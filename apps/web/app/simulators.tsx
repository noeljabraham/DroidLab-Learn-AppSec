"use client";
import { useState } from "react";
import {
  ShieldCheck,
  RotateCcw,
  Lock,
  Unlock,
  FileText,
  Bell,
  Clock,
  Terminal,
  AlertTriangle,
  Code2,
  CheckCircle2,
} from "lucide-react";

export type SimEvidence = Record<string, unknown>;

type SimProps = {
  simulator: string;
  challengeId: string;
  fixtures?: Record<string, string>;
  onComplete: (evidence: SimEvidence, flagHint?: string) => void;
};

export function BrowserSimulator({
  simulator,
  challengeId,
  fixtures,
  onComplete,
}: SimProps) {
  if (simulator === "storage-explorer") {
    return <StorageExplorerSim onComplete={onComplete} />;
  }
  if (simulator === "notification-privacy") {
    return <NotificationPrivacySim onComplete={onComplete} />;
  }
  if (simulator === "timeline-explorer") {
    return <TimelineExplorerSim fixtures={fixtures} onComplete={onComplete} />;
  }
  if (simulator === "session-simulator") {
    return <SessionSim onComplete={onComplete} />;
  }
  if (simulator === "secops-console") {
    return <SecOpsSim fixtures={fixtures} onComplete={onComplete} />;
  }
  if (simulator === "manifest-editor") {
    return <ManifestEditorSim onComplete={onComplete} />;
  }
  if (simulator === "incident-simulator") {
    return <IncidentSim onComplete={onComplete} />;
  }
  return <GenericLabSim challengeId={challengeId} fixtures={fixtures} onComplete={onComplete} />;
}

function StorageExplorerSim({ onComplete }: { onComplete: (e: SimEvidence) => void }) {
  const [sessionOpen, setSessionOpen] = useState(true);
  const [purgeOnLogout, setPurgeOnLogout] = useState(false);
  const [draftExists, setDraftExists] = useState(true);
  const [vaultIntact, setVaultIntact] = useState(true);
  const [freshSession, setFreshSession] = useState(false);

  function logout() {
    setSessionOpen(false);
    if (purgeOnLogout) setDraftExists(false);
  }
  function startFresh() {
    if (sessionOpen) return;
    setSessionOpen(true);
    setFreshSession(true);
    onComplete({
      session_closed: true,
      drafts_cleared: !draftExists,
      private_protected: vaultIntact,
      fresh_session_ok: !draftExists && vaultIntact,
    });
  }
  function reset() {
    setSessionOpen(true);
    setPurgeOnLogout(false);
    setDraftExists(true);
    setVaultIntact(true);
    setFreshSession(false);
  }

  return (
    <div className="panel" style={{ padding: 14 }}>
      <div className="row" style={{ justifyContent: "space-between", marginBottom: 10 }}>
        <strong><FileText size={16} /> VaultNotes Storage Explorer (Browser Simulation)</strong>
        <button className="outlineBtn" onClick={reset}><RotateCcw size={14} /> Reset</button>
      </div>
      <div style={{ display: "grid", gap: 8, fontSize: 13 }}>
        <div>Session state: <code>{sessionOpen ? "ACTIVE (synth_user)" : "CLOSED"}</code></div>
        <div><code>cache/drafts/draft_tmp_01.txt</code>: <code>{draftExists ? "PRESENT (sensitive draft)" : "PURGED"}</code></div>
        <div><code>files/private_vault.enc</code>: <code>{vaultIntact ? "ENCRYPTED (Keystore)" : "MISSING"}</code></div>
        <label className="row" style={{ cursor: "pointer" }}>
          <input
            type="checkbox"
            checked={purgeOnLogout}
            onChange={(e) => setPurgeOnLogout(e.target.checked)}
          />
          Enable &ldquo;Purge temporary drafts on logout&rdquo;
        </label>
        <div className="row wrap">
          <button className="outlineBtn" disabled={!sessionOpen} onClick={logout}>
            1. Close Session (Logout)
          </button>
          <button className="primary" disabled={sessionOpen} onClick={startFresh}>
            2. Start Fresh Session &amp; Verify
          </button>
        </div>
        {freshSession && !draftExists && vaultIntact && (
          <div className="green"><CheckCircle2 size={15} /> Clean session verified! Evidence ready to submit.</div>
        )}
      </div>
    </div>
  );
}

