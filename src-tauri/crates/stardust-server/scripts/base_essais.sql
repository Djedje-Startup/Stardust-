-- Base PostgreSQL d'ESSAI de Stardust v1 (`stardust_essais`), distincte de la
-- base de développement (`stardust_dev`) : les tests d'intégration de ce dépôt
-- et de ses clients (`djecore-sync` de DjeDje) y écrivent, jamais ailleurs.
-- À exécuter une fois, en superutilisateur, APRÈS roles_dev.sql (les rôles sont
-- communs au serveur PostgreSQL ; aucun mot de passe ici) :
--   psql -v ON_ERROR_STOP=1 -d postgres -f base_essais.sql
-- Les migrations y sont appliquées par les tests eux-mêmes
-- (`stardust_server::v1::base_essais`, rôle `stardust_migration`).
-- Variables attendues dans `.env` : DATABASE_URL_V1_ESSAIS_MIGRATION et
-- DATABASE_URL_V1_ESSAIS_APP (mêmes rôles que la base de développement).

SELECT 'CREATE DATABASE stardust_essais OWNER stardust_proprietaire'
 WHERE NOT EXISTS (SELECT 1 FROM pg_database WHERE datname = 'stardust_essais')\gexec

GRANT CONNECT ON DATABASE stardust_essais TO stardust_migration, stardust_app;

\connect stardust_essais
-- La base appartient au propriétaire ; personne d'autre n'y crée d'objets.
REVOKE CREATE ON SCHEMA public FROM PUBLIC;
GRANT CREATE, USAGE ON SCHEMA public TO stardust_proprietaire;
