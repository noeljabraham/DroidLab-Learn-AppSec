import {
  Calculator,
  Camera,
  Mic,
  Contact,
  MapPin,
  ChevronLeft,
  Check,
  ShieldCheck,
} from "lucide-react";
import { Draft, Lab } from "./store";
export const labels = [
  "Camera",
  "Microphone",
  "Contacts",
  "Location",
  "Calculation",
];
export function Permissions({
  d,
  edit,
}: {
  d: Draft;
  edit: (v: Partial<Draft>) => void;
}) {
  return (
    <div className="permissions">
      {[Camera, Mic, Contact, MapPin].map((Icon, i) => (
        <button
          key={i}
          role="switch"
          aria-checked={d.grants[i]}
          onClick={() =>
            edit({
              grants: d.grants.map((x, j) => (i === j ? !x : x)),
              solved: false,
            })
          }
        >
          <Icon size={19} />
          {labels[i]}
          <i />
        </button>
      ))}
    </div>
  );
}
export function Demo({
  d,
  edit,
  open,
}: {
  d: Draft;
  edit: (v: Partial<Draft>) => void;
  open: () => void;
}) {
  const count = d.grants.filter((x) => !x).length;
  return (
    <div className="stage">
      <svg aria-hidden="true" viewBox="0 0 580 500" className="art">
        <defs>
          <linearGradient id="bot" x2=".6" y2="1">
            <stop stopColor="#b8ffed" />
            <stop offset=".45" stopColor="#48e8c1" />
            <stop offset="1" stopColor="#119b96" />
          </linearGradient>
          <pattern
            id="dots"
            width="22"
            height="22"
            patternUnits="userSpaceOnUse"
          >
            <circle cx="2" cy="2" r="1" fill="#65e9ed" opacity=".38" />
          </pattern>
        </defs>
        <path fill="url(#dots)" d="M0 0h580v500H0z" />
        {[175, 216, 257].map((r) => (
          <circle
            key={r}
            cx="294"
            cy="254"
            r={r}
            fill="none"
            stroke="#38d9da"
            opacity=".17"
          />
        ))}
        <g fill="none" stroke="#46e3da" opacity=".55">
          <path d="M8 213h44l36 36h85M554 335h-45l-32-32h-42M102 426l41-41h75" />
          {[
            [8, 213],
            [554, 335],
            [102, 426],
            [449, 99],
          ].map(([x, y]) => (
            <circle key={x} cx={x} cy={y} r="4" fill="#37e9dd" />
          ))}
        </g>
        <g transform="translate(36 96) rotate(-22 110 130)">
          <path
            d="M41 57L23 20M163 57l20-37"
            stroke="#80f8d8"
            strokeWidth="9"
            strokeLinecap="round"
          />
          <path
            d="M0 139A105 105 0 0 1 210 139Z M0 149h210v108a24 24 0 0 1-24 24H24a24 24 0 0 1-24-24Z"
            fill="url(#bot)"
          />
          <g fill="#092330">
            <circle cx="57" cy="97" r="10" />
            <circle cx="150" cy="97" r="10" />
          </g>
          <rect
            x="-42"
            y="144"
            rx="17"
            width="33"
            height="103"
            fill="url(#bot)"
          />
        </g>
      </svg>
      <div className="floatcard">
        <div className="row justify-between">
          <small>INTERACTIVE DEMO</small>
          <span className="simtag">Simulation</span>
        </div>
        <div className="row mt-5">
          <span className="icon">
            <Calculator />
          </span>
          <div>
            <b>CalcPlus</b>
            <p>App permissions</p>
          </div>
        </div>
        <Permissions d={d} edit={edit} />
        <button className="demoStatus" onClick={open}>
          <ShieldCheck size={18} />
          {count === 4
            ? "All denied · Test calculator"
            : 4 - count + " unnecessary permissions"}{" "}
          <span>→</span>
        </button>
      </div>
    </div>
  );
}
export function Simulator({
  l,
  d,
  edit,
}: {
  l: Lab;
  d: Draft;
  edit: (v: Partial<Draft>) => void;
}) {
  if (l.check === "permissions")
    return (
      <div className="screen">
        <h3>CalcPlus</h3>
        <div className="row wrap">
          {["App info", "Permissions", "Calculator"].map((s) => (
            <button
              className={s === d.section ? "selected" : ""}
              key={s}
              onClick={() => edit({ section: s })}
            >
              {s}
            </button>
          ))}
        </div>
        {d.section === "App info" ? (
          <button onClick={() => edit({ section: "Permissions" })}>
            Permissions · {d.grants.filter(Boolean).length} allowed →
          </button>
        ) : d.section === "Permissions" ? (
          <>
            <Permissions d={d} edit={edit} />
            <button onClick={() => edit({ section: "Calculator" })}>
              <ChevronLeft size={16} /> Return to calculator
            </button>
          </>
        ) : (
          <>
            <output>{d.calc || "0"}</output>
            <div className="keys">
              {"789÷456×123−C0=+".split("").map((k) => (
                <button
                  key={k}
                  onClick={() => {
                    if (k === "C") return edit({ calc: "" });
                    const m = d.calc.match(/^(\d{1,8})([+−×÷])(\d{1,8})$/);
                    if (k === "=") {
                      if (!m || (m[2] === "÷" && !Number(m[3])))
                        return edit({ calc: "Try again" });
                      const a = +m[1],
                        b = +m[3];
                      edit({
                        calc:
                          "= " +
                          (
                            {
                              "+": a + b,
                              "−": a - b,
                              "×": a * b,
                              "÷": a / b,
                            } as Record<string, number>
                          )[m[2]],
                        solved: !d.grants.some(Boolean),
                      });
                    } else {
                      const next = (/^[=T]/.test(d.calc) ? "" : d.calc) + k;
                      if (/^\d{1,8}([+−×÷]\d{0,8})?$/.test(next))
                        edit({ calc: next });
                    }
                  }}
                >
                  {k}
                </button>
              ))}
            </div>
          </>
        )}
      </div>
    );
  const config =
    l.module.includes("development") || l.module.includes("storage");
  return (
    <div className="screen">
      <small>
        {l.app} / {l.module}
      </small>
      <h3>
        {config
          ? "Configuration"
          : l.module.includes("forensics")
            ? "Evidence viewer"
            : "Decision simulator"}
      </h3>
      <blockquote>{l.scene}</blockquote>
      {l.fixture && (
        <label>
          {l.fixture.prompt}
          <select
            className="w-full"
            value={d.value ?? -1}
            onChange={(e) => edit({ value: Number(e.target.value) })}
          >
            <option value="-1">Select a value…</option>
            {l.fixture.options.map((o, i) => (
              <option key={i} value={i}>
                {o}
              </option>
            ))}
          </select>
        </label>
      )}
      {l.id === "LAB-057" && (
        <blockquote>
          🔒 ChatSpace ·{" "}
          {[
            "New message",
            "Case notes from Sam",
            "Message plus sender",
          ].includes(l.fixture?.options[d.value] || "")
            ? l.fixture?.options[d.value]
            : "No preview configured"}
        </blockquote>
      )}
      {l.id === "LAB-017" && (
        <blockquote>
          Privacy dashboard ·{" "}
          {l.fixture?.options[d.value] ||
            "13:45 Call audio • 13:50 End call • 14:10 Microphone"}
        </blockquote>
      )}
      {l.id === "LAB-034" && (
        <blockquote>
          PocketBank · Authentication cancelled ·{" "}
          {l.fixture?.options[d.value] || "Select transaction state"}
        </blockquote>
      )}
      <p>{l.question}</p>
      {l.choices.map((choice, i) => (
        <button
          key={i}
          aria-pressed={d.pick === i}
          className={d.pick === i ? "choice selected" : "choice"}
          onClick={() => edit({ pick: i })}
        >
          {d.pick === i && <Check size={18} />}
          {choice}
        </button>
      ))}
      {config && (
        <pre>
          {JSON.stringify(
            {
              app: l.app,
              value: l.fixture?.options[d.value] || null,
              policy: l.choices[d.pick] || null,
            },
            null,
            2,
          )}
        </pre>
      )}
    </div>
  );
}
