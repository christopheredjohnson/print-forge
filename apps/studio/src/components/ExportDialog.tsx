import { useEffect, useRef, useState } from "react";
import { ApiError, renderJob, type CheckResponse, type Diagnostic } from "../api";
import { geometry, labelsPerSheet } from "../model/geometry";
import { imageUrl, UPLOAD_PREFIX } from "../model/image";
import { recordCount, recordName } from "../model/project";
import { buildJob, buildTemplate, cliCommand, datasetFile, defaultPrintReady, slug } from "../model/template";
import type { Issue } from "../model/types";
import { track } from "../session";
import { useEditor } from "../store";
import type { EngineCheck } from "../useEngineCheck";
import { Modal } from "./Modal";

function download(name: string, blob: Blob) {
  const a = document.createElement("a");
  a.href = URL.createObjectURL(blob);
  a.download = name;
  document.body.appendChild(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(a.href), 2000);
}

/** Explain why the engine refused to render, using its first error. */
function renderRefusal(check: CheckResponse): string {
  const all = [...check.diagnostics, ...check.rows.flatMap((row) => row.diagnostics)];
  const first = all.find((d) => d.severity === "error")?.message ?? check.rows.find((row) => row.layout)?.layout?.message;
  return `The engine couldn't create this PDF${printReadyHint(all)}${first ? `: ${first}` : "."} Fix it, or close this dialog and check the Checks panel.`;
}

function printReadyHint(diagnostics: Diagnostic[]): string {
  return diagnostics.some((d) => d.phase === "preflight") ? " with these print-ready settings" : "";
}

