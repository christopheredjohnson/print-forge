import { useState } from "react";
import type { Issue } from "../model/types";
import { useEditor } from "../store";
import type { EngineCheck } from "../useEngineCheck";

export function ChecksPanel({ issues, engine }: { issues: Issue[]; engine: EngineCheck }) {
  const [open, setOpen] = useState(true);
  const applyFix = useEditor((s) => s.applyFix);
  const errors = issues.filter((i) => i.severity === "error").length;
  const warnings = issues.length - errors;

  let status;
  if (engine.status === "offline") status = <span className="badge err">Engine offline — checks incomplete</span>;
  else if (engine.status === "error") status = <span className="badge err">Engine check failed</span>;
  else if (!issues.length && engine.status === "ready") status = <span className="badge ok">All checks pass</span>;

  return (
    <section className="checks" aria-label="Checks">
      <button className="checks-head" onClick={() => setOpen(!open)} aria-expanded={open}>
        <strong>Checks</strong>
        {errors > 0 && <span className="badge err">{errors} to fix</span>}
        {warnings > 0 && <span className="badge warn">{warnings} warning{warnings > 1 ? "s" : ""}</span>}
        {status}
        {engine.status === "checking" && <span className="muted small-text">Checking every record…</span>}
        <span className="spacer" />
        <span className="muted small-text">{open ? "Hide ▾" : "Show ▴"}</span>
      </button>
      {open && engine.status === "error" && <div className="issue"><span className="msg">{engine.error}</span></div>}
      {open &&
        issues.map((issue) => (
          <div className="issue" key={issue.key}>
            <span className={`sev ${issue.severity}`}>{issue.severity === "error" ? "FIX" : "CHECK"}</span>
            <span className="msg">{issue.message}</span>
            <span className="code" title={issue.source === "engine" ? "Reported by the Print Forge engine" : "Studio check"}>{issue.code}</span>
            {issue.fixes.map((fix) => (
              <button key={fix.label} className="small" onClick={() => applyFix(fix.action)}>{fix.label}</button>
            ))}
            {issue.elementId && !issue.fixes.some((f) => f.action.kind === "show") && (
              <button className="small ghost" onClick={() => applyFix({ kind: "show", elementId: issue.elementId, record: issue.record })}>Select</button>
            )}
          </div>
        ))}
    </section>
  );
}
