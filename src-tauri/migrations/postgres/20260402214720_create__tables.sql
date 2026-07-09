-- ============================================================================
-- STARDUST - Base de données PostgreSQL COMPLÈTE (SANS max_uses)
-- ============================================================================
-- Version: 2.2.0
-- Description: Gestion des licences, activation_keys, abonnements, offres, paiements
-- OFFRES DISPONIBLES: Basic, Premium, Gold (3 plans × 4 durées = 12 offres)
--
-- ✅ TYPES CORRIGÉS :
--    - BYTEA pour les données chiffrées (Vec<u8>)
--    - TEXT pour les données en clair
--    - INTEGER pour les compteurs/identifiants
-- ============================================================================

-- ============================================================================
-- 0. FONCTIONS UTILITAIRES (DOIVENT ÊTRE CRÉÉES AVANT LES TABLES)
-- ============================================================================

-- ✅ Fonction générique pour mettre à jour le timestamp
CREATE OR REPLACE FUNCTION update_timestamp()
RETURNS TRIGGER AS $$
BEGIN
    NEW.updated_at = CURRENT_TIMESTAMP;
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

-- ============================================================================
-- 1. TABLE DES CLIENTS / ÉTABLISSEMENTS
-- ============================================================================

-- TABLE: Etablissement (pour synchronisation avec Surya)
CREATE TABLE IF NOT EXISTS Etablissement (
    id_etablissement UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    nom BYTEA NOT NULL,                          -- 🔐 CHIFFRÉ
    sigle BYTEA,                                 -- 🔐 CHIFFRÉ
    numero_agrement BYTEA NOT NULL,              -- 🔐 CHIFFRÉ
    numero_fiscal BYTEA NOT NULL,                -- 🔐 CHIFFRÉ
    registre_commerciale BYTEA,                  -- 🔐 CHIFFRÉ
    type_etablissement TEXT NOT NULL,            -- ❌ EN CLAIR (CHECK)
    statut_juridique TEXT NOT NULL CHECK(statut_juridique IN ('SARL', 'SA', 'ASSOCIATION', 'GIE', 'AUTRE')), -- ❌ EN CLAIR
    pays BYTEA NOT NULL,                         -- 🔐 CHIFFRÉ
    region BYTEA NOT NULL,                       -- 🔐 CHIFFRÉ
    ville BYTEA NOT NULL,                        -- 🔐 CHIFFRÉ
    commune BYTEA,                               -- 🔐 CHIFFRÉ
    quartier BYTEA,                              -- 🔐 CHIFFRÉ
    adresse BYTEA NOT NULL,                      -- 🔐 CHIFFRÉ
    code_postal BYTEA,                           -- 🔐 CHIFFRÉ
    telephone_principal BYTEA NOT NULL,          -- 🔐 CHIFFRÉ
    telephone_secondaire BYTEA,                  -- 🔐 CHIFFRÉ
    email BYTEA,                                 -- 🔐 CHIFFRÉ
    site_web BYTEA,                              -- 🔐 CHIFFRÉ
    annee_scolaire_debut BYTEA NOT NULL,         -- 🔐 CHIFFRÉ
    annee_scolaire_fin BYTEA NOT NULL,           -- 🔐 CHIFFRÉ
    statut TEXT NOT NULL CHECK(statut IN ('ACTIF', 'INACTIF', 'EN_ATTENTE')), -- ❌ EN CLAIR
    date_creation BYTEA NOT NULL,                -- 🔐 CHIFFRÉ
    date_modification BYTEA,                     -- 🔐 CHIFFRÉ
    synced INTEGER NOT NULL DEFAULT 0 CHECK(synced IN (0, 1)),
    sync_date TIMESTAMPTZ
);

CREATE INDEX idx_etablissement_nom ON Etablissement(nom);
CREATE INDEX idx_etablissement_ville ON Etablissement(ville);
CREATE INDEX idx_etablissement_statut ON Etablissement(statut);
CREATE INDEX idx_etablissement_synced ON Etablissement(synced);

-- Trigger pour updated_at
CREATE TRIGGER trg_etablissement_update_timestamp
    BEFORE UPDATE ON Etablissement
    FOR EACH ROW
    EXECUTE FUNCTION update_timestamp();

