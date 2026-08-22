-- Module de caisse : entrées (paiements reçus physiquement à l'agence) et
-- sorties (dépenses) simples. Purement local à Stardust (Djedje n'a pas
-- besoin de connaître la comptabilité interne de l'agence) — fonctionne
-- donc aussi hors-ligne, contrairement à la réactivation qu'une entrée peut
-- déclencher (qui nécessite la base Djedje).
CREATE TABLE IF NOT EXISTS caisse_mouvements (
    mouvement_id TEXT PRIMARY KEY,
    type_mouvement TEXT NOT NULL CHECK (type_mouvement IN ('ENTREE', 'SORTIE')),
    montant INTEGER NOT NULL CHECK (montant > 0),
    devise TEXT NOT NULL DEFAULT 'XOF',
    moyen_paiement TEXT,
    motif TEXT,
    id_etablissement TEXT,
    abonnement_id TEXT,
    reactivation_demandee INTEGER NOT NULL DEFAULT 0,
    reactivation_statut TEXT NOT NULL DEFAULT 'NON_APPLICABLE' CHECK (reactivation_statut IN ('NON_APPLICABLE', 'REUSSIE', 'ECHOUEE')),
    reactivation_erreur TEXT,
    description TEXT,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_caisse_mouvements_created_at ON caisse_mouvements(created_at DESC);
CREATE INDEX IF NOT EXISTS idx_caisse_mouvements_etablissement ON caisse_mouvements(id_etablissement);
CREATE INDEX IF NOT EXISTS idx_caisse_mouvements_abonnement ON caisse_mouvements(abonnement_id);
