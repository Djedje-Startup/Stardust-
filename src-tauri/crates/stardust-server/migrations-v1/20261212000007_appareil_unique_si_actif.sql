-- A3 (validé par le propriétaire le 2026-12-12) : une machine = un poste ACTIF
-- par licence. L'ancienne contrainte UNIQUE (licence_id, empreinte_materielle)
-- comptait aussi les postes révoqués : un PC qui avait perdu son trousseau
-- (nouvelle clé d'appareil, même empreinte matérielle) ne pouvait plus jamais
-- être rattaché, même après révocation de son ancien poste. Les lignes révoquées
-- restent en base (historique, liste de révocation signée, audit).
-- Test : tests/v1_integration.rs,
-- une_machine_dont_le_poste_est_revoque_peut_etre_enrolee_a_nouveau.
SET LOCAL ROLE stardust_proprietaire;
ALTER TABLE plateforme.appareil DROP CONSTRAINT appareil_licence_id_empreinte_materielle_key;
CREATE UNIQUE INDEX appareil_actif_unique_par_machine
    ON plateforme.appareil (licence_id, empreinte_materielle)
    WHERE revoque_le IS NULL;
RESET ROLE;