export function ExportDialog({ issues, engine, onClose }: { issues: Issue[]; engine: EngineCheck; onClose: () => void }) {
  const project = useEditor((s) => s.project)!;
  const record = useEditor((s) => s.record);
  const applyFix = useEditor((s) => s.applyFix);
  const isCard = project.kind === "card";
  const total = recordCount(project);
  const [printReady, setPrintReady] = useState(defaultPrintReady(project));
  const [scope, setScope] = useState<"all" | "current">("all");
  const [busy, setBusy] = useState(false);
  const [pdf, setPdf] = useState<{ url: string; blob: Blob } | null>(null);
  const [error, setError] = useState<string | null>(null);
  const opened = useRef(false);

  const images = [...new Set(project.elements.flatMap((e) => (e.type === "image" ? [e.src] : [])))];
  const errors = issues.filter((i) => i.severity === "error");
  const warnings = issues.filter((i) => i.severity === "warning");
  const engineReady = engine.status === "ready" && engine.checked === project;
  const blocked = errors.length > 0;

  useEffect(() => {
    if (opened.current) return;
    opened.current = true;
    track("export_opened", { errors: errors.length, warnings: warnings.length });
    if (blocked) track("export_blocked", { errors: errors.map((e) => e.code) });
  }, [blocked, errors, warnings]);

  useEffect(() => () => {
    if (pdf) URL.revokeObjectURL(pdf.url);
  }, [pdf]);

  const records = scope === "current" && total ? [record] : undefined;
  const count = records ? 1 : Math.max(total, 1);
  const summary = isCard
    ? `${count} card${count === 1 ? "" : "s"}`
    : `${total} label${total === 1 ? "" : "s"} on ${Math.max(1, Math.ceil(total / labelsPerSheet(geometry(project).stock!)))} sheet(s)`;

  const create = async () => {
    setBusy(true);
    setError(null);
    try {
      const blob = await renderJob(buildJob(project, { printReady, records }));
      setPdf((previous) => {
        if (previous) URL.revokeObjectURL(previous.url);
        return { url: URL.createObjectURL(blob), blob };
      });
      track("pdf_created", { print_ready: printReady, scope, records: count });
    } catch (e) {
      const message = e instanceof ApiError && e.check ? renderRefusal(e.check) : (e as Error).message;
      setError(message);
      track("pdf_failed", { message });
    } finally {
      setBusy(false);
    }
  };

  if (blocked) {
    return (
      <Modal title="Export PDF" onClose={onClose} footer={<><button onClick={onClose}>Back to editing</button><button className="primary" disabled>Create PDF</button></>}>
        <div className="callout error">
          <strong>{errors.length} problem{errors.length > 1 ? "s" : ""} must be fixed before export.</strong> A printer would reject or mis-print this file.
        </div>
        <ul>
          {errors.slice(0, 8).map((issue) => (
            <li key={issue.key} style={{ marginBottom: 6 }}>
              {issue.message}{" "}
              {issue.fixes[0] && (
                <button className="small" onClick={() => { applyFix(issue.fixes[0].action); onClose(); }}>{issue.fixes[0].label}</button>
              )}
            </li>
          ))}
          {errors.length > 8 && <li className="muted">…and {errors.length - 8} more in the Checks panel</li>}
        </ul>
      </Modal>
    );
  }

  const footer = pdf ? (
    <>
      <span className="muted small-text" style={{ marginRight: "auto" }}>Made by the Print Forge engine — this is the file the printer gets.</span>
      <button onClick={() => setPdf(null)}>Change options</button>
      <button className="primary" onClick={() => { download(`${slug(project.name)}.pdf`, pdf.blob); track("pdf_downloaded"); }}>Download PDF</button>
    </>
  ) : (
    <>
      <button onClick={onClose}>Cancel</button>
      <button className="primary" onClick={() => void create()} disabled={busy || !engineReady}>
        {busy ? "Creating PDF…" : engineReady ? "Create PDF" : "Waiting for checks…"}
      </button>
    </>
  );

  return (
    <Modal title="Export PDF" onClose={onClose} footer={footer}>
      {error && <div className="callout error">{error}</div>}
      {(engine.status === "offline" || engine.status === "error") && (
        <div className="callout error">The Print Forge engine can't be reached, so this job can't be checked or rendered. {engine.error}</div>
      )}
      {pdf ? (
        <>
          <div className="callout ok"><strong>PDF ready:</strong> {summary}{printReady ? ", print-ready (PDF/X-4)" : ""}. Check every page before downloading.</div>
          <iframe className="pdf-frame" src={pdf.url} title="PDF proof" />
        </>
      ) : (
        <>
          <div className="callout ok"><strong>Ready:</strong> {summary}. Every record was laid out by the engine without problems.</div>
          {warnings.length > 0 && <div className="callout warn">{warnings.length} warning{warnings.length > 1 ? "s" : ""}: {warnings.slice(0, 3).map((w) => w.message).join(" · ")}</div>}
          <h3>Options</h3>
          <label style={{ display: "block" }}>
            <input type="checkbox" checked={printReady} onChange={(e) => setPrintReady(e.target.checked)} /> Print-ready for a commercial printer (PDF/X-4, embedded fonts)
          </label>
          {isCard && total > 1 && (
            <>
              <label style={{ display: "block", marginTop: 6 }}>
                <input type="radio" name="scope" checked={scope === "all"} onChange={() => setScope("all")} /> All {total} cards
              </label>
              <label style={{ display: "block" }}>
                <input type="radio" name="scope" checked={scope === "current"} onChange={() => setScope("current")} /> Only {recordName(project, record)}
              </label>
            </>
          )}
          <details style={{ marginTop: 14 }}>
            <summary className="muted">For developers: template &amp; command line</summary>
            <div className="row" style={{ margin: "8px 0", gap: 6 }}>
              <button className="small" onClick={() => { download(`${slug(project.name)}.json`, new Blob([JSON.stringify(buildTemplate(project), null, 2) + "\n"], { type: "application/json" })); track("template_downloaded"); }}>Download template (.json)</button>
              <button className="small" onClick={() => { const d = datasetFile(project); download(d.name, new Blob([d.text], { type: d.type })); track("data_downloaded"); }}>Download data</button>
              {images.map((src) => {
                const file = src.slice(UPLOAD_PREFIX.length);
                return <a key={src} className="button small" href={imageUrl(project.id, src)} download={file} title="Save into examples/uploads/">Download {file}</a>;
              })}
            </div>
            <pre className="cmd">{cliCommand(project, printReady)}</pre>
          </details>
        </>
      )}
    </Modal>
  );
}
