# Dockerfile — build headless du binaire serveur `stardust_server`
# (crates/stardust-server/src/bin/stardust_server.rs), indépendant de l'app
# desktop Tauri : depuis B1 il ne dépend plus de Tauri (crate stardust-server).
# Générique : fonctionne sur tout hébergeur qui sait lancer un conteneur
# Docker (VPS avec Docker, Railway, Render, Fly.io, etc.) — aucune option
# spécifique à une plateforme n'est codée en dur ici.
#
# Build:  docker build -t stardust-server -f src-tauri/Dockerfile src-tauri
# Run:    docker run --env-file .env -p 8080:8080 stardust-server
#
# Le dossier src-tauri/ est copié en entier parce qu'il est la racine du
# workspace Cargo (Cargo.lock, migrations). Les secrets et bases locales en
# sont exclus par .dockerignore.

FROM rust:1-bookworm AS builder

WORKDIR /app

# Dépendances système nécessaires à la compilation (OpenSSL pour reqwest,
# pkg-config pour le découvrir).
RUN apt-get update && apt-get install -y --no-install-recommends \
    pkg-config \
    libssl-dev \
    && rm -rf /var/lib/apt/lists/*

COPY . .

RUN cargo build --release -p stardust-server --bin stardust_server

FROM debian:bookworm-slim AS runtime

RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    libssl3 \
    wget \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app

COPY --from=builder /app/target/release/stardust_server /usr/local/bin/stardust_server

# Les migrations SQL sont embarquées dans le binaire à la compilation
# (macro sqlx::migrate!) — rien d'autre à copier.

EXPOSE 8080

# Health-check — voir la route GET /health (crates/stardust-server/src/api/mod.rs).
HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 \
    CMD wget -qO- "http://127.0.0.1:${PORT:-8080}/health" || exit 1

ENTRYPOINT ["/usr/local/bin/stardust_server"]