function NotificationPrivacySim({ onComplete }: { onComplete: (e: SimEvidence) => void }) {
  const [visibility, setVisibility] = useState<"PUBLIC" | "PRIVATE" | "SECRET">("PUBLIC");
  const [publicText, setPublicText] = useState("Alice: Meet at Room 402 with the key");
  const [locked, setLocked] = useState(true);

  function verify() {
    const ok = visibility === "PRIVATE" && publicText.trim() === "New message";
    onComplete({
      sensitive_hidden: visibility !== "PUBLIC" && !publicText.includes("Room 402"),
      generic_visible: visibility === "PRIVATE" && publicText.trim() === "New message",
      in_app_functional: true,
    });
    return ok;
  }

  return (
    <div className="panel" style={{ padding: 14 }}>
      <div className="row" style={{ justifyContent: "space-between", marginBottom: 10 }}>
        <strong><Bell size={16} /> Notification Privacy Simulator</strong>
        <button className="outlineBtn" onClick={() => setLocked(!locked)}>
          {locked ? <Lock size={14} /> : <Unlock size={14} />} {locked ? "Lock Screen" : "Unlocked"}
        </button>
      </div>
      <div style={{ padding: 10, borderRadius: 8, background: "var(--r)", marginBottom: 10, fontSize: 13 }}>
        <div style={{ opacity: 0.7 }}>Preview ({locked ? "Lock Screen" : "In-App"}):</div>
        <strong>
          {!locked
            ? "ChatSpace — Alice: Meet at Room 402 with the key"
            : visibility === "PUBLIC"
              ? "ChatSpace — Alice: Meet at Room 402 with the key"
              : visibility === "PRIVATE"
                ? `ChatSpace — ${publicText}`
                : "(Hidden completely)"}
        </strong>
      </div>
      <div style={{ display: "grid", gap: 8, fontSize: 13 }}>
        <label className="row">
          Visibility:
          <select
            value={visibility}
            onChange={(e) => setVisibility(e.target.value as "PUBLIC" | "PRIVATE" | "SECRET")}
            style={{ background: "var(--s)", color: "var(--fg)", border: "1px solid var(--bd)", padding: "4px 8px", borderRadius: 6 }}
          >
            <option value="PUBLIC">VISIBILITY_PUBLIC</option>
            <option value="PRIVATE">VISIBILITY_PRIVATE</option>
            <option value="SECRET">VISIBILITY_SECRET</option>
          </select>
        </label>
        <label className="row">
          Public fallback text:
          <input
            value={publicText}
            onChange={(e) => setPublicText(e.target.value)}
            placeholder="New message"
            style={{ flex: 1, background: "var(--s)", color: "var(--fg)", border: "1px solid var(--bd)", padding: "4px 8px", borderRadius: 6 }}
          />
        </label>
        <button className="primary" onClick={verify}>Verify Notification Config</button>
      </div>
    </div>
  );
}

