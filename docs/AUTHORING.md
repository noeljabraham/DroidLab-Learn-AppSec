# Contribute a lesson

Copy the [working template](../curriculum/template/lab.json) into a new directory such as labs/02/camera-window/lab.json. Use the next unused LAB number. The folder name may be descriptive. A complete small case lives in [the privacy dashboard example](../labs/02/lab-017/lab.json). No core code is required for another case.

1. Preserve the schema and version the lesson. Define a measurable objective, difficulty, duration, synthetic scenario, preparation, reset, task list, hints, evidence and a concise explanation. Use prerequisites only from earlier IDs. Use one of the twelve recognized app names. The default decision engine handles new cases.
2. Write a fixture prompt and three distinct possible settings. The target is the zero-based correct setting. Write two distinct knowledge responses and a zero-based answer. The respective weights are 60 and 40. Set pass to 100 unless a reviewed lesson needs a lower threshold. Include rubric criteria for any submitted work.
3. Include specific Android documentation and an applicable MASVS reference. Translate display strings while keeping IDs, application names and rule identifiers stable. Native output extensions currently use exact English values. Coordinate translations of those extensions with maintainers.
4. Run `.venv/bin/python scripts/validate.py`, then `.venv/bin/python -m pytest -q`. For local preview run `cd apps/web && npm run build && python3 -m http.server 8123 --bind 127.0.0.1 --directory out`. Search by ID and verify initial, incorrect, partial, correct and reset states. Run npm test in apps/web with Chrome installed. Rebuild Android assets with the setup script if testing on Android.
5. Include the generated web and Android JSON and coverage report in your change. Keep tests and new teaching material in the PR. Update any exact baseline counts if the catalog grows.

Do not embed commands, markup, executable fixtures, third-party APKs or arbitrary URLs. Changing the device allowlist, native activities, actions or checks requires separate maintainer review. Declarative content must be safe when all answers are public.
