// src/services/abonnement/service.rs
use sqlx::{PgPool, Row};
use chrono::{Utc, DateTime};
use log::{info, warn, error};
use anyhow::Result;
use uuid::Uuid;
use serde_json::json;

#[derive(sqlx::FromRow)]
struct LicenceExpiration {
    pub licence_id: Uuid,
    pub id_etablissement: Uuid,
    pub date_expiration: DateTime<Utc>,
    pub licence_key: String,
    pub grace_period_jours: Option<i32>,
}

/// Statistiques renvoyées par `rattraper_abonnements_manquants`.
#[derive(Debug, Default, serde::Serialize)]
pub struct RattrapageStats {
    pub examinees: u32,
    pub creees: u32,
    pub deja_existantes: u32,
    pub ignorees: u32,
    pub erreurs: u32,
}

/// ⚠️ Deux bases PostgreSQL distinctes cohabitent ici :
/// - `pool` : base PROPRE à Stardust (activation_keys, security_audit_logs,
///   used_challenges, paiement_sessions...) — utilisée pour tout ce qui est
///   interne à Stardust.
/// - `djedje_pool` : base PARTAGÉE avec Djedje — utilisée UNIQUEMENT pour le
///   contrat de données abonnements/licences/evenements_licence (c'est cette
///   base que Djedje relit directement toutes les ~3 minutes).
/// Ne jamais utiliser l'un pour une requête destinée à l'autre : les deux
/// bases n'ont ni les mêmes contraintes, ni forcément le même schéma.
pub struct AbonnementService {
    pool: PgPool,
    djedje_pool: PgPool,
    key_manager: crate::crypto::CryptoKeyManager,
}

impl AbonnementService {
    pub fn new(pool: PgPool, djedje_pool: PgPool, key_manager: crate::crypto::CryptoKeyManager) -> Self {
        Self { pool, djedje_pool, key_manager }
    }

    // ================================================================
    // 1. VÉRIFICATION DES LICENCES EXPIRÉES
    // ================================================================

    pub async fn verifier_licences_expirees(&self) -> Result<Vec<Uuid>> {
        info!("🔍 Vérification des licences expirées...");
        
        let now = Utc::now();
        
        let licences = sqlx::query_as::<_, LicenceExpiration>(
            r#"
            SELECT 
                l.licence_id, 
                l.id_etablissement, 
                l.date_expiration, 
                l.licence_key,
                COALESCE(c.grace_period_days, 7) as grace_period_jours
            FROM licences l
            LEFT JOIN configuration_paiement c ON c.id_etablissement = l.id_etablissement
            WHERE l.statut IN ('ACTIVE', 'GRACE_PERIOD')
            AND l.duree != 'A_VIE'
            AND l.date_expiration IS NOT NULL
            "#
        )
        .fetch_all(&self.djedje_pool)
        .await?;

        let mut expirations = Vec::new();

        for licence in licences {
            let expiration = licence.date_expiration;
            let jours_restants = (expiration - now).num_days();
            let grace_period = licence.grace_period_jours.unwrap_or(7) as i64;

            // ✅ Si la licence est expirée depuis plus que la période de grâce
            if jours_restants < -grace_period {
                // Mettre à jour la licence
                sqlx::query(
                    r#"
                    UPDATE licences
                    SET statut = 'EXPIRED',
                        updated_at = CURRENT_TIMESTAMP
                    WHERE licence_id = $1
                    "#
                )
                .bind(licence.licence_id)
                .execute(&self.djedje_pool)
                .await?;

                // Mettre à jour l'abonnement associé
                sqlx::query(
                    r#"
                    UPDATE abonnements
                    SET statut = 'EXPIRE',
                        updated_at = CURRENT_TIMESTAMP
                    WHERE licence_id = $1
                    AND statut = 'ACTIF'
                    "#
                )
                .bind(licence.licence_id)
                .execute(&self.djedje_pool)
                .await?;

                expirations.push(licence.licence_id);

                // Enregistrer l'événement
                sqlx::query(
                    r#"
                    INSERT INTO evenements_licence (
                        id_etablissement, licence_id, type_event, message, details
                    ) VALUES ($1, $2, 'EXPIRATION', $3, $4)
                    "#
                )
                .bind(licence.id_etablissement)
                .bind(licence.licence_id)
                .bind(format!("Licence expirée - {} jours après la période de grâce", -jours_restants - grace_period))
                .bind(json!({
                    "date_expiration": licence.date_expiration,
                    "grace_period": grace_period,
                    "jours_restants": jours_restants
                }))
                .execute(&self.djedje_pool)
                .await?;

                info!("⛔ Licence expirée: {}", licence.licence_key);

            // ✅ Si la licence est en période de grâce
            } else if jours_restants < 0 {
                sqlx::query(
                    r#"
                    UPDATE licences
                    SET statut = 'GRACE_PERIOD',
                        updated_at = CURRENT_TIMESTAMP
                    WHERE licence_id = $1
                    "#
                )
                .bind(licence.licence_id)
                .execute(&self.djedje_pool)
                .await?;

                warn!("⏳ Licence en période de grâce: {} ({} jours)", 
                    licence.licence_key, -jours_restants);
            }
        }

        if !expirations.is_empty() {
            info!("✅ {} licences expirées", expirations.len());
        } else {
            info!("✅ Aucune licence expirée");
        }

        Ok(expirations)
    }

    // ================================================================
    // 2. VÉRIFICATION AUTO-REVOKE (SÉCURITÉ)
    // ================================================================

