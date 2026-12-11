-- Rôles et permissions côté serveur (djecore-administration) : une permission
-- est (module, action) ; un rôle est attribué à une personne sur une portée
-- organisation | site | unite. Refus par défaut. Données d'organisation : RLS forcée.
SET LOCAL ROLE stardust_proprietaire;
CREATE SCHEMA noyau;

CREATE TABLE noyau.role (
    id               uuid PRIMARY KEY,
    organisation_id  uuid NOT NULL REFERENCES plateforme.organisation (id),
    nom              text NOT NULL CHECK (length(nom) BETWEEN 1 AND 100),
    UNIQUE (id, organisation_id),
    UNIQUE (organisation_id, nom)
);

CREATE TABLE noyau.role_permission (
    role_id          uuid NOT NULL,
    organisation_id  uuid NOT NULL,
    module           text NOT NULL,
    action           text NOT NULL,
    PRIMARY KEY (role_id, module, action),
    FOREIGN KEY (role_id, organisation_id) REFERENCES noyau.role (id, organisation_id)
);

CREATE TABLE noyau.attribution (
    id               uuid PRIMARY KEY,
    organisation_id  uuid NOT NULL,
    personne_id      uuid NOT NULL,
    role_id          uuid NOT NULL,
    portee           text NOT NULL CHECK (portee IN ('organisation', 'site', 'unite')),
    portee_id        uuid,
    CHECK ((portee = 'organisation') = (portee_id IS NULL)),
    FOREIGN KEY (personne_id, organisation_id) REFERENCES plateforme.personne (id, organisation_id),
    FOREIGN KEY (role_id, organisation_id) REFERENCES noyau.role (id, organisation_id)
);
CREATE INDEX attribution_personne ON noyau.attribution (organisation_id, personne_id);

DO $$
DECLARE t text;
BEGIN
    FOREACH t IN ARRAY ARRAY['role', 'role_permission', 'attribution'] LOOP
        EXECUTE format('ALTER TABLE noyau.%I ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format('ALTER TABLE noyau.%I FORCE ROW LEVEL SECURITY', t);
        EXECUTE format($p$CREATE POLICY isolation ON noyau.%I
            USING (organisation_id = nullif(current_setting('djecore.organisation_id', true), '')::uuid)
            WITH CHECK (organisation_id = nullif(current_setting('djecore.organisation_id', true), '')::uuid)$p$, t);
    END LOOP;
END $$;

-- Offres affichées par le site et par DjeDje (lecture publique).
CREATE TABLE plateforme.offre (
    code           text PRIMARY KEY CHECK (code ~ '^[a-z0-9_]{1,40}$'),
    nom            text NOT NULL,
    modules        text[] NOT NULL,
    appareils_max  integer NOT NULL CHECK (appareils_max >= 1),
    prix           numeric(14, 2) NOT NULL CHECK (prix >= 0),
    devise         char(3) NOT NULL,
    publique       boolean NOT NULL DEFAULT false
);

GRANT USAGE ON SCHEMA noyau TO stardust_app;
GRANT SELECT, INSERT, UPDATE ON noyau.role, noyau.role_permission, noyau.attribution TO stardust_app;
-- Retirer une permission ou une attribution est une suppression réelle (pas une donnée métier).
GRANT DELETE ON noyau.role_permission, noyau.attribution TO stardust_app;
GRANT SELECT, INSERT, UPDATE ON plateforme.offre TO stardust_app;
RESET ROLE;
