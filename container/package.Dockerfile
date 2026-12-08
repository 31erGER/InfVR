# Paketbau und Ende-zu-Ende-Prüfung der Anwendungshülle (DIST-001, DIST-002, DIST-003,
# DIST-005/AK3, PROC-011/AK6, PROC-013).
#
# Basis ist die älteste unterstützte Distribution (Ubuntu 24.04 LTS): Ein AppImage
# bündelt Bibliotheken der Build-Distribution und nimmt andere vom System; gebaut auf einer
# neueren Distribution passen sie auf älteren nicht zusammen (gemessen: libgcrypt aus
# Debian trixie gegen libgpg-error aus Ubuntu 24.04). Debian trixie und neuere Ubuntu
# sind abwärtskompatibel und werden in tools/fresh-start.sh mitgeprüft.
#
# - Rust und tauri-cli in festgeschriebenen Versionen
# - Xvfb, openbox und wmctrl stellen eine Bildschirmsitzung mit Fenstermanager bereit,
#   damit das Schließen des Fensters wie durch den Benutzer ausgelöst werden kann.
FROM ubuntu:24.04

ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update \
 && apt-get install -y --no-install-recommends \
      ca-certificates curl build-essential pkg-config libssl-dev \
      libwebkit2gtk-4.1-dev libxdo-dev librsvg2-dev \
      xvfb xauth openbox wmctrl xdotool dbus-x11 file dpkg-dev fakeroot \
      squashfs-tools desktop-file-utils procps strace \
 && rm -rf /var/lib/apt/lists/*

ENV RUSTUP_HOME=/opt/rustup \
    CARGO_HOME=/opt/cargo-tools \
    PATH=/opt/cargo-tools/bin:$PATH
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
      | sh -s -- -y --profile minimal --default-toolchain 1.100.1 --component clippy,rustfmt --no-modify-path \
 && cargo install tauri-cli --version 2.11.5 --locked \
 && rm -rf /opt/cargo-tools/registry /opt/cargo-tools/git \
 && chmod -R a+rX /opt/rustup /opt/cargo-tools

# Gewöhnlicher Benutzer mit uid 1000 wie in Stufe 1 (das Image bringt „ubuntu“ mit).
RUN userdel --remove ubuntu 2>/dev/null; useradd --create-home --uid 1000 infvr \
 && mkdir -p /cargo-home /work/target \
 && chown -R infvr:infvr /cargo-home /work
ENV CARGO_HOME=/cargo-home \
    CARGO_TARGET_DIR=/work/target \
    CARGO_TERM_COLOR=never \
    APPIMAGE_EXTRACT_AND_RUN=1
USER infvr
WORKDIR /work/src