    pub async fn verifier_auto_revoke(&self) -> Result<Vec<Uuid>> {
        info!("🔍 Vérification des licences auto-revoke...");
        
        let mut revoked = Vec::new();
        
        // ✅ 1. Détecter les clés utilisées sur plusieurs appareils en même temps
        let suspicious = sqlx::query(
            r#"
            SELECT 
                ak.id as activation_key_id,
                ak.key_text,
                COUNT(DISTINCT a.identifiant_unique) as device_count,
                COUNT(DISTINCT a.adresse_mac) as mac_count
            FROM activation_keys ak
            JOIN licences l ON l.licence_key = ak.key_text
            JOIN activations_appareils a ON a.licence_id = l.licence_id
            WHERE a.date_activation > NOW() - INTERVAL '1 hour'
            AND ak.auto_revoke = 1
            AND ak.status = 'active'
            GROUP BY ak.id, ak.key_text
            HAVING COUNT(DISTINCT a.identifiant_unique) > 1
            "#
        )
        .fetch_all(&self.pool)
        .await?;

        for row in suspicious {
            let key_id: i32 = row.get("activation_key_id");
            let key_text: String = row.get("key_text");
            let device_count: i64 = row.get("device_count");
            
            warn!("🚨 Clé suspecte: {} ({} appareils)", key_text, device_count);
            
            // ✅ Révocation automatique
            let result = sqlx::query(
                r#"
                UPDATE activation_keys
                SET status = 'revoked',
                    revocations = revocations + 1,
                    updated_at = NOW(),
                    sync_date = NOW()
                WHERE id = $1
                AND auto_revoke = 1
                AND status = 'active'
                RETURNING id
                "#
            )
            .bind(key_id)
            .fetch_optional(&self.pool)
            .await?;

            if let Some(row) = result {
                let revoked_id: i32 = row.get("id");
                let revoked_uuid = Uuid::from_u64_pair(revoked_id as u64, 0);
                revoked.push(revoked_uuid);
                
                // ✅ Enregistrer l'événement
                let _ = sqlx::query(
                    r#"
                    INSERT INTO evenements_licence (
                        id_etablissement, licence_id, type_event, message, details, source
                    ) 
                    SELECT 
                        l.id_etablissement, 
                        l.licence_id, 
                        'REVOCATION', 
                        $1,
                        jsonb_build_object('reason', 'auto_revoke', 'device_count', $2),
                        'SYSTEM'
                    FROM licences l
                    WHERE l.licence_key = $3
                    "#
                )
                .bind(format!("Révocation automatique - {} appareils détectés", device_count))
                .bind(device_count)
                .bind(&key_text)
                .execute(&self.pool)
                .await;
                
                warn!("🚫 Licence révoquée automatiquement: {}", key_text);
            }
        }

        // ✅ 2. Détecter les tentatives de force brute
        let brute_force = sqlx::query(
            r#"
            SELECT 
                ak.id as activation_key_id,
                ak.key_text,
                COUNT(*) as failed_attempts
            FROM security_audit_logs sal
            JOIN activation_keys ak ON ak.id = sal.activation_key_id
            WHERE sal.action = 'validate'
            AND sal.created_at > NOW() - INTERVAL '1 hour'
            AND sal.details LIKE '%failed%'
            AND ak.auto_revoke = 1
            AND ak.status = 'active'
            GROUP BY ak.id, ak.key_text
            HAVING COUNT(*) > 5
            "#
        )
        .fetch_all(&self.pool)
        .await?;

        for row in brute_force {
            let key_id: i32 = row.get("activation_key_id");
            let key_text: String = row.get("key_text");
            let failed_attempts: i64 = row.get("failed_attempts");
            
            warn!("🚨 Force brute détectée sur: {} ({} tentatives échouées)", key_text, failed_attempts);
            
            let result = sqlx::query(
                r#"
                UPDATE activation_keys
                SET status = 'revoked',
                    revocations = revocations + 1,
                    updated_at = NOW(),
                    sync_date = NOW()
                WHERE id = $1
                AND auto_revoke = 1
                AND status = 'active'
                RETURNING id
                "#
            )
            .bind(key_id)
            .fetch_optional(&self.pool)
            .await?;

            if let Some(row) = result {
                let revoked_id: i32 = row.get("id");
                let revoked_uuid = Uuid::from_u64_pair(revoked_id as u64, 0);
                revoked.push(revoked_uuid);
                warn!("🚫 Licence révoquée (force brute): {}", key_text);
            }
        }

        if !revoked.is_empty() {
            info!("✅ {} licences révoquées automatiquement", revoked.len());
        }
        
        Ok(revoked)
    }

    // ================================================================
    // 3. NETTOYAGE DES CHALLENGES EXPIRÉS
    // ================================================================

    pub async fn nettoyer_challenges_expires(&self) -> Result<usize> {
        let result = sqlx::query(
            r#"
            DELETE FROM used_challenges
            WHERE expires_at < NOW()
            "#
        )
        .execute(&self.pool)
        .await?;
        
        let count = result.rows_affected() as usize;
        if count > 0 {
            info!("🧹 {} challenges expirés nettoyés", count);
        }
        
        Ok(count)
    }

    // ================================================================
    // 4. NETTOYAGE DES SESSIONS DE PAIEMENT EXPIRÉES
    // ================================================================

    pub async fn nettoyer_sessions_expirees(&self) -> Result<usize> {
        let result = sqlx::query(
            r#"
            DELETE FROM paiement_sessions
            WHERE date_expiration < NOW()
            "#
        )
        .execute(&self.pool)
        .await?;
        
        let count = result.rows_affected() as usize;
        if count > 0 {
            info!("🧹 {} sessions de paiement expirées nettoyées", count);
        }
        
        Ok(count)
    }

    // ================================================================
    // 5. STATUT D'UNE LICENCE
    // ================================================================

