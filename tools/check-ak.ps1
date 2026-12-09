# AK-Abdeckung unter Windows (DEV-003/AK1): dünner Aufrufer von tools/check-ak.sh.
#
# Aufruf:  pwsh tools/check-ak.ps1 [-Phase 1]
param([int]$Phase = 1)
& (Join-Path $PSScriptRoot 'werkzeug.ps1') check-ak.sh $Phase
exit $LASTEXITCODE
