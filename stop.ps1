Set-Location $PSScriptRoot
if (Test-Path .venv/Scripts/python.exe) { & .venv/Scripts/python.exe scripts/manage.py stop @args }
else { py -3.12 scripts/manage.py stop @args }
exit $LASTEXITCODE
