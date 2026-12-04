/** Moderated-session instrumentation (docs/studio/prototype-test-plan.md).
 * Events stay in this browser's local storage until the moderator downloads them. */
import { useSyncExternalStore } from "react";

export interface SessionEvent {
  t: string;
  type: string;
  task: string | null;
  [key: string]: unknown;
}

interface Session {
  participant: string;
  activeTask: string | null;
  taskStart: number | null;
  events: SessionEvent[];
}

const KEY = "pf-studio-session";
const listeners = new Set<() => void>();

function load(): Session {
  try {
    const raw = localStorage.getItem(KEY);
    if (raw) return JSON.parse(raw) as Session;
  } catch {
    /* storage unavailable */
  }
  return { participant: "", activeTask: null, taskStart: null, events: [] };
}

let session: Session = typeof localStorage === "undefined" ? { participant: "", activeTask: null, taskStart: null, events: [] } : load();

function commit(next: Session) {
  session = next;
  try {
    localStorage.setItem(KEY, JSON.stringify(session));
  } catch {
    /* keep in memory */
  }
  listeners.forEach((listener) => listener());
}

export function track(type: string, detail: Record<string, unknown> = {}) {
  commit({ ...session, events: [...session.events, { t: new Date().toISOString(), type, task: session.activeTask, ...detail }] });
}

export function setParticipant(participant: string) {
  commit({ ...session, participant });
}

export function startTask(task: string) {
  session = { ...session, activeTask: task, taskStart: Date.now() };
  track("task_start", { participant: session.participant });
}

export function resetSession() {
  commit({ participant: "", activeTask: null, taskStart: null, events: [] });
}

export function useSession(): Session {
  return useSyncExternalStore(
    (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    () => session,
  );
}

export interface TaskSummary {
  outcome: string | null;
  seconds_to_first_pdf: number | null;
  seconds_to_first_correct_pdf: number | null;
  pdfs_created: number;
  exports_blocked_by_errors: number;
  assists: number;
}

/** Per-task metrics. A PDF counts when the engine produced it; "correct" is
 * the moderator's judgement of the most recent PDF against the task checklist. */
export function summarize(events: SessionEvent[]): Record<string, TaskSummary> {
  const tasks: Record<string, TaskSummary & { start: number; lastPdf: number | null }> = {};
  for (const event of events) {
    if (!event.task) continue;
    const ms = Date.parse(event.t);
    if (event.type === "task_start") {
      tasks[event.task] = { start: ms, lastPdf: null, outcome: null, seconds_to_first_pdf: null, seconds_to_first_correct_pdf: null, pdfs_created: 0, exports_blocked_by_errors: 0, assists: 0 };
      continue;
    }
    const task = tasks[event.task];
    if (!task) continue;
    const seconds = (at: number) => Math.round((at - task.start) / 1000);
    if (event.type === "pdf_created") {
      task.pdfs_created++;
      task.lastPdf = ms;
      task.seconds_to_first_pdf ??= seconds(ms);
    }
    if (event.type === "export_blocked") task.exports_blocked_by_errors++;
    if (event.type === "assist") task.assists++;
    if (event.type === "task_outcome") {
      task.outcome = String(event.outcome);
      if (event.outcome === "correct" && task.lastPdf !== null) task.seconds_to_first_correct_pdf ??= seconds(task.lastPdf);
    }
  }
  return Object.fromEntries(Object.entries(tasks).map(([key, { start: _start, lastPdf: _last, ...summary }]) => [key, summary]));
}

export function sessionExport(): string {
  return JSON.stringify({ participant: session.participant || "unknown", exported_at: new Date().toISOString(), summary: summarize(session.events), events: session.events }, null, 2);
}
