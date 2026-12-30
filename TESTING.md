# Verification report

Tested on one Apple Silicon development Mac with 24 GB RAM, Hypervisor.Framework, Python 3.12.16, Node 26.7, Gradle 9.1, JDK 25 and the installed Android 37.2 beta 3 Google APIs Play Store 16 KB ARM64 image. Results apply to this machine and fixture version. No third-party APKs or additional SDK images were downloaded.

| Check | Evidence |
| --- | --- |
| Setup | ./setup.sh all completed using the existing SDK and project environment. All twelve debug APKs compiled. A fresh extraction of the source archive on this Mac also passed default setup, CalcPlus build, eight pytest checks and authenticated launch/stop. It used a new virtual environment and the installed SDK and Gradle cache. Two immediate start and stop cycles passed after the loopback socket fix, including an authenticated health request and rejected unauthenticated request. |
| Web | Static Next production export, strict TypeScript and ESLint passed. Four Playwright tests passed in installed Chrome. |
| Browser assessment | All 119 three-by-two combinations were enumerated per case and had one full-credit combination each. Calculator test covered 0, 80 and 100, repeat reward 0, reset and IndexedDB reload. A ten-case module issued a certificate and backup import restored the progress. |
| Layout | Chrome at 1440 × 950, 1280 × 800 and 390 × 844 checked landing width. Desktop landing, laptop lab, live Android and classroom screenshots were reviewed. No comprehensive assistive technology audit. |
| Python | Eight pytest tests passed. Includes mocked evidence, real SQLite, wrong origin/host/token, foreign AVD identity, altered APKs, malformed cases, role denial, retries, conflicts, grades and certificate revocation. One upstream Starlette/AnyIO deprecation warning. |
| Classroom | Separate disposable PostgreSQL test passed. Browser pilot used disposable SQLite and two loopback origins. Administrator creation of a class, instructor enrollment, assignment and explicit student sync were exercised. Compose configuration validates. Docker daemon was unavailable, so no Compose stack ran. |
| Device | Project AVD booted. CalcPlus prepared all four grants, scored 0 initially, 20, 40, 60 and 80 after sequential revocations, then 100 after tapping 2 + 3 =. Reset restored 0. Separate automation used Android Settings itself to deny all four. |
| Integrated browser | Real AVD PNG display, browser calculator taps, authenticated assessment, no duplicate XP, reset and SQLite browser reload passed. The browser test changes grants via the dedicated test helper. The Settings test is separate. |
| Android instrumentation | 24 tests passed across 12 packages. One per package verifies package isolation and absence of internet permission. The other iterates that package’s cases and selects the expected values through Android accessibility nodes, checking the recorded markers. Together these cover the 119 synthetic cases. |
| Native sample output | Eleven cases in tests/practice_live.py additionally passed initial, partial and full checks through the companion on a real emulator. See [coverage](docs/COVERAGE.md). |
| Kotlin | Five JUnit reference checks passed. The final offline Gradle build included all debug APKs, instrumentation APKs and workbook tests. |

## Reproduce

From the root after setup, run the following. On Windows substitute the virtual environment’s Scripts executable. The optional live harnesses currently target macOS and English Android UI labels.

```sh
.venv/bin/python scripts/validate.py
.venv/bin/python scripts/check_docs.py
.venv/bin/python -m pytest -q
(cd apps/web && npm run lint && npm run build && npx tsc --noEmit && npm test)
(cd android && ./gradlew assembleDebug assembleAndroidTest testShopeasyDebugUnitTest)
.venv/bin/python apps/companion/device.py
.venv/bin/python -m tests.classroom_live
```

The optional PostgreSQL test requires pgserver 0.1.4 on a supported host. Set TEST_POSTGRES=1 for tests/test_server.py. The default suite uses a temporary SQLite file.

Run the following only with exclusive use of the disposable DroidLab AVD and the normal local service stopped. The tests change or clear training app data. Do not use Gradle connected tests across arbitrary connected devices. The live tests require the local Chrome channel.

```sh
.venv/bin/python -m tests.instrumentation_live
.venv/bin/python -m tests.practice_live
.venv/bin/python -m tests.settings_live
.venv/bin/python -m tests.device_live
.venv/bin/python -m tests.browser_live
.venv/bin/python -m tests.launcher_live
```

The browser test uses a unique QA alias. It does not populate Guest. The optional launcher test stops the dedicated AVD. If a test fails, inspect the first failed condition and .avd/log, then prepare the case again. The initial Compose UI test library hit an unavailable InputManager method on the beta image. The checked-in platform accessibility test passed without that dependency.

Not verified on Windows, Linux, Intel macOS, additional Android releases, fresh network-isolated machines or public hosting. Snapshot round-trip, rotation, native keyboard behavior, classroom gateway security and full accessibility still require dedicated acceptance tests.
