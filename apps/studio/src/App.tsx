import { useEffect, useState } from "react";
import { loadProject } from "./api";
import { Editor } from "./components/Editor";
import { ModeratorPanel } from "./components/ModeratorPanel";
import { StartScreen } from "./components/StartScreen";
import { migrateProject } from "./model/project";
import { navigate, useRoute } from "./router";
import { useEditor } from "./store";
import { track } from "./session";
import { useToast } from "./toast";

function ProjectRoute({ id }: { id: string }) {
  const current = useEditor((s) => s.project?.id);
  const open = useEditor((s) => s.open);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (current === id) return;
    let cancelled = false;
    setError(null);
    loadProject(id)
      .then((stored) => {
        if (cancelled) return;
        const project = migrateProject(stored.project);
        if (!project) throw new Error("This project was saved by an incompatible version of Studio.");
        open(project, stored.updated_at);
        track("project_opened", { kind: project.kind });
      })
      .catch((e: Error) => !cancelled && setError(e.message));
    return () => {
      cancelled = true;
    };
  }, [id, current, open]);

  if (error) {
    return (
      <div className="center-msg">
        <h2>Couldn't open this project</h2>
        <p className="muted">{error}</p>
        <button onClick={() => navigate("/")}>Back to projects</button>
      </div>
    );
  }
  return current === id ? <Editor /> : <div className="center-msg muted">Opening project…</div>;
}

export function App() {
  const route = useRoute();
  const toastMessage = useToast((s) => s.message);
  const [moderator, setModerator] = useState(() => new URLSearchParams(window.location.search).has("moderator"));

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.shiftKey && e.key.toLowerCase() === "m") {
        e.preventDefault();
        setModerator((on) => !on);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const match = /^\/p\/([A-Za-z0-9-]+)$/.exec(route);
  return (
    <>
      {match ? <ProjectRoute id={match[1]} /> : <StartScreen />}
      {moderator && <ModeratorPanel onHide={() => setModerator(false)} />}
      {toastMessage && <div className="toast" role="status">{toastMessage}</div>}
    </>
  );
}
