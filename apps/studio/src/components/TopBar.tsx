import { useEffect, useState } from "react";
import { saveCurrent } from "../actions";
import { sizeLabel } from "../model/geometry";
import type { Issue, Units } from "../model/types";
import { navigate } from "../router";
import { track } from "../session";
import { isDirty, useEditor } from "../store";

export function TopBar({ issues, onExport }: { issues: Issue[]; onExport: () => void }) {
  const project = useEditor((s) => s.project)!;
  const dirty = useEditor(isDirty);
  const { savedAt, units, setUnits, undo, redo, past, future, change } = useEditor();
  const [name, setName] = useState(project.name);
  useEffect(() => setName(project.name), [project.name]);
  const errors = issues.filter((i) => i.severity === "error").length;

  const leave = () => {
    if (dirty && !window.confirm("You have unsaved changes. Leave without saving?")) return;
    track("left_editor", { dirty });
    useEditor.getState().close();
    navigate("/");
  };

  return (
    <header className="topbar">
      <button className="ghost small" onClick={leave}>◀ Projects</button>
      <input
        className="name"
        type="text"
        aria-label="Project name"
        value={name}
        onChange={(e) => setName(e.target.value)}
        onBlur={() => {
          const next = name.trim() || "Untitled";
          if (next !== project.name) change((p) => void (p.name = next), "renamed");
          else setName(project.name);
        }}
        onKeyDown={(e) => e.key === "Enter" && (e.target as HTMLInputElement).blur()}
      />
      <span className="muted small-text" style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>{sizeLabel(project)}</span>
      <div className="spacer" />
      <label className="muted small-text">
        Units{" "}
        <select value={units} onChange={(e) => setUnits(e.target.value as Units)} style={{ width: "auto", padding: "2px 6px" }}>
          <option value="in">inches</option>
          <option value="mm">mm</option>
        </select>
      </label>
      <button className="ghost small" onClick={undo} disabled={!past.length} title="Undo (⌘Z)">↶ Undo</button>
      <button className="ghost small" onClick={redo} disabled={!future.length} title="Redo (⇧⌘Z)">↷ Redo</button>
      <span className={`save-state ${dirty ? "dirty" : ""}`}>
        {dirty ? "● Unsaved changes" : savedAt ? `Saved ${new Date(savedAt).toLocaleTimeString([], { hour: "numeric", minute: "2-digit" })}` : "Saved"}
      </span>
      <button onClick={() => void saveCurrent()} title="Save (⌘S)">Save</button>
      <button className="primary" onClick={onExport}>
        Export PDF {errors > 0 && <span className="badge err" title={`${errors} issue(s) to fix`}>{errors}</span>}
      </button>
    </header>
  );
}
