#!/bin/sh
set -eu
cd "$(dirname "$0")"
if [ -x .venv/bin/python ]; then py=.venv/bin/python
elif command -v python3.12 >/dev/null; then py=python3.12
elif command -v uv >/dev/null && py=$(uv --no-cache python find --offline 3.12 2>/dev/null); then :
else py=python3; fi
exec "$py" scripts/manage.py update "$@"