-- TABLE: clients (🔓 NON CHIFFRÉ)
CREATE TABLE IF NOT EXISTS clients (
    id SERIAL PRIMARY KEY,
    name TEXT NOT NULL,
    email TEXT NOT NULL UNIQUE,
    phone TEXT,
    company TEXT,
    status TEXT NOT NULL DEFAULT 'active' CHECK(status IN ('active', 'inactive', 'suspended')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    created_by TEXT,
    notes TEXT,
    synced INTEGER NOT NULL DEFAULT 0 CHECK(synced IN (0, 1)),
    sync_date TIMESTAMPTZ
);

CREATE INDEX idx_clients_status ON clients(status);
CREATE INDEX idx_clients_email ON clients(email);
CREATE INDEX idx_clients_name ON clients(name);

-- Trigger pour clients
CREATE TRIGGER trg_clients_update_timestamp
    BEFORE UPDATE ON clients
    FOR EACH ROW
    EXECUTE FUNCTION update_timestamp();

-- ============================================================================
-- 2. TABLE DES CLÉS D'ACTIVATION (SANS max_uses)
-- ============================================================================

-- ============================================================================
-- TABLE DES CLÉS D'ACTIVATION - VERSION CORRIGÉE (BIGSERIAL)
-- ============================================================================

CREATE TABLE IF NOT EXISTS activation_keys (
    id BIGSERIAL PRIMARY KEY,
    client_id INTEGER REFERENCES clients(id) ON DELETE SET NULL,
    id_etablissement UUID REFERENCES Etablissement(id_etablissement) ON DELETE SET NULL ON UPDATE CASCADE,
    
    key_text BYTEA NOT NULL UNIQUE,
    school_name BYTEA NOT NULL,
    plan BYTEA NOT NULL,
    status TEXT NOT NULL CHECK(status IN ('active', 'expired', 'suspended', 'revoked')),
    created_at BYTEA NOT NULL,
    expires_at BYTEA NOT NULL,
    
    uses BIGINT NOT NULL DEFAULT 0,              -- ✅ CORRIGÉ : BIGINT
    
    last_used TIMESTAMPTZ,
    city TEXT,
    
    hw_lock BIGINT NOT NULL DEFAULT 0,           -- ✅ CORRIGÉ : BIGINT
    two_fa BIGINT NOT NULL DEFAULT 0,            -- ✅ CORRIGÉ : BIGINT
    secret_2fa BYTEA,
    ip_restrict BIGINT NOT NULL DEFAULT 0,       -- ✅ CORRIGÉ : BIGINT
    auto_revoke BIGINT NOT NULL DEFAULT 0,       -- ✅ CORRIGÉ : BIGINT
    fingerprint BYTEA,
    sec_score BIGINT NOT NULL DEFAULT 0,         -- ✅ CORRIGÉ : BIGINT
    activation_method BYTEA NOT NULL,
    revocations BIGINT NOT NULL DEFAULT 0,       -- ✅ CORRIGÉ : BIGINT
    key_hash BYTEA NOT NULL,
    note BYTEA,
    created_by BYTEA,
    synced BIGINT NOT NULL DEFAULT 0,            -- ✅ CORRIGÉ : BIGINT
    sync_date TIMESTAMPTZ
);

-- ============================================================================
-- INDEX POUR ACTIVATION_KEYS (PostgreSQL)
-- ============================================================================

-- Recherche par clé (index sur BYTEA)
CREATE INDEX IF NOT EXISTS idx_activation_keys_key_text ON activation_keys(key_text);

-- Filtrage par statut (index sur BYTEA)
CREATE INDEX IF NOT EXISTS idx_activation_keys_status ON activation_keys(status);

-- Filtrage par plan (index sur BYTEA)
CREATE INDEX IF NOT EXISTS idx_activation_keys_plan ON activation_keys(plan);

-- Synchronisation
CREATE INDEX IF NOT EXISTS idx_activation_keys_synced ON activation_keys(synced);

-- Recherche par établissement (en clair)
CREATE INDEX IF NOT EXISTS idx_activation_keys_etablissement ON activation_keys(id_etablissement);

-- Pour les expirations (index sur BYTEA)
CREATE INDEX IF NOT EXISTS idx_activation_keys_expires ON activation_keys(expires_at);

-- ✅ Sécurité 2FA - Recherche par secret (index sur BYTEA)
CREATE INDEX IF NOT EXISTS idx_activation_keys_secret_2fa ON activation_keys(secret_2fa) 
    WHERE secret_2fa IS NOT NULL;

-- ✅ Index composite pour les recherches de licence active (index sur BYTEA)
CREATE INDEX IF NOT EXISTS idx_activation_keys_active 
    ON activation_keys(key_text, status) 
    WHERE status = 'active';

-- ✅ Index pour les clés expirées (index partiel sur BYTEA)
CREATE INDEX IF NOT EXISTS idx_activation_keys_expired 
    ON activation_keys(expires_at, status) 
    WHERE status = 'active';

-- ✅ Index pour le HW Lock (index sur BYTEA)
CREATE INDEX IF NOT EXISTS idx_activation_keys_fingerprint 
    ON activation_keys(fingerprint) 
    WHERE hw_lock = 1;

-- ============================================================================
-- COMMENTAIRES
-- ============================================================================

COMMENT ON TABLE activation_keys IS 'Clés d''activation avec sécurités avancées (HW Lock, 2FA, IP Restrict, Auto-revoke)';
COMMENT ON COLUMN activation_keys.hw_lock IS 'Hardware Lock : lie la clé à l''empreinte matérielle de l''appareil';
COMMENT ON COLUMN activation_keys.secret_2fa IS 'Secret TOTP pour l''authentification à deux facteurs (Google Authenticator) - CHIFFRÉ';
COMMENT ON COLUMN activation_keys.two_fa IS '2FA activée (1) ou désactivée (0)';
COMMENT ON COLUMN activation_keys.ip_restrict IS 'Restriction IP activée (1) ou désactivée (0)';
COMMENT ON COLUMN activation_keys.auto_revoke IS 'Révocation automatique activée (1) ou désactivée (0)';
COMMENT ON COLUMN activation_keys.sec_score IS 'Score de sécurité (0-100) calculé automatiquement';
COMMENT ON COLUMN activation_keys.fingerprint IS 'Empreinte de l''appareil pour le HW Lock - CHIFFRÉ';

CREATE TRIGGER trg_activation_keys_update_timestamp
    BEFORE UPDATE ON activation_keys
    FOR EACH ROW
    EXECUTE FUNCTION update_timestamp();

-- ============================================================================
-- 3. TABLE DES ÉVÉNEMENTS DES CLÉS D'ACTIVATION (🔓 NON CHIFFRÉ)
-- ============================================================================

CREATE TABLE IF NOT EXISTS activation_key_events (
    id SERIAL PRIMARY KEY,
    activation_key_id INTEGER NOT NULL REFERENCES activation_keys(id) ON DELETE CASCADE,
    event_type TEXT NOT NULL CHECK(event_type IN ('activation', 'suspension', 'reactivation', 'revocation', 'expiration', 'login')),
    event_message TEXT NOT NULL,
    dot_color TEXT NOT NULL,
    event_time TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    metadata JSONB,
    synced INTEGER NOT NULL DEFAULT 0 CHECK(synced IN (0, 1)),
    sync_date TIMESTAMPTZ
);

CREATE INDEX idx_key_events_key_id ON activation_key_events(activation_key_id);
CREATE INDEX idx_key_events_time ON activation_key_events(event_time);

-- ============================================================================
-- 4. TABLE DES LICENCES (🔓 NON CHIFFRÉ)
-- ============================================================================

CREATE TABLE IF NOT EXISTS licences (
    licence_id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    licence_key TEXT UNIQUE NOT NULL,
    id_etablissement UUID NOT NULL,
    
    type_licence TEXT NOT NULL CHECK (type_licence IN ('ENTREPRISE', 'EDUCATION', 'TRIAL')),
    statut TEXT NOT NULL CHECK (statut IN ('ACTIVE', 'EXPIRED', 'REVOKED', 'SUSPENDED', 'GRACE_PERIOD')),
    
    date_expiration TIMESTAMPTZ NOT NULL,
    created_at TIMESTAMPTZ DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMPTZ DEFAULT CURRENT_TIMESTAMP,
    
    activations_max INTEGER NOT NULL DEFAULT 5,
    activations_utilisees INTEGER NOT NULL DEFAULT 0,
    
    duree TEXT DEFAULT 'MENSUEL' CHECK (duree IN ('MENSUEL', 'TRIMESTRIEL', 'SEMESTRIEL', 'ANNUEL', 'A_VIE')),
    
    notification_envoyee_j30 BOOLEAN DEFAULT FALSE,
    notification_envoyee_j15 BOOLEAN DEFAULT FALSE,
    notification_envoyee_j7 BOOLEAN DEFAULT FALSE,
    notification_envoyee_j3 BOOLEAN DEFAULT FALSE,
    notification_envoyee_j1 BOOLEAN DEFAULT FALSE,
    
    synced INTEGER NOT NULL DEFAULT 0,
    sync_date TIMESTAMPTZ,
    
    CHECK (activations_utilisees <= activations_max)
);

CREATE INDEX idx_licences_key ON licences(licence_key);
CREATE INDEX idx_licences_etablissement ON licences(id_etablissement);
CREATE INDEX idx_licences_statut ON licences(statut);
CREATE INDEX idx_licences_expiration ON licences(date_expiration);
CREATE INDEX idx_licences_statut_expiration ON licences(statut, date_expiration);

CREATE TRIGGER trg_licences_update_timestamp
    BEFORE UPDATE ON licences
    FOR EACH ROW
    EXECUTE FUNCTION update_timestamp();

-- ============================================================================
-- 5. TABLE DES ACTIVATIONS APPAREILS (🔓 NON CHIFFRÉ)
-- ============================================================================

CREATE TABLE IF NOT EXISTS activations_appareils (
    activation_id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    licence_id UUID NOT NULL REFERENCES licences(licence_id) ON DELETE CASCADE,
    id_etablissement UUID NOT NULL,
    
    nom_appareil TEXT NOT NULL,
    identifiant_unique TEXT NOT NULL,
    adresse_mac TEXT,
    
    statut TEXT NOT NULL CHECK (statut IN ('ACTIVE', 'REVOKED', 'EXPIRED')),
    date_activation TIMESTAMPTZ DEFAULT CURRENT_TIMESTAMP,
    date_derniere_verification TIMESTAMPTZ DEFAULT CURRENT_TIMESTAMP,
    
    metadata JSONB,
    
    synced INTEGER NOT NULL DEFAULT 0,
    sync_date TIMESTAMPTZ,
    
    CONSTRAINT unique_appareil_licence UNIQUE (licence_id, identifiant_unique)
);

CREATE INDEX idx_activations_licence ON activations_appareils(licence_id);
CREATE INDEX idx_activations_identifiant ON activations_appareils(identifiant_unique);
CREATE INDEX idx_activations_statut ON activations_appareils(statut);

-- ============================================================================
-- 6. TABLE DES CHALLENGES (anti-rejeu) (🔓 NON CHIFFRÉ)
-- ============================================================================

CREATE TABLE IF NOT EXISTS used_challenges (
    challenge TEXT PRIMARY KEY,
    licence_id UUID NOT NULL REFERENCES licences(licence_id) ON DELETE CASCADE,
    device_id TEXT NOT NULL,
    used_at TIMESTAMPTZ DEFAULT CURRENT_TIMESTAMP,
    expires_at TIMESTAMPTZ DEFAULT (CURRENT_TIMESTAMP + INTERVAL '5 minutes'),
    source TEXT DEFAULT 'surya',
    ip_address TEXT,
    synced INTEGER NOT NULL DEFAULT 0,
    sync_date TIMESTAMPTZ
);

CREATE INDEX idx_used_challenges_licence ON used_challenges(licence_id);
CREATE INDEX idx_used_challenges_device ON used_challenges(device_id);
CREATE INDEX idx_used_challenges_expires ON used_challenges(expires_at);
CREATE INDEX idx_used_challenges_source ON used_challenges(source);

-- ============================================================================
-- 7. TABLE DES OFFRES (🔓 NON CHIFFRÉ)
-- ============================================================================

CREATE TABLE IF NOT EXISTS offres (
    offre_id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    
    code TEXT UNIQUE NOT NULL,
    nom TEXT NOT NULL,
    description TEXT,
    statut TEXT NOT NULL CHECK (statut IN ('ACTIF', 'INACTIF')) DEFAULT 'ACTIF',
    
    duree TEXT NOT NULL CHECK (duree IN ('MENSUEL', 'TRIMESTRIEL', 'SEMESTRIEL', 'ANNUEL', 'A_VIE')),
    prix INTEGER NOT NULL CHECK (prix >= 0),
    devise TEXT DEFAULT 'XOF',
    
    prix_original INTEGER,
    reduction_pourcentage INTEGER CHECK (reduction_pourcentage BETWEEN 0 AND 100),
    
    essai_gratuit BOOLEAN DEFAULT FALSE,
    duree_essai_jours INTEGER CHECK (duree_essai_jours > 0),
    
    fonctionnalites JSONB DEFAULT '{}'::jsonb,
    
    renouvellement_automatique BOOLEAN DEFAULT TRUE,
    grace_period_jours INTEGER DEFAULT 7,
    
    icon TEXT,
    couleur TEXT,
    ordre_affichage INTEGER DEFAULT 0,
    est_populaire BOOLEAN DEFAULT FALSE,
    est_meilleur_rapport BOOLEAN DEFAULT FALSE,
    
    nombre_abonnes INTEGER DEFAULT 0,
    total_revenu INTEGER DEFAULT 0,
    
    created_at TIMESTAMPTZ DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMPTZ DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX idx_offres_statut ON offres(statut);
CREATE INDEX idx_offres_duree ON offres(duree);
CREATE INDEX idx_offres_prix ON offres(prix);
CREATE INDEX idx_offres_code ON offres(code);

CREATE TRIGGER trg_offres_update_timestamp
    BEFORE UPDATE ON offres
    FOR EACH ROW
    EXECUTE FUNCTION update_timestamp();

-- ============================================================================
-- 8. TABLE DES ABONNEMENTS (🔓 NON CHIFFRÉ)
-- ============================================================================

CREATE TABLE IF NOT EXISTS abonnements (
    abonnement_id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    id_etablissement UUID NOT NULL,
    licence_id UUID NOT NULL,
    offre_id UUID,  -- ✅ Ajouté
    
    -- ✅ PLUS DE CHECK : plan accepte toutes les valeurs
    plan TEXT NOT NULL,
    
    duree TEXT NOT NULL CHECK (duree IN ('MENSUEL', 'TRIMESTRIEL', 'SEMESTRIEL', 'ANNUEL', 'A_VIE')),
    
    montant_original INTEGER NOT NULL,
    montant_remise INTEGER DEFAULT 0,
    montant_final INTEGER NOT NULL,
    devise TEXT DEFAULT 'XOF',
    
    date_debut TIMESTAMPTZ NOT NULL,
    date_debut_periode TIMESTAMPTZ,
    date_fin_periode TIMESTAMPTZ,
    date_prochain_paiement TIMESTAMPTZ,
    date_fin TIMESTAMPTZ,
    date_annulation TIMESTAMPTZ,
    
    statut TEXT NOT NULL CHECK (statut IN ('ACTIF', 'SUSPENDU', 'EXPIRE', 'ANNULE', 'EN_ATTENTE_PAIEMENT')),
    statut_renouvellement TEXT DEFAULT 'AUTO' CHECK (statut_renouvellement IN ('AUTO', 'MANUEL', 'SUSPENDU')),
    renouvellement_auto BOOLEAN NOT NULL DEFAULT TRUE,
    
    grace_period_jours INTEGER DEFAULT 7,
    
    metadata JSONB,
    
    synced INTEGER NOT NULL DEFAULT 0 CHECK(synced IN (0, 1)),
    sync_date TIMESTAMPTZ,
    
    created_at TIMESTAMPTZ DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMPTZ DEFAULT CURRENT_TIMESTAMP,
    
    FOREIGN KEY (licence_id) REFERENCES licences(licence_id) ON DELETE CASCADE,
    FOREIGN KEY (offre_id) REFERENCES offres(offre_id) ON DELETE SET NULL,
    
    CHECK (montant_final = montant_original - montant_remise),
    CHECK (montant_remise >= 0),
    CHECK (montant_final >= 0)
);

-- ✅ Index pour la colonne offre_id
CREATE INDEX idx_abonnements_offre ON abonnements(offre_id);

-- ✅ Index existants
CREATE INDEX idx_abonnements_etablissement ON abonnements(id_etablissement);
CREATE INDEX idx_abonnements_licence ON abonnements(licence_id);
CREATE INDEX idx_abonnements_statut ON abonnements(statut);
CREATE INDEX idx_abonnements_date_fin ON abonnements(date_fin);
CREATE INDEX idx_abonnements_prochain_paiement ON abonnements(date_prochain_paiement);
CREATE INDEX idx_abonnements_grace_period ON abonnements(grace_period_jours);

-- ✅ Index pour les abonnements actifs
CREATE INDEX idx_abonnements_actif ON abonnements(licence_id, statut) WHERE statut = 'ACTIF';

-- ✅ Index pour les renouvellements automatiques
CREATE INDEX idx_abonnements_renouvellement ON abonnements(renouvellement_auto, date_prochain_paiement) WHERE renouvellement_auto = TRUE;

CREATE TRIGGER trg_abonnements_update_timestamp
    BEFORE UPDATE ON abonnements
    FOR EACH ROW
    EXECUTE FUNCTION update_timestamp();

-- ============================================================================
-- 9. TABLE DES TRANSACTIONS DE PAIEMENT (🔓 NON CHIFFRÉ)
-- ============================================================================

CREATE TABLE IF NOT EXISTS transactions_paiement (
    transaction_id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    id_etablissement UUID NOT NULL,
    abonnement_id UUID REFERENCES abonnements(abonnement_id) ON DELETE SET NULL,
    licence_id UUID REFERENCES licences(licence_id) ON DELETE SET NULL,
    
    montant INTEGER NOT NULL,
    devise TEXT DEFAULT 'XOF',
    methode TEXT NOT NULL CHECK (methode IN ('MTN_MONEY', 'AIRTELL_MONEY', 'ORANGE_MONEY', 'CARTE', 'MANUEL', 'WAVE')),
    description TEXT,
    
    numero_telephone TEXT NOT NULL,
    nom_payeur TEXT,
    email_payeur TEXT,
    
    reference_externe TEXT UNIQUE,
    reference_interne TEXT UNIQUE,
    
    statut TEXT NOT NULL CHECK (statut IN (
        'EN_ATTENTE', 'EN_COURS', 'REUSSI', 'ECHOUE', 'ANNULE', 'REMBOURSE', 'TIMEOUT'
    )),
    code_erreur TEXT,
    message_erreur TEXT,
    message_operateur TEXT,
    
    date_demande TIMESTAMPTZ DEFAULT CURRENT_TIMESTAMP,
    date_validation TIMESTAMPTZ,
    date_expiration TIMESTAMPTZ,
    
    requete_api JSONB,
    reponse_api JSONB,
    webhook_data JSONB,
    metadata JSONB,
    notes TEXT,
    
    synced INTEGER NOT NULL DEFAULT 0,
    sync_date TIMESTAMPTZ,
    
    created_at TIMESTAMPTZ DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMPTZ DEFAULT CURRENT_TIMESTAMP,
    
    CHECK (date_expiration IS NULL OR date_expiration >= date_demande),
    CHECK (date_validation IS NULL OR date_validation >= date_demande)
);

CREATE INDEX idx_transactions_etablissement ON transactions_paiement(id_etablissement);
CREATE INDEX idx_transactions_abonnement ON transactions_paiement(abonnement_id);
CREATE INDEX idx_transactions_licence ON transactions_paiement(licence_id);
CREATE INDEX idx_transactions_statut ON transactions_paiement(statut);
CREATE INDEX idx_transactions_methode ON transactions_paiement(methode);
CREATE INDEX idx_transactions_reference_externe ON transactions_paiement(reference_externe);
CREATE INDEX idx_transactions_reference_interne ON transactions_paiement(reference_interne);
CREATE INDEX idx_transactions_date_demande ON transactions_paiement(date_demande);

CREATE TRIGGER trg_transactions_update_timestamp
    BEFORE UPDATE ON transactions_paiement
    FOR EACH ROW
    EXECUTE FUNCTION update_timestamp();

-- ============================================================================
-- 10. TABLE DES SESSIONS DE PAIEMENT (🔓 NON CHIFFRÉ)
-- ============================================================================

CREATE TABLE IF NOT EXISTS paiement_sessions (
    session_id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    id_etablissement UUID NOT NULL,
    transaction_id UUID NOT NULL REFERENCES transactions_paiement(transaction_id) ON DELETE CASCADE,
    
    statut TEXT NOT NULL CHECK (statut IN ('ACTIVE', 'TIMEOUT', 'COMPLETED', 'CANCELLED')),
    token_verification TEXT,
    qr_code TEXT,
    url_paiement TEXT,
    
    date_creation TIMESTAMPTZ DEFAULT CURRENT_TIMESTAMP,
    date_expiration TIMESTAMPTZ,
    date_completion TIMESTAMPTZ,
    metadata JSONB
);

CREATE INDEX idx_paiement_sessions_transaction ON paiement_sessions(transaction_id);
CREATE INDEX idx_paiement_sessions_statut ON paiement_sessions(statut);
CREATE INDEX idx_paiement_sessions_expiration ON paiement_sessions(date_expiration);

-- ============================================================================
-- 11. TABLE DES NOTIFICATIONS ENVOYÉES (🔓 NON CHIFFRÉ)
-- ============================================================================

CREATE TABLE IF NOT EXISTS notifications_envoyees (
    notification_id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    id_etablissement UUID NOT NULL,
    licence_id UUID NOT NULL REFERENCES licences(licence_id) ON DELETE CASCADE,
    type_notification TEXT NOT NULL CHECK (type_notification IN ('J30', 'J15', 'J7', 'J3', 'J1', 'EXPIRATION')),
    envoyee_le TIMESTAMPTZ DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX idx_notifications_licence ON notifications_envoyees(licence_id);
CREATE INDEX idx_notifications_type ON notifications_envoyees(type_notification);

-- ============================================================================
-- 12. TABLE DES ÉVÉNEMENTS DE LICENCE (🔓 NON CHIFFRÉ)
-- ============================================================================

CREATE TABLE IF NOT EXISTS evenements_licence (
    event_id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    id_etablissement UUID NOT NULL,
    licence_id UUID REFERENCES licences(licence_id) ON DELETE CASCADE,
    abonnement_id UUID REFERENCES abonnements(abonnement_id) ON DELETE SET NULL,
    transaction_id UUID REFERENCES transactions_paiement(transaction_id) ON DELETE SET NULL,
    
    type_event TEXT NOT NULL CHECK (type_event IN (
        'ACTIVATION', 'ACTIVATION_APPAREIL', 'DESACTIVATION_APPAREIL',
        'EXPIRATION', 'SUSPENSION', 'REACTIVATION', 'REVOCATION',
        'PAIEMENT_REUSSI', 'PAIEMENT_ECHOUE', 'PAIEMENT_REMBOURSE',
        'RENOUVELLEMENT', 'ABONNEMENT_CREE', 'ABONNEMENT_ANNULE',
        'ABONNEMENT_SUSPENDU', 'ABONNEMENT_REPRIS',
        'GRACE_PERIOD_START', 'GRACE_PERIOD_END'
    )),
    message TEXT,
    details JSONB,
    ip_address TEXT,
    user_agent TEXT,
    source TEXT,
    created_at TIMESTAMPTZ DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX idx_evenements_licence ON evenements_licence(licence_id);
CREATE INDEX idx_evenements_abonnement ON evenements_licence(abonnement_id);
CREATE INDEX idx_evenements_type ON evenements_licence(type_event);
CREATE INDEX idx_evenements_created ON evenements_licence(created_at);

-- ============================================================================
-- 13. TABLE CONFIGURATION PAIEMENT (🔓 NON CHIFFRÉ)
-- ============================================================================

CREATE TABLE IF NOT EXISTS configuration_paiement (
    config_id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    id_etablissement UUID NOT NULL UNIQUE,
    
    mtn_active BOOLEAN DEFAULT TRUE,
    mtn_api_key TEXT,
    mtn_api_secret TEXT,
    mtn_merchant_code TEXT,
    mtn_environment TEXT DEFAULT 'sandbox',
    mtn_callback_url TEXT,
    mtn_timeout_seconds INTEGER DEFAULT 600,
    
    airtel_active BOOLEAN DEFAULT TRUE,
    airtel_api_key TEXT,
    airtel_api_secret TEXT,
    airtel_merchant_code TEXT,
    airtel_environment TEXT DEFAULT 'sandbox',
    airtel_callback_url TEXT,
    airtel_timeout_seconds INTEGER DEFAULT 600,
    
    devise TEXT DEFAULT 'XOF',
    paiement_auto BOOLEAN DEFAULT TRUE,
    grace_period_days INTEGER DEFAULT 7,
    
    created_at TIMESTAMPTZ DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMPTZ DEFAULT CURRENT_TIMESTAMP
);

CREATE TRIGGER trg_configuration_paiement_update_timestamp
    BEFORE UPDATE ON configuration_paiement
    FOR EACH ROW
    EXECUTE FUNCTION update_timestamp();

-- ============================================================================
-- 14. TABLE CACHE LICENCE (🔓 NON CHIFFRÉ)
-- ============================================================================

CREATE TABLE IF NOT EXISTS licence_cache (
    id INTEGER PRIMARY KEY DEFAULT 1,
    licence_key TEXT NOT NULL,
    statut TEXT NOT NULL,
    date_expiration TIMESTAMPTZ,
    jours_restants INTEGER,
    updated_at TIMESTAMPTZ DEFAULT CURRENT_TIMESTAMP
);

-- ============================================================================
-- 15. HISTORIQUE RENOUVELLEMENTS (🔓 NON CHIFFRÉ)
-- ============================================================================

CREATE TABLE IF NOT EXISTS historique_renouvellements (
    renouvellement_id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    abonnement_id UUID NOT NULL REFERENCES abonnements(abonnement_id) ON DELETE CASCADE,
    offre_id UUID NOT NULL REFERENCES offres(offre_id),
    montant INTEGER NOT NULL,
    date_renouvellement TIMESTAMPTZ DEFAULT CURRENT_TIMESTAMP,
    date_expiration_precedente TIMESTAMPTZ,
    date_nouvelle_expiration TIMESTAMPTZ,
    statut TEXT NOT NULL CHECK (statut IN ('SUCCES', 'ECHEC', 'EN_ATTENTE')),
    message TEXT,
    created_at TIMESTAMPTZ DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX idx_historique_renouvellements_abonnement ON historique_renouvellements(abonnement_id);
CREATE INDEX idx_historique_renouvellements_date ON historique_renouvellements(date_renouvellement);

-- ============================================================================
-- 16. JOURNAUX D'AUDIT SÉCURITÉ (🔓 NON CHIFFRÉ)
-- ============================================================================

CREATE TABLE IF NOT EXISTS security_audit_logs (
    id SERIAL PRIMARY KEY,
    activation_key_id INTEGER REFERENCES activation_keys(id) ON DELETE SET NULL,
    action TEXT NOT NULL CHECK(action IN ('view', 'copy', 'suspend', 'reactivate', 'revoke', 'generate', 'export')),
    user_id TEXT,
    user_name TEXT,
    ip_address TEXT,
    user_agent TEXT,
    details TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    synced INTEGER NOT NULL DEFAULT 0 CHECK(synced IN (0, 1)),
    sync_date TIMESTAMPTZ
);

CREATE INDEX idx_audit_key_id ON security_audit_logs(activation_key_id);
CREATE INDEX idx_audit_created_at ON security_audit_logs(created_at);
CREATE INDEX idx_audit_action ON security_audit_logs(action);

-- ============================================================================
-- 17. TABLE DES ADMINISTRATEURS (🔓 NON CHIFFRÉ)
-- ============================================================================

CREATE TABLE IF NOT EXISTS admin_users (
    id SERIAL PRIMARY KEY,
    name TEXT NOT NULL,
    email TEXT NOT NULL UNIQUE,
    password_hash TEXT NOT NULL,
    role TEXT NOT NULL CHECK(role IN ('superadmin', 'admin', 'viewer')),
    status TEXT NOT NULL CHECK(status IN ('active', 'suspended', 'pending')),
    avatar TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    last_login TIMESTAMPTZ,
    last_ip TEXT,
    is_immutable INTEGER NOT NULL DEFAULT 0,
    created_by INTEGER REFERENCES admin_users(id) ON DELETE SET NULL,
    synced INTEGER NOT NULL DEFAULT 0,
    sync_date TIMESTAMPTZ
);

CREATE INDEX idx_admin_users_role ON admin_users(role);
CREATE INDEX idx_admin_users_status ON admin_users(status);
CREATE INDEX idx_admin_users_email ON admin_users(email);

-- ============================================================================
-- 18. TABLE DES PERMISSIONS (🔓 NON CHIFFRÉ)
-- ============================================================================

CREATE TABLE IF NOT EXISTS permissions (
    id SERIAL PRIMARY KEY,
    code TEXT NOT NULL UNIQUE,
    label TEXT NOT NULL,
    description TEXT NOT NULL,
    category TEXT NOT NULL CHECK(category IN ('licences', 'abonnements', 'clients', 'securite', 'systeme')),
    synced INTEGER NOT NULL DEFAULT 0,
    sync_date TIMESTAMPTZ
);

CREATE TABLE IF NOT EXISTS role_permissions (
    id SERIAL PRIMARY KEY,
    role TEXT NOT NULL CHECK(role IN ('superadmin', 'admin', 'viewer')),
    permission_code TEXT NOT NULL REFERENCES permissions(code) ON DELETE CASCADE,
    synced INTEGER NOT NULL DEFAULT 0,
    sync_date TIMESTAMPTZ,
    UNIQUE(role, permission_code)
);

-- ============================================================================
-- 19. TABLE SESSIONS UTILISATEUR (🔓 NON CHIFFRÉ)
-- ============================================================================

CREATE TABLE IF NOT EXISTS user_sessions (
    id SERIAL PRIMARY KEY,
    user_id INTEGER NOT NULL REFERENCES admin_users(id) ON DELETE CASCADE,
    device_name TEXT NOT NULL,
    device_type TEXT CHECK(device_type IN ('desktop', 'mobile', 'tablet', 'other')),
    browser TEXT,
    os TEXT,
    ip_address TEXT NOT NULL,
    location TEXT,
    is_current INTEGER NOT NULL DEFAULT 0,
    login_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    last_activity_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    expires_at TIMESTAMPTZ,
    revoked_at TIMESTAMPTZ,
    synced INTEGER NOT NULL DEFAULT 0,
    sync_date TIMESTAMPTZ
);

CREATE INDEX idx_user_sessions_user ON user_sessions(user_id);
CREATE INDEX idx_user_sessions_current ON user_sessions(is_current);

-- ============================================================================
-- 20. TABLE LOGS D'ACTIVITÉ ADMIN (🔓 NON CHIFFRÉ)
-- ============================================================================

CREATE TABLE IF NOT EXISTS admin_activity_logs (
    id SERIAL PRIMARY KEY,
    admin_id INTEGER NOT NULL REFERENCES admin_users(id) ON DELETE CASCADE,
    action TEXT NOT NULL,
    resource_type TEXT NOT NULL,
    resource_id TEXT,
    details TEXT,
    ip_address TEXT,
    user_agent TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    synced INTEGER NOT NULL DEFAULT 0,
    sync_date TIMESTAMPTZ
);

CREATE INDEX idx_admin_logs_admin ON admin_activity_logs(admin_id);
CREATE INDEX idx_admin_logs_created ON admin_activity_logs(created_at);

-- ============================================================================
-- 21. TABLE PLATFORM SETTINGS (🔓 NON CHIFFRÉ)
-- ============================================================================

CREATE TABLE IF NOT EXISTS platform_settings (
    id SERIAL PRIMARY KEY,
    platform_name TEXT NOT NULL DEFAULT 'Stardust',
    contact_email TEXT NOT NULL,
    support_email TEXT NOT NULL,
    timezone TEXT NOT NULL DEFAULT 'Europe/Paris',
    language TEXT NOT NULL DEFAULT 'fr',
    date_format TEXT NOT NULL DEFAULT 'DD/MM/YYYY',
    
    two_factor_auth INTEGER NOT NULL DEFAULT 1,
    session_timeout TEXT NOT NULL DEFAULT '8',
    password_policy TEXT NOT NULL DEFAULT 'strong',
    max_login_attempts INTEGER NOT NULL DEFAULT 5,
    
    email_notifications INTEGER NOT NULL DEFAULT 1,
    notify_payment INTEGER NOT NULL DEFAULT 1,
    notify_expiry INTEGER NOT NULL DEFAULT 1,
    
    theme TEXT NOT NULL DEFAULT 'dark' CHECK(theme IN ('dark', 'light', 'system')),
    accent_color TEXT NOT NULL DEFAULT '#388bfd',
    compact_mode INTEGER NOT NULL DEFAULT 0,
    
    company_name TEXT,
    vat_number TEXT,
    address TEXT,
    billing_email TEXT,
    auto_invoice INTEGER NOT NULL DEFAULT 1,
    
    auto_sync INTEGER NOT NULL DEFAULT 1,
    sync_network TEXT NOT NULL DEFAULT 'wifi' CHECK(sync_network IN ('always', 'wifi', 'manual')),
    
    backup_auto INTEGER NOT NULL DEFAULT 1,
    backup_frequency TEXT NOT NULL DEFAULT 'daily' CHECK(backup_frequency IN ('daily', 'weekly', 'monthly')),
    backup_retention INTEGER NOT NULL DEFAULT 30,
    
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_by INTEGER REFERENCES admin_users(id) ON DELETE SET NULL,
    synced INTEGER NOT NULL DEFAULT 0,
    sync_date TIMESTAMPTZ
);

CREATE TRIGGER trg_platform_settings_update_timestamp
    BEFORE UPDATE ON platform_settings
    FOR EACH ROW
    EXECUTE FUNCTION update_timestamp();

-- ============================================================================
-- FONCTION: Mise à jour des statistiques des offres
-- ============================================================================

CREATE OR REPLACE FUNCTION update_offre_stats()
RETURNS TRIGGER AS $$
BEGIN
    UPDATE offres
    SET nombre_abonnes = (
        SELECT COUNT(*) 
        FROM abonnements 
        WHERE offre_id = NEW.offre_id 
        AND statut = 'ACTIF'
    )
    WHERE offre_id = NEW.offre_id;
    
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER trg_abonnements_update_stats
    AFTER INSERT OR UPDATE ON abonnements
    FOR EACH ROW
    EXECUTE FUNCTION update_offre_stats();

-- ============================================================================
-- FONCTION: Mise à jour du cache de licence
-- ============================================================================

CREATE OR REPLACE FUNCTION update_licence_cache()
RETURNS TRIGGER AS $$
BEGIN
    INSERT INTO licence_cache (licence_key, statut, date_expiration, jours_restants, updated_at)
    VALUES (
        NEW.licence_key,
        NEW.statut,
        NEW.date_expiration,
        EXTRACT(DAY FROM (NEW.date_expiration - CURRENT_TIMESTAMP))::INTEGER,
        CURRENT_TIMESTAMP
    )
    ON CONFLICT (id) DO UPDATE SET
        statut = EXCLUDED.statut,
        date_expiration = EXCLUDED.date_expiration,
        jours_restants = EXCLUDED.jours_restants,
        updated_at = EXCLUDED.updated_at;
    
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER trg_licences_update_cache
    AFTER UPDATE OF statut, date_expiration ON licences
    FOR EACH ROW
    EXECUTE FUNCTION update_licence_cache();

-- ============================================================================
-- FONCTION: Vérifier les licences expirées (automatisation)
-- ============================================================================

CREATE OR REPLACE FUNCTION check_expired_licences()
RETURNS INTEGER AS $$
DECLARE
    v_count INTEGER := 0;
    v_licence RECORD;
    v_grace_period INTEGER;
BEGIN
    FOR v_licence IN 
        SELECT l.*, COALESCE(c.grace_period_days, 7) as grace_period_days
        FROM licences l
        LEFT JOIN configuration_paiement c ON c.id_etablissement = l.id_etablissement
        WHERE l.statut IN ('ACTIVE', 'GRACE_PERIOD')
        AND l.duree != 'A_VIE'
    LOOP
        v_grace_period := COALESCE(v_licence.grace_period_days, 7);
        
        IF v_licence.date_expiration + (v_grace_period || ' days')::INTERVAL < CURRENT_TIMESTAMP THEN
            UPDATE licences 
            SET statut = 'EXPIRED', updated_at = CURRENT_TIMESTAMP
            WHERE licence_id = v_licence.licence_id;
            
            INSERT INTO evenements_licence (
                id_etablissement, licence_id, type_event, message, details
            ) VALUES (
                v_licence.id_etablissement,
                v_licence.licence_id,
                'EXPIRATION',
                'Licence expirée automatiquement',
                jsonb_build_object('date_expiration', v_licence.date_expiration, 'grace_period', v_grace_period)
            );
            
            v_count := v_count + 1;
        END IF;
    END LOOP;
    
    RETURN v_count;
END;
$$ LANGUAGE plpgsql;

-- ============================================================================
-- INSERTION DES OFFRES PAR DÉFAUT
-- ============================================================================

INSERT INTO offres (code, nom, description, duree, prix, devise, fonctionnalites, est_populaire, ordre_affichage) VALUES

-- ============================================================
-- BASIC (4 offres)
-- ============================================================
('BASIC_MENSUEL', 'Basic', 
 'Solution simple pour les petites structures', 'MENSUEL', 10000, 'XOF', 
 '{"users": 5, "storage": "10GB", "support": "standard"}', FALSE, 1),

('BASIC_TRIMESTRIEL', 'Basic Trimestriel', 
 'Économisez 10% sur votre abonnement Basic', 'TRIMESTRIEL', 27000, 'XOF', 
 '{"users": 5, "storage": "10GB", "support": "standard"}', FALSE, 2),

('BASIC_ANNUEL', 'Basic Annuel', 
 'Économisez 25% sur votre abonnement Basic', 'ANNUEL', 90000, 'XOF', 
 '{"users": 5, "storage": "10GB", "support": "standard"}', FALSE, 3),

('BASIC_A_VIE', 'Basic À vie', 
 'Payez une fois, utilisez toujours - Basic', 'A_VIE', 250000, 'XOF', 
 '{"users": 5, "storage": "10GB", "support": "standard"}', FALSE, 4),

-- ============================================================
-- PREMIUM (4 offres)
-- ============================================================
('PREMIUM_MENSUEL', 'Premium', 
 'Pour les établissements en croissance', 'MENSUEL', 25000, 'XOF', 
 '{"users": 20, "storage": "50GB", "support": "priority", "parents": true, "api": true}', TRUE, 5),

('PREMIUM_TRIMESTRIEL', 'Premium Trimestriel', 
 'Économisez 10% sur votre abonnement Premium', 'TRIMESTRIEL', 67500, 'XOF', 
 '{"users": 20, "storage": "50GB", "support": "priority", "parents": true, "api": true}', FALSE, 6),

('PREMIUM_ANNUEL', 'Premium Annuel', 
 'Économisez 25% sur votre abonnement Premium', 'ANNUEL', 225000, 'XOF', 
 '{"users": 20, "storage": "50GB", "support": "priority", "parents": true, "api": true}', FALSE, 7),

('PREMIUM_A_VIE', 'Premium À vie', 
 'Payez une fois, utilisez toujours - Premium', 'A_VIE', 600000, 'XOF', 
 '{"users": 20, "storage": "50GB", "support": "priority", "parents": true, "api": true}', FALSE, 8),

-- ============================================================
-- GOLD (4 offres)
-- ============================================================
('GOLD_MENSUEL', 'Gold', 
 'La solution premium avec support prioritaire et analytics avancés', 'MENSUEL', 35000, 'XOF', 
 '{"users": 50, "storage": "100GB", "support": "24/7", "parents": true, "api": true, "analytics": true}', TRUE, 9),

('GOLD_TRIMESTRIEL', 'Gold Trimestriel', 
 'Économisez 10% sur votre abonnement Gold', 'TRIMESTRIEL', 94500, 'XOF', 
 '{"users": 50, "storage": "100GB", "support": "24/7", "parents": true, "api": true, "analytics": true}', FALSE, 10),

('GOLD_ANNUEL', 'Gold Annuel', 
 'Économisez 25% sur votre abonnement Gold', 'ANNUEL', 315000, 'XOF', 
 '{"users": 50, "storage": "100GB", "support": "24/7", "parents": true, "api": true, "analytics": true}', FALSE, 11),

('GOLD_A_VIE', 'Gold À vie', 
 'Payez une fois, utilisez toujours - Gold', 'A_VIE', 850000, 'XOF', 
 '{"users": 50, "storage": "100GB", "support": "24/7", "parents": true, "api": true, "analytics": true}', FALSE, 12);

-- ============================================================================
-- TABLE: licence_allowed_ips (🔓 NON CHIFFRÉ)
-- ============================================================================

CREATE TABLE IF NOT EXISTS licence_allowed_ips (
    id SERIAL PRIMARY KEY,
    licence_id UUID NOT NULL REFERENCES licences(licence_id) ON DELETE CASCADE,
    ip_address TEXT NOT NULL,
    ip_range TEXT,
    description TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    created_by TEXT,
    synced INTEGER NOT NULL DEFAULT 0 CHECK(synced IN (0, 1)),
    sync_date TIMESTAMPTZ,
    
    UNIQUE(licence_id, ip_address)
);

CREATE INDEX idx_licence_allowed_ips_licence ON licence_allowed_ips(licence_id);
CREATE INDEX idx_licence_allowed_ips_ip ON licence_allowed_ips(ip_address);

-- ============================================================================
-- TABLE: recovery_otps (🔓 NON CHIFFRÉ)
-- ============================================================================

CREATE TABLE IF NOT EXISTS recovery_otps (
    id BIGSERIAL PRIMARY KEY,
    etablissement_id TEXT NOT NULL,
    otp TEXT NOT NULL,
    expires_at TIMESTAMPTZ NOT NULL,
    attempts INTEGER DEFAULT 0,
    created_at TIMESTAMPTZ DEFAULT NOW(),
    UNIQUE(etablissement_id)
);

-- ============================================================================
-- TABLE: recovery_attempts (🔓 NON CHIFFRÉ)
-- ============================================================================

CREATE TABLE IF NOT EXISTS recovery_attempts (
    id BIGSERIAL PRIMARY KEY,
    etablissement_id TEXT NOT NULL,
    ip_address TEXT NOT NULL,
    user_agent TEXT,
    status TEXT DEFAULT 'INITIATED',
    created_at TIMESTAMPTZ DEFAULT NOW()
);

-- ============================================================================
-- TABLE: recovery_logs (🔓 NON CHIFFRÉ)
-- ============================================================================

CREATE TABLE IF NOT EXISTS recovery_logs (
    id BIGSERIAL PRIMARY KEY,
    etablissement_id TEXT NOT NULL,
    device_id TEXT,
    ip_address TEXT NOT NULL,
    status TEXT NOT NULL,
    message TEXT,
    created_at TIMESTAMPTZ DEFAULT NOW()
);

-- ============================================================================
-- INDEX POUR LES TABLES DE RECOVERY
-- ============================================================================

CREATE INDEX idx_recovery_otps_etablissement ON recovery_otps(etablissement_id);
CREATE INDEX idx_recovery_attempts_etablissement ON recovery_attempts(etablissement_id);
CREATE INDEX idx_recovery_logs_etablissement ON recovery_logs(etablissement_id);
CREATE INDEX idx_recovery_otps_expires ON recovery_otps(expires_at);

-- ============================================================================
-- RÉSUMÉ DES TYPES CORRIGÉS
-- ============================================================================
-- 
-- 🔐 CHIFFRÉ (BYTEA) :
--    - Etablissement : nom, sigle, numero_agrement, numero_fiscal, registre_commerciale,
--      pays, region, ville, commune, quartier, adresse, code_postal,
--      telephone_principal, telephone_secondaire, email, site_web,
--      annee_scolaire_debut, annee_scolaire_fin, date_creation, date_modification
--    - activation_keys : key_text, school_name, plan, status, created_at, expires_at,
--      secret_2fa, fingerprint, activation_method, key_hash, note, created_by
--
-- ❌ EN CLAIR (TEXT) :
--    - Etablissement : type_etablissement, statut_juridique, statut
--    - activation_keys : id_etablissement (UUID)
--    - Toutes les autres tables (offres, abonnements, etc.)
--
-- ✅ EN CLAIR (INTEGER) :
--    - Tous les compteurs : uses, hw_lock, two_fa, ip_restrict, auto_revoke,
--      sec_score, revocations, synced, etc.
--
-- ============================================================================
-- FIN DE LA BASE DE DONNÉES POSTGRESQL COMPLÈTE
-- ============================================================================