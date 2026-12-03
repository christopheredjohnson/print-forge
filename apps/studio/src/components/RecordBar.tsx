import { geometry, labelsPerSheet } from "../model/geometry";
import { recordCount, recordName } from "../model/project";
import type { Issue } from "../model/types";
import { track } from "../session";
import { useEditor } from "../store";

export function RecordBar({ issues }: { issues: Issue[] }) {
  const project = useEditor((s) => s.project)!;
  const { record, view, sheet, setRecord, setSheet } = useEditor();
  const total = recordCount(project);

  if (project.kind === "label" && view === "sheet") {
    const sheets = Math.max(1, Math.ceil(total / labelsPerSheet(geometry(project).stock!)));
    const go = (d: number) => setSheet((sheet + d + sheets) % sheets);
    return (
      <div className="record-bar">
        <button className="small" onClick={() => go(-1)} aria-label="Previous sheet">‹</button>
        <span style={{ minWidth: 220, textAlign: "center" }}>Sheet {sheet + 1} of {sheets} · {total} labels</span>
        <button className="small" onClick={() => go(1)} aria-label="Next sheet">›</button>
      </div>
    );
  }

  if (!total) {
    return <div className="record-bar muted">No data yet. Previews show field names.</div>;
  }

  const go = (index: number, via: string) => {
    setRecord(index);
    track("record_viewed", { record: index, via });
  };
  const bad = new Set(issues.filter((i) => i.severity === "error" && i.record !== undefined).map((i) => i.record));
  const warn = new Set(issues.filter((i) => i.severity === "warning" && i.record !== undefined).map((i) => i.record));
  const name = recordName(project, record).replace(/^record \d+ \(|\)$/g, "");

  return (
    <div className="record-bar">
      <button className="small" onClick={() => go((record - 1 + total) % total, "step")} aria-label="Previous record">‹</button>
      <span style={{ minWidth: 220, textAlign: "center" }} aria-live="polite">
        Record <strong>{record + 1}</strong> of {total}: {name}
      </span>
      <button className="small" onClick={() => go((record + 1) % total, "step")} aria-label="Next record">›</button>
      {total <= 60 && (
        <div className="dots">
          {Array.from({ length: total }, (_, i) => (
            <button
              key={i}
              className={`dot ${i === record ? "cur" : ""} ${bad.has(i) ? "bad" : warn.has(i) ? "warn" : ""}`}
              onClick={() => go(i, "dot")}
              title={`${recordName(project, i)}${bad.has(i) ? " — has problems" : ""}`}
              aria-label={`Go to ${recordName(project, i)}${bad.has(i) ? ", has problems" : ""}`}
            />
          ))}
        </div>
      )}
    </div>
  );
}