function TimelineExplorerSim({
  fixtures,
  onComplete,
}: {
  fixtures?: Record<string, string>;
  onComplete: (e: SimEvidence) => void;
}) {
  const parsed = (() => {
    try {
      return JSON.parse(fixtures?.["evidence_bundle.json"] || "{}").artifacts || [];
    } catch {
      return [];
    }
  })() as Array<{ id: string; source: string; timestamp: string; summary: string }>;

  const [orderInput, setOrderInput] = useState("EV-1,EV-2,EV-3,EV-4,EV-5");
  const [anomaly, setAnomaly] = useState("EV-1");
  const [normalized, setNormalized] = useState(false);

  return (
    <div className="panel" style={{ padding: 14 }}>
      <div className="row" style={{ justifyContent: "space-between", marginBottom: 10 }}>
        <strong><Clock size={16} /> Digital Evidence Timeline Explorer</strong>
        <button className="outlineBtn" onClick={() => setNormalized(!normalized)}>
          {normalized ? "Show Raw Offsets" : "Normalize to UTC"}
        </button>
      </div>
      <div style={{ display: "grid", gap: 6, marginBottom: 10, fontSize: 12 }}>
        {parsed.map((ev) => (
          <div key={ev.id} style={{ padding: 8, borderRadius: 6, background: "var(--r)" }}>
            <code>{ev.id}</code> [{ev.source}] —{" "}
            <code>{normalized ? new Date(ev.timestamp).toISOString() : ev.timestamp}</code>
            <div>{ev.summary}</div>
          </div>
        ))}
      </div>
      <div style={{ display: "grid", gap: 8, fontSize: 13 }}>
        <label>
          Chronological IDs (comma-separated):
          <input
            value={orderInput}
            onChange={(e) => setOrderInput(e.target.value)}
            style={{ width: "100%", marginTop: 4, background: "var(--s)", color: "var(--fg)", border: "1px solid var(--bd)", padding: "6px 8px", borderRadius: 6 }}
          />
        </label>
        <label>
          Initial anomalous event ID:
          <input
            value={anomaly}
            onChange={(e) => setAnomaly(e.target.value)}
            style={{ width: "100%", marginTop: 4, background: "var(--s)", color: "var(--fg)", border: "1px solid var(--bd)", padding: "6px 8px", borderRadius: 6 }}
          />
        </label>
        <button
          className="primary"
          onClick={() =>
            onComplete({
              ordered_ids: orderInput.split(",").map((s) => s.trim()).filter(Boolean),
              utc_normalized: normalized,
              initial_anomaly: anomaly.trim(),
            })
          }
        >
          Validate Timeline Evidence
        </button>
      </div>
    </div>
  );
}

function SessionSim({ onComplete }: { onComplete: (e: SimEvidence) => void }) {
  const [enforceExpiry, setEnforceExpiry] = useState(false);
  const [requireReauth, setRequireReauth] = useState(false);
  const [clearLogout, setClearLogout] = useState(false);

  return (
    <div className="panel" style={{ padding: 14 }}>
      <strong><ShieldCheck size={16} /> CampusConnect Session Lifecycle Simulator</strong>
      <p style={{ fontSize: 13, opacity: 0.85 }}>
        Simulated clock: <code>now = 1760003600</code> · Token <code>expiresAt = 1760000000</code> (EXPIRED)
      </p>
      <div style={{ display: "grid", gap: 8, fontSize: 13 }}>
        <label className="row">
          <input type="checkbox" checked={enforceExpiry} onChange={(e) => setEnforceExpiry(e.target.checked)} />
          Reject token when <code>nowEpoch &gt;= expiresAt</code>
        </label>
        <label className="row">
          <input type="checkbox" checked={requireReauth} onChange={(e) => setRequireReauth(e.target.checked)} />
          Prompt reauthentication on expired session
        </label>
        <label className="row">
          <input type="checkbox" checked={clearLogout} onChange={(e) => setClearLogout(e.target.checked)} />
          Purge in-memory and persistent session store on logout
        </label>
        <button
          className="primary"
          onClick={() =>
            onComplete({
              expiry_enforced: enforceExpiry,
              reauth_required: requireReauth,
              logout_cleared: clearLogout,
            })
          }
        >
          Run Auth Lifecycle Tests
        </button>
      </div>
    </div>
  );
}

