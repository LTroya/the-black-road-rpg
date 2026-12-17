# syntax=docker/dockerfile:1

# --- Stage 1: Build Inertia React + Tailwind frontend assets ---
FROM node:24-slim AS frontend
WORKDIR /build/crates/control-plane
COPY crates/control-plane/package.json crates/control-plane/package-lock.json ./
RUN npm ci
COPY crates/control-plane/vite.config.ts crates/control-plane/tsconfig.json ./
COPY crates/control-plane/resources ./resources
COPY crates/control-plane/public ./public
RUN npm run build

# --- Stage 2: Build Laravel Rust control-plane release binary ---
FROM rust:1-slim-bookworm AS backend
WORKDIR /build
RUN apt-get update \
    && apt-get install -y --no-install-recommends pkg-config libssl-dev ca-certificates \
    && rm -rf /var/lib/apt/lists/*
COPY Cargo.toml Cargo.lock ./
COPY crates/rpg-core ./crates/rpg-core
COPY crates/control-plane ./crates/control-plane
COPY crates/game-server ./crates/game-server
COPY data ./data
RUN cargo build --release -p control-plane

# --- Stage 3: Minimal runtime image ---
FROM debian:bookworm-slim AS runtime
WORKDIR /app
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates libssl3 \
    && rm -rf /var/lib/apt/lists/*

COPY --from=backend /build/target/release/control-plane /app/control-plane
COPY --from=backend /build/data /app/data
COPY --from=backend /build/crates/control-plane/resources/views /app/resources/views
COPY --from=frontend /build/crates/control-plane/public /app/public

RUN mkdir -p /app/storage/logs /app/storage/framework

ENV APP_ENV=production \
    APP_DEBUG=false \
    RPG_DATA_DIR=/app/data \
    INERTIA_SSR=false

EXPOSE 8000

CMD ["sh", "-c", "/app/control-plane migrate --force --no-interaction && exec /app/control-plane serve --host 0.0.0.0 --port 8000"]
