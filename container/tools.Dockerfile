# Werkzeug-Container der Projektskripte (START-006): Bash, Docker-Befehl mit Compose,
# curl und jq. Die Skripte in tools/ starten sich selbst hierin neu; auf dem Rechner ist
# damit nur Docker nötig, weder PowerShell noch Rust noch Node (START-006/AK3), und die
# Logik steht für Linux und Windows nur einmal (AK4).
#
# Der Container erhält den Docker-Socket des Rechners und startet darüber die eigentlichen
# Umgebungen (Stufe 1, Paketbau, Image) als Geschwister.
FROM docker:29-cli AS docker

FROM debian:trixie-slim
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates curl jq procps \
 && rm -rf /var/lib/apt/lists/*
COPY --from=docker /usr/local/bin/docker /usr/local/bin/docker
COPY --from=docker /usr/local/libexec/docker/cli-plugins /usr/local/libexec/docker/cli-plugins
WORKDIR /work/src
