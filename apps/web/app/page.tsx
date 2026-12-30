"use client";
import { Classroom, useClassroom } from "./classroom";
import { useEffect, useState, useRef } from "react";
import {
  ArrowRight,
  ArrowUpRight,
  Download,
  Menu,
  Sun,
  Moon,
  ChevronRight,
  ShieldCheck,
  GraduationCap,
  MonitorSmartphone,
  Layers,
  Calculator,
  LockKeyhole,
  ScanSearch,
  BookOpen,
  CheckCircle,
  WifiOff,
  UserRound,
  Terminal,
  Clock3,
} from "lucide-react";
import {
  Data,
  Lab,
  Attempt,
  empty,
  fresh,
  api,
  base,
  repo,
  store,
  session,
  best,
  download,
  score,
} from "./store";
import { Button as B } from "./button";
import { Workspace } from "./lab";
import { Demo } from "./sim";
import { CtfPlatform, PublicChallenge } from "./ctf";
const nav = [
  "Dashboard",
  "Learning paths",
  "Labs",
  "CTF Arena",
  "Device manager",
  "Training apps",
  "Progress",
  "Achievements",
  "Assessments",
  "Capstone projects",
  "Certificates",
  "Profile",
  "Documentation",
  "Community",
];
const ranks = [
  "Android Explorer",
  "Privacy Defender",
  "Application Security Learner",
  "Mobile Security Analyst",
  "Android Security Engineer",
];
const Github = () => (
  <svg
    width="19"
    height="19"
    viewBox="0 0 24 24"
    aria-hidden
    fill="currentColor"
  >
    <path d="M12 1a11 11 0 0 0-3.48 21.44c.55.1.75-.24.75-.53v-2.05c-3.05.66-3.7-1.3-3.7-1.3-.5-1.27-1.22-1.6-1.22-1.6-1-.69.08-.67.08-.67 1.1.08 1.68 1.14 1.68 1.14.98 1.68 2.57 1.19 3.2.91.1-.71.38-1.19.7-1.46-2.44-.28-5-1.22-5-5.43 0-1.2.42-2.18 1.13-2.95-.11-.28-.49-1.4.11-2.91 0 0 .92-.3 3.02 1.12a10.5 10.5 0 0 1 5.5 0c2.1-1.42 3.02-1.12 3.02-1.12.6 1.51.22 2.63.11 2.91.7.77 1.13 1.75 1.13 2.95 0 4.22-2.57 5.15-5.01 5.42.4.35.75 1.02.75 2.05v3c0 .29.2.64.76.52A11 11 0 0 0 12 1" />
  </svg>
);
type Health = {
  sdk: boolean;
  images: string[];
  ram: number;
  disk: number;
  acceleration: string;
  os: string;
  active: string;
};
export default function Home() {
  const [labs, setLabs] = useState<Lab[]>([]),
    [challenges, setChallenges] = useState<PublicChallenge[]>([]),
    [profile, setProfile] = useState("Guest"),
    [data, setData] = useState<Data>(fresh),
    [page, P] = useState("Home"),
    [id, I] = useState("LAB-001"),
    [query, Q] = useState(""),
    [filter, F] = useState(""),
    [menu, M] = useState(false),
    [local, A] = useState(false),
    [ready, R] = useState(false),
    [light, T] = useState(false),
    [health, H] = useState<Health>(),
    [msg, S] = useState(""),
    [busy, W] = useState(false),
    [online, O] = useState(true);
  const sync = useClassroom(profile, data.attempts);
  const [today] = useState(Date.now);
  const queue = useRef(Promise.resolve());
  const fail = (e: unknown) => S(String(e));
  useEffect(() => {
    let socket: WebSocket,
      closed = false;
    const connect = () => {
      if (!session() || closed) return;
      socket = new WebSocket("ws://127.0.0.1:8765/status", session()!);
      socket.onmessage = (e) => R(JSON.parse(e.data));
      socket.onclose = () => {
        R(false);
        setTimeout(connect, 6000);
      };
    };
    const status = () => O(navigator.onLine);
    async function start() {
      if (
        location.hash.startsWith("#session=") &&
        location.origin === "http://127.0.0.1:8765"
      ) {
        sessionStorage.setItem("session", location.hash.slice(9));
        history.replaceState(null, "", location.pathname);
      }
      const p = localStorage.getItem("learner") || "Guest";
      const [list, ctfList, record] = await Promise.all([
        fetch(base + "/labs.json").then((r) => r.json()),
        fetch(base + "/challenges.json")
          .then((r) => (r.ok ? r.json() : []))
          .catch(() => []),
        store(p),
      ]);
      if (closed) return;
      status();
      setLabs(list);
      setChallenges(ctfList);
      setProfile(p);
      setData(record);
      A(!!session());
      T(localStorage.theme === "light");
      if (session()) {
        P("Dashboard");
        connect();
      }
    }
    start().catch(fail);
    window.addEventListener("online", status);
    window.addEventListener("offline", status);
    return () => {
      closed = true;
      socket?.close();
      window.removeEventListener("online", status);
      window.removeEventListener("offline", status);
    };
  }, []);
  if (!labs.length)
    return (
      <main className="wrapMain" role="status">
        {msg || "Loading DroidLab…"}
      </main>
    );
  const modules = Array.from(new Set(labs.map((l) => l.module))),
    l = labs.find((x) => x.id === id)!,
    draft = data.drafts[id] || empty();
  const attempts = data.attempts,
    points = (x: Lab) => best(attempts, x.id),
    passed = (x: Lab) => points(x) >= x.pass,
    done = labs.filter(passed),
    xp = labs.reduce((a, x) => a + points(x), 0);
  const path = data.path || modules[0],
    group = (m: string) => labs.filter((x) => x.module === m),
    next =
      labs.find((x) => x.module === path && !passed(x)) ||
      labs.find((x) => !passed(x)) ||
      l;
  const days = new Set(
    attempts.filter((a) => a.score === 100).map((a) => a.date.slice(0, 10)),
  );
  let streak = 0;
  while (
    days.has(new Date(today - 86400000 * streak).toISOString().slice(0, 10))
  )
    streak++;
  function persist(p: Partial<Data>, toast = false) {
    const v = { ...data, ...p };
    setData(v);
    queue.current = queue.current
      .then(async () => {
        await store(profile, v);
        if (toast) S("Progress saved locally.");
      })
      .catch(fail);
  }
  function submit(a: Attempt) {
    const records = [...attempts, a],
      issued = { ...data.issued };
    for (const m of [l.module, "Academy"])
      if (
        !issued[m] &&
        (m === "Academy" ? labs : group(m)).every(
          (x) => best(records, x.id) >= x.pass,
        )
      )
        issued[m] = { uid: crypto.randomUUID(), date: a.date };
    persist({ attempts: records, issued });
    return Math.max(0, a.score - points(l));
  }
  function go(p: string, f = "") {
    P(p);
    M(false);
    Q("");
    F(f);
    S("");
    window.scrollTo(0, 0);
    if (p === "Device manager" && local) device("health");
  }
  function open(x: Lab) {
    I(x.id);
    persist({ active: x.id });
    go("Workspace");
  }
  async function device(a: string) {
    if (
      ["restore", "snapshot"].includes(a) &&
      !confirm(
        "This will replace the current " +
          (a === "restore" ? "training AVD state" : "snapshot") +
          ". Continue?",
      )
    )
      return;
    W(true);
    S("");
    try {
      if (a !== "health") await api(a, profile);
      H(await api("health", profile));
    } catch (e) {
      fail(e);
    } finally {
      W(false);
    }
  }
  async function change(p: string) {
    sync.connect();
    await queue.current;
    const loaded = await store(p);
    localStorage.setItem("learner", p);
    setProfile(p);
    setData(loaded);
    go("Dashboard");
  }
  function github() {
    if (repo) window.open(repo, "_blank", "noopener");
    else go("Community");
  }
  const featured = [
    labs[0],
    labs.find((x) => x.id === "LAB-027")!,
    labs.find((x) => x.id === "LAB-058")!,
  ];
  const cards = (list: Lab[]) => (
    <div className="cards">
      {list.map((x) => {
        const i = modules.indexOf(x.module),
          Icon =
            x === labs[0]
              ? Calculator
              : [
                  BookOpen,
                  ShieldCheck,
                  LockKeyhole,
                  UserRound,
                  Layers,
                  Terminal,
                  ScanSearch,
                ][i % 7];
        return (
          <button
            className={
              "labcard c" +
              (x === labs[0] ? 0 : i === 2 ? 1 : i === 6 ? 2 : i % 3)
            }
            key={x.id}
            onClick={() => open(x)}
          >
            <div className="row">
              <span className="icon">
                <Icon />
              </span>
              <small>{x.id}</small>
              {passed(x) ? (
                <CheckCircle className="green ml-auto" />
              ) : (
                <ArrowUpRight className="ml-auto" size={19} />
              )}
            </div>
            <h3>{x.title}</h3>
            <p>{x.module}</p>
            <div className="row meta">
              {x.level}
              <Clock3 size={14} />
              {x.minutes} min ·{" "}
              {x.check === "permissions" ? "Android / Sim" : "Simulation"}
            </div>
          </button>
        );
      })}
    </div>
  );
  const paths = (
    <div className="cards">
      {modules.map((m, i) => (
        <div className="box" key={m}>
          <small>MODULE {String(i + 1).padStart(2, "0")}</small>
          <h3>{m}</h3>
          <progress
            aria-label={m}
            max={group(m).length}
            value={group(m).filter(passed).length}
          />
          <p>
            {group(m).filter(passed).length} / {group(m).length} completed
          </p>
          <button
            onClick={() => {
              persist({ path: m });
              go("Labs", m);
            }}
          >
            Follow path <ArrowRight size={16} />
          </button>
          <button onClick={() => download(m + ".json", group(m))}>
            Download <Download size={15} />
          </button>
        </div>
      ))}
    </div>
  );
  const guide = (
    <div className="box guide">
      <small>INSTALLATION GUIDE</small>
      <h2>Run your own Android lab</h2>
      <p>
        For browser simulations, just select a lab. For device practice, get the
        source and install Node 22+, Python 3.12, Java 17+, Android SDK platform
        36, emulator, command-line tools and a compatible API 30+ image through
        Android Studio. Enable hardware virtualization.
      </p>
      <pre>
        {repo
          ? "git clone " + repo + ".git\ncd " + repo.split("/").pop() + "\n"
          : "# From the DroidLab project directory\n"}
        ./setup.sh{"\n"}./start.sh
      </pre>
      <p>
        Windows PowerShell · use .\setup.ps1 then .\start.ps1. Keep the private
        launch link on this machine.
      </p>
      <B onClick={() => go("Device manager")}>
        Check compatibility <MonitorSmartphone size={18} />
      </B>
      <h3>Frequently asked questions</h3>
      {[
        "Do I need an account?|No. Guest mode saves progress in this browser or local installation. Export a backup before clearing browser data.",
        "Is the emulator required?|Only for Android practice. Simulations are labeled and never verify device state.",
        "Why is Android disconnected?|Use the local launch link. Check SDK Manager, virtualization, free disk space and port 5680. Start the device and choose Prepare lab.",
        "Can I work offline?|After setup, the local export, cases and installed Android components run without the institution server.",
      ].map((s) => (
        <details key={s}>
          <summary>{s.split("|")[0]}</summary>
          {s.split("|")[1]}
        </details>
      ))}
      <button onClick={() => download("DroidLab.json", labs)}>
        Download all lessons <Download size={16} />
      </button>
    </div>
  );
  const community = (
    <div className="box guide">
      <h2>Build a lab with us</h2>
      <p>
        Copy a declarative lesson into labs/, use a unique ID and synthetic
        fixture, then run the validator. Submit your explanation, references and
        tests for review. Code is Apache-2.0. Lessons are CC BY 4.0.
      </p>
      <pre>python scripts/validate.py</pre>
      {repo ? (
        <B onClick={github}>
          <Github />
          View on GitHub
        </B>
      ) : (
        <p>
          GitHub repository URL hasn’t been configured for this build. See
          CONTRIBUTING.md in the source.
        </p>
      )}
    </div>
  );
  const activity = (
    <div className="box">
      <h3>Attempt history</h3>
      {!attempts.length && <p>Submit a lab to see evidence here.</p>}
      {attempts
        .slice()
        .reverse()
        .map((a) => (
          <details key={a.uid}>
            <summary>
              {a.lab} · {a.score}% · {a.mode} ·{" "}
              {new Date(a.date).toLocaleDateString()}
            </summary>
            <pre>{JSON.stringify(a.checks)}</pre>
            {labs.find((x) => x.id === a.lab)?.evidence}
          </details>
        ))}
    </div>
  );
  const header = (
    <header>
      <div className="bar">
        <button className="logo" onClick={() => go("Home")}>
          <span>
            <GraduationCap size={28} />
          </span>
          Droid<span>Lab</span>
        </button>
        <nav>
          {[
            "Learn",
            "Labs",
            "CTF Arena",
            "Learning Paths",
            "Playground",
            "Documentation",
            "Community",
          ].map((s, i) => (
            <button
              key={s}
              onClick={() =>
                i === 4
                  ? open(labs[0])
                  : go(
                      [
                        "Dashboard",
                        "Labs",
                        "CTF Arena",
                        "Learning paths",
                        "",
                        "Documentation",
                        "Community",
                      ][i],
                    )
              }
            >
              {s}
            </button>
          ))}
        </nav>
        <div className="row ml-auto">
          <button
            aria-label="Toggle theme"
            onClick={() => {
              localStorage.theme = light ? "dark" : "light";
              T(!light);
            }}
          >
            {light ? <Moon size={19} /> : <Sun size={19} />}
          </button>
          <B className="git" variant="outline" onClick={github}>
            <Github />
            GitHub <ArrowUpRight size={14} />
          </B>
          <button aria-label="Menu" onClick={() => M(!menu)}>
            <Menu size={21} />
          </button>
        </div>
      </div>
      {menu && (
        <div className="menu">
          {nav.map((n) => (
            <button key={n} onClick={() => go(n)}>
              {n}
            </button>
          ))}
        </div>
      )}
    </header>
  );
  return (
    <div className={light ? "theme light" : "theme"}>
      {header}
      {msg && (
        <button className="notice" role="status" onClick={() => S("")}>
          {msg} ×
        </button>
      )}
      {page === "Home" ? (
        <main>
          <div className="heroBg">
            <div className="hero wrapMain">
              <div className="intro">
                <div className="kicker">
                  <i /> FREE & OPEN SOURCE
                </div>
                <h1>
                  Learn Android
                  <br />
                  Security <em>by Doing.</em>
                </h1>
                <p>
                  A free, open-source Android security academy with interactive
                  lessons, hands-on laboratories and your own virtual Android
                  device.
                </p>
                <div className="row wrap actions">
                  <B onClick={() => open(labs[0])}>
                    Start Learning <ArrowRight size={18} />
                  </B>
                  <B variant="outline" onClick={() => go("Documentation")}>
                    <Download size={17} /> Install DroidLab
                  </B>
                  <button onClick={github}>
                    <Github /> View on GitHub
                  </button>
                </div>
                <div className="row fine wrap">
                  <span>
                    <Layers />
                    {modules.length} modules
                  </span>
                  <span>
                    <BookOpen />
                    {labs.length} labs
                  </span>
                  <span>
                    <WifiOff />
                    Offline ready locally
                  </span>
                </div>
              </div>
              <Demo
                d={data.drafts["LAB-001"] || empty()}
                edit={(v) =>
                  persist({
                    drafts: {
                      ...data.drafts,
                      "LAB-001": {
                        ...(data.drafts["LAB-001"] || empty()),
                        ...v,
                      },
                    },
                  })
                }
                open={() => open(labs[0])}
              />
            </div>
          </div>
          <div className="wrapMain sections">
            <div className="row justify-between">
              <h2>Featured laboratories</h2>
              <button onClick={() => go("Labs")}>
                Explore all labs <ArrowRight size={17} />
              </button>
            </div>
            {cards(featured)}
            <h2>How it works</h2>
            <div className="cards">
              {[
                "01 · Choose a learning path",
                "02 · Practice in a simulation or AVD",
                "03 · Check evidence and earn XP",
              ].map((s) => (
                <div className="box" key={s}>
                  {s}
                </div>
              ))}
            </div>
            <h2>Learning paths</h2>
            {paths}
            {guide}
            {community}
            <p>
              DroidLab contributors · Apache-2.0 software · CC BY 4.0 lessons
            </p>
            <a href={base + "/notices.txt"}>
              Attributions and third-party notices
            </a>
          </div>
        </main>
      ) : page === "Workspace" ? (
        <Workspace
          key={id}
          material={sync.summary?.assignments
            .find((row) => row[0] === id)
            ?.slice(1)
            .join(" · ")}
          {...{ l, d: draft, profile, local, ready, submit }}
          edit={(v) =>
            persist({ drafts: { ...data.drafts, [id]: { ...draft, ...v } } })
          }
          end={() => go("Dashboard")}
          save={() => persist({}, true)}
        />
      ) : (
        <main className="shell">
          <aside>
            {nav.map((n) => (
              <button
                className={page === n ? "selected" : ""}
                key={n}
                onClick={() => go(n)}
              >
                {n}
                <ChevronRight size={14} />
              </button>
            ))}
          </aside>
          <div className="content">
            <small>
              {local ? "LOCAL ACADEMY" : "BROWSER ACADEMY"} / {profile}
            </small>
            <h2>{page}</h2>
            {page === "Dashboard" && (
              <>
                <div className="cards">
                  {[
                    ranks[Math.min(4, Math.floor(xp / 2400))],
                    xp + " XP",
                    done.length + " / " + labs.length + " complete",
                  ].map((v) => (
                    <div className="box" key={v}>
                      {v}
                    </div>
                  ))}
                </div>
                <p>
                  {online ? "Network available" : "Offline"} ·{" "}
                  {local ? "SQLite" : "IndexedDB"} ·{" "}
                  {ready ? "Android online" : "Android disconnected"} ·{" "}
                  {sync.status}
                </p>
                <div className="box">
                  <small>ACTIVE PATH / {path}</small>
                  <h3>Up next · {next.title}</h3>
                  <p>{next.scene}</p>
                  <div className="row wrap">
                    <B onClick={() => open(next)}>
                      Start lab <ArrowRight size={16} />
                    </B>
                    {data.active && (
                      <B
                        variant="outline"
                        onClick={() =>
                          open(labs.find((x) => x.id === data.active) || next)
                        }
                      >
                        Resume {data.active}
                      </B>
                    )}
                  </div>
                </div>
                <p>
                  {Object.keys(data.issued).length} badges · {streak} day streak
                </p>
                {activity}
                {paths}
              </>
            )}
            {page === "Learning paths" && paths}
            {["Labs", "Assessments", "Capstone projects"].includes(page) && (
              <>
                <div className="row wrap">
                  <input
                    placeholder="Search laboratories"
                    aria-label="Search laboratories"
                    value={query}
                    onChange={(e) => Q(e.target.value)}
                  />
                  <select
                    aria-label="Module"
                    value={filter}
                    onChange={(e) => F(e.target.value)}
                  >
                    <option value="">All modules</option>
                    {modules.map((m) => (
                      <option key={m}>{m}</option>
                    ))}
                  </select>
                </div>
                <p>
                  Browser simulations available offline with local installation.
                  LAB-001 also supports genuine Android verification. Capstone
                  scenarios are practice for reviewed projects.
                </p>
                {cards(
                  labs.filter(
                    (x) =>
                      (page !== "Capstone projects" || x.module === page) &&
                      (!filter || filter === x.module) &&
                      [x.id, x.title, x.app, x.module]
                        .join(" ")
                        .toLowerCase()
                        .includes(query.toLowerCase()),
                  ),
                )}
              </>
            )}
            {page === "CTF Arena" && (
              <CtfPlatform
                challenges={challenges}
                onOpenLab={(lid) => {
                  const found = labs.find((x) => x.id === lid);
                  if (found) open(found);
                }}
              />
            )}
            {page === "Device manager" &&
              (!local ? (
                <>
                  <p>
                    Browser mode cannot inspect the SDK. Open DroidLab from the
                    local launcher to run diagnostics.
                  </p>
                  <button onClick={() => go("Documentation")}>
                    Installation instructions →
                  </button>
                </>
              ) : (
                <div className="box">
                  <h3>
                    {ready ? "Connected" : "Disconnected"} · DroidLab_Studio
                  </h3>
                  {health && (
                    <>
                      <p>
                        {health.os} · {health.ram} GB RAM · {health.disk} GB
                        free
                      </p>
                      <p>
                        {health.sdk
                          ? "SDK tools detected"
                          : "Install missing SDK tools"}{" "}
                        · {health.acceleration}
                      </p>
                      <pre>
                        {health.images.join("\n") ||
                          "Install a compatible Android image"}
                      </pre>
                      <p>Prepared · {health.active || "None"}</p>
                    </>
                  )}
                  <div className="row wrap">
                    {[
                      "health",
                      "start",
                      "enhanced",
                      "stop",
                      "snapshot",
                      "restore",
                    ].map((a, i) => (
                      <B
                        key={a}
                        variant="outline"
                        disabled={busy}
                        onClick={() => device(a)}
                      >
                        {
                          [
                            "Check system",
                            "Start · 3 GB",
                            "Start · 4 GB",
                            "Stop",
                            "Save snapshot",
                            "Restore snapshot",
                          ][i]
                        }
                      </B>
                    ))}
                  </div>
                  <p>
                    {busy
                      ? "Contacting emulator…"
                      : "Reprepare the lab after snapshot operations."}
                  </p>
                </div>
              ))}
            {page === "Training apps" && (
              <div className="cards">
                {Array.from(new Set(labs.map((x) => x.app))).map((a) => (
                  <button
                    className="box"
                    key={a}
                    onClick={() => {
                      go("Labs");
                      Q(a);
                    }}
                  >
                    {a} · {a === "CalcPlus" ? "Calculator" : "Case simulator"}
                  </button>
                ))}
              </div>
            )}
            {page === "Progress" && (
              <>
                {activity}
                {paths}
              </>
            )}
            {page === "Achievements" && (
              <>
                <h3>
                  {streak} day streak · {done.length} milestones
                </h3>
                <p>
                  Complete a module for its badge. XP uses your best submission
                  in each lab.
                </p>
                {Object.entries(data.issued).map(([m, c]) => (
                  <p key={m}>
                    🏅 {m} · {c.date.slice(0, 10)}
                  </p>
                ))}
                {paths}
              </>
            )}
            {page === "Certificates" && (
              <>
                <p>
                  Complete all cases in a module to issue a local course
                  completion record. Includes simulations. Self-reported,
                  unsuitable for supervised exams.
                </p>
                {Object.entries(data.issued).map(([m, c]) => (
                  <article key={m} className="box">
                    <small>DROIDLAB · COURSE COMPLETION</small>
                    <h2>{profile}</h2>
                    <h3>{m}</h3>
                    <p>
                      {c.date.slice(0, 10)} · {c.uid}
                    </p>
                    <p>
                      Local completion including simulations · verify against
                      this profile’s records.
                    </p>
                    <button
                      onClick={() =>
                        download("completion.json", {
                          profile,
                          module: m,
                          ...c,
                          scope:
                            "Local course completion including simulations",
                        })
                      }
                    >
                      Download
                    </button>
                    <button onClick={() => window.print()}>Print / PDF</button>
                  </article>
                ))}
                <input
                  aria-label="Certificate identifier"
                  placeholder="Verify local ID"
                  value={query}
                  onChange={(e) => Q(e.target.value)}
                />
                {query &&
                  (Object.values(data.issued).some((c) => c.uid === query)
                    ? " Found locally"
                    : " Unknown ID")}
              </>
            )}
            {page === "Profile" && <Classroom {...{ sync, profile, data }} />}
            {page === "Profile" && (
              <div className="box">
                <h3>{profile}</h3>
                <p>
                  Choose a local alias. Profiles share this computer and are not
                  password protected.
                </p>
                <form
                  onSubmit={(e) => {
                    e.preventDefault();
                    change(
                      String(
                        new FormData(e.currentTarget).get("alias"),
                      ).trim() || "Guest",
                    ).catch(fail);
                  }}
                >
                  <input
                    name="alias"
                    pattern="[A-Za-z0-9 _\-]{1,40}"
                    maxLength={40}
                    placeholder="Local alias"
                    aria-label="Local alias"
                  />
                  <B>Open or create</B>
                </form>
                <button onClick={() => change("Guest")}>Guest mode</button>
                <button onClick={() => download("DroidLab-backup.json", data)}>
                  Back up progress
                </button>
                <p>
                  Import a backup to merge attempts as self-reported results.
                  Existing drafts take priority.
                </p>
                <input
                  aria-label="Import backup"
                  type="file"
                  accept=".json"
                  onChange={async (e) => {
                    try {
                      const file = e.target.files?.[0];
                      if (!file) return;
                      if (file.size > 5000000) throw Error();
                      const v: Data = JSON.parse(await file.text()),
                        seen = new Set(attempts.map((a) => a.uid));
                      if (
                        typeof v.path !== "string" ||
                        !Array.isArray(v.attempts)
                      )
                        throw Error();
                      const added = v.attempts
                        .map((a) => {
                          const x = labs.find((y) => y.id === a.lab);
                          if (
                            !x ||
                            typeof a.uid !== "string" ||
                            !/^[a-f0-9-]{36}$/i.test(a.uid) ||
                            !Array.isArray(a.checks) ||
                            a.checks.length !== x.weights.length ||
                            a.checks.some((c) => typeof c !== "boolean") ||
                            score(x, a.checks) !== a.score
                          )
                            throw Error();
                          return {
                            ...a,
                            mode: "Imported",
                            date: new Date(a.date).toISOString(),
                          };
                        })
                        .filter((a) => !seen.has(a.uid) && seen.add(a.uid));
                      const drafts: Data["drafts"] = {};
                      for (const [k, vv] of Object.entries(v.drafts)) {
                        if (
                          !labs.some((x) => x.id === k) ||
                          Object.entries(empty()).some(
                            ([a, b]) =>
                              typeof vv[a as keyof typeof vv] !== typeof b,
                          ) ||
                          !Array.isArray(vv.ticks) ||
                          !Array.isArray(vv.grants) ||
                          vv.grants.length !== 4 ||
                          vv.grants.some((x) => typeof x !== "boolean")
                        )
                          throw Error();
                        drafts[k] = vv;
                      }
                      const merged = [...attempts, ...added].sort((a, b) =>
                        a.date.localeCompare(b.date),
                      );
                      const issued = { ...data.issued };
                      for (const name of [...modules, "Academy"]) {
                        if (
                          issued[name] ||
                          !(name === "Academy" ? labs : group(name)).every(
                            (x) => best(merged, x.id) >= x.pass,
                          )
                        )
                          continue;
                        const c = v.issued?.[name];
                        issued[name] =
                          c &&
                          typeof c.uid === "string" &&
                          /^[0-9a-f-]{36}$/i.test(c.uid)
                            ? {
                                uid: c.uid,
                                date: new Date(c.date).toISOString(),
                              }
                            : {
                                uid: crypto.randomUUID(),
                                date: new Date().toISOString(),
                              };
                      }
                      persist(
                        {
                          issued,
                          active:
                            data.active ||
                            labs.find((x) => x.id === v.active)?.id ||
                            "",
                          attempts: merged,
                          drafts: { ...drafts, ...data.drafts },
                          path: data.path || v.path,
                        },
                        true,
                      );
                    } catch {
                      S("Invalid backup");
                    }
                  }}
                />
                <button
                  className="danger"
                  onClick={async () => {
                    if (
                      confirm(
                        "Delete all local learning records for " +
                          profile +
                          "?",
                      )
                    ) {
                      await queue.current;
                      sync.connect();
                      await store(profile, null);
                      localStorage.removeItem("learner");
                      setProfile("Guest");
                      setData(await store("Guest"));
                      S("Profile cleared.");
                    }
                  }}
                >
                  Delete profile data
                </button>
              </div>
            )}
            {page === "Documentation" && guide}
            {page === "Community" && community}
          </div>
        </main>
      )}
    </div>
  );
}
