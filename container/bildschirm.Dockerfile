# Bildschirmfotos der Oberfläche (UI-003 AK5) in der Web-Ansicht der Desktop-App unter
# Linux: WebKitGTK 4.1 wie im Paket (container/package.Dockerfile), gesteuert über die
# GObject-Anbindung von Python, auf einem virtuellen Bildschirm (Xvfb).
# Gebaut von tools/bildschirmfotos.sh.
FROM ubuntu:24.04
RUN apt-get update \
 && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
      xvfb xauth python3-gi python3-gi-cairo gir1.2-gtk-3.0 gir1.2-webkit2-4.1 \
      fonts-dejavu-core fonts-noto-color-emoji locales \
 && sed -i 's/^# *de_DE.UTF-8/de_DE.UTF-8/' /etc/locale.gen && locale-gen \
 && rm -rf /var/lib/apt/lists/*
