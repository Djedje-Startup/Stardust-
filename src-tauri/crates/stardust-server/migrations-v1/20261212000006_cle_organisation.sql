-- D-18 : clé de données (DEK) de chaque organisation, qui chiffre au repos les
-- valeurs sensibles reçues des postes (`$sensible` -> `$scelle`, voir
-- src/v1/scellement.rs). Gardée chiffrée par la clé maîtresse du serveur
-- (STARDUST_KEK, AES-256-GCM, contexte authentifié = organisation) : jamais en
-- clair en base. Une ligne par organisation ; ni modification ni suppression
-- par le rôle applicatif.
SET LOCAL ROLE stardust_proprietaire;
CREATE TABLE sync.cle_organisation (
    organisation_id  uuid PRIMARY KEY REFERENCES plateforme.organisation (id),
    -- nonce (12) || DEK chiffrée (32) || étiquette (16)
    dek_chiffree     bytea NOT NULL CHECK (length(dek_chiffree) = 60),
    version_kek      integer NOT NULL DEFAULT 1,
    cree_le          timestamptz NOT NULL DEFAULT now()
);
ALTER TABLE sync.cle_organisation ENABLE ROW LEVEL SECURITY;
ALTER TABLE sync.cle_organisation FORCE ROW LEVEL SECURITY;
CREATE POLICY isolation ON sync.cle_organisation
    USING (organisation_id = nullif(current_setting('djecore.organisation_id', true), '')::uuid)
    WITH CHECK (organisation_id = nullif(current_setting('djecore.organisation_id', true), '')::uuid);
GRANT SELECT, INSERT ON sync.cle_organisation TO stardust_app;
RESET ROLE;