    pub async fn get_statut_licence(&self, licence_key: &str) -> Result<LicenceStatusResponse> {
        let row = sqlx::query(
            r#"
            SELECT 
                l.licence_id,
                l.statut,
                l.date_expiration,
                l.duree,
                COALESCE(c.grace_period_days, 7) as grace_period_jours
            FROM licences l
            LEFT JOIN configuration_paiement c ON c.id_etablissement = l.id_etablissement
            WHERE l.licence_key = $1
            "#
        )
        .bind(licence_key)
        .fetch_optional(&self.djedje_pool)
        .await?;

        if let Some(row) = row {
            let statut: String = row.get("statut");
            let date_expiration: DateTime<Utc> = row.get("date_expiration");
            let duree: Option<String> = row.get("duree");
            let grace_period_jours: Option<i32> = row.get("grace_period_jours");

            let now = Utc::now();
            let jours_restants = (date_expiration - now).num_days();
            let grace_period = grace_period_jours.unwrap_or(7) as i64;

            let (statut_final, est_actif, est_suspendu, est_expire, est_en_grace_period) = 
                if duree.as_deref() == Some("A_VIE") {
                    ("ACTIVE".to_string(), true, false, false, false)
                } else if statut == "REVOKED" {
                    ("REVOKED".to_string(), false, false, true, false)
                } else if statut == "SUSPENDED" {
                    ("SUSPENDED".to_string(), false, true, false, false)
                } else if jours_restants > 0 {
                    ("ACTIVE".to_string(), true, false, false, false)
                } else if jours_restants >= -grace_period {
                    ("GRACE_PERIOD".to_string(), false, false, false, true)
                } else {
                    ("EXPIRED".to_string(), false, false, true, false)
                };

            let statut_clone = statut_final.clone();

            Ok(LicenceStatusResponse {
                statut: statut_final,
                date_expiration: Some(date_expiration),
                jours_restants: Some(jours_restants),
                est_actif,
                est_suspendu,
                est_expire,
                est_en_grace_period,
                grace_period_restante: if est_en_grace_period { Some(grace_period + jours_restants) } else { None },
                message: match statut_clone.as_str() {
                    "ACTIVE" => format!("✅ Licence active - {} jours restants", jours_restants),
                    "GRACE_PERIOD" => format!("⚠️ Période de grâce - {} jours restants", grace_period + jours_restants),
                    "EXPIRED" => "❌ Licence expirée - Veuillez renouveler".to_string(),
                    "SUSPENDED" => "⛔ Licence suspendue - Contactez l'administrateur".to_string(),
                    "REVOKED" => "🚫 Licence révoquée".to_string(),
                    _ => "Statut inconnu".to_string(),
                },
            })
        } else {
            Ok(LicenceStatusResponse {
                statut: "INEXISTANT".to_string(),
                date_expiration: None,
                jours_restants: None,
                est_actif: false,
                est_suspendu: false,
                est_expire: false,
                est_en_grace_period: false,
                grace_period_restante: None,
                message: "Licence non trouvée".to_string(),
            })
        }
    }

    // ================================================================
    // 7. RÉACTIVATION (paiement à l'agence) — TRANSACTIONNEL
    // ================================================================
    //
    // Écrit dans la base PostgreSQL PARTAGÉE avec Djedje : abonnements +
    // licences + evenements_licence dans UNE SEULE transaction, pour que
    // Djedje (qui lit directement cette base toutes les ~3 minutes, plus une
    // reprise immédiate à la reconnexion) voie un état toujours cohérent —
    // jamais un abonnement ACTIF avec une licence encore SUSPENDED/EXPIRED.

    /// Calcule (date_debut, date_prochain_paiement, date_fin) pour une durée
    /// canonique donnée, à partir d'un instant de départ. `LIFETIME` ne
    /// renouvelle jamais : les deux dates de fin sont `None`.
    fn calculer_dates_abonnement(
        duree: &str,
        depuis: DateTime<Utc>,
    ) -> Result<(DateTime<Utc>, Option<DateTime<Utc>>, Option<DateTime<Utc>>)> {
        let fin = match duree {
            "MONTHLY" => Some(depuis + chrono::Months::new(1)),
            "QUARTERLY" => Some(depuis + chrono::Months::new(3)),
            "SEMESTER" => Some(depuis + chrono::Months::new(6)),
            "YEARLY" => Some(depuis + chrono::Months::new(12)),
            "LIFETIME" => None,
            other => return Err(anyhow::anyhow!("Durée inconnue: {}", other)),
        };
        Ok((depuis, fin, fin))
    }

