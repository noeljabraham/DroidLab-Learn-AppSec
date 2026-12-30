# Instructor and administrator handbook

## Self-hosting

Use the supplied Compose file with Docker Compose or a compatible open-source runtime such as Podman Compose. One deployment represents one institution. From the project root generate independent credentials and keep them in an institution-managed secret store.

```sh
export ADMIN_TOKEN="$(python3 -c 'import secrets;print(secrets.token_hex(32))')"
export DB_PASSWORD="$(python3 -c 'import secrets;print(secrets.token_hex(32))')"
export INSTITUTION="Example Academy"
docker compose up --build
```

Use the same database password when restarting the existing volume. Do not share the admin token. The service listens on [local port 8787](http://127.0.0.1:8787). PostgreSQL stays inside the Compose network. For remote teaching, administrators must provide TLS, access restrictions, appropriate retention policies and a trusted reverse proxy. Set LEARNER_ORIGINS on the classroom container to an exact comma-separated list of approved web origins if adding a public learning site. Loopback local learning is allowed by default. Do not expose the companion.

For a single-machine pilot with the installed Python environment, set ADMIN_TOKEN as above and run the following.

```sh
DATABASE_URL=sqlite:.state/pilot.sqlite .venv/bin/python -m uvicorn apps.server.main:app --host 127.0.0.1 --port 8787
```

## Operations

1. The administrator signs in with ADMIN_TOKEN, enters a new classroom and instructor alias and applies Create class and instructor. Transfer the one-time displayed credential privately. Each instructor credential scopes to one classroom. Teachers can enroll aliases and revoke student access. Credentials are bearer secrets. Loss requires re-provisioning.
2. Instructors choose a lab and deadline and put reference material or expectations in Notes. Withdrawing the assignment removes it from that class. Independent learners retain access. Assign selected module replaces assignment dates and notes for all its labs. Use the student filter for individual reviews.
3. Learners open Profile and enter the classroom origin and student credential. With consent, existing and subsequent attempt IDs, lab IDs, modes and scores sync. No profile name, device data or report is included automatically. Reports require a separate confirmation. Students can review assignment dates, instructor feedback and certificate IDs there.
4. Inspect Events, then grade the alias and lab with a written justification. The original attempt remains intact. For projects, use each of the four 25-point criteria and inspect source and test evidence independently. A classroom certificate requires recorded grades of 100 on every lab in its module. Select a lab belonging to the module and issue. Verify with GET /verify/{uuid}. Invalidation disables verification.
5. CSV contains machine-reported scores. Reviews and audit entries are separate. Anonymous projection aggregates class submissions. Avoid projection for identifiable small cohorts. Never use local scores as proof of supervised performance.

## Backup and recovery

Stop new submissions during maintenance. With the server running, use `docker compose exec -T db pg_dump -U postgres -Fc academy > academy.dump`. Protect the dump as student data. Test restoration in a fresh database on an isolated instance with `pg_restore --no-owner -d academy_restore academy.dump`. Verify room counts, reviews and certificate status before switching traffic. Do not overwrite a live database. For local SQLite stop the service and copy the .state directory into protected storage. Test recovery in a separate checkout.
