"use client";
import { useState } from "react";
import {
  Flag,
  Trophy,
  Users,
  Shield,
  Lightbulb,
  Lock,
  CheckCircle2,
  Maximize2,
  Minimize2,
  Play,
  Pause,
  Snowflake,
  Download,
  Plus,
  Flame,
} from "lucide-react";
import { BrowserSimulator, SimEvidence } from "./simulators";

export type PublicChallenge = {
  id: string;
  lab_id: string;
  title: string;
  category: string;
  difficulty: string;
  points: number;
  estimated_minutes: number;
  environment_type: string;
  assessment_type: string;
  flag_mechanism: string;
  version: string;
  description: string;
  initial_state: string;
  objectives: string[];
  rules: string[];
  resources: string[];
  reset_instructions: string;
  refs: string[];
  hints: Array<{ index: number; cost: number; unlocked?: boolean; text?: string | null }>;
  fixtures?: Record<string, string>;
  assessment: {
    validation_type: string;
    simulator: string;
    objectives: string[];
    explanation?: string;
  };
  solve_count?: number;
  solved?: boolean;
  locked?: boolean;
  locked_reason?: string;
  first_blood_solver?: string;
};

type Competition = {
  id: string;
  name: string;
  description: string;
  institution: string;
  mode: "individual" | "team";
  status: string;
  scoring_mode: string;
  rehearsal: boolean;
  frozen: boolean;
  start_at?: string | null;
  end_at?: string | null;
};

type ScoreRow = {
  rank: number;
  solver_key: string;
  display_name: string;
  institution: string;
  score: number;
  solves: number;
  first_bloods: number;
  last_solve_at: string;
};

