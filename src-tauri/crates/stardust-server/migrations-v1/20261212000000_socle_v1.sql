-- =====================================================================
-- Stardust v1 — socle (spécification 3.3, 3.4, 5, 8, 9).
-- Exécutée par `stardust_migration` ; les objets appartiennent à
-- `stardust_proprietaire` (NOLOGIN). Le serveur en marche se connecte en
-- `stardust_app` : non propriétaire, sans BYPASSRLS, sans DELETE.
-- =====================================================================
SET LOCAL ROLE stardust_proprietaire;

CREATE SCHEMA plateforme;
CREATE SCHEMA sync;

-- ---------------------------------------------------------------------
-- Plateforme
-- ---------------------------------------------------------------------
CREATE TABLE plateforme.organisation (
    id          uuid PRIMARY KEY,
    nom         text NOT NULL CHECK (length(nom) BETWEEN 1 AND 200),
    cree_le     timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE plateforme.personne (
    id              uuid PRIMARY KEY,
    organisation_id uuid REFERENCES plateforme.organisation (id),
    typ             text NOT NULL CHECK (typ IN ('utilisateur', 'responsable', 'plateforme')),
    email           text NOT NULL CHECK (email = lower(email) AND position('@' in email) > 1),
    hache_mdp       text NOT NULL,
    nom             text NOT NULL,
    actif           boolean NOT NULL DEFAULT true,
    echecs          integer NOT NULL DEFAULT 0,
    verrou_jusqu    timestamptz,
    version_perm    bigint NOT NULL DEFAULT 1,
    cree_le         timestamptz NOT NULL DEFAULT now(),
    -- un utilisateur d'organisation appartient à une organisation ; un
    -- administrateur plateforme à aucune.
    CHECK ((typ = 'utilisateur') = (organisation_id IS NOT NULL)),
    UNIQUE (id, organisation_id)
);
-- L'e-mail est l'identifiant de connexion : unique sur toute la plateforme.
CREATE UNIQUE INDEX personne_email_unique ON plateforme.personne (email);

CREATE TABLE plateforme.licence (
    id               uuid PRIMARY KEY,
    -- HMAC-SHA256(cle, cle_hmac_licences) : la clé n'est JAMAIS stockée en clair.
    cle_empreinte    bytea NOT NULL UNIQUE CHECK (length(cle_empreinte) = 32),
    cle_suffixe      text NOT NULL CHECK (length(cle_suffixe) = 4),
    offre            text NOT NULL,
    modules          text[] NOT NULL,
    appareils_max    integer NOT NULL CHECK (appareils_max >= 1),
    expire_le        timestamptz NOT NULL,
    revoquee_le      timestamptz,
    utilisee_le      timestamptz,
    organisation_id  uuid REFERENCES plateforme.organisation (id),
    cree_par         uuid REFERENCES plateforme.personne (id),
    cree_le          timestamptz NOT NULL DEFAULT now(),
    row_version      bigint NOT NULL DEFAULT 1,
    CHECK ((utilisee_le IS NULL) = (organisation_id IS NULL))
);

CREATE TABLE plateforme.appareil (
    id                    uuid PRIMARY KEY,
    organisation_id       uuid NOT NULL REFERENCES plateforme.organisation (id),
    licence_id            uuid NOT NULL REFERENCES plateforme.licence (id),
    cle_publique          bytea NOT NULL CHECK (length(cle_publique) = 32),
    -- empreinte SHA-256 (base64url) de la clé publique : `cnf.jkt` / `jkt`.
    jkt                   text NOT NULL UNIQUE,
    empreinte_materielle  bytea NOT NULL CHECK (length(empreinte_materielle) = 32),
    nom                   text NOT NULL,
    enrole_le             timestamptz NOT NULL DEFAULT now(),
    revoque_le            timestamptz,
    UNIQUE (licence_id, empreinte_materielle)
);

CREATE TABLE plateforme.session (
    id               uuid PRIMARY KEY,
    personne_id      uuid NOT NULL REFERENCES plateforme.personne (id),
    organisation_id  uuid REFERENCES plateforme.organisation (id),
    audience         text NOT NULL CHECK (audience IN ('djedje', 'zenith', 'admin')),
    cree_le          timestamptz NOT NULL DEFAULT now(),
    revoquee_le      timestamptz,
    FOREIGN KEY (personne_id, organisation_id) REFERENCES plateforme.personne (id, organisation_id)
);

-- Jeton de rafraîchissement : opaque, stocké HACHÉ (SHA-256), rotation à
-- chaque usage ; réutiliser un jeton consommé révoque toute la session.
CREATE TABLE plateforme.jeton_rafraichissement (
    empreinte    bytea PRIMARY KEY CHECK (length(empreinte) = 32),
    session_id   uuid NOT NULL REFERENCES plateforme.session (id),
    emis_le      timestamptz NOT NULL DEFAULT now(),
    expire_le    timestamptz NOT NULL,
    consomme_le  timestamptz
);
CREATE INDEX jeton_rafraichissement_session ON plateforme.jeton_rafraichissement (session_id);

-- ---------------------------------------------------------------------
-- Audit : ajout seul, chaîné par hachage.
-- ---------------------------------------------------------------------
CREATE TABLE plateforme.audit (
    id                 bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    horodatage         timestamptz NOT NULL DEFAULT clock_timestamp(),
    organisation_id    uuid,
    acteur             text NOT NULL,
    action             text NOT NULL,
    detail             jsonb NOT NULL DEFAULT '{}'::jsonb,
    hachage_precedent  bytea,
    hachage            bytea NOT NULL
);

CREATE FUNCTION plateforme.audit_chainer() RETURNS trigger
LANGUAGE plpgsql AS $$
DECLARE
    precedent bytea;
BEGIN
    -- Sérialise les écritures d'audit : la chaîne reste linéaire.
    PERFORM pg_advisory_xact_lock(hashtext('plateforme.audit'));
    SELECT hachage INTO precedent FROM plateforme.audit ORDER BY id DESC LIMIT 1;
    NEW.hachage_precedent := precedent;
    NEW.hachage := sha256(
        coalesce(precedent, '\x'::bytea)
        || convert_to(
            NEW.horodatage::text || '|' || coalesce(NEW.organisation_id::text, '') || '|'
            || NEW.acteur || '|' || NEW.action || '|' || NEW.detail::text, 'UTF8'));
    RETURN NEW;
END $$;

CREATE TRIGGER audit_chainer BEFORE INSERT ON plateforme.audit
    FOR EACH ROW EXECUTE FUNCTION plateforme.audit_chainer();

CREATE FUNCTION plateforme.audit_immuable() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    RAISE EXCEPTION 'le journal d''audit est en ajout seul';
END $$;

CREATE TRIGGER audit_immuable BEFORE UPDATE OR DELETE OR TRUNCATE ON plateforme.audit
    FOR EACH STATEMENT EXECUTE FUNCTION plateforme.audit_immuable();

-- ---------------------------------------------------------------------
-- Synchronisation (spécification 9) — données d'organisation : RLS FORCÉE.
-- ---------------------------------------------------------------------
CREATE TABLE sync.compteur (
    organisation_id  uuid PRIMARY KEY REFERENCES plateforme.organisation (id),
    version          bigint NOT NULL DEFAULT 0
);

CREATE TABLE sync.operation_recue (
    organisation_id  uuid NOT NULL REFERENCES plateforme.organisation (id),
    op_id            uuid NOT NULL,
    resultat         jsonb NOT NULL,
    recu_le          timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (organisation_id, op_id)
);

-- Dernier état connu de chaque entité synchronisée.
CREATE TABLE sync.donnees (
    organisation_id  uuid NOT NULL REFERENCES plateforme.organisation (id),
    entite           text NOT NULL,
    entite_id        uuid NOT NULL,
    version_serveur  bigint NOT NULL,
    row_version      bigint NOT NULL,
    supprime         boolean NOT NULL DEFAULT false,
    donnees          jsonb NOT NULL,
    modifie_le       timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (organisation_id, entite, entite_id)
);
CREATE INDEX donnees_tirage ON sync.donnees (organisation_id, version_serveur);

-- Refus par défaut : sans `SET LOCAL djecore.organisation_id`, aucune ligne.
DO $$
DECLARE t text;
BEGIN
    FOREACH t IN ARRAY ARRAY['compteur', 'operation_recue', 'donnees'] LOOP
        EXECUTE format('ALTER TABLE sync.%I ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format('ALTER TABLE sync.%I FORCE ROW LEVEL SECURITY', t);
        EXECUTE format($p$CREATE POLICY isolation ON sync.%I
            USING (organisation_id = nullif(current_setting('djecore.organisation_id', true), '')::uuid)
            WITH CHECK (organisation_id = nullif(current_setting('djecore.organisation_id', true), '')::uuid)$p$, t);
    END LOOP;
END $$;

-- ---------------------------------------------------------------------
-- Droits du rôle applicatif : pas de DELETE, pas de TRUNCATE, pas de DDL.
-- ---------------------------------------------------------------------
GRANT USAGE ON SCHEMA plateforme, sync TO stardust_app;
GRANT SELECT, INSERT, UPDATE ON
    plateforme.organisation, plateforme.personne, plateforme.licence,
    plateforme.appareil, plateforme.session, plateforme.jeton_rafraichissement
    TO stardust_app;
GRANT SELECT, INSERT ON plateforme.audit TO stardust_app;
GRANT SELECT, INSERT, UPDATE ON sync.compteur, sync.operation_recue, sync.donnees TO stardust_app;
GRANT USAGE ON SCHEMA plateforme TO stardust_lecture_audit;
GRANT SELECT ON plateforme.audit TO stardust_lecture_audit;

-- Rendre la main au rôle de migration (sqlx inscrit ensuite la migration).
RESET ROLE;
