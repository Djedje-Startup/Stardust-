-- Fichiers et pièces jointes (spécification 9.6) : contenu chiffré au repos,
-- adressé par empreinte SHA-256, rangé sous org/<organisation_id>/.
SET LOCAL ROLE stardust_proprietaire;
CREATE TABLE sync.fichier (
    organisation_id  uuid NOT NULL REFERENCES plateforme.organisation (id),
    empreinte        text NOT NULL CHECK (empreinte ~ '^[0-9a-f]{64}$'),
    taille           bigint NOT NULL CHECK (taille >= 0),
    depose_par       uuid NOT NULL REFERENCES plateforme.personne (id),
    depose_le        timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (organisation_id, empreinte)
);
ALTER TABLE sync.fichier ENABLE ROW LEVEL SECURITY;
ALTER TABLE sync.fichier FORCE ROW LEVEL SECURITY;
CREATE POLICY isolation ON sync.fichier
    USING (organisation_id = nullif(current_setting('djecore.organisation_id', true), '')::uuid)
    WITH CHECK (organisation_id = nullif(current_setting('djecore.organisation_id', true), '')::uuid);
GRANT SELECT, INSERT ON sync.fichier TO stardust_app;
RESET ROLE;
