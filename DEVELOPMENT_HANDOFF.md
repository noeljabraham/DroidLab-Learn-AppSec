# Development handoff

Start with [progress](PROGRESS.md), [test commands](TESTING.md), [lab coverage](docs/COVERAGE.md), and [CTF coverage](docs/CTF_COVERAGE.md). The repository root is `droidlab/`.

## Current Architecture

* **Frontend (`apps/web/`)**: Static Next.js export (`apps/web/out`) with `app/page.tsx`, `app/ctf.tsx`, `app/simulators.tsx`, `app/lab.tsx`, `app/sim.tsx`, `app/classroom.tsx`, and `app/store.ts`.
* **Server (`apps/server/`)**: FastAPI classroom + CTF engine (`main.py`, `db.py`, `ctf_routes.py`, `flags.py`, `scoring.py`, `challenges.py`, `templates.py`, `certificates.py`).
* **Local Companion (`apps/companion/`)**: Authenticated loopback device bridge (`main.py`, `device.py`) targeting `DroidLab_Studio` (`emulator-5680`).
* **Content & Catalog**: `labs/` (120 labs) and `challenges/` (8 reference CTF packs) validated/exported by `scripts/validate.py` and `scripts/build_ctf_catalog.py`.

## Next implementation action

1. Extend `LAB-019` (PhotoBox) to a device-backed Android photo picker workflow with instrumentation checks, then continue expanding native Android activities for `VaultNotes`, `PocketBank`, `CampusConnect`, `ChatSpace`, `HealthRecord`, `ShopEasy`, `LocationMate`, `SecureFiles`, `DeviceCare`, and `Agent`.
2. Run `docker compose up --build` in an environment with Docker daemon running to verify PostgreSQL + FastAPI container startup.