function SecOpsSim({
  fixtures,
  onComplete,
}: {
  fixtures?: Record<string, string>;
  onComplete: (e: SimEvidence) => void;
}) {
  const events = (() => {
    try {
      return JSON.parse(fixtures?.["alert_stream.json"] || "{}").events || [];
    } catch {
      return [];
    }
  })() as Array<{ id: string; device: string; signal: string }>;

  const [selected, setSelected] = useState<string[]>([]);
  const [severity, setSeverity] = useState("Low");
  const [containment, setContainment] = useState("ignore");

  function toggle(id: string) {
    setSelected((prev) => (prev.includes(id) ? prev.filter((x) => x !== id) : [...prev, id].sort()));
  }

  return (
    <div className="panel" style={{ padding: 14 }}>
      <strong><Terminal size={16} /> Mobile SecOps Console</strong>
      <div style={{ display: "grid", gap: 6, margin: "10px 0", fontSize: 12 }}>
        {events.map((ev) => (
          <label key={ev.id} className="row" style={{ padding: 6, borderRadius: 6, background: "var(--r)" }}>
            <input type="checkbox" checked={selected.includes(ev.id)} onChange={() => toggle(ev.id)} />
            <code>{ev.id}</code> ({ev.device}): {ev.signal}
          </label>
        ))}
      </div>
      <div style={{ display: "grid", gap: 8, fontSize: 13 }}>
        <label className="row">
          Severity:
          <select value={severity} onChange={(e) => setSeverity(e.target.value)} style={{ background: "var(--s)", color: "var(--fg)", border: "1px solid var(--bd)", padding: "4px 8px", borderRadius: 6 }}>
            <option>Low</option>
            <option>Medium</option>
            <option>High</option>
          </select>
        </label>
        <label className="row">
          Containment:
          <select value={containment} onChange={(e) => setContainment(e.target.value)} style={{ background: "var(--s)", color: "var(--fg)", border: "1px solid var(--bd)", padding: "4px 8px", borderRadius: 6 }}>
            <option value="ignore">Dismiss as noise</option>
            <option value="quarantine_and_revoke">Quarantine training profile &amp; revoke session</option>
          </select>
        </label>
        <button
          className="primary"
          onClick={() =>
            onComplete({
              correlated_alerts: selected,
              severity,
              containment,
            })
          }
        >
          Submit Triage Decision
        </button>
      </div>
    </div>
  );
}

function ManifestEditorSim({ onComplete }: { onComplete: (e: SimEvidence) => void }) {
  const [exportedFalse, setExportedFalse] = useState(false);
  const [cleartextOff, setCleartextOff] = useState(false);
  const [logsRedacted, setLogsRedacted] = useState(false);
  const [inputValidated, setInputValidated] = useState(false);

  return (
    <div className="panel" style={{ padding: 14 }}>
      <strong><Code2 size={16} /> Release Hardening &amp; Manifest Editor</strong>
      <div style={{ display: "grid", gap: 8, marginTop: 10, fontSize: 13 }}>
        <label className="row"><input type="checkbox" checked={exportedFalse} onChange={(e) => setExportedFalse(e.target.checked)} /> Set <code>android:exported=&quot;false&quot;</code> on internal SyncReceiver</label>
        <label className="row"><input type="checkbox" checked={cleartextOff} onChange={(e) => setCleartextOff(e.target.checked)} /> Set <code>cleartextTrafficPermitted=&quot;false&quot;</code> in network_security_config.xml</label>
        <label className="row"><input type="checkbox" checked={logsRedacted} onChange={(e) => setLogsRedacted(e.target.checked)} /> Disable <code>android:debuggable</code> and redact token logs</label>
        <label className="row"><input type="checkbox" checked={inputValidated} onChange={(e) => setInputValidated(e.target.checked)} /> Enforce quantity bounds (<code>1..99</code>) on deep-link input</label>
        <button
          className="primary"
          onClick={() =>
            onComplete({
              exported_false: exportedFalse,
              cleartext_disabled: cleartextOff,
              logs_redacted: logsRedacted,
              input_validated: inputValidated,
            })
          }
        >
          Run Release Security Checklist
        </button>
      </div>
    </div>
  );
}

