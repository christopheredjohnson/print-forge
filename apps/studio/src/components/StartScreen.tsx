import { useEffect, useState } from "react";
import { deleteProject, listProjects, saveProject, type ProjectSummary } from "../api";
import { navigate } from "../router";
import { sizeOptions } from "../model/geometry";
import { createProject } from "../model/project";
import type { Kind } from "../model/types";
import { useEditor } from "../store";
import { track } from "../session";

const DEFAULT_NAMES: Record<Kind, string> = { card: "Team business cards", label: "Address labels" };

function CardIllustration() {
  return (
    <svg width="140" height="80" viewBox="0 0 140 80" aria-hidden="true">
      <rect x="2" y="2" width="136" height="76" rx="4" fill="#fff" stroke="#9aa6ba" />
      <rect x="40" y="30" width="80" height="8" rx="2" fill="#2457c5" />
      <rect x="40" y="44" width="56" height="5" rx="2" fill="#9aa6ba" />
      <rect x="40" y="56" width="66" height="5" rx="2" fill="#c8cfdb" />
      <rect x="12" y="12" width="18" height="18" rx="3" fill="#dfe6f3" />
    </svg>
  );
}

function LabelIllustration() {
  const cells = [];
  for (let r = 0; r < 4; r++) for (let c = 0; c < 3; c++) cells.push(<rect key={`${r}-${c}`} x={35 + c * 24} y={8 + r * 11} width="22" height="9" rx="1.5" />);
  return (
    <svg width="140" height="80" viewBox="0 0 140 80" aria-hidden="true">
      <rect x="30" y="2" width="80" height="76" fill="#fff" stroke="#9aa6ba" />
      <g fill="#dfe6f3" stroke="#9aa6ba" strokeWidth=".5">{cells}</g>
    </svg>
  );
}

export function StartScreen() {
  const open = useEditor((s) => s.open);
  const [kind, setKind] = useState<Kind | null>(null);
  const [name, setName] = useState("");
  const [size, setSize] = useState("");
  const [starter, setStarter] = useState(false);
  const [busy, setBusy] = useState(false);
  const [projects, setProjects] = useState<ProjectSummary[] | null>(null);
  const [error, setError] = useState<string | null>(null);

  const refresh = () =>
    listProjects()
      .then((list) => {
        setProjects(list);
        setError(null);
      })
      .catch((e: Error) => setError(e.message));

  useEffect(() => {
    void refresh();
  }, []);

  const choose = (next: Kind) => {
    setKind(next);
    setName(DEFAULT_NAMES[next]);
    setSize(Object.keys(sizeOptions(next))[0]);
  };

  const create = async () => {
    if (!kind) return;
    setBusy(true);
    const project = createProject(kind, name.trim() || "Untitled", size, starter);
    try {
      const stored = await saveProject(project);
      open(project, stored.updated_at);
      track("project_created", { kind, size, starter });
      navigate(`/p/${project.id}`);
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setBusy(false);
    }
  };

  const remove = async (project: ProjectSummary) => {
    if (!window.confirm(`Delete “${project.name}”? This can't be undone.`)) return;
    try {
      await deleteProject(project.id);
      track("project_deleted");
    } catch (e) {
      setError((e as Error).message);
    }
    void refresh();
  };

  return (
    <main className="start">
      <div className="start-wrap">
        <div className="brand">Print Forge Studio</div>
        <p className="muted" style={{ marginTop: 6 }}>
          Create a print template, connect your data, check every record, and export a print-ready PDF.
        </p>
        {error && <div className="callout error">{error}</div>}

        <div className="kind-cards">
          <button className={`kind ${kind === "card" ? "selected" : ""}`} onClick={() => choose("card")} aria-pressed={kind === "card"}>
            <div className="ill"><CardIllustration /></div>
            <strong>Business cards</strong>
            <span className="muted">One card per person. Trim, bleed and safe area set up for you.</span>
          </button>
          <button className={`kind ${kind === "label" ? "selected" : ""}`} onClick={() => choose("label")} aria-pressed={kind === "label"}>
            <div className="ill"><LabelIllustration /></div>
            <strong>Sheet labels</strong>
            <span className="muted">Design one label; every row of your list fills the sheet.</span>
          </button>
        </div>

        {kind && (
          <form
            className="setup"
            onSubmit={(e) => {
              e.preventDefault();
              void create();
            }}
          >
            <h2>{kind === "card" ? "New business cards" : "New sheet labels"}</h2>
            <div className="grid2" style={{ marginTop: 6 }}>
              <div>
                <label className="field" htmlFor="setup-name">Project name</label>
                <input id="setup-name" type="text" value={name} onChange={(e) => setName(e.target.value)} autoFocus />
              </div>
              <div>
                <label className="field" htmlFor="setup-size">{kind === "card" ? "Card size" : "Label stock"}</label>
                <select id="setup-size" value={size} onChange={(e) => setSize(e.target.value)}>
                  {Object.entries(sizeOptions(kind)).map(([key, option]) => (
                    <option key={key} value={key}>{option.label}</option>
                  ))}
                </select>
              </div>
            </div>
            <label className="field">Start from</label>
            <div className="row">
              <label><input type="radio" name="start" checked={!starter} onChange={() => setStarter(false)} /> Blank</label>
              <label style={{ marginLeft: 16 }}><input type="radio" name="start" checked={starter} onChange={() => setStarter(true)} /> Starter layout</label>
            </div>
            <div className="row" style={{ marginTop: 18, justifyContent: "flex-end" }}>
              <button className="primary" type="submit" disabled={busy}>{busy ? "Creating…" : "Create project"}</button>
            </div>
          </form>
        )}

        {projects && projects.length > 0 && (
          <section style={{ marginTop: 28 }}>
            <h3>Your projects</h3>
            {projects.map((p) => (
              <div className="saved-item" key={p.id}>
                <div>
                  <strong>{p.name}</strong>
                  <br />
                  <span className="muted small-text">
                    {p.kind === "label" ? "Sheet labels" : "Business cards"} · saved {new Date(p.updated_at).toLocaleString()}
                  </span>
                </div>
                <div className="row">
                  <button className="small" onClick={() => navigate(`/p/${p.id}`)}>Open</button>
                  <button className="small ghost danger" onClick={() => void remove(p)}>Delete</button>
                </div>
              </div>
            ))}
          </section>
        )}
      </div>
    </main>
  );
}