export function CtfPlatform({
  challenges,
  onOpenLab,
}: {
  challenges: PublicChallenge[];
  onOpenLab?: (labId: string) => void;
}) {
  const [tab, setTab] = useState<"practice" | "lobby" | "board" | "scoreboard" | "organizer">("practice");
  const [serverUrl, setServerUrl] = useState("http://127.0.0.1:8787");
  const [token, setToken] = useState("");
  const [adminToken, setAdminToken] = useState("");
  const [competitions, setCompetitions] = useState<Competition[]>([]);
  const [activeComp, setActiveComp] = useState<Competition | null>(null);
  const [board, setBoard] = useState<PublicChallenge[]>([]);
  const [scoreboard, setScoreboard] = useState<ScoreRow[]>([]);
  const [anonymousMode, setAnonymousMode] = useState(false);
  const [fullscreen, setFullscreen] = useState(false);

  // Filters
  const [search, setSearch] = useState("");
  const [catFilter, setCatFilter] = useState("");
  const [diffFilter, setDiffFilter] = useState("");
  const [statusFilter, setStatusFilter] = useState<"all" | "solved" | "unsolved">("all");

  // Active challenge workspace
  const [selected, setSelected] = useState<PublicChallenge | null>(null);
  const [flagInput, setFlagInput] = useState("");
  const [feedback, setFeedback] = useState("");
  const [attemptLog, setAttemptLog] = useState<Array<{ ts: string; ok: boolean; msg: string }>>([]);
  const [localSolved, setLocalSolved] = useState<Record<string, boolean>>(() => {
    if (typeof window === "undefined") return {};
    try {
      const saved = localStorage.getItem("droidlab_ctf_solved");
      return saved ? JSON.parse(saved) : {};
    } catch {
      return {};
    }
  });

  // Registration & team state
  const [alias, setAlias] = useState("");
  const [inst, setInst] = useState("");
  const [inviteCode, setInviteCode] = useState("");
  const [teamName, setTeamName] = useState("");
  const [teamCode, setTeamCode] = useState("");

  // 6-step Organizer Wizard
  const [wizStep, setWizStep] = useState(1);
  const [wiz, setWiz] = useState({
    name: "",
    description: "",
    institution: "DroidLab Academy",
    rules: "Defensive scope only. No sharing flags.",
    mode: "individual" as "individual" | "team",
    invite_code: "",
    min_team_size: 2,
    max_team_size: 4,
    template_id: "beginner-ctf",
    scoring_mode: "fixed" as "fixed" | "dynamic",
    first_blood_bonus: 25,
    wrong_penalty: 0,
    public_scoreboard: true,
    rehearsal: false,
  });

  function markLocalSolved(cid: string) {
    const next = { ...localSolved, [cid]: true };
    setLocalSolved(next);
    try {
      localStorage.setItem("droidlab_ctf_solved", JSON.stringify(next));
    } catch {
      // ignore
    }
  }

  async function apiFetch(path: string, opts: RequestInit = {}, useAdmin = false) {
    const tok = useAdmin ? adminToken : token;
    const headers: Record<string, string> = {
      "Content-Type": "application/json",
      ...(tok ? { Authorization: `Bearer ${tok}` } : {}),
    };
    const res = await fetch(`${serverUrl.replace(/\/$/, "")}${path}`, { ...opts, headers });
    if (!res.ok) {
      let detail = `HTTP ${res.status}`;
      try {
        detail = (await res.json()).detail || detail;
      } catch {
        // ignore
      }
      throw new Error(detail);
    }
    return res.json();
  }

  async function loadCompetitions() {
    try {
      const data = await apiFetch("/ctf/competitions");
      setCompetitions(data.competitions || []);
      setFeedback("");
    } catch (e) {
      setFeedback(`Server unreachable: ${String(e)}`);
    }
  }

  async function openCompetition(c: Competition) {
    setActiveComp(c);
    try {
      const b = await apiFetch(`/ctf/competitions/${c.id}/board`);
      setBoard(b.challenges || []);
      const sb = await apiFetch(`/ctf/competitions/${c.id}/scoreboard?anonymous=${anonymousMode}`);
      setScoreboard(sb.scoreboard || []);
      setTab("board");
    } catch (e) {
      setFeedback(String(e));
    }
  }

  async function submitFlagOrEvidence(evidence?: SimEvidence) {
    if (!selected) return;
    if (tab === "practice") {
      if (evidence) {
        markLocalSolved(selected.id);
        setFeedback("Practice simulation verified! Local completion recorded.");
        setAttemptLog((p) => [{ ts: new Date().toLocaleTimeString(), ok: true, msg: "Simulation verified" }, ...p]);
      } else if (/^DROIDLAB\{.+\}$/.test(flagInput.trim())) {
        markLocalSolved(selected.id);
        setFeedback("Practice flag format accepted!");
        setAttemptLog((p) => [{ ts: new Date().toLocaleTimeString(), ok: true, msg: "Flag accepted (practice)" }, ...p]);
      } else {
        setFeedback("Expected format: DROIDLAB{...} or complete the interactive simulator.");
        setAttemptLog((p) => [{ ts: new Date().toLocaleTimeString(), ok: false, msg: "Rejected" }, ...p]);
      }
      return;
    }

    if (!activeComp) return;
    try {
      const res = await apiFetch(`/ctf/competitions/${activeComp.id}/submit`, {
        method: "POST",
        body: JSON.stringify({
          challenge_id: selected.id,
          flag: flagInput.trim(),
          classification: evidence ? "browser_simulation" : "server_verified",
          evidence: evidence || {},
        }),
      });
      setFeedback(res.feedback + (res.is_first_blood ? " FIRST BLOOD!" : ""));
      setAttemptLog((p) => [
        { ts: new Date().toLocaleTimeString(), ok: res.accepted, msg: res.feedback },
        ...p,
      ]);
      if (res.accepted) {
        openCompetition(activeComp);
      }
    } catch (e) {
      setFeedback(String(e));
    }
  }

  const displayList = tab === "practice" ? challenges : board;
  const categories = Array.from(new Set(displayList.map((c) => c.category)));
  const filtered = displayList.filter((c) => {
    const solved = tab === "practice" ? !!localSolved[c.id] : !!c.solved;
    if (statusFilter === "solved" && !solved) return false;
    if (statusFilter === "unsolved" && solved) return false;
    if (catFilter && c.category !== catFilter) return false;
    if (diffFilter && c.difficulty !== diffFilter) return false;
    if (
      search &&
      !`${c.id} ${c.title} ${c.category}`.toLowerCase().includes(search.toLowerCase())
    )
      return false;
    return true;
  });

  return (
    <div style={{ display: "grid", gap: 16 }}>
      <div className="row wrap" style={{ justifyContent: "space-between", borderBottom: "1px solid var(--bd)", paddingBottom: 12 }}>
        <div className="row wrap">
          <button className={tab === "practice" ? "primary" : "outlineBtn"} onClick={() => setTab("practice")}>
            <Flag size={15} /> Practice CTF ({challenges.length})
          </button>
          <button className={tab === "lobby" ? "primary" : "outlineBtn"} onClick={() => { setTab("lobby"); loadCompetitions(); }}>
            <Users size={15} /> Competition Lobby
          </button>
          {activeComp && (
            <>
              <button className={tab === "board" ? "primary" : "outlineBtn"} onClick={() => setTab("board")}>
                <Shield size={15} /> Challenge Board
              </button>
              <button className={tab === "scoreboard" ? "primary" : "outlineBtn"} onClick={() => openCompetition(activeComp).then(() => setTab("scoreboard"))}>
                <Trophy size={15} /> Live Scoreboard
              </button>
            </>
          )}
          <button className={tab === "organizer" ? "primary" : "outlineBtn"} onClick={() => setTab("organizer")}>
            <Plus size={15} /> Organizer Console
          </button>
        </div>
        <button className="outlineBtn" onClick={() => setFullscreen(!fullscreen)}>
          {fullscreen ? <Minimize2 size={15} /> : <Maximize2 size={15} />} {fullscreen ? "Exit Fullscreen" : "Fullscreen"}
        </button>
      </div>

      {feedback && (
        <div className="panel" style={{ padding: 10, borderColor: "var(--a)" }}>
          {feedback}
        </div>
      )}

      {tab === "lobby" && (
        <div style={{ display: "grid", gap: 14 }}>
          <div className="panel" style={{ padding: 14, display: "grid", gap: 10 }}>
            <strong>Self-Hosted Competition Server</strong>
            <div className="row wrap">
              <input
                value={serverUrl}
                onChange={(e) => setServerUrl(e.target.value)}
                placeholder="http://127.0.0.1:8787"
                style={{ flex: 1, minWidth: 220, background: "var(--s)", color: "var(--fg)", border: "1px solid var(--bd)", padding: "8px 10px", borderRadius: 8 }}
              />
              <button className="primary" onClick={loadCompetitions}>Connect &amp; Refresh</button>
            </div>
            <div className="row wrap">
              <input
                value={token}
                onChange={(e) => setToken(e.target.value)}
                placeholder="Participant bearer token (after registering)"
                style={{ flex: 1, minWidth: 220, background: "var(--s)", color: "var(--fg)", border: "1px solid var(--bd)", padding: "8px 10px", borderRadius: 8 }}
              />
            </div>
          </div>

          <div style={{ display: "grid", gap: 10 }}>
            {competitions.map((c) => (
              <div key={c.id} className="panel" style={{ padding: 14, display: "grid", gap: 8 }}>
                <div className="row wrap" style={{ justifyContent: "space-between" }}>
                  <div>
                    <strong>{c.name}</strong> {c.rehearsal && <code>[REHEARSAL]</code>}
                    <div style={{ fontSize: 12, opacity: 0.75 }}>{c.institution} · {c.mode} · {c.scoring_mode} · Status: {c.status}</div>
                  </div>
                  <button className="primary" onClick={() => openCompetition(c)}>Enter Board</button>
                </div>
                <div className="row wrap" style={{ fontSize: 13 }}>
                  <input value={alias} onChange={(e) => setAlias(e.target.value)} placeholder="Alias" style={{ background: "var(--s)", color: "var(--fg)", border: "1px solid var(--bd)", padding: "6px 8px", borderRadius: 6 }} />
                  <input value={inst} onChange={(e) => setInst(e.target.value)} placeholder="Institution" style={{ background: "var(--s)", color: "var(--fg)", border: "1px solid var(--bd)", padding: "6px 8px", borderRadius: 6 }} />
                  <input value={inviteCode} onChange={(e) => setInviteCode(e.target.value)} placeholder="Invite code (if required)" style={{ background: "var(--s)", color: "var(--fg)", border: "1px solid var(--bd)", padding: "6px 8px", borderRadius: 6 }} />
                  <button
                    className="outlineBtn"
                    onClick={async () => {
                      try {
                        const r = await apiFetch(`/ctf/competitions/${c.id}/register`, {
                          method: "POST",
                          body: JSON.stringify({ alias, institution: inst, invite_code: inviteCode }),
                        });
                        setToken(r.credential);
                        setFeedback(`Registered as ${r.alias}! Token saved for this session.`);
                      } catch (e) {
                        setFeedback(String(e));
                      }
                    }}
                  >
                    Register
                  </button>
                </div>
                {c.mode === "team" && token && (
                  <div className="row wrap" style={{ fontSize: 13 }}>
                    <input value={teamName} onChange={(e) => setTeamName(e.target.value)} placeholder="New team name" style={{ background: "var(--s)", color: "var(--fg)", border: "1px solid var(--bd)", padding: "6px 8px", borderRadius: 6 }} />
                    <button
                      className="outlineBtn"
                      onClick={async () => {
                        try {
                          const r = await apiFetch(`/ctf/competitions/${c.id}/teams`, {
                            method: "POST",
                            body: JSON.stringify({ action: "create", name: teamName, institution: inst }),
                          });
                          setFeedback(`Team '${r.name}' created! Share invite code: ${r.invite_code}`);
                        } catch (e) {
                          setFeedback(String(e));
                        }
                      }}
                    >
                      Create Team
                    </button>
                    <input value={teamCode} onChange={(e) => setTeamCode(e.target.value)} placeholder="Team invite code" style={{ background: "var(--s)", color: "var(--fg)", border: "1px solid var(--bd)", padding: "6px 8px", borderRadius: 6 }} />
                    <button
                      className="outlineBtn"
                      onClick={async () => {
                        try {
                          const r = await apiFetch(`/ctf/competitions/${c.id}/teams`, {
                            method: "POST",
                            body: JSON.stringify({ action: "join", invite_code: teamCode }),
                          });
                          setFeedback(`Joined team '${r.name}'!`);
                        } catch (e) {
                          setFeedback(String(e));
                        }
                      }}
                    >
                      Join Team
                    </button>
                  </div>
                )}
              </div>
            ))}
          </div>
        </div>
      )}

      {(tab === "practice" || tab === "board") && (
        <div style={{ display: "grid", gap: 14 }}>
          {activeComp && tab === "board" && (
            <div className="panel row wrap" style={{ padding: 12, justifyContent: "space-between" }}>
              <div>
                <strong>{activeComp.name}</strong> · Status: <code>{activeComp.status}</code>{" "}
                {activeComp.frozen && <code>[SCOREBOARD FROZEN]</code>}
              </div>
              <div className="row" style={{ fontSize: 13 }}>
                <span>Solved: {board.filter((x) => x.solved).length} / {board.length}</span>
              </div>
            </div>
          )}

          <div className="row wrap">
            <input
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder="Search challenges (e.g. CTF-001, permissions, forensics)..."
              style={{ flex: 1, minWidth: 220, background: "var(--s)", color: "var(--fg)", border: "1px solid var(--bd)", padding: "8px 10px", borderRadius: 8 }}
            />
            <select value={catFilter} onChange={(e) => setCatFilter(e.target.value)} style={{ background: "var(--s)", color: "var(--fg)", border: "1px solid var(--bd)", padding: "8px 10px", borderRadius: 8 }}>
              <option value="">All Categories</option>
              {categories.map((c) => <option key={c}>{c}</option>)}
            </select>
            <select value={diffFilter} onChange={(e) => setDiffFilter(e.target.value)} style={{ background: "var(--s)", color: "var(--fg)", border: "1px solid var(--bd)", padding: "8px 10px", borderRadius: 8 }}>
              <option value="">All Difficulties</option>
              {["Beginner", "Easy", "Medium", "Hard", "Expert"].map((d) => <option key={d}>{d}</option>)}
            </select>
            <select value={statusFilter} onChange={(e) => setStatusFilter(e.target.value as "all" | "solved" | "unsolved")} style={{ background: "var(--s)", color: "var(--fg)", border: "1px solid var(--bd)", padding: "8px 10px", borderRadius: 8 }}>
              <option value="all">All Status</option>
              <option value="unsolved">Unsolved</option>
              <option value="solved">Solved</option>
            </select>
          </div>

          {selected ? (
            <div style={{ display: "grid", gap: 12 }}>
              <div className="row" style={{ justifyContent: "space-between" }}>
                <button className="outlineBtn" onClick={() => { setSelected(null); setFeedback(""); }}>
                  Back to Challenge Board
                </button>
                <div className="row">
                  <code>{selected.id}</code>
                  <strong>{selected.title}</strong>
                  <span>{selected.points} pts · {selected.difficulty}</span>
                </div>
              </div>

              <div style={{ display: "grid", gridTemplateColumns: "minmax(240px, 1fr) minmax(300px, 1.3fr) minmax(240px, 1fr)", gap: 12 }}>
                {/* LEFT: Scenario, Objectives, Hints */}
                <div className="panel" style={{ padding: 14, display: "grid", gap: 10, alignContent: "start" }}>
                  <strong>Scenario &amp; Objectives</strong>
                  <p style={{ fontSize: 13, whiteSpace: "pre-line", margin: 0 }}>{selected.description}</p>
                  <div style={{ fontSize: 12 }}>
                    <strong>Objectives:</strong>
                    <ul style={{ paddingLeft: 18, margin: "4px 0" }}>
                      {selected.objectives.map((o, i) => <li key={i}>{o}</li>)}
                    </ul>
                  </div>
                  <div style={{ fontSize: 12 }}>
                    <strong>Progressive Hints:</strong>
                    {selected.hints.map((h) => (
                      <div key={h.index} style={{ marginTop: 6, padding: 6, borderRadius: 6, background: "var(--r)" }}>
                        <div className="row" style={{ justifyContent: "space-between" }}>
                          <span><Lightbulb size={13} /> Hint #{h.index + 1} (-{h.cost} pts)</span>
                          {!h.unlocked && tab === "board" && activeComp && (
                            <button
                              className="outlineBtn"
                              onClick={async () => {
                                try {
                                  const r = await apiFetch(`/ctf/competitions/${activeComp.id}/hints/${selected.id}/${h.index}`, { method: "POST" });
                                  setFeedback(`Hint unlocked (-${r.cost} pts): ${r.text}`);
                                  openCompetition(activeComp);
                                } catch (e) {
                                  setFeedback(String(e));
                                }
                              }}
                            >
                              Unlock
                            </button>
                          )}
                        </div>
                        {h.text && <div style={{ marginTop: 4 }}>{h.text}</div>}
                      </div>
                    ))}
                  </div>
                </div>

                {/* CENTER: Interactive Simulator or Lab Link */}
                <div style={{ display: "grid", gap: 10, alignContent: "start" }}>
                  <BrowserSimulator
                    simulator={selected.assessment.simulator}
                    challengeId={selected.id}
                    fixtures={selected.fixtures}
                    onComplete={(ev) => submitFlagOrEvidence(ev)}
                  />
                  {selected.lab_id && onOpenLab && (
                    <button className="outlineBtn" onClick={() => onOpenLab(selected.lab_id)}>
                      Open Linked Practical Lab ({selected.lab_id})
                    </button>
                  )}
                </div>

                {/* RIGHT: Flag Submission, History */}
                <div className="panel" style={{ padding: 14, display: "grid", gap: 10, alignContent: "start" }}>
                  <strong>Flag Submission</strong>
                  <input
                    value={flagInput}
                    onChange={(e) => setFlagInput(e.target.value)}
                    placeholder="DROIDLAB{...}"
                    style={{ width: "100%", background: "var(--s)", color: "var(--fg)", border: "1px solid var(--bd)", padding: "8px 10px", borderRadius: 8 }}
                  />
                  <button className="primary" onClick={() => submitFlagOrEvidence()}>
                    Submit Flag
                  </button>
                  {selected.assessment.explanation && (selected.solved || localSolved[selected.id]) && (
                    <div style={{ padding: 8, borderRadius: 6, background: "var(--r)", fontSize: 12 }}>
                      <strong>Post-Completion Explanation:</strong>
                      <div>{selected.assessment.explanation}</div>
                    </div>
                  )}
                  <div style={{ fontSize: 12 }}>
                    <strong>Attempt History</strong>
                    {attemptLog.length === 0 && <div style={{ opacity: 0.7 }}>No attempts yet in this session.</div>}
                    {attemptLog.map((a, i) => (
                      <div key={i} style={{ padding: 4, borderBottom: "1px solid var(--bd)" }}>
                        {a.ok ? "✅" : "❌"} {a.ts} — {a.msg}
                      </div>
                    ))}
                  </div>
                </div>
              </div>
            </div>
          ) : (
            <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fill, minmax(260px, 1fr))", gap: 12 }}>
              {filtered.slice(0, 60).map((c) => {
                const isSolved = tab === "practice" ? !!localSolved[c.id] : !!c.solved;
                return (
                  <button
                    key={c.id}
                    className="panel"
                    disabled={!!c.locked}
                    onClick={() => { setSelected(c); setFlagInput(""); setFeedback(""); }}
                    style={{ padding: 14, display: "grid", gap: 6, textAlign: "left", alignContent: "start" }}
                  >
                    <div className="row" style={{ justifyContent: "space-between", width: "100%" }}>
                      <code>{c.id}</code>
                      <span style={{ fontSize: 12, fontWeight: 700, color: "var(--a)" }}>{c.points} pts</span>
                    </div>
                    <strong>{c.title}</strong>
                    <div style={{ fontSize: 12, opacity: 0.8 }}>{c.category} · {c.difficulty}</div>
                    <div className="row wrap" style={{ fontSize: 11, opacity: 0.75 }}>
                      <span>{c.assessment_type.replace(/_/g, " ")}</span>
                      {c.first_blood_solver && <span><Flame size={12} /> 1st Blood</span>}
                      {c.locked && <span><Lock size={12} /> {c.locked_reason}</span>}
                      {isSolved && <span className="green"><CheckCircle2 size={12} /> Solved</span>}
                    </div>
                  </button>
                );
              })}
            </div>
          )}
        </div>
      )}

      {tab === "scoreboard" && activeComp && (
        <div className="panel" style={{ padding: 16, display: "grid", gap: 12 }}>
          <div className="row wrap" style={{ justifyContent: "space-between" }}>
            <strong><Trophy size={16} /> Live Scoreboard — {activeComp.name}</strong>
            <div className="row wrap">
              <label className="row" style={{ fontSize: 13 }}>
                <input
                  type="checkbox"
                  checked={anonymousMode}
                  onChange={(e) => {
                    setAnonymousMode(e.target.checked);
                    openCompetition(activeComp);
                  }}
                />
                Anonymous Projection Mode
              </label>
              <button className="outlineBtn" onClick={() => openCompetition(activeComp)}>Refresh</button>
            </div>
          </div>
          <div style={{ overflowX: "auto" }}>
            <table style={{ width: "100%", borderCollapse: "collapse", fontSize: 13 }}>
              <thead>
                <tr style={{ borderBottom: "1px solid var(--bd)", textAlign: "left" }}>
                  <th style={{ padding: 8 }}>Rank</th>
                  <th style={{ padding: 8 }}>Participant / Team</th>
                  <th style={{ padding: 8 }}>Institution</th>
                  <th style={{ padding: 8 }}>Score</th>
                  <th style={{ padding: 8 }}>Solves</th>
                  <th style={{ padding: 8 }}>1st Bloods</th>
                  <th style={{ padding: 8 }}>Last Solve</th>
                </tr>
              </thead>
              <tbody>
                {scoreboard.length === 0 && (
                  <tr><td colSpan={7} style={{ padding: 12, opacity: 0.7 }}>No registered participants or solves yet.</td></tr>
                )}
                {scoreboard.map((r) => (
                  <tr key={r.solver_key} style={{ borderBottom: "1px solid var(--bd)" }}>
                    <td style={{ padding: 8 }}>#{r.rank}</td>
                    <td style={{ padding: 8 }}><strong>{r.display_name}</strong></td>
                    <td style={{ padding: 8 }}>{r.institution || "—"}</td>
                    <td style={{ padding: 8, color: "var(--a)", fontWeight: 700 }}>{r.score}</td>
                    <td style={{ padding: 8 }}>{r.solves}</td>
                    <td style={{ padding: 8 }}>{r.first_bloods}</td>
                    <td style={{ padding: 8, fontSize: 11 }}>{r.last_solve_at ? new Date(r.last_solve_at).toLocaleTimeString() : "—"}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      )}

      {tab === "organizer" && (
        <div className="panel" style={{ padding: 16, display: "grid", gap: 14 }}>
          <strong>Organizer &amp; Competition Creation Wizard (Step {wizStep} / 6)</strong>
          <input
            value={adminToken}
            onChange={(e) => setAdminToken(e.target.value)}
            type="password"
            placeholder="Admin / Instructor Bearer Token"
            style={{ background: "var(--s)", color: "var(--fg)", border: "1px solid var(--bd)", padding: "8px 10px", borderRadius: 8 }}
          />
          {wizStep === 1 && (
            <div style={{ display: "grid", gap: 8 }}>
              <input value={wiz.name} onChange={(e) => setWiz({ ...wiz, name: e.target.value })} placeholder="Competition Name" style={{ background: "var(--s)", color: "var(--fg)", border: "1px solid var(--bd)", padding: "8px 10px", borderRadius: 8 }} />
              <input value={wiz.institution} onChange={(e) => setWiz({ ...wiz, institution: e.target.value })} placeholder="Institution" style={{ background: "var(--s)", color: "var(--fg)", border: "1px solid var(--bd)", padding: "8px 10px", borderRadius: 8 }} />
              <textarea value={wiz.description} onChange={(e) => setWiz({ ...wiz, description: e.target.value })} placeholder="Description & Rules" rows={2} style={{ background: "var(--s)", color: "var(--fg)", border: "1px solid var(--bd)", padding: "8px 10px", borderRadius: 8 }} />
            </div>
          )}
          {wizStep === 2 && (
            <div style={{ display: "grid", gap: 8 }}>
              <select value={wiz.mode} onChange={(e) => setWiz({ ...wiz, mode: e.target.value as "individual" | "team" })} style={{ background: "var(--s)", color: "var(--fg)", border: "1px solid var(--bd)", padding: "8px 10px", borderRadius: 8 }}>
                <option value="individual">Individual Mode</option>
                <option value="team">Team Mode</option>
              </select>
              <input value={wiz.invite_code} onChange={(e) => setWiz({ ...wiz, invite_code: e.target.value })} placeholder="Optional Competition Invite Code" style={{ background: "var(--s)", color: "var(--fg)", border: "1px solid var(--bd)", padding: "8px 10px", borderRadius: 8 }} />
            </div>
          )}
          {wizStep === 3 && (
            <div style={{ display: "grid", gap: 8 }}>
              <label>Competition Template:</label>
              <select value={wiz.template_id} onChange={(e) => setWiz({ ...wiz, template_id: e.target.value })} style={{ background: "var(--s)", color: "var(--fg)", border: "1px solid var(--bd)", padding: "8px 10px", borderRadius: 8 }}>
                <option value="beginner-ctf">Template A — Beginner Android Security CTF (8 ref challenges)</option>
                <option value="college-ctf">Template B — College Android Security Competition (Teams)</option>
                <option value="advanced-engineering">Template C — Advanced Android Security Engineering</option>
                <option value="mobile-forensics">Template D — Mobile Digital Forensics Challenge</option>
                <option value="mobile-secops">Template E — Mobile Security Operations Tournament</option>
              </select>
            </div>
          )}
          {wizStep === 4 && (
            <div style={{ display: "grid", gap: 8 }}>
              <select value={wiz.scoring_mode} onChange={(e) => setWiz({ ...wiz, scoring_mode: e.target.value as "fixed" | "dynamic" })} style={{ background: "var(--s)", color: "var(--fg)", border: "1px solid var(--bd)", padding: "8px 10px", borderRadius: 8 }}>
                <option value="fixed">Fixed Scoring</option>
                <option value="dynamic">Dynamic Scoring</option>
              </select>
            </div>
          )}
          {wizStep === 5 && (
            <div style={{ display: "grid", gap: 8 }}>
              <label className="row"><input type="checkbox" checked={wiz.public_scoreboard} onChange={(e) => setWiz({ ...wiz, public_scoreboard: e.target.checked })} /> Public Scoreboard</label>
              <label className="row"><input type="checkbox" checked={wiz.rehearsal} onChange={(e) => setWiz({ ...wiz, rehearsal: e.target.checked })} /> Rehearsal Mode (Dry-run)</label>
            </div>
          )}
          {wizStep === 6 && (
            <div style={{ fontSize: 13 }}>
              Ready to create <strong>{wiz.name || "Untitled Competition"}</strong> ({wiz.template_id}, {wiz.mode}, {wiz.scoring_mode}).
            </div>
          )}
          <div className="row wrap">
            <button className="outlineBtn" disabled={wizStep <= 1} onClick={() => setWizStep(wizStep - 1)}>Previous</button>
            {wizStep < 6 ? (
              <button className="primary" onClick={() => setWizStep(wizStep + 1)}>Next</button>
            ) : (
              <button
                className="primary"
                onClick={async () => {
                  try {
                    const r = await apiFetch("/ctf/competitions", { method: "POST", body: JSON.stringify(wiz) }, true);
                    setFeedback(`Competition created: ${r.id}`);
                    loadCompetitions();
                  } catch (e) {
                    setFeedback(String(e));
                  }
                }}
              >
                Create Competition
              </button>
            )}
          </div>

          {activeComp && (
            <div className="row wrap" style={{ borderTop: "1px solid var(--bd)", paddingTop: 12 }}>
              <strong>Live Controls ({activeComp.name}):</strong>
              <button className="outlineBtn" onClick={() => apiFetch(`/ctf/competitions/${activeComp.id}/lifecycle`, { method: "POST", body: JSON.stringify({ action: "start" }) }, true).then(() => openCompetition(activeComp))}>
                <Play size={14} /> Start
              </button>
              <button className="outlineBtn" onClick={() => apiFetch(`/ctf/competitions/${activeComp.id}/lifecycle`, { method: "POST", body: JSON.stringify({ action: "pause" }) }, true).then(() => openCompetition(activeComp))}>
                <Pause size={14} /> Pause
              </button>
              <button className="outlineBtn" onClick={() => apiFetch(`/ctf/competitions/${activeComp.id}/lifecycle`, { method: "POST", body: JSON.stringify({ action: "freeze" }) }, true).then(() => openCompetition(activeComp))}>
                <Snowflake size={14} /> Freeze
              </button>
              <button className="outlineBtn" onClick={() => apiFetch(`/ctf/competitions/${activeComp.id}/lifecycle`, { method: "POST", body: JSON.stringify({ action: "end" }) }, true).then(() => openCompetition(activeComp))}>
                End Event
              </button>
              <a className="outlineBtn" href={`${serverUrl.replace(/\/$/, "")}/ctf/competitions/${activeComp.id}/export?format=csv`} target="_blank" rel="noreferrer">
                <Download size={14} /> Export CSV
              </a>
            </div>
          )}
        </div>
      )}
    </div>
  );
}
