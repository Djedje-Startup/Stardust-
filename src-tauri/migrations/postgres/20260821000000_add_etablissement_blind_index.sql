-- ============================================================================
-- Ajout d'index aveugles (blind index) sur Etablissement.numero_agrement et
-- Etablissement.email, chiffrés en BYTEA et donc impossibles à retrouver par
-- égalité directe (chaque chiffrement produit un IV aléatoire).
--
-- Corrige un bug réel : recovery_service.rs::init_recovery comparait
-- `e.numero_agrement = $1` (une valeur en clair) à une colonne BYTEA chiffrée
-- — cette comparaison ne matchait JAMAIS, la récupération de compte était
-- cassée depuis toujours, silencieusement (aucune erreur, juste "établissement
-- introuvable" à chaque tentative).
-- ============================================================================

ALTER TABLE Etablissement
    ADD COLUMN IF NOT EXISTS numero_agrement_bidx BYTEA,
    ADD COLUMN IF NOT EXISTS email_bidx BYTEA;

CREATE INDEX IF NOT EXISTS idx_etablissement_numero_agrement_bidx
    ON Etablissement(numero_agrement_bidx);

CREATE INDEX IF NOT EXISTS idx_etablissement_email_bidx
    ON Etablissement(email_bidx)
    WHERE email_bidx IS NOT NULL;
