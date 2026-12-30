import { useEffect, useState } from "react";
import type { Attempt, Data } from "./store";
import { Button } from "./button";

type Access = { url: string; token: string; owner: string };
type Summary = {
  assignments: string[][];
  reviews: string[][];
  certificates: string[][];
};
async function request(a: Access, path: string, body?: object) {
  const r = await fetch(a.url + path, {
    redirect: "error",
    referrerPolicy: "no-referrer",
    method: body ? "POST" : "GET",
    headers: {
      Authorization: "Bearer " + a.token,
      "Content-Type": "application/json",
    },
    body: body ? JSON.stringify(body) : undefined,
    signal: AbortSignal.timeout(10000),
  });
  if (!r.ok)
    throw Error(
      r.status === 409
        ? "Conflicting record preserved. Contact the instructor."
        : "Classroom request failed (" + r.status + ")",
    );
  return r.json();
}
export function useClassroom(profile: string, attempts: Attempt[]) {
  const [access, set] = useState<Access>(),
    [status, tell] = useState("Sync off"),
    [summary, S] = useState<Summary>();
  const active = access?.owner === profile ? access : undefined;
  useEffect(() => {
    if (!active) return;
    let cancelled = false,
      timer: ReturnType<typeof setTimeout>;
    async function sync() {
      if (!active) return;
      try {
        const snapshot = await request(active, "/overview");
        if (!snapshot.assignments) throw Error("Student credential required");
        for (let i = 0; i < attempts.length && !cancelled; i += 200) {
          await request(
            active,
            "/sync",
            attempts
              .slice(i, i + 200)
              .map(({ uid, lab, mode, score }) => ({ uid, lab, mode, score })),
          );
        }
        if (!cancelled) {
          S(snapshot);
          tell("Classroom synced · " + attempts.length + " attempts");
        }
      } catch (e) {
        if (!cancelled) tell(String(e) + " · local data retained");
      }
      if (!cancelled) timer = setTimeout(sync, 60000);
    }
    sync();
    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  }, [active, attempts]);
  return {
    status: active ? status : "Sync off",
    summary: active ? summary : undefined,
    active,
    connect: (a?: Access) => {
      set(a);
      tell(a ? "Syncing…" : "Sync off");
      S(undefined);
    },
  };
}
export function Classroom({
  sync,
  profile,
  data,
}: {
  sync: ReturnType<typeof useClassroom>;
  profile: string;
  data: Data;
}) {
  const [message, M] = useState("");
  return (
    <div className="box">
      <h3>Optional classroom</h3>
      <p>{sync.status}</p>
      {!sync.active ? (
        <form
          onSubmit={(e) => {
            e.preventDefault();
            try {
              const f = new FormData(e.currentTarget),
                url = new URL(String(f.get("server")));
              if (
                url.protocol !== "https:" &&
                !(
                  url.protocol === "http:" &&
                  ["127.0.0.1", "localhost"].includes(url.hostname)
                )
              )
                throw Error("Use HTTPS or loopback.");
              if (
                url.pathname !== "/" ||
                url.search ||
                url.hash ||
                url.username ||
                url.password
              )
                throw Error("Enter only the classroom origin.");
              if (
                confirm(
                  "Share all existing and future attempt IDs, lab IDs, scores and evidence types with " +
                    url.origin +
                    " for this session?",
                )
              )
                sync.connect({
                  url: url.origin,
                  owner: profile,
                  token: String(f.get("key")),
                });
            } catch (e) {
              M(String(e));
            }
          }}
        >
          <input
            aria-label="Classroom URL"
            type="url"
            name="server"
            placeholder="http://127.0.0.1:8787"
            required
          />
          <input
            aria-label="Student credential"
            name="key"
            type="password"
            autoComplete="off"
            placeholder="Student credential"
            required
          />
          <Button>Enable session sync</Button>
        </form>
      ) : (
        <>
          <button onClick={() => sync.connect()}>Disconnect</button>
          {sync.summary &&
            Object.entries(sync.summary).map(([name, rows]) => (
              <div key={name}>
                <h3>{name}</h3>
                {rows.map((row, i) => (
                  <p key={i}>{row.join(" · ")}</p>
                ))}
              </div>
            ))}
          {Object.entries(data.drafts)
            .filter(([, d]) => d.report.trim())
            .map(([lab, d]) => (
              <button
                key={lab}
                onClick={async () => {
                  if (
                    !sync.active ||
                    !confirm(
                      "Share the " +
                        lab +
                        " written report with this classroom?",
                    )
                  )
                    return;
                  try {
                    await request(sync.active, "/sync", [
                      {
                        lab,
                        uid: crypto.randomUUID(),
                        report: d.report,
                        score: 0,
                        mode: "Report",
                      },
                    ]);
                    M("Report delivered for review.");
                  } catch (e) {
                    M(String(e));
                  }
                }}
              >
                Send {lab} report for review
              </button>
            ))}
        </>
      )}
      <output>{message}</output>
    </div>
  );
}