    /// ================================================================
    /// CRÉATION INITIALE — à la génération d'une nouvelle clé de licence
    /// ================================================================
    ///
    /// Djedje est volontairement codé pour ne JAMAIS fabriquer de données
    /// d'abonnement par défaut de son côté — PostgreSQL (donc Stardust) est
    /// la seule autorité sur l'abonnement. Sans cet appel, un établissement
    /// dont la licence vient d'être générée par l'agence se retrouve avec
    /// une ligne `abonnements` manquante côté Djedje, et le logiciel le
    /// considère comme "sans abonnement actif" — silencieusement.
    ///
    /// ⚠️ NE MODIFIE PAS l'écriture existante d'activation_keys/licences
    /// (locale, gérée par LicenceService) : la ligne `licences` insérée ici
    /// est une opération SÉPARÉE et ADDITIVE, avec `ON CONFLICT DO NOTHING`
    /// — elle sert uniquement à satisfaire la contrainte FK
    /// `abonnements.licence_id -> licences.licence_id` côté Djedje si la
    /// licence n'y existe pas encore (ex: l'établissement n'a pas encore
    /// activé son appareil dans Djedje au moment où l'agence génère la clé).
    /// Si Djedje l'a déjà créée via son propre flux d'activation, ce
    /// INSERT ne fait rien (aucun écrasement).
    ///
    /// Même garantie pour `Etablissement` (autre FK de `abonnements`) : si
    /// l'établissement n'a pas encore été synchronisé côté Djedje au moment
    /// de la génération de la licence, on l'upsert ici (chiffré + blind
    /// index, `ON CONFLICT DO NOTHING`) plutôt que de laisser échouer toute
    /// la transaction sur une contrainte FK.
    pub async fn creer_abonnement_initial(
        &self,
        etablissement: &crate::models::etablissement::Etablissement,
        licence_id: Uuid,
        licence_key: &str,
        plan: &str,               // canonique : STANDARD | PREMIUM | GOLDEN
        duree: &str,              // canonique : MONTHLY | QUARTERLY | SEMESTER | YEARLY | LIFETIME
        duree_licence_fr: &str,   // MENSUEL | TRIMESTRIEL | SEMESTRIEL | ANNUEL | A_VIE (contrat licences)
        montant_original: i32,
        montant_remise: i32,
        montant_final: i32,
        date_expiration_licence: DateTime<Utc>,
        source: &str,
    ) -> Result<(Uuid, bool)> {
        let id_etablissement = Uuid::parse_str(&etablissement.id_etablissement)
            .map_err(|e| anyhow::anyhow!("id_etablissement invalide: {}", e))?;

        let mut tx = self.djedje_pool.begin().await?;

        // ✅ Idempotence : si un abonnement ACTIF existe déjà pour cette
        // licence (ex: appel en double, ou script de rattrapage relancé),
        // ne rien recréer. Le `bool` du retour indique si une NOUVELLE
        // ligne a été créée (utilisé par le script de rattrapage pour
        // compter précisément).
        if let Some(existing) = sqlx::query_scalar::<_, Uuid>(
            "SELECT abonnement_id FROM abonnements WHERE licence_id = $1 AND statut = 'ACTIF' LIMIT 1"
        )
        .bind(licence_id)
        .fetch_optional(&mut *tx)
        .await?
        {
            info!("ℹ️ Abonnement déjà existant pour la licence {}, rien à créer", licence_id);
            tx.commit().await?;
            return Ok((existing, false));
        }

        // ✅ Garantit que l'établissement référencé par la FK existe côté
        // Djedje, SANS écraser une ligne déjà enrichie par Djedje (DO NOTHING).
        // ⚠️ Le schéma Djedje pour Etablissement a son PROPRE système de blind
        // index, plus étendu que celui ajouté côté Stardust (nom_bidx et
        // numero_fiscal_bidx/telephone_principal_bidx sont NOT NULL, nom_bidx
        // et email_bidx sont UNIQUE) — tous doivent être fournis ici.
        let key = self.key_manager.get_current_key();
        let encrypted_etab = etablissement.encrypt(&key.key)?;
        let bidx = |v: &str| crate::crypto::compute_blind_index(v, &key.key);
        let bidx_opt = |v: &Option<String>| v.as_ref().map(|s| bidx(s));

        let nom_bidx = bidx(&etablissement.nom);
        let sigle_bidx = bidx_opt(&etablissement.sigle);
        let numero_agrement_bidx = bidx(&etablissement.numero_agrement);
        let numero_fiscal_bidx = bidx(&etablissement.numero_fiscal);
        let telephone_principal_bidx = bidx(&etablissement.telephone_principal);
        let email_bidx = bidx_opt(&etablissement.email);
        let site_web_bidx = bidx_opt(&etablissement.site_web);

        sqlx::query(
            r#"
            INSERT INTO Etablissement (
                id_etablissement, nom, nom_bidx, sigle, sigle_bidx,
                numero_agrement, numero_agrement_bidx, numero_fiscal, numero_fiscal_bidx,
                registre_commerciale, type_etablissement, statut_juridique,
                pays, region, ville, commune, quartier, adresse, code_postal,
                telephone_principal, telephone_principal_bidx, telephone_secondaire,
                email, email_bidx, site_web, site_web_bidx,
                annee_scolaire_debut, annee_scolaire_fin, statut,
                date_creation, synced
            ) VALUES (
                $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17,
                $18, $19, $20, $21, $22, $23, $24, $25, $26, $27, $28, $29, $30, 1
            )
            ON CONFLICT (id_etablissement) DO NOTHING
            "#
        )
        .bind(id_etablissement)
        .bind(&encrypted_etab.nom)
        .bind(&nom_bidx)
        .bind(&encrypted_etab.sigle)
        .bind(&sigle_bidx)
        .bind(&encrypted_etab.numero_agrement)
        .bind(&numero_agrement_bidx)
        .bind(&encrypted_etab.numero_fiscal)
        .bind(&numero_fiscal_bidx)
        .bind(&encrypted_etab.registre_commerciale)
        .bind(&encrypted_etab.type_etablissement)
        .bind(&encrypted_etab.statut_juridique)
        .bind(&encrypted_etab.pays)
        .bind(&encrypted_etab.region)
        .bind(&encrypted_etab.ville)
        .bind(&encrypted_etab.commune)
        .bind(&encrypted_etab.quartier)
        .bind(&encrypted_etab.adresse)
        .bind(&encrypted_etab.code_postal)
        .bind(&encrypted_etab.telephone_principal)
        .bind(&telephone_principal_bidx)
        .bind(&encrypted_etab.telephone_secondaire)
        .bind(&encrypted_etab.email)
        .bind(&email_bidx)
        .bind(&encrypted_etab.site_web)
        .bind(&site_web_bidx)
        .bind(&encrypted_etab.annee_scolaire_debut)
        .bind(&encrypted_etab.annee_scolaire_fin)
        .bind(&encrypted_etab.statut)
        .bind(&encrypted_etab.date_creation)
        .execute(&mut *tx)
        .await
        // ⚠️ `ON CONFLICT (id_etablissement)` ne couvre QUE ce conflit-là. Le
        // schéma Djedje impose aussi `nom_bidx`/`email_bidx` UNIQUE (voir le
        // commentaire plus haut) : si un AUTRE établissement (id différent)
        // porte déjà le même nom ou le même email, l'INSERT échoue quand
        // même — silencieusement avant ce correctif (l'erreur brute Postgres
        // remontait jusqu'au log, jamais jusqu'à l'utilisateur, qui voyait
        // "licence créée avec succès" alors que l'abonnement n'avait jamais
        // atteint Djedje). On transforme cette erreur précise en message
        // clair, propagé jusqu'à la réponse de `create_licence`.
        .map_err(|e| {
            if let sqlx::Error::Database(db_err) = &e {
                if db_err.code().as_deref() == Some("23505") {
                    let constraint = db_err.constraint().unwrap_or("inconnue");
                    return anyhow::anyhow!(
                        "Un autre établissement existe déjà côté Djedje avec le même nom ou le même email (contrainte '{}'). Utilisez un nom/email différent, ou vérifiez qu'il ne s'agit pas d'un doublon.",
                        constraint
                    );
                }
            }
            anyhow::Error::from(e)
        })?;

        // ✅ Garantit que la ligne `licences` référencée par la FK existe,
        // SANS modifier une ligne déjà créée par Djedje (DO NOTHING).
        sqlx::query(
            r#"
            INSERT INTO licences (
                licence_id, licence_key, id_etablissement,
                type_licence, statut, date_expiration,
                activations_max, activations_utilisees, duree
            ) VALUES ($1, $2, $3, 'EDUCATION', 'ACTIVE', $4, 5, 0, $5)
            ON CONFLICT (licence_id) DO NOTHING
            "#
        )
        .bind(licence_id)
        .bind(licence_key)
        .bind(id_etablissement)
        .bind(date_expiration_licence)
        .bind(duree_licence_fr)
        .execute(&mut *tx)
        .await?;

        let abonnement_id = Uuid::new_v4();
        let now = Utc::now();
        let (date_debut, date_prochain_paiement, date_fin) =
            Self::calculer_dates_abonnement(duree, now)?;

        sqlx::query(
            r#"
            INSERT INTO abonnements (
                abonnement_id, id_etablissement, licence_id,
                plan, duree,
                montant_original, montant_remise, montant_final, devise,
                date_debut, date_prochain_paiement, date_fin,
                statut, renouvellement_auto
            ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, 'XOF', $9, $10, $11, 'ACTIF', true)
            "#
        )
        .bind(abonnement_id)
        .bind(id_etablissement)
        .bind(licence_id)
        .bind(plan)
        .bind(duree)
        .bind(montant_original)
        .bind(montant_remise)
        .bind(montant_final)
        .bind(date_debut)
        .bind(date_prochain_paiement)
        .bind(date_fin)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            r#"
            INSERT INTO evenements_licence (
                id_etablissement, licence_id, abonnement_id, type_event, message, source
            ) VALUES ($1, $2, $3, 'ABONNEMENT_CREE', 'Création à la génération de la licence', $4)
            "#
        )
        .bind(id_etablissement)
        .bind(licence_id)
        .bind(abonnement_id)
        .bind(source)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        info!("✅ Abonnement initial créé côté Djedje: {} (licence {})", abonnement_id, licence_id);
        Ok((abonnement_id, true))
    }

    /// ================================================================
    /// SCRIPT DE RATTRAPAGE — licences déjà actives sans ligne `abonnements`
    /// ================================================================
    ///
    /// Parcourt les abonnements ACTIFS connus de la base PROPRE à Stardust
    /// (`self.pool`) — c'est là que vivent plan/durée/montants pour chaque
    /// licence générée par l'agence — et appelle `creer_abonnement_initial`
    /// pour chacun. Sans effet sur ceux déjà présents côté Djedje
    /// (idempotent, voir plus haut). À exécuter une fois après déploiement
    /// de ce correctif, puis inutile (le flux de création couvre le reste).
    pub async fn rattraper_abonnements_manquants(&self, source: &str) -> Result<RattrapageStats> {
        info!("🔧 Rattrapage des abonnements manquants côté Djedje...");

        let rows = sqlx::query(
            r#"
            SELECT
                l.licence_id, l.licence_key, l.id_etablissement, l.date_expiration, l.duree AS duree_licence,
                a.plan, a.duree AS duree_abonnement,
                a.montant_original, a.montant_remise, a.montant_final
            FROM licences l
            JOIN abonnements a ON a.licence_id = l.licence_id
            WHERE l.statut = 'ACTIVE' AND a.statut = 'ACTIF'
            "#
        )
        .fetch_all(&self.pool)
        .await?;

        let mut stats = RattrapageStats::default();

        for row in rows {
            stats.examinees += 1;

            let licence_id: Uuid = row.get("licence_id");
            let licence_key: String = row.get("licence_key");
            let id_etablissement: Uuid = row.get("id_etablissement");
            let date_expiration: DateTime<Utc> = row.get("date_expiration");
            let duree_licence_fr: String = row.get("duree_licence");
            let plan_local: String = row.get("plan");
            let duree_local: String = row.get("duree_abonnement");
            let montant_original: i32 = row.get("montant_original");
            let montant_remise: i32 = row.get("montant_remise");
            let montant_final: i32 = row.get("montant_final");

            let (plan_c, duree_c) = match (
                crate::models::plan_codes::normalize_plan(&plan_local),
                crate::models::plan_codes::normalize_duree(&duree_local),
            ) {
                (Some(p), Some(d)) => (p, d),
                _ => {
                    warn!("⚠️ Rattrapage: plan/durée non normalisables ('{}'/'{}') pour licence {} — ignorée", plan_local, duree_local, licence_key);
                    stats.ignorees += 1;
                    continue;
                }
            };

            // ✅ Établissement lu + déchiffré depuis la base PROPRE à Stardust
            // (source de vérité locale), pour l'upsert non-destructif côté
            // Djedje effectué à l'intérieur de creer_abonnement_initial.
            let etab_row = match sqlx::query(
                r#"
                SELECT id_etablissement, nom, sigle, numero_agrement, numero_fiscal,
                       registre_commerciale, type_etablissement, statut_juridique,
                       pays, region, ville, commune, quartier, adresse, code_postal,
                       telephone_principal, telephone_secondaire, email, site_web,
                       annee_scolaire_debut, annee_scolaire_fin, statut,
                       date_creation, date_modification, synced, sync_date
                FROM Etablissement
                WHERE id_etablissement = $1
                "#
            )
            .bind(id_etablissement)
            .fetch_optional(&self.pool)
            .await
            {
                Ok(Some(r)) => r,
                Ok(None) => {
                    error!("❌ Rattrapage: établissement {} introuvable côté Stardust — licence {} ignorée", id_etablissement, licence_key);
                    stats.erreurs += 1;
                    continue;
                }
                Err(e) => {
                    error!("❌ Rattrapage: lecture établissement {} échouée: {} — licence {} ignorée", id_etablissement, e, licence_key);
                    stats.erreurs += 1;
                    continue;
                }
            };

            let encrypted_etab = crate::models::etablissement::EtablissementEncrypted {
                id_etablissement: etab_row.get::<Uuid, _>("id_etablissement").to_string(),
                nom: etab_row.get("nom"),
                sigle: etab_row.get("sigle"),
                numero_agrement: etab_row.get("numero_agrement"),
                numero_fiscal: etab_row.get("numero_fiscal"),
                registre_commerciale: etab_row.get("registre_commerciale"),
                type_etablissement: etab_row.get("type_etablissement"),
                statut_juridique: etab_row.get("statut_juridique"),
                pays: etab_row.get("pays"),
                region: etab_row.get("region"),
                ville: etab_row.get("ville"),
                commune: etab_row.get("commune"),
                quartier: etab_row.get("quartier"),
                adresse: etab_row.get("adresse"),
                code_postal: etab_row.get("code_postal"),
                telephone_principal: etab_row.get("telephone_principal"),
                telephone_secondaire: etab_row.get("telephone_secondaire"),
                email: etab_row.get("email"),
                site_web: etab_row.get("site_web"),
                annee_scolaire_debut: etab_row.get("annee_scolaire_debut"),
                annee_scolaire_fin: etab_row.get("annee_scolaire_fin"),
                statut: etab_row.get("statut"),
                date_creation: etab_row.get("date_creation"),
                date_modification: etab_row.get("date_modification"),
                synced: etab_row.get::<i32, _>("synced") as i64,
                sync_date: etab_row.get::<Option<DateTime<Utc>>, _>("sync_date").map(|d| d.to_rfc3339()),
            };

            let key = self.key_manager.get_current_key();
            let etablissement = match encrypted_etab.decrypt(&key.key) {
                Ok(e) => e,
                Err(e) => {
                    error!("❌ Rattrapage: déchiffrement établissement {} échoué: {} — licence {} ignorée", id_etablissement, e, licence_key);
                    stats.erreurs += 1;
                    continue;
                }
            };

            match self.creer_abonnement_initial(
                &etablissement,
                licence_id,
                &licence_key,
                plan_c,
                duree_c,
                &duree_licence_fr,
                montant_original,
                montant_remise,
                montant_final,
                date_expiration,
                source,
            ).await {
                Ok((_, true)) => stats.creees += 1,
                Ok((_, false)) => stats.deja_existantes += 1,
                Err(e) => {
                    error!("❌ Rattrapage: échec pour licence {}: {:?}", licence_key, e);
                    stats.erreurs += 1;
                }
            }
        }

        info!(
            "✅ Rattrapage terminé: {} examinées, {} créées, {} déjà existantes, {} ignorées, {} erreurs",
            stats.examinees, stats.creees, stats.deja_existantes, stats.ignorees, stats.erreurs
        );

        Ok(stats)
    }

    /// Réactive un abonnement après paiement reçu à l'agence : remet
    /// l'abonnement à ACTIF avec de nouvelles dates calculées depuis `duree`,
    /// repasse la licence associée à ACTIVE si elle était EXPIRED/SUSPENDED,
    /// et journalise l'événement — le tout dans une seule transaction.
    pub async fn reactiver_abonnement(
        &self,
        abonnement_id: Uuid,
        source: &str,
    ) -> Result<(DateTime<Utc>, Option<DateTime<Utc>>, Option<DateTime<Utc>>)> {
        let mut tx = self.djedje_pool.begin().await?;

        let row = sqlx::query(
            r#"
            SELECT licence_id, id_etablissement, duree
            FROM abonnements
            WHERE abonnement_id = $1
            FOR UPDATE
            "#
        )
        .bind(abonnement_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| anyhow::anyhow!("Abonnement introuvable: {}", abonnement_id))?;

        let licence_id: Uuid = row.get("licence_id");
        let id_etablissement: Uuid = row.get("id_etablissement");
        let duree: String = row.get("duree");

        let now = Utc::now();
        let (date_debut, date_prochain_paiement, date_fin) =
            Self::calculer_dates_abonnement(&duree, now)?;

        sqlx::query(
            r#"
            UPDATE abonnements
            SET statut = 'ACTIF',
                date_debut = $1,
                date_prochain_paiement = $2,
                date_fin = $3,
                date_annulation = NULL,
                updated_at = NOW()
            WHERE abonnement_id = $4
            "#
        )
        .bind(date_debut)
        .bind(date_prochain_paiement)
        .bind(date_fin)
        .bind(abonnement_id)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            r#"
            UPDATE licences
            SET statut = 'ACTIVE', updated_at = NOW()
            WHERE licence_id = $1 AND statut IN ('EXPIRED', 'SUSPENDED')
            "#
        )
        .bind(licence_id)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            r#"
            INSERT INTO evenements_licence (
                id_etablissement, licence_id, abonnement_id, type_event, message, source
            ) VALUES ($1, $2, $3, 'REACTIVATION', $4, $5)
            "#
        )
        .bind(id_etablissement)
        .bind(licence_id)
        .bind(abonnement_id)
        .bind("Réactivé après paiement agence")
        .bind(source)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        info!("✅ Abonnement réactivé (agence): {}", abonnement_id);
        Ok((date_debut, date_prochain_paiement, date_fin))
    }

    // ================================================================
    // 7bis. MONTÉE DE GAMME (changement d'offre) — TRANSACTIONNEL
    // ================================================================

    /// Change le plan/durée/tarif d'un abonnement — typiquement pour faire
    /// monter un établissement vers une offre supérieure (STANDARD ->
    /// PREMIUM -> GOLDEN). La validation "c'est bien une montée de gamme"
    /// est faite par l'appelant (commands::abonnement) qui connaît le
    /// catalogue d'offres local ; ce service se contente d'appliquer le
    /// changement de façon atomique côté Djedje.
    ///
    /// Si `nouvelle_duree` diffère de la durée actuelle, les dates
    /// (date_debut/date_prochain_paiement/date_fin) sont recalculées depuis
    /// maintenant ; sinon elles sont conservées telles quelles.
    pub async fn changer_offre_abonnement(
        &self,
        abonnement_id: Uuid,
        nouveau_plan: &str,
        nouvelle_duree: &str,
        montant_original: i32,
        montant_remise: i32,
        montant_final: i32,
        source: &str,
    ) -> Result<(DateTime<Utc>, Option<DateTime<Utc>>, Option<DateTime<Utc>>)> {
        let mut tx = self.djedje_pool.begin().await?;

        let row = sqlx::query(
            r#"
            SELECT licence_id, id_etablissement, duree, plan,
                   date_debut, date_prochain_paiement, date_fin
            FROM abonnements
            WHERE abonnement_id = $1
            FOR UPDATE
            "#
        )
        .bind(abonnement_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| anyhow::anyhow!("Abonnement introuvable: {}", abonnement_id))?;

        let licence_id: Uuid = row.get("licence_id");
        let id_etablissement: Uuid = row.get("id_etablissement");
        let ancienne_duree: String = row.get("duree");
        let ancien_plan: String = row.get("plan");

        let now = Utc::now();
        let (date_debut, date_prochain_paiement, date_fin) = if ancienne_duree != nouvelle_duree {
            Self::calculer_dates_abonnement(nouvelle_duree, now)?
        } else {
            (
                row.get("date_debut"),
                row.get("date_prochain_paiement"),
                row.get("date_fin"),
            )
        };

        sqlx::query(
            r#"
            UPDATE abonnements
            SET plan = $1,
                duree = $2,
                montant_original = $3,
                montant_remise = $4,
                montant_final = $5,
                date_debut = $6,
                date_prochain_paiement = $7,
                date_fin = $8,
                updated_at = NOW()
            WHERE abonnement_id = $9
            "#
        )
        .bind(nouveau_plan)
        .bind(nouvelle_duree)
        .bind(montant_original)
        .bind(montant_remise)
        .bind(montant_final)
        .bind(date_debut)
        .bind(date_prochain_paiement)
        .bind(date_fin)
        .bind(abonnement_id)
        .execute(&mut *tx)
        .await?;

        // ⚠️ 'CHANGEMENT_OFFRE' n'existe pas forcément dans la CHECK
        // constraint de `evenements_licence.type_event` côté Djedje (schéma
        // externe, non versionné ici) — on réutilise 'RENOUVELLEMENT', déjà
        // dans le contrat, en précisant la nature réelle du changement dans
        // le message/details.
        sqlx::query(
            r#"
            INSERT INTO evenements_licence (
                id_etablissement, licence_id, abonnement_id, type_event, message, details, source
            ) VALUES ($1, $2, $3, 'RENOUVELLEMENT', $4, $5, $6)
            "#
        )
        .bind(id_etablissement)
        .bind(licence_id)
        .bind(abonnement_id)
        .bind(format!(
            "Montée de gamme: {} ({}) -> {} ({})",
            ancien_plan, ancienne_duree, nouveau_plan, nouvelle_duree
        ))
        .bind(json!({
            "type": "CHANGEMENT_OFFRE",
            "ancien_plan": ancien_plan,
            "nouveau_plan": nouveau_plan,
            "ancienne_duree": ancienne_duree,
            "nouvelle_duree": nouvelle_duree,
            "montant_original": montant_original,
            "montant_remise": montant_remise,
            "montant_final": montant_final,
        }))
        .bind(source)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        info!(
            "✅ Offre changée pour l'abonnement {}: {} -> {}",
            abonnement_id, ancien_plan, nouveau_plan
        );
        Ok((date_debut, date_prochain_paiement, date_fin))
    }

    /// Journalise un paiement encaissé physiquement à l'agence (module de
    /// caisse) contre un abonnement donné, dans `evenements_licence` côté
    /// Djedje — purement informatif, n'échoue jamais la réactivation qui
    /// l'accompagne (voir commands::caisse::enregistrer_entree_caisse).
    pub async fn enregistrer_evenement_paiement(
        &self,
        abonnement_id: Uuid,
        montant: i32,
        reference: &str,
        source: &str,
    ) -> Result<()> {
        let row = sqlx::query(
            "SELECT licence_id, id_etablissement FROM abonnements WHERE abonnement_id = $1"
        )
        .bind(abonnement_id)
        .fetch_optional(&self.djedje_pool)
        .await?
        .ok_or_else(|| anyhow::anyhow!("Abonnement introuvable: {}", abonnement_id))?;

        let licence_id: Uuid = row.get("licence_id");
        let id_etablissement: Uuid = row.get("id_etablissement");

        sqlx::query(
            r#"
            INSERT INTO evenements_licence (
                id_etablissement, licence_id, abonnement_id, type_event, message, details, source
            ) VALUES ($1, $2, $3, 'PAIEMENT_REUSSI', $4, $5, $6)
            "#
        )
        .bind(id_etablissement)
        .bind(licence_id)
        .bind(abonnement_id)
        .bind(format!("Paiement encaissé à l'agence: {} XOF", montant))
        .bind(json!({ "montant": montant, "reference_interne": reference }))
        .bind(source)
        .execute(&self.djedje_pool)
        .await?;

        Ok(())
    }

    // ================================================================
    // 8. DÉSACTIVATION MANUELLE (agence) — TRANSACTIONNEL
    // ================================================================

    /// Suspend ou annule un abonnement, met la licence associée en SUSPENDED
    /// ou REVOKED en conséquence, et journalise l'événement — dans une seule
    /// transaction. `statut_abonnement` doit être `'SUSPENDU'` ou `'ANNULE'`.
    pub async fn desactiver_abonnement(
        &self,
        abonnement_id: Uuid,
        statut_abonnement: &str,
        source: &str,
    ) -> Result<()> {
        let (statut_licence, type_event, message): (&str, &str, &str) = match statut_abonnement {
            "SUSPENDU" => ("SUSPENDED", "ABONNEMENT_SUSPENDU", "Suspendu par l'agence"),
            "ANNULE" => ("REVOKED", "REVOCATION", "Révoqué par l'agence"),
            other => return Err(anyhow::anyhow!("Statut abonnement invalide pour désactivation: {}", other)),
        };

        let mut tx = self.djedje_pool.begin().await?;

        let row = sqlx::query(
            r#"
            SELECT licence_id, id_etablissement
            FROM abonnements
            WHERE abonnement_id = $1
            FOR UPDATE
            "#
        )
        .bind(abonnement_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| anyhow::anyhow!("Abonnement introuvable: {}", abonnement_id))?;

        let licence_id: Uuid = row.get("licence_id");
        let id_etablissement: Uuid = row.get("id_etablissement");

        if statut_abonnement == "ANNULE" {
            sqlx::query(
                r#"
                UPDATE abonnements
                SET statut = $1, date_annulation = NOW(), updated_at = NOW()
                WHERE abonnement_id = $2
                "#
            )
            .bind(statut_abonnement)
            .bind(abonnement_id)
            .execute(&mut *tx)
            .await?;
        } else {
            sqlx::query(
                r#"
                UPDATE abonnements
                SET statut = $1, updated_at = NOW()
                WHERE abonnement_id = $2
                "#
            )
            .bind(statut_abonnement)
            .bind(abonnement_id)
            .execute(&mut *tx)
            .await?;
        }

        sqlx::query(
            r#"
            UPDATE licences
            SET statut = $1, updated_at = NOW()
            WHERE licence_id = $2
            "#
        )
        .bind(statut_licence)
        .bind(licence_id)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            r#"
            INSERT INTO evenements_licence (
                id_etablissement, licence_id, abonnement_id, type_event, message, source
            ) VALUES ($1, $2, $3, $4, $5, $6)
            "#
        )
        .bind(id_etablissement)
        .bind(licence_id)
        .bind(abonnement_id)
        .bind(type_event)
        .bind(message)
        .bind(source)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        info!("⛔ Abonnement désactivé ({}): {}", statut_abonnement, abonnement_id);
        Ok(())
    }

    // ================================================================
    // 6. STATISTIQUES DE MAINTENANCE
    // ================================================================

    pub async fn get_maintenance_stats(&self) -> Result<String> {
        let total_licences: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM licences"
        )
        .fetch_one(&self.pool)
        .await?;
        
        let expired_licences: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM licences WHERE statut = 'EXPIRED'"
        )
        .fetch_one(&self.pool)
        .await?;
        
        let revoked_licences: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM licences WHERE statut = 'REVOKED'"
        )
        .fetch_one(&self.pool)
        .await?;
        
        let active_licences: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM licences WHERE statut = 'ACTIVE'"
        )
        .fetch_one(&self.pool)
        .await?;
        
        let grace_period_licences: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM licences WHERE statut = 'GRACE_PERIOD'"
        )
        .fetch_one(&self.pool)
        .await?;
        
        Ok(format!(
            "Total: {}, Actives: {}, Expirées: {}, Révoquées: {}, Période de grâce: {}",
            total_licences, active_licences, expired_licences, revoked_licences, grace_period_licences
        ))
    }
}

// ================================================================
// RÉPONSE
// ================================================================

#[derive(Debug, serde::Serialize)]
pub struct LicenceStatusResponse {
    pub statut: String,
    pub date_expiration: Option<DateTime<Utc>>,
    pub jours_restants: Option<i64>,
    pub est_actif: bool,
    pub est_suspendu: bool,
    pub est_expire: bool,
    pub est_en_grace_period: bool,
    pub grace_period_restante: Option<i64>,
    pub message: String,
}