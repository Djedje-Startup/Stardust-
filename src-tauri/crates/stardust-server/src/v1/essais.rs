//! Base PostgreSQL **d'essai** des tests d'intégration (`stardust_essais`,
//! `scripts/base_essais.sql`), distincte de la base de développement : les
//! tests de ce dépôt et des clients (`djecore-sync` de DjeDje) n'écrivent plus
//! dans `stardust_dev`. Jamais appelé par le serveur.

use sqlx::postgres::PgPoolOptions;

/// Les migrations v1, embarquées à la compilation.
pub static MIGRATIONS: sqlx::migrate::Migrator = sqlx::migrate!("./migrations-v1");

fn variable(nom: &str) -> String {
    let v = std::env::var(nom).unwrap_or_else(|_| panic!("{nom} requise : base d'essai, voir scripts/base_essais.sql"));
    // Garde-fou : jamais la base de développement.
    assert!(!v.contains("/stardust_dev"), "{nom} désigne la base de développement : les tests exigent la base d'essai");
    v
}

/// URL (rôle applicatif) de la base d'essai, migrée une fois par processus
/// avec le rôle de migration. Variables : `DATABASE_URL_V1_ESSAIS_MIGRATION`,
/// `DATABASE_URL_V1_ESSAIS_APP`.
pub async fn base_essais() -> String {
    static MIGREE: tokio::sync::OnceCell<()> = tokio::sync::OnceCell::const_new();
    MIGREE
        .get_or_init(|| async {
            let pool = PgPoolOptions::new()
                .max_connections(1)
                .connect(&variable("DATABASE_URL_V1_ESSAIS_MIGRATION"))
                .await
                .expect("connexion de migration à la base d'essai");
            MIGRATIONS.run(&pool).await.expect("migrations de la base d'essai");
            pool.close().await;
        })
        .await;
    variable("DATABASE_URL_V1_ESSAIS_APP")
}
