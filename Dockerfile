# syntax=docker/dockerfile:1

# --- Stage 1: Build Inertia React + Tailwind frontend assets ---
FROM node:24-slim AS frontend
WORKDIR /build/crates/control-plane
COPY crates/control-plane/package.json crates/control-plane/package-lock.json ./
RUN npm ci
COPY crates/control-plane/vite.config.ts crates/control-plane/tsconfig.json ./
COPY crates/control-plane/resources ./resources
COPY crates/control-plane/public ./public
COPY client-godot/assets/models/characters/rig_*.glb /build/client-godot/assets/models/characters/
COPY client-godot/assets/vfx/hero_effects.* /build/client-godot/assets/vfx/
RUN npm run build

# --- Stage 2: Build Rust workspace binaries (control-plane + game-server) ---
FROM rust:1-slim-bookworm AS backend
WORKDIR /build
RUN apt-get update \
    && apt-get install -y --no-install-recommends pkg-config libssl-dev ca-certificates \
    && rm -rf /var/lib/apt/lists/*
COPY Cargo.toml Cargo.lock ./
COPY crates/rpg-core ./crates/rpg-core
# Art and Inertia page updates only need a new Vite build.
COPY crates/control-plane/Cargo.toml crates/control-plane/build.rs ./crates/control-plane/
COPY crates/control-plane/src ./crates/control-plane/src
COPY crates/control-plane/database ./crates/control-plane/database
COPY crates/game-server ./crates/game-server
COPY data ./data
RUN cargo build --release -p control-plane -p game-server

# --- Stage 3a: Layer 2 Game Server (30 Hz authoritative sim + WebSocket /ws) ---
FROM debian:bookworm-slim AS game-server
WORKDIR /app
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates libssl3 \
    && rm -rf /var/lib/apt/lists/*

COPY --from=backend /build/target/release/game-server /app/game-server
COPY --from=backend /build/data /app/data

ENV GAME_SERVER_BIND=0.0.0.0:8100 \
    RPG_DATA_DIR=/app/data \
    GAME_SERVER_TICK_HZ=30 \
    RUST_LOG=game_server=info,rpg_core=info

EXPOSE 8100

CMD ["/app/game-server"]

# --- Stage 3b: Layer 1 Control Plane (default target) ---
FROM debian:bookworm-slim AS runtime
WORKDIR /app
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates libssl3 \
    && rm -rf /var/lib/apt/lists/*

COPY --from=backend /build/target/release/control-plane /app/control-plane
COPY --from=backend /build/data /app/data
COPY --from=frontend /build/crates/control-plane/resources/views /app/resources/views
COPY --from=frontend /build/crates/control-plane/public /app/public

RUN mkdir -p /app/storage/logs /app/storage/framework /app/public/downloads

ENV APP_ENV=production \
    APP_DEBUG=false \
    RPG_DATA_DIR=/app/data \
    INERTIA_SSR=false

EXPOSE 8000

CMD ["sh", "-c", "/app/control-plane migrate --force --no-interaction && exec /app/control-plane serve --host 0.0.0.0 --port 8000"]
