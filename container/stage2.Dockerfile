# Container-Umgebung Stufe 2 (DEV-005, zweite Stufe):
# Stufe 1 plus ein echtes vLLM in einer eigenen Python-Umgebung, ohne GPU.
# Nachgewiesen werden Registrieren, Voraussetzungsprüfung und Schema-Ermittlung.
# Die vLLM-Version ist festgeschrieben und wird bewusst angehoben; ein Lauf gegen die
# neueste Version: pwsh tools/test-vllm.ps1 -VllmVersion latest
ARG BASE=vllm-deck-test:stage1
FROM ${BASE}

ARG VLLM_VERSION=0.34.0
USER root
RUN curl -LsSf https://astral.sh/uv/install.sh | env UV_INSTALL_DIR=/usr/local/bin sh
# CPU-Variante von PyTorch: ohne GPU-Bibliotheken, deutlich kleiner.
RUN uv venv /opt/vllm --python 3.12 \
 && if [ "$VLLM_VERSION" = "latest" ]; then SPEC=vllm; else SPEC="vllm==$VLLM_VERSION"; fi \
 && uv pip install --python /opt/vllm/bin/python --torch-backend=cpu "$SPEC" \
 && chown -R deck:deck /opt/vllm
# Der von uv verwaltete Interpreter liegt unter /root; für den Testbenutzer lesbar machen.
RUN chmod 755 /root && chmod -R a+rX /root/.local/share/uv
USER deck
# Ohne GPU erkennt vLLM das Gerät nicht; die CPU-Plattform gilt nur in dieser Umgebung.
ENV VLLM_DECK_TEST_VLLM=/opt/vllm/bin/vllm \
    VLLM_TARGET_DEVICE=cpu
