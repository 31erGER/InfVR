# Stufe 2 unter Windows (DEV-005/AK2): dünner Aufrufer von tools/test-vllm.sh.
#
# Aufruf:  pwsh tools/test-vllm.ps1 [latest | <Version> | bezug]
& (Join-Path $PSScriptRoot 'werkzeug.ps1') test-vllm.sh @args
exit $LASTEXITCODE