function IncidentSim({ onComplete }: { onComplete: (e: SimEvidence) => void }) {
  const [assets, setAssets] = useState<string[]>([]);
  const [preserveFirst, setPreserveFirst] = useState(false);
  const [containment, setContainment] = useState("wipe_immediately");
  const [report, setReport] = useState("");

  function toggleAsset(a: string) {
    setAssets((p) => (p.includes(a) ? p.filter((x) => x !== a) : [...p, a].sort()));
  }

  return (
    <div className="panel" style={{ padding: 14 }}>
      <strong><AlertTriangle size={16} /> Incident Commander Simulation</strong>
      <div style={{ display: "grid", gap: 8, marginTop: 10, fontSize: 13 }}>
        <div>Affected training assets:</div>
        <div className="row wrap">
          {["ASSET-A", "ASSET-B", "ASSET-C"].map((a) => (
            <label key={a} className="row">
              <input type="checkbox" checked={assets.includes(a)} onChange={() => toggleAsset(a)} /> {a}
            </label>
          ))}
        </div>
        <label className="row">
          <input type="checkbox" checked={preserveFirst} onChange={(e) => setPreserveFirst(e.target.checked)} />
          Preserve volatile evidence &amp; logs BEFORE containment
        </label>
        <label className="row">
          Containment action:
          <select value={containment} onChange={(e) => setContainment(e.target.value)} style={{ background: "var(--s)", color: "var(--fg)", border: "1px solid var(--bd)", padding: "4px 8px", borderRadius: 6 }}>
            <option value="wipe_immediately">Wipe device immediately</option>
            <option value="isolate_and_revoke">Isolate work profile &amp; revoke synthetic tokens</option>
          </select>
        </label>
        <textarea
          rows={3}
          value={report}
          onChange={(e) => setReport(e.target.value)}
          placeholder="Document root cause, preserved evidence, and containment steps..."
          style={{ width: "100%", background: "var(--s)", color: "var(--fg)", border: "1px solid var(--bd)", padding: 8, borderRadius: 6 }}
        />
        <button
          className="primary"
          onClick={() =>
            onComplete({
              assets_identified: assets,
              evidence_preserved_first: preserveFirst,
              containment_selected: containment,
              report_complete: report.trim().length >= 15,
            })
          }
        >
          Complete Incident Response
        </button>
      </div>
    </div>
  );
}

function GenericLabSim({
  challengeId,
  fixtures,
  onComplete,
}: {
  challengeId: string;
  fixtures?: Record<string, string>;
  onComplete: (e: SimEvidence) => void;
}) {
  const parsed = (() => {
    try {
      return JSON.parse(fixtures?.["fixture"] || "{}");
    } catch {
      return {};
    }
  })() as { prompt?: string; options?: string[] };

  const [opt, setOpt] = useState(0);

  return (
    <div className="panel" style={{ padding: 14 }}>
      <strong>Interactive Defensive Simulation ({challengeId})</strong>
      {parsed.prompt && <p style={{ fontSize: 13, marginTop: 8 }}>{parsed.prompt}</p>}
      <div style={{ display: "grid", gap: 6, margin: "10px 0", fontSize: 13 }}>
        {(parsed.options || ["Apply least-privilege defensive control", "Keep permissive default", "Disable logging"]).map(
          (o, idx) => (
            <label key={idx} className="row" style={{ padding: 6, borderRadius: 6, background: "var(--r)" }}>
              <input type="radio" name={`opt-${challengeId}`} checked={opt === idx} onChange={() => setOpt(idx)} />
              {o}
            </label>
          ),
        )}
      </div>
      <button className="primary" onClick={() => onComplete({ fixture_target: opt, decision_answer: 0 })}>
        Verify Configuration
      </button>
    </div>
  );
}
