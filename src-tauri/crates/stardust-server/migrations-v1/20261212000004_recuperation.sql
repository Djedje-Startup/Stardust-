-- Récupération de compte (spécification 7.2) : code à usage unique haché,
-- 10 minutes, 5 essais ; puis jeton de récupération haché, usage unique.
SET LOCAL ROLE stardust_proprietaire;
CREATE TABLE plateforme.recuperation (
    id                 uuid PRIMARY KEY,
    personne_id        uuid NOT NULL REFERENCES plateforme.personne (id),
    code_empreinte     bytea NOT NULL CHECK (length(code_empreinte) = 32),
    jeton_empreinte    bytea UNIQUE CHECK (length(jeton_empreinte) = 32),
    cree_le            timestamptz NOT NULL DEFAULT now(),
    expire_le          timestamptz NOT NULL,
    tentatives         integer NOT NULL DEFAULT 0,
    utilisee_le        timestamptz
);
CREATE INDEX recuperation_personne ON plateforme.recuperation (personne_id, cree_le DESC);
GRANT SELECT, INSERT, UPDATE ON plateforme.recuperation TO stardust_app;
RESET ROLE;
