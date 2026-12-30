Set-Location $PSScriptRoot
if (Test-Path .venv/Scripts/python.exe) { & .venv/Scripts/python.exe scripts/manage.py start @args }
else { py -3.12 scripts/manage.py start @args }
exit $LASTEXITCODE
