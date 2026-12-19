# syntax=docker/dockerfile:1
# Container-Image der Anwendung (DIST-011): InfVR im Server-Modus mit eingebauter
# Oberfläche, ohne Engine. Engines bezieht die Anwendung nach ihren Rezepten in das
# Datenvolumen /daten; sie überleben den Wechsel des Image.
#
# Bauen und prüfen: tools/image.sh   (Bauumgebung ist das Wurzelverzeichnis des Projekts)
#
# Die Versionen sind festgeschrieben und werden bewusst angehoben.
ARG NODE_IMAGE=node:26-trixie-slim
ARG RUST_IMAGE=rust:1.100.1-trixie
ARG UV_IMAGE=ghcr.io/astral-sh/uv:0.13.13
ARG BASE_IMAGE=debian:trixie-slim

# --- Oberfläche ---------------------------------------------------------------------
FROM ${NODE_IMAGE} AS ui
WORKDIR /ui
COPY frontend/package.json frontend/package-lock.json ./
RUN --mount=type=cache,target=/root/.npm npm ci --no-audit --no-fund
COPY frontend/ ./
RUN npm run --silent build

# --- Programme ----------------------------------------------------------------------
FROM ${RUST_IMAGE} AS build
ARG INFVR_BUILD_COMMIT=""
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
# DIST-012/AK2: Die Oberfläche wird in das Programm eingebaut (crates/dev-server/build.rs).
COPY --from=ui /ui/dist /ui/dist
ENV INFVR_UI_DIST=/ui/dist \
    INFVR_BUILD_COMMIT=${INFVR_BUILD_COMMIT} \
    CARGO_PROFILE_RELEASE_STRIP=symbols
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked -p infvr-dev-server -p infvr-daemon \
        --bin infvr-server --bin infvr-ctl \
 && mkdir -p /out \
 && cp target/release/infvr-server target/release/infvr-ctl /out/

FROM ${UV_IMAGE} AS uv

# --- Image --------------------------------------------------------------------------
FROM ${BASE_IMAGE}
# DIST-011/AK1: keine Engine und kein Python-Paket einer Engine, nur was die mitgelieferten
# Rezepte zum Bezug brauchen: uv (holt Python selbst), git, curl und Zertifikate.
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates curl git \
 && rm -rf /var/lib/apt/lists/*
COPY --from=uv /uv /uvx /usr/local/bin/
COPY --from=build /out/infvr-server /out/infvr-ctl /usr/local/bin/
COPY container/entrypoint.sh /usr/local/bin/infvr-entrypoint
COPY container/geraetegruppen.sh /usr/local/lib/infvr/geraetegruppen.sh

# DIST-011/AK2: Dienst und Engine laufen als gewöhnlicher Benutzer. Der Startschritt
# beginnt als root, übernimmt die Gruppen der GPU-Geräte und gibt die Rechte dann ab.
RUN useradd --uid 1000 --user-group --no-create-home --home-dir /daten/home \
        --shell /usr/sbin/nologin infvr \
 && mkdir -p /daten /modelle /hf \
 && chown infvr:infvr /daten /hf \
 && chmod 755 /usr/local/bin/infvr-entrypoint

# DIST-014/AK1, DIST-016/AK1: alle Daten unter /daten, im Layout der Desktop-Pakete.
# Geheimnisse kommen von außen (DIST-014/AK3); einen Schlüsselbund gibt es hier nicht.
ENV INFVR_CONTAINER=1 \
    INFVR_CONFIG_DIR=/daten/config \
    INFVR_DATA_DIR=/daten/data \
    INFVR_CACHE_DIR=/daten/cache \
    INFVR_STATE_DIR=/daten/state \
    INFVR_RUNTIME_DIR=/run/infvr \
    INFVR_SECRET_STORE=environment \
    INFVR_LISTEN=0.0.0.0:8787 \
    HOME=/daten/home \
    HF_HOME=/hf \
    UV_CACHE_DIR=/daten/cache/uv
VOLUME /daten
EXPOSE 8787 8788

# DIST-011/AK3: bereit, sobald Oberfläche und Schnittstelle antworten.
HEALTHCHECK --interval=10s --timeout=3s --start-period=15s --start-interval=1s --retries=3 \
    CMD curl -fsS -o /dev/null "http://127.0.0.1:${INFVR_LISTEN##*:}/api/bereit" || exit 1

ENTRYPOINT ["infvr-entrypoint"]
CMD ["infvr-server"]
