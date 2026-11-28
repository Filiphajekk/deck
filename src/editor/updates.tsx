// In-app updates: the "Updates" section in Settings and the banner shown when the
// background check finds a new version. The backend does the work (src-tauri/src/updater.rs).
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { CheckCircle2, Download, LoaderCircle, RefreshCw, X } from "lucide-react";
import { useEffect, useState } from "react";
import { useT } from "../i18n";
import { errorText } from "./errorText";
import { Btn, Toggle } from "./ui";

export interface UpdateInfo {
  version: string;
  currentVersion: string;
  notes: string;
  date: string | null;
}

type Phase =
  | { kind: "idle" }
  | { kind: "checking" }
  | { kind: "upToDate" }
  | { kind: "downloading"; percent: number }
  | { kind: "installing" }
  | { kind: "error"; message: string };

interface UpdateState {
  current: string;
  available: UpdateInfo | null;
  phase: Phase;
}

// One state for the whole editor (banner and Settings show the same thing).
let state: UpdateState = { current: "", available: null, phase: { kind: "idle" } };
const subscribers = new Set<(s: UpdateState) => void>();
let started = false;

function setState(patch: Partial<UpdateState>) {
  state = { ...state, ...patch };
  subscribers.forEach((f) => f(state));
}

function start() {
  if (started) return;
  started = true;
  invoke<{ currentVersion: string; available: UpdateInfo | null }>("update_status")
    .then((s) => setState({ current: s.currentVersion, available: s.available }))
    .catch(() => {});
  void listen<UpdateInfo>("update:available", (e) => setState({ available: e.payload }));
  void listen<number>("update:progress", (e) =>
    setState({ phase: { kind: "downloading", percent: e.payload } }),
  );
  void listen("update:installing", () => setState({ phase: { kind: "installing" } }));
}

function useUpdate(): UpdateState {
  const [s, set] = useState(state);
  useEffect(() => {
    start();
    subscribers.add(set);
    set(state);
    return () => {
      subscribers.delete(set);
    };
  }, []);
  return s;
}

async function checkNow() {
  setState({ phase: { kind: "checking" } });
  try {
    const found = await invoke<UpdateInfo | null>("update_check");
    setState({ available: found, phase: found ? { kind: "idle" } : { kind: "upToDate" } });
  } catch (e) {
    setState({ phase: { kind: "error", message: String(e) } });
  }
}

async function installNow() {
  setState({ phase: { kind: "downloading", percent: 0 } });
  try {
    // On success the app closes and the installer starts the new version.
    await invoke("update_install");
  } catch (e) {
    setState({ phase: { kind: "error", message: String(e) } });
  }
}

function busy(p: Phase) {
  return p.kind === "checking" || p.kind === "downloading" || p.kind === "installing";
}

function Progress({ phase }: { phase: Phase }) {
  const t = useT();
  if (phase.kind === "downloading") {
    return (
      <div className="space-y-1">
        <p className="flex items-center gap-1.5 text-xs text-sky-300">
          <LoaderCircle size={12} className="animate-spin" />
          {t("update.downloading", { percent: phase.percent })}
        </p>
        <div className="h-1.5 w-full overflow-hidden rounded-full bg-neutral-800">
          <div
            className="h-full bg-sky-500 transition-all"
            style={{ width: `${phase.percent}%` }}
          />
        </div>
      </div>
    );
  }
  if (phase.kind === "installing") {
    return (
      <p className="flex items-center gap-1.5 text-xs text-sky-300">
        <LoaderCircle size={12} className="animate-spin" />
        {t("update.installing")}
      </p>
    );
  }
  return null;
}

/** Section in Settings: version, automatic checks, check and install buttons, notes. */
export function UpdateSection({
  checkUpdates,
  onCheckUpdates,
}: {
  checkUpdates: boolean;
  onCheckUpdates: (v: boolean) => void;
}) {
  const t = useT();
  const s = useUpdate();
  const { phase, available } = s;
  return (
    <div className="space-y-3">
      <p className="text-sm text-neutral-300">
        {t("update.current", { version: s.current || "…" })}
      </p>
      <Toggle
        checked={checkUpdates}
        onChange={onCheckUpdates}
        label={t("update.auto")}
        hint={t("update.autoHint")}
      />
      <div className="flex flex-wrap items-center gap-2">
        <Btn onClick={checkNow} disabled={busy(phase)}>
          {phase.kind === "checking" ? (
            <LoaderCircle size={15} className="animate-spin" />
          ) : (
            <RefreshCw size={15} />
          )}
          {t("update.check")}
        </Btn>
        {available && (
          <Btn variant="primary" onClick={installNow} disabled={busy(phase)}>
            <Download size={15} /> {t("update.install", { version: available.version })}
          </Btn>
        )}
      </div>
      {phase.kind === "upToDate" && !available && (
        <p className="flex items-center gap-1.5 text-sm text-emerald-400">
          <CheckCircle2 size={15} /> {t("update.upToDate")}
        </p>
      )}
      {phase.kind === "error" && (
        <p className="text-sm break-words text-rose-400">
          {t("update.failed")} {errorText(t, phase.message)}
        </p>
      )}
      <Progress phase={phase} />
      {available && <Notes info={available} />}
    </div>
  );
}

function Notes({ info }: { info: UpdateInfo }) {
  const t = useT();
  return (
    <div className="rounded-lg border border-neutral-800 bg-neutral-950/60 p-3">
      <p className="mb-1 text-xs font-semibold text-neutral-400">
        {t("update.whatsNew", { version: info.version })}
      </p>
      <pre className="max-h-64 overflow-y-auto font-sans text-sm whitespace-pre-wrap text-neutral-300">
        {info.notes || t("update.noNotes")}
      </pre>
    </div>
  );
}

/** Thin bar under the header when a new version was found in the background. */
export function UpdateBanner({ onOpenSettings }: { onOpenSettings: () => void }) {
  const t = useT();
  const { available, phase } = useUpdate();
  const [hidden, setHidden] = useState<string | null>(null);
  if (!available || hidden === available.version) return null;
  return (
    <div className="flex items-center gap-3 border-b border-sky-900/60 bg-sky-950/50 px-4 py-2 text-sm text-sky-100">
      <Download size={15} className="shrink-0 text-sky-300" />
      <span className="flex-1">
        {t("update.banner", { version: available.version, current: available.currentVersion })}
      </span>
      {busy(phase) ? (
        <div className="w-56">
          <Progress phase={phase} />
        </div>
      ) : (
        <>
          <Btn small variant="ghost" onClick={onOpenSettings}>
            {t("update.details")}
          </Btn>
          <Btn small variant="primary" onClick={installNow}>
            {t("update.installShort")}
          </Btn>
          <button
            className="text-sky-300 hover:text-white"
            title={t("update.later")}
            onClick={() => setHidden(available.version)}
          >
            <X size={15} />
          </button>
        </>
      )}
    </div>
  );
}
