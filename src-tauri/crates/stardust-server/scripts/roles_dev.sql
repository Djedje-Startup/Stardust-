-- Rôles PostgreSQL de Stardust v1 (spécification 3.4).
-- À exécuter en superutilisateur, sur la base cible. AUCUN mot de passe ici :
-- ils sont passés par variables psql (-v mdp_migration=… -v mdp_app=…),
-- générés aléatoirement, jamais écrits dans un fichier suivi par git.
--   psql -v ON_ERROR_STOP=1 -v mdp_migration="$M" -v mdp_app="$A" -d stardust_dev -f roles_dev.sql

DO $$ BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'stardust_proprietaire') THEN
    CREATE ROLE stardust_proprietaire NOLOGIN;
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'stardust_migration') THEN
    CREATE ROLE stardust_migration LOGIN NOSUPERUSER NOBYPASSRLS NOCREATEDB NOCREATEROLE INHERIT;
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'stardust_app') THEN
    CREATE ROLE stardust_app LOGIN NOSUPERUSER NOBYPASSRLS NOCREATEDB NOCREATEROLE NOINHERIT;
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'stardust_lecture_audit') THEN
    CREATE ROLE stardust_lecture_audit NOLOGIN;
  END IF;
END $$;

ALTER ROLE stardust_migration PASSWORD :'mdp_migration';
ALTER ROLE stardust_app PASSWORD :'mdp_app';
GRANT stardust_proprietaire TO stardust_migration;

-- La base appartient au propriétaire ; personne d'autre n'y crée d'objets.
REVOKE CREATE ON SCHEMA public FROM PUBLIC;
GRANT CREATE, USAGE ON SCHEMA public TO stardust_proprietaire;
GRANT CONNECT ON DATABASE stardust_dev TO stardust_migration, stardust_app;
