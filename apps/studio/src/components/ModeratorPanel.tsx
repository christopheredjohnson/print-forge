import { useEffect, useState } from "react";
import { deleteProject, listProjects } from "../api";
import { navigate } from "../router";
import { resetSession, sessionExport, setParticipant, startTask, summarize, track, useSession } from "../session";
import { useEditor } from "../store";
import { toast } from "../toast";

const TASKS = [
  ["T1", "T1 · Business cards"],
  ["T2", "T2 · Labels"],
  ["T3", "T3 · Reopen & reprint"],
] as const;

export function ModeratorPanel({ onHide }: { onHide: () => void }) {
  const session = useSession();
  const [task, setTask] = useState<string>(session.activeTask ?? "T1");
  const [now, setNow] = useState(Date.now());
  const [note, setNote] = useState("");
  const [running, setRunning] = useState(false);

  useEffect(() => {
    if (!running) return;
    const id = setInterval(() => setNow(Date.now()), 500);
    return () => clearInterval(id);
  }, [running]);

  const seconds = running && session.taskStart ? Math.floor((now - session.taskStart) / 1000) : 0;
  const clock = `${String(Math.floor(seconds / 60)).padStart(2, "0")}:${String(seconds % 60).padStart(2, "0")}`;
  const stats = summarize(session.events)[task];

  const newParticipant = async () => {
    if (!window.confirm("Start a new participant? This clears the event log and deletes every saved Studio project. Download the log first.")) return;
    try {
      const projects = await listProjects();
      await Promise.all(projects.map((p) => deleteProject(p.id)));
    } catch (e) {
      toast(`Couldn't clear projects: ${(e as Error).message}`);
    }
    resetSession();
    setRunning(false);
    useEditor.getState().close();
    navigate("/");
  };

  return (
    <div className="mod" role="complementary" aria-label="Moderator panel">
      <div className="row" style={{ justifyContent: "space-between" }}>
        <strong>Moderator</strong>
        <button onClick={onHide}>Hide</button>
      </div>
      <div className="grid2" style={{ marginTop: 8 }}>
        <input type="text" placeholder="Participant (P01)" value={session.participant} onChange={(e) => setParticipant(e.target.value)} aria-label="Participant ID" />
        <select value={task} onChange={(e) => setTask(e.target.value)} aria-label="Task">
          {TASKS.map(([key, label]) => <option key={key} value={key}>{label}</option>)}
        </select>
      </div>
      <div className="row" style={{ marginTop: 8, justifyContent: "space-between" }}>
        <span className="timer">{clock}</span>
        <button onClick={() => { startTask(task); setRunning(true); setNow(Date.now()); }}>Start task</button>
      </div>
      <div className="row" style={{ marginTop: 8, flexWrap: "wrap", gap: 4 }}>
        <button onClick={() => { track("task_outcome", { outcome: "correct" }); setRunning(false); }}>✓ Correct PDF</button>
        <button onClick={() => track("task_outcome", { outcome: "incorrect" })}>✗ Incorrect PDF</button>
        <button onClick={() => { track("task_outcome", { outcome: "gave_up" }); setRunning(false); }}>Gave up</button>
        <button onClick={() => { const text = window.prompt("Assist level and what was said (e.g. 'L2: pointed to Data tab')"); if (text !== null) track("assist", { note: text }); }}>+ Assist</button>
      </div>
      <textarea
        placeholder="Observation (Enter to log)"
        value={note}
        onChange={(e) => setNote(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter" && !e.shiftKey) {
            e.preventDefault();
            if (note.trim()) track("note", { note: note.trim() });
            setNote("");
          }
        }}
        style={{ marginTop: 8, minHeight: 40 }}
      />
      <div className="row" style={{ marginTop: 6, justifyContent: "space-between" }}>
        <span style={{ color: "#aab3c5" }}>{stats ? `PDFs ${stats.pdfs_created} · blocked ${stats.exports_blocked_by_errors} · assists ${stats.assists}` : ""}</span>
      </div>
      <div className="row" style={{ marginTop: 6, gap: 4, justifyContent: "flex-end" }}>
        <button onClick={() => void newParticipant()}>New participant</button>
        <button onClick={() => {
          const a = document.createElement("a");
          a.href = URL.createObjectURL(new Blob([sessionExport()], { type: "application/json" }));
          a.download = `studio-session-${(session.participant || "unknown").replace(/[^A-Za-z0-9-]/g, "")}-${new Date().toISOString().slice(0, 10)}.json`;
          a.click();
          setTimeout(() => URL.revokeObjectURL(a.href), 2000);
        }}>Download log</button>
      </div>
      <div className="log">
        {session.events.slice(-30).reverse().map((e, i) => (
          <div key={i}>{e.t.slice(11, 19)} {e.type}{e.note ? ` — ${String(e.note)}` : ""}{e.outcome ? ` — ${String(e.outcome)}` : ""}</div>
        ))}
      </div>
    </div>
  );
}
