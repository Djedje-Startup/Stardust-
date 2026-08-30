-- ============================================================================
-- STARDUST - Authentification & gestion des comptes admin
-- ============================================================================
-- Adapte les tables admin_users / role_permissions (créées mais jamais
-- utilisées jusqu'ici) au modèle de rôles réel de Stardust :
--   superadmin    -> accès total
--   admin         -> clés d'activation (gestion), établissements/offres/
--                    abonnements (lecture), dashboard
--   receptionniste -> dashboard (lecture), réactivation d'abonnement
-- ('viewer' n'est plus un rôle valide : les lignes existantes sont migrées
-- vers 'receptionniste').
--
-- Ajoute aussi `must_change_password` : force la réinitialisation du mot de
-- passe à la première connexion (compte créé par le superadmin avec un mot
-- de passe temporaire, ou compte superadmin par défaut).
-- ============================================================================

-- ----------------------------------------------------------------------------
-- admin_users : reconstruction (CHECK role + colonne must_change_password)
-- ----------------------------------------------------------------------------
CREATE TABLE admin_users_new (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    email TEXT NOT NULL UNIQUE,
    password_hash TEXT NOT NULL,
    role TEXT NOT NULL CHECK(role IN ('superadmin', 'admin', 'receptionniste')),
    status TEXT NOT NULL CHECK(status IN ('active', 'suspended', 'pending')),
    avatar TEXT,
    must_change_password INTEGER NOT NULL DEFAULT 0 CHECK(must_change_password IN (0, 1)),
    created_at TEXT NOT NULL,
    last_login TEXT,
    last_ip TEXT,
    is_immutable INTEGER NOT NULL DEFAULT 0,
    created_by INTEGER,
    synced INTEGER NOT NULL DEFAULT 0,
    sync_date TEXT,

    FOREIGN KEY (created_by) REFERENCES admin_users_new(id) ON DELETE SET NULL
);

INSERT INTO admin_users_new (
    id, name, email, password_hash, role, status, avatar,
    must_change_password, created_at, last_login, last_ip,
    is_immutable, created_by, synced, sync_date
)
SELECT
    id, name, email, password_hash,
    CASE WHEN role = 'viewer' THEN 'receptionniste' ELSE role END,
    status, avatar,
    0, created_at, last_login, last_ip,
    is_immutable, created_by, synced, sync_date
FROM admin_users;

DROP TABLE admin_users;
ALTER TABLE admin_users_new RENAME TO admin_users;

CREATE INDEX idx_admin_users_role ON admin_users(role);
CREATE INDEX idx_admin_users_status ON admin_users(status);
CREATE INDEX idx_admin_users_email ON admin_users(email);

-- ----------------------------------------------------------------------------
-- role_permissions : reconstruction (CHECK role)
-- ----------------------------------------------------------------------------
CREATE TABLE role_permissions_new (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    role TEXT NOT NULL CHECK(role IN ('superadmin', 'admin', 'receptionniste')),
    permission_code TEXT NOT NULL,
    synced INTEGER NOT NULL DEFAULT 0,
    sync_date TEXT,

    FOREIGN KEY (permission_code) REFERENCES permissions(code) ON DELETE CASCADE,
    UNIQUE(role, permission_code)
);

INSERT INTO role_permissions_new (id, role, permission_code, synced, sync_date)
SELECT id, CASE WHEN role = 'viewer' THEN 'receptionniste' ELSE role END, permission_code, synced, sync_date
FROM role_permissions;

DROP TABLE role_permissions;
ALTER TABLE role_permissions_new RENAME TO role_permissions;

-- ----------------------------------------------------------------------------
-- Catalogue des permissions (idempotent)
-- ----------------------------------------------------------------------------
INSERT OR IGNORE INTO permissions (code, label, description, category) VALUES
('dashboard.view', 'Voir le dashboard', 'Accès au tableau de bord global', 'systeme'),
('etablissements.view', 'Voir les établissements', 'Consulter la liste des établissements', 'clients'),
('offres.view', 'Voir les offres', 'Consulter le catalogue des offres', 'abonnements'),
('offres.manage', 'Gérer les offres', 'Créer/modifier/supprimer les offres', 'abonnements'),
('abonnements.view', 'Voir les abonnements', 'Consulter la liste des abonnements', 'abonnements'),
('abonnements.manage', 'Gérer les abonnements', 'Modifier, suspendre, annuler, monter en gamme', 'abonnements'),
('abonnements.reactivate', 'Réactiver un abonnement', 'Encaisser et réactiver un abonnement suspendu/expiré', 'abonnements'),
('cles.manage', 'Gérer les clés d''activation', 'Créer/révoquer les clés d''activation', 'licences'),
('caisse.manage', 'Gérer la caisse', 'Accès aux mouvements de caisse', 'systeme'),
('users.manage', 'Gérer les utilisateurs', 'Créer/bloquer/débloquer les comptes et rôles', 'securite');

-- ----------------------------------------------------------------------------
-- Attribution des permissions par rôle (idempotent)
-- Le rôle 'superadmin' n'a pas besoin d'être listé : il a un accès total
-- géré directement dans le code (bypass des vérifications de permission).
-- ----------------------------------------------------------------------------
INSERT OR IGNORE INTO role_permissions (role, permission_code) VALUES
('admin', 'dashboard.view'),
('admin', 'etablissements.view'),
('admin', 'offres.view'),
('admin', 'abonnements.view'),
('admin', 'cles.manage'),
('receptionniste', 'dashboard.view'),
('receptionniste', 'abonnements.reactivate');
