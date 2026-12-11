-- Double authentification TOTP (spécification 5.1 : obligatoire pour la plateforme).
-- Le secret est CHIFFRÉ (AES-256-GCM, clé serveur STARDUST_CLE_CHIFFREMENT) ;
-- le dernier pas de temps accepté empêche de rejouer un code.
SET LOCAL ROLE stardust_proprietaire;
ALTER TABLE plateforme.personne
    ADD COLUMN totp_secret_chiffre bytea,
    ADD COLUMN totp_dernier_pas bigint NOT NULL DEFAULT 0,
    ADD CONSTRAINT plateforme_exige_2fa CHECK (typ <> 'plateforme' OR totp_secret_chiffre IS NOT NULL) NOT VALID;
RESET ROLE;
