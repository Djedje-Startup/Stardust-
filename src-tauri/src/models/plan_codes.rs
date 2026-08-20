// src/models/plan_codes.rs
//
// Source de vérité unique pour les codes de plan et de durée du contrat de
// données partagé avec Djedje. Ces valeurs sont des CHECK constraints
// PostgreSQL strictes sur `abonnements.plan`/`duree` et `paiements_plan.
// plan_type`/`duree` (base commune) : toute autre valeur fait échouer
// l'écriture côté SQL. Utiliser exclusivement ces constantes/fonctions
// plutôt que des chaînes littérales dispersées dans le code.

/// Codes de plan canoniques — voir `public/Répartition Standard.docx` côté
/// Djedje pour la grille de fonctionnalités par offre.
pub const STANDARD: &str = "STANDARD";
pub const PREMIUM: &str = "PREMIUM";
pub const GOLDEN: &str = "GOLDEN";

pub const PLAN_CODES: [&str; 3] = [STANDARD, PREMIUM, GOLDEN];

/// Codes de durée canoniques.
pub const MONTHLY: &str = "MONTHLY";
pub const QUARTERLY: &str = "QUARTERLY";
pub const SEMESTER: &str = "SEMESTER";
pub const YEARLY: &str = "YEARLY";
pub const LIFETIME: &str = "LIFETIME";

pub const DUREE_CODES: [&str; 5] = [MONTHLY, QUARTERLY, SEMESTER, YEARLY, LIFETIME];

pub fn is_valid_plan(plan: &str) -> bool {
    PLAN_CODES.contains(&plan)
}

pub fn is_valid_duree(duree: &str) -> bool {
    DUREE_CODES.contains(&duree)
}

/// Normalise une valeur de plan vers un code canonique. Tolère la casse et
/// les anciens noms utilisés historiquement dans Stardust (BASIC/GOLD/
/// ENTERPRISE) afin de ne pas casser les saisies existantes, mais ne renvoie
/// jamais autre chose qu'un des 3 codes canoniques.
pub fn normalize_plan(input: &str) -> Option<&'static str> {
    match input.trim().to_uppercase().as_str() {
        "STANDARD" | "BASIC" => Some(STANDARD),
        "PREMIUM" => Some(PREMIUM),
        "GOLDEN" | "GOLD" | "ENTERPRISE" => Some(GOLDEN),
        _ => None,
    }
}

/// Normalise une valeur de durée vers un code canonique. Tolère les anciens
/// codes français utilisés historiquement dans Stardust.
pub fn normalize_duree(input: &str) -> Option<&'static str> {
    match input.trim().to_uppercase().as_str() {
        "MONTHLY" | "MENSUEL" => Some(MONTHLY),
        "QUARTERLY" | "TRIMESTRIEL" => Some(QUARTERLY),
        "SEMESTER" | "SEMESTRIEL" => Some(SEMESTER),
        "YEARLY" | "ANNUEL" => Some(YEARLY),
        "LIFETIME" | "A_VIE" => Some(LIFETIME),
        _ => None,
    }
}
