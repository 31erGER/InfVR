# Container-Umgebung Stufe 1 (DEV-005/AK1, AK3):
# Linux-spezifische Tests (Pseudo-Terminal, Prozessgruppen, Signale,
# Hintergrunddienst) ohne GPU, ohne Python und ohne Engine.
# Die Rust-Version ist festgeschrieben und wird bewusst angehoben.
FROM rust:1.100.1-trixie

RUN rustup component add clippy rustfmt

# Entwicklungsdateien der System-Web-Ansicht (WebKitGTK), damit die Anwendungshülle
# (crates/app-tauri) mitgeprüft wird. Zur Laufzeit braucht die App nur die
# Bibliotheken der Distribution (DIST-001/AK2, DIST-003/AK1).
RUN apt-get update \
 && apt-get install -y --no-install-recommends \
      libwebkit2gtk-4.1-dev libxdo-dev librsvg2-dev pkg-config \
 && rm -rf /var/lib/apt/lists/*

# Testläufe als gewöhnlicher Benutzer: Der Dienst darf keine Rechte brauchen.
RUN useradd --create-home --uid 1000 infvr \
 && mkdir -p /cargo-home /work/target /home/infvr/.local /home/infvr/.cache/uv \
 && chown -R infvr:infvr /cargo-home /work /home/infvr/.local /home/infvr/.cache
ENV CARGO_HOME=/cargo-home \
    CARGO_TARGET_DIR=/work/target \
    CARGO_TERM_COLOR=never
USER infvr
WORKDIR /work/src
