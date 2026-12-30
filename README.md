# DroidLab

Learn Android security by doing. DroidLab is a free, local-first academy for individuals and classrooms. Use a browser to work through synthetic cases or run a dedicated Android emulator on your laptop. No subscriptions, account requirement, telemetry service or hosted API.

![DroidLab landing page with the interactive CalcPlus permissions demonstration](docs/home.png)

## What you can do

* Search 120 lessons across 12 modules. Try the permission manager, calculator, evidence and configuration exercises. Export lessons by module.
* Run **LAB-001 — The Suspicious Calculator** on Android. Revoke four runtime grants and verify that arithmetic still works. Compare automatic feedback after each change.
* Earn best-score XP, save drafts and attempt history, switch local aliases and download local completion records. Classroom participation is optional.
* Self-host a classroom to enroll aliases, assign work, review reports and issue instructor-reviewed module certificates.

This is a development build. Most lessons use a synthetic fixture and a decision exercise. Coding and capstone scenarios are preparatory activities. Completing them does not establish implementation competence. Read [individual coverage](docs/COVERAGE.md), [verification results](TESTING.md) and [remaining work](PROGRESS.md).

## Browser edition

On an existing static deployment, open **Start Learning** or **Labs**. No installation, credentials or backend are needed. This checkout has no published URL. To serve the committed curriculum from source with Node 22+ and npm, use the following commands.

```sh
cd apps/web
npm ci
npm run build
python3 -m http.server 8123 --directory out --bind 127.0.0.1
```

Open [the static site](http://127.0.0.1:8123). The HTTP server only serves files. Any static host works. Progress lives in IndexedDB for this browser origin. Back up before changing hosts. Download the export or use local mode for fully offline access. The public build does not install an offline service worker.

For a project site, the manual [Pages workflow](.github/workflows/pages.yml) builds with the repository subpath and GitHub link. Publication defaults off. Set NEXT_PUBLIC_BASE_PATH to an empty string for a domain root. Set NEXT_PUBLIC_REPOSITORY to a trusted HTTPS repository URL at build time for custom hosting. No external deployment was made.

## Local quick start

Clone the repository you are reading or extract its source. From the directory containing this README, run the scripts below. Initial setup fetches Python, npm and Gradle dependencies. Use a trusted network. The scripts do not install system software, acquire SDK images or accept SDK licenses.

**macOS / Linux**

```sh
./setup.sh
./start.sh
```

**Windows PowerShell**

```powershell
.\setup.ps1
.\start.ps1
```

Setup builds CalcPlus by default. Use `./setup.sh all` or `.\setup.ps1 all` to build every training package. To add just one later, run `.venv/bin/python scripts/manage.py android VaultNotes` or the equivalent with `.venv\Scripts\python.exe`. APKs are installed on demand. Start opens the dashboard and prints a private link. Keep that terminal open. Run the stop script from another terminal to close the service and dedicated AVD. Update performs a fast-forward Git pull and repeats setup. Back up first.

### Requirements and recovery

* Modern browser, Node 22+ with npm, Python 3.12 with venv and pip. Windows setup uses the Python launcher. If multiple Python versions are installed, create the environment with Python 3.12 before setup. No virtualization required for browser activities.
* For Android, use [Android Studio and SDK Manager](https://developer.android.com/studio), JDK 17+ compatible with Gradle 9.1, platform 36, build tools, platform-tools, command-line tools (latest), emulator and an installed API 30+ image matching the CPU. Set ANDROID_HOME for a nonstandard SDK. Use platform-provided virtualization. The development target is 16 GB host RAM, 3 GB guest RAM and at least 15 GB free disk. The 4 GB guest option needs more headroom. These are planning estimates.
* Verified on one Apple Silicon Mac with 24 GB RAM and an existing ARM64 beta image. Windows, Linux, Intel Macs, lower-memory hardware and other Android releases need testing.
* No SDK detected? Use the browser edition, or install the missing SDK components manually, confirm licenses and repeat setup. AVD not ready? Check hardware acceleration, free space, port 5680 and .avd/log. Stop and start again. Use the native window for scrolling, keyboard entry and gestures.
* If the link expires after a restart, use the new private link. Avoid sharing it. Never sign in to personal services inside the training emulator.

![Three-panel laboratory workspace in browser simulation mode](docs/workspace.png)
![Live emulator captured in the local laboratory](docs/device.png)

## Architecture

```mermaid
flowchart LR
  A[Static Next export] --> B[Browser simulation / IndexedDB]
  A -->|Local private session| C[FastAPI companion / SQLite]
  C -->|Approved actions| D[Dedicated AVD / Kotlin training apps]
  A -->|Explicit student opt-in| E[Optional classroom / PostgreSQL]
```

See [architecture](ARCHITECTURE.md) and the [instructor handbook](docs/INSTRUCTOR.md) for deployment and backup. The institution has no device control channel.

## Learn and contribute

[Student handbook](docs/STUDENT.md) · [Curriculum and roadmap](CURRICULUM.md) · [Lesson authoring](docs/AUTHORING.md) · [Contribution guide](CONTRIBUTING.md) · [Security](SECURITY.md) · [Governance](GOVERNANCE.md)

Use only original training apps, disposable virtual devices and synthetic records. No testing of third-party targets. Report safety issues privately.

Original software is [Apache-2.0](LICENSE). Original lessons are [CC BY 4.0](CONTENT-LICENSE.md). [Third-party terms](THIRD_PARTY_NOTICES.md) apply separately. No SDK, system image or APK is included in the repository.
