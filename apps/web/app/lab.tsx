/* eslint-disable @next/next/no-img-element -- local emulator blob frames must bypass image optimization */
import { useEffect, useState, useRef } from "react";
import {
  PanelLeft,
  ChevronLeft,
  ChevronRight,
  Maximize,
  Lightbulb,
  RotateCcw,
  CheckCircle2,
} from "lucide-react";
import { Button as B } from "./button";
import {
  api,
  Attempt,
  Draft,
  Lab,
  download,
  empty,
  grade,
  score,
} from "./store";
import { Simulator, labels } from "./sim";
type Props = {
  l: Lab;
  d: Draft;
  edit: (p: Partial<Draft>) => void;
  profile: string;
  local: boolean;
  ready: boolean;
  end: () => void;
  submit: (a: Attempt) => number;
  material?: string;
  save: () => void;
};
export function Workspace({
  l,
  d,
  edit,
  profile,
  local,
  ready,
  end,
  submit,
  material,
  save,
}: Props) {
  const [native, mode] = useState(false),
    [hide, collapse] = useState(false),
    [busy, setBusy] = useState(""),
    [msg, tell] = useState(""),
    [checks, result] = useState<boolean[]>([]),
    [view, show] = useState(false),
    [frame, setFrame] = useState("");
  const display = useRef<HTMLDivElement>(null);
  const [left, L] = useState(29),
    [right, R] = useState(26);
  const calc = l.check === "permissions";
  useEffect(() => {
    if (!native || !view || !ready) return;
    let stopped = false,
      url = "",
      timer: ReturnType<typeof setTimeout>;
    async function refresh() {
      try {
        const blob = await api("frame", profile, l.id);
        if (stopped) return;
        URL.revokeObjectURL(url);
        url = URL.createObjectURL(blob);
        setFrame(url);
        timer = setTimeout(refresh, 550);
      } catch {
        if (!stopped)
          tell(
            "Display unavailable. Use the native window or prepare the lab.",
          );
      }
    }
    refresh();
    return () => {
      stopped = true;
      clearTimeout(timer);
      URL.revokeObjectURL(url);
    };
  }, [native, view, ready, profile, l.id]);
  function update(v: Partial<Draft>) {
    edit(v);
    result([]);
    tell("");
  }
  async function action(name: string, args = {}) {
    setBusy(name);
    tell("");
    try {
      if (name === "reset") {
        if (native) await api("prepare", profile, l.id);
        update(empty());
        tell("Initial state restored. Best score retained.");
        return;
      }
      if (name === "check" || name === "submit") {
        const res = native ? await api(name, profile, l.id) : null;
        const c = res?.checks || grade(l, d);
        result(c);
        if (name === "submit") {
          const a = res
            ? res.attempts.at(-1)
            : {
                lab: l.id,
                date: new Date().toISOString(),
                uid: crypto.randomUUID(),
                checks: c,
                score: score(l, c),
                mode: "Browser simulation",
              };
          const gained = submit(a);
          tell(
            (a.score >= l.pass ? "Complete" : "Partial attempt saved") +
              " · +" +
              gained +
              " XP · Best score counts once.",
          );
        }
        return;
      }
      const r = await api(name, profile, l.id, args);
      if (name === "frame") download("DroidLab.png", r);
      if (name === "prepare") {
        result([]);
        show(true);
        tell("Ready. Initial state prepared.");
      }
    } catch (e) {
      tell(String(e));
    } finally {
      setBusy("");
    }
  }
  const hint = () => edit({ hint: Math.min(d.hint + 1, l.hints.length) });
  const resize = (side: boolean) => (
    <div
      role="separator"
      aria-label={side ? "Instructions width" : "Assessment width"}
      aria-orientation="vertical"
      aria-valuenow={side ? left : right}
      tabIndex={0}
      className="divider"
      onPointerDown={(e) => e.currentTarget.setPointerCapture(e.pointerId)}
      onPointerMove={(e) => {
        if (e.currentTarget.hasPointerCapture(e.pointerId))
          (side ? L : R)(
            Math.max(
              19,
              Math.min(
                36,
                (100 * (side ? e.clientX : innerWidth - e.clientX)) /
                  innerWidth,
              ),
            ),
          );
      }}
      onKeyDown={(e) => {
        if (e.key.startsWith("Arrow"))
          (side ? L : R)(
            Math.min(
              36,
              Math.max(
                19,
                (side ? left : right) +
                  ((e.key === "ArrowRight") === side ? 1 : -1),
              ),
            ),
          );
      }}
    />
  );
  return (
    <main className="workspace">
      <div className="row wrap">
        <button
          aria-label="Toggle instructions"
          onClick={() => collapse(!hide)}
        >
          <PanelLeft />
        </button>
        <small>{l.id}</small>
        <h2>{l.title}</h2>
        <span className="muted">
          {l.level} · {l.minutes} min
        </span>
      </div>
      <div
        className="panels"
        style={{
          gridTemplateColumns:
            (hide ? "" : left + "% 10px ") + "1fr 10px " + right + "%",
        }}
      >
        {!hide && (
          <>
            <section className="box">
              <small>MISSION</small>
              <h3>{l.objective}</h3>
              <p>{l.scene}</p>
              {material && <blockquote>Instructor · {material}</blockquote>}
              <p>Prerequisites · {l.requires.join(", ") || "None"}</p>
              {l.tasks.map((t, i) => (
                <label
                  key={t}
                  className={"task " + (d.step === i ? "current" : "")}
                >
                  <input
                    type="checkbox"
                    checked={d.ticks.includes(i)}
                    onChange={() =>
                      edit({
                        step: i,
                        ticks: d.ticks.includes(i)
                          ? d.ticks.filter((x) => x !== i)
                          : [...d.ticks, i],
                      })
                    }
                  />
                  {i + 1}. {t}
                </label>
              ))}
              <p>Checklist for your notes only.</p>
              {l.hints.slice(0, d.hint).map((h) => (
                <blockquote key={h}>{h}</blockquote>
              ))}
              <details>
                <summary>Theory & glossary</summary>
                {l.theory}
                <p>
                  Grant — access given to an app. Sandbox — an isolated
                  application environment. MASVS — Mobile Application Security
                  Verification Standard.
                </p>
              </details>
              <details>
                <summary>References · MASVS-{l.standard}</summary>
                {l.refs.map((r, i) => (
                  <a key={r} target="_blank" rel="noreferrer" href={r}>
                    {i ? "OWASP MASVS" : "Android Developers"} ↗{" "}
                  </a>
                ))}
              </details>
            </section>
            {resize(true)}
          </>
        )}
        <section className="box device" ref={display}>
          <div className="row wrap justify-between">
            <div className="row wrap">
              <button
                className={!native ? "selected" : ""}
                onClick={() => {
                  mode(false);
                  result([]);
                  tell("");
                }}
              >
                Simulation
              </button>
              <button
                disabled={!local}
                title={!local ? "Install DroidLab for Android practice" : ""}
                className={native ? "selected" : ""}
                onClick={() => {
                  mode(true);
                  result([]);
                  tell("");
                }}
              >
                Android{" "}
                {local
                  ? ready
                    ? "• Online"
                    : "• Offline"
                  : "• Install required"}
              </button>
            </div>
            <button
              aria-label="Fullscreen"
              onClick={() =>
                document.fullscreenElement
                  ? document.exitFullscreen()
                  : display.current?.requestFullscreen()
              }
            >
              <Maximize size={18} />
            </button>
          </div>
          {!native ? (
            <Simulator l={l} d={d} edit={update} />
          ) : (
            <>
              <p>
                {calc
                  ? "Real Android · local device evidence"
                  : "Simulated case running on Android"}{" "}
                · Native window available on normal startup
              </p>
              <div className="row wrap">
                {["prepare", "launch", "settings", "frame"].map((x, i) => (
                  <B
                    key={x}
                    disabled={!!busy}
                    variant={i ? "outline" : "default"}
                    onClick={() => action(x)}
                  >
                    {
                      ["Prepare lab", "Open app", "App settings", "Screenshot"][
                        i
                      ]
                    }
                  </B>
                ))}
                <button onClick={() => show(!view)}>
                  {view ? "Hide display" : "Show display"}
                </button>
              </div>
              {view && ready && frame && (
                <button
                  aria-label="Android touchscreen"
                  className="touch"
                  onClick={(e) => {
                    const r = e.currentTarget.getBoundingClientRect();
                    action("tap", {
                      x: (e.clientX - r.left) / r.width,
                      y: (e.clientY - r.top) / r.height,
                    });
                  }}
                  onKeyDown={(e) => {
                    if (/^[0-9+=]$/.test(e.key)) action("key", { key: e.key });
                  }}
                >
                  <img src={frame} alt="Live training emulator" />
                </button>
              )}
              <div className="row wrap">
                {["home", "back", "recent", "rotate"].map((key) => (
                  <button key={key} onClick={() => action("key", { key })}>
                    {key}
                  </button>
                ))}
              </div>
            </>
          )}
        </section>
        {resize(false)}
        <section className="box">
          <small>ASSESSMENT</small>
          <h3>{checks.length ? score(l, checks) + "%" : "Awaiting check"}</h3>
          <progress
            aria-label="Assessment score"
            max="100"
            value={score(l, checks)}
          />
          <p>{l.evidence}</p>
          {(calc ? labels : ["Fixture", "Case decision"]).map((v, i) => (
            <div className="row criteria" key={v}>
              <CheckCircle2
                aria-label={checks[i] ? "Passed" : "Pending"}
                className={checks[i] ? "green" : "muted"}
                size={16}
              />
              {v}
              <span>{l.weights[i]} XP</span>
            </div>
          ))}
          {checks.length > 0 && (
            <blockquote>
              {checks.every(Boolean)
                ? l.theory
                : calc
                  ? checks.slice(0, 4).every(Boolean)
                    ? "Complete a calculation now."
                    : "Deny each remaining grant, then calculate."
                  : "Review the evidence and try another response. " +
                    l.hints[0]}
            </blockquote>
          )}
          {checks.length > 0 && (
            <details>
              <summary>Evidence record</summary>
              <pre>
                {JSON.stringify(
                  {
                    source: native ? "Local Android" : "Browser simulation",
                    app: l.app,
                    checks: Object.fromEntries(
                      (calc ? labels : ["Fixture", "Response"]).map((v, i) => [
                        v,
                        checks[i],
                      ]),
                    ),
                  },
                  null,
                  2,
                )}
              </pre>
            </details>
          )}
          <div role="status">{busy ? busy + "…" : msg}</div>
          <B
            variant="outline"
            className="w-full mt-4"
            disabled={!!busy}
            onClick={() => action("check")}
          >
            Check answer
          </B>
          <B
            className="w-full mt-2"
            disabled={!!busy}
            onClick={() => action("submit")}
          >
            Submit experiment
          </B>
          <details open={l.module === "Capstone projects"}>
            <summary>Report & review rubric</summary>
            {l.rubric.map((r) => (
              <p key={r}>{r}</p>
            ))}
            <textarea
              aria-label="Report"
              placeholder="Synthetic evidence only"
              value={d.report}
              onChange={(e) => edit({ report: e.target.value })}
            />
            <button
              onClick={() =>
                download(l.id + ".json", { lab: l.id, report: d.report })
              }
            >
              Export for review
            </button>
            <p>Written work requires separate instructor review.</p>
          </details>
        </section>
      </div>
      <div className="row wrap justify-between">
        <button disabled={!d.step} onClick={() => edit({ step: d.step - 1 })}>
          <ChevronLeft />
          Previous task
        </button>
        <button
          disabled={d.step === l.tasks.length - 1}
          onClick={() => edit({ step: d.step + 1 })}
        >
          Next task
          <ChevronRight />
        </button>
        <button onClick={save}>Save progress</button>
        <button onClick={hint} disabled={d.hint === l.hints.length}>
          <Lightbulb size={18} />
          Hint {d.hint}/{l.hints.length}
        </button>
        <button disabled={!!busy} onClick={() => action("reset")}>
          <RotateCcw size={17} />
          Reset experiment
        </button>
        <B variant="outline" onClick={end}>
          End session
        </B>
      </div>
    </main>
  );
}
