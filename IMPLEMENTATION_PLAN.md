# DroidLab Implementation Plan

## Vision

DroidLab is a free, open-source (Apache-2.0 software, CC BY 4.0 content) Android Security Learning Academy and CTF Competition Platform supporting four product modes:

1. **Learn** — Guided courses, 12 learning paths, theory, interactive demonstrations, hints, quizzes, XP, achievements, and certificates.
2. **Practice** — Independent practical laboratories with dedicated Android training apps, emulator or browser simulators, evidence collection, and reset/retry.
3. **CTF Challenge** — Independent challenges with fictional scenarios, categories, difficulties, points, `DROIDLAB{...}` flags, hint penalties, submission history, and post-completion explanations.
4. **Competition** — Instructor-managed live competitions with individual and team modes, invitation codes, timed events, challenge board, live scoreboard, first-blood recognition, dynamic scoring, freeze/pause/resume, and certificates.

## Milestones

| Milestone | Scope | Status |
|---|---|---|
| 1. Repository audit | Baseline verification, gap analysis, docs alignment | Done |
| 2. Core CTF engine | Competition DB, challenge loader, flag validation, scoring, hints, lifecycle, tests | In progress |
| 3. First working competition | 8 reference CTF challenges, lobby, challenge board, scoreboard, organizer controls | Pending |
| 4. Teams & classroom events | Team registration, invitations, team scoring, 5 templates, reporting | Pending |
| 5. Browser simulation platform | 16 stateful browser simulators, static export, IndexedDB, Vercel/Pages support | Pending |
| 6. Android training platform | 12 training apps, emulator workflows, native checks, coding workbooks | Pending |
| 7. Full curriculum expansion | 120 guided lessons, 120 practicals, 120 CTF variants, `docs/CTF_COVERAGE.md` | Pending |
| 8. Institutional administration | Organizer & admin dashboards, PDF/QR certificates, audit history | Pending |
| 9. Distribution | Vercel, GitHub Pages, Docker Compose, offline/LAN scripts, macOS/Linux/Windows | Pending |
| 10. Production readiness | Security, accessibility, E2E Playwright, load & recovery testing | Pending |
