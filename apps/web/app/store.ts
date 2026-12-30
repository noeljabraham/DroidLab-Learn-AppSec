export type Lab = {
  id: string;
  module: string;
  title: string;
  level: string;
  minutes: number;
  app: string;
  scene: string;
  theory: string;
  objective: string;
  question: string;
  fixture?: { prompt: string; options: string[]; target: number };
  choices: string[];
  answer: number;
  tasks: string[];
  hints: string[];
  check: string;
  weights: number[];
  standard: string;
  refs: string[];
  rubric: string[];
  pass: number;
  requires: string[];
  reset: string;
  evidence: string;
};
export type Attempt = {
  uid: string;
  lab: string;
  date: string;
  score: number;
  mode: string;
  checks: boolean[];
};
export type Draft = {
  step: number;
  ticks: number[];
  hint: number;
  grants: boolean[];
  calc: string;
  value: number;
  pick: number;
  report: string;
  solved: boolean;
  section: string;
};
export type Data = {
  attempts: Attempt[];
  drafts: Record<string, Draft>;
  path: string;
  issued: Record<string, { uid: string; date: string }>;
  active: string;
};
export const fresh = (): Data => ({
  attempts: [],
  drafts: {},
  path: "",
  issued: {},
  active: "",
});
export const empty = (): Draft => ({
  step: 0,
  ticks: [],
  hint: 0,
  grants: [true, true, true, true],
  calc: "",
  value: -1,
  pick: -1,
  report: "",
  solved: false,
  section: "Permissions",
});
export const base = process.env.NEXT_PUBLIC_BASE_PATH || "";
export const repo = process.env.NEXT_PUBLIC_REPOSITORY || "";
export function session() {
  return location.origin === "http://127.0.0.1:8765"
    ? sessionStorage.getItem("session")
    : null;
}
export async function api(
  action: string,
  profile: string,
  lab = "LAB-001",
  args: object = {},
) {
  const res = await fetch("/api/" + action, {
    method: "POST",
    headers: {
      Authorization: "Bearer " + session(),
      "Content-Type": "application/json",
    },
    body: JSON.stringify({ profile, lab, ...args }),
  });
  if (!res.ok)
    throw Error(
      res.status === 403
        ? "Reopen the private local launch link."
        : (await res.json()).detail || "Action failed",
    );
  return action === "frame" ? res.blob() : res.json();
}
export async function store(
  profile: string,
  data?: Data | null,
): Promise<Data> {
  if (session()) {
    if (data !== undefined) {
      await api(data ? "save" : "delete", profile, undefined, { data });
      return data || fresh();
    }
    const { data: saved, attempts } = await api("load", profile);
    const result = saved || fresh();
    result.attempts = [
      ...result.attempts.filter((a: Attempt) => !a.mode.startsWith("Android")),
      ...attempts,
    ].sort((a, b) => a.date.localeCompare(b.date));
    return result;
  }
  return new Promise((resolve, reject) => {
    const db = indexedDB.open("DroidLab", 1);
    db.onupgradeneeded = () => db.result.createObjectStore("profiles");
    db.onerror = () => reject(db.error);
    db.onsuccess = () => {
      const t = db.result.transaction("profiles", "readwrite"),
        s = t.objectStore("profiles");
      const r =
        data === undefined
          ? s.get(profile)
          : data === null
            ? s.delete(profile)
            : s.put(data, profile);
      t.oncomplete = () => {
        db.result.close();
        resolve(data || r.result || fresh());
      };
      t.onabort = () => reject(t.error);
    };
  });
}
export function download(name: string, value: unknown) {
  const a = document.createElement("a");
  a.href = URL.createObjectURL(
    value instanceof Blob
      ? value
      : new Blob([JSON.stringify(value, null, 2)], {
          type: "application/json",
        }),
  );
  a.download = name;
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 2000);
}
export function grade(l: Lab, d: Draft) {
  return l.check === "permissions"
    ? [...d.grants.map((v) => !v), d.solved]
    : [d.value === l.fixture?.target, d.pick === l.answer];
}
export function score(l: Lab, checks: boolean[]) {
  return l.weights.reduce((s, w, i) => s + (checks[i] ? w : 0), 0);
}
export function best(attempts: Attempt[], id: string) {
  return Math.max(
    0,
    ...attempts.filter((a) => a.lab === id).map((a) => a.score),
  );
}
