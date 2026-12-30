# Architecture and trust boundaries

## Three independent deployments

A static Next.js export serves React, TypeScript, Tailwind and a Radix-based shadcn-style button. No server rendering is needed. The browser requests only the included curriculum during startup. The public build keeps local profiles, drafts, evidence, completion dates and certificate IDs in IndexedDB. Static hosts must serve the configured base path. Browser storage is scoped to an origin and can be cleared or evicted.

The local launcher serves the same export through FastAPI on 127.0.0.1:8765. A URL fragment bootstraps an ephemeral bearer credential in session storage. API POSTs require exact Host, Origin and bearer values. The status socket uses the same origin plus a session subprotocol. Device commands are serialized in a single companion process. Screenshots come from the dedicated emulator, refreshed as PNG frames while visible. The browser sends normalized taps and limited keys. The SDK window handles full native input.

SQLite holds profile JSON, append-only device attempts and current device ownership. Deleting a profile clears its local rows. A best-score calculation across attempt history makes repeat submissions reward only improvements. Simulation answers never create Android attempt rows. Starting another lab replaces active ownership. Android assessment is local evidence on a learner-controlled machine. A determined local user can edit results.

The optional institution runs a separate FastAPI service and PostgreSQL. The browser only contacts it after consent. Credentials stay in memory. Sync batches up to 200 events per request and retries every minute while connected. Event IDs make identical retries idempotent. Conflicting payloads return 409 with no replacement. Instructor reviews live separately. Report text requires a second explicit action. Institution responses are read-only educational data. No remote device operations exist.

## Content and APK pipeline

The source of truth is labs/*/*/lab.json. The validator allows known app names, structured checks, finite choices, explicit weights and HTTPS references from approved documentation hosts. It generates a static JSON catalog, Android assets and a coverage table. Python loads original validated definitions. Rebuild all consumers together after changing lessons.

Gradle generates twelve application IDs from shared Compose code with flavor-specific manifests. Only CalcPlus requests the four target permissions. Local build digests are recorded under .state and checked before installation. The LMS never supplies APK paths, ADB arguments or scripts. The AVD uses .avd, a fixed name and port. Name and canonical path must agree before any Android shell action. AVD images, training APKs, local databases and private build configuration are excluded from Git.

## Operational constraints

Use one active learner tab and one emulator at a time. Concurrent edits to the same profile can overwrite drafts. Server credentials are scoped capabilities, without an identity provider. Institutional multi-tenancy is by deployment. Service configuration and published curriculum are release-managed. The local client does not ingest arbitrary remote manifests.
