import { useEffect, useRef } from "react";
import { addElement, addImage, IMAGE_ACCEPT, insertField, loadData } from "../actions";
import { parseCsv } from "../model/csv";
import { recordObject } from "../model/project";
import { track } from "../session";
import { useEditor } from "../store";
import { toast } from "../toast";

const SAMPLES = { card: "task1-team.csv", label: "task2-recipients.csv" } as const;
const TAGS = { text: "Text", line: "Line", rect: "Box", qr: "QR", image: "Image" } as const;

function ElementsTab() {
  const project = useEditor((s) => s.project)!;
  const selected = useEditor((s) => s.selected);
  const select = useEditor((s) => s.select);
  const imageInput = useRef<HTMLInputElement>(null);
  return (
    <>
      <h3>Add</h3>
      <div className="add-grid">
        <button onClick={() => addElement("text")}>T&nbsp; Text</button>
        <button onClick={() => addElement("line")}>— Line</button>
        <button onClick={() => addElement("rect")}>▭ Box</button>
        <button onClick={() => addElement("qr")}>▦ QR code</button>
        <button onClick={() => imageInput.current?.click()} title="Add a logo or photo (PNG, JPEG or SVG)">🖼 Image</button>
        <input
          ref={imageInput}
          type="file"
          accept={IMAGE_ACCEPT}
          hidden
          aria-label="Image file"
          onChange={(e) => {
            const file = e.target.files?.[0];
            e.target.value = "";
            if (file) void addImage(file);
          }}
        />
      </div>
      <h3>On this {project.kind === "card" ? "card" : "label"}</h3>
      {project.elements.length === 0 && <p className="muted small-text">Nothing here yet. Add text above, or click a field in the Data tab.</p>}
      {project.elements
        .slice()
        .reverse()
        .map((el) => (
          <button key={el.id} className={`layer ${el.id === selected ? "sel" : ""}`} onClick={() => select(el.id)}>
            <span className="kind-tag">{TAGS[el.type]}</span>
            <span className="txt">{el.type === "text" || el.type === "qr" ? el.value.replace(/\n/g, " ") : el.type === "image" ? el.name : ""}</span>
            {el.locked && <span aria-label="locked">🔒</span>}
          </button>
        ))}
    </>
  );
}

function DataTab() {
  const project = useEditor((s) => s.project)!;
  const { record, change, focusField } = useEditor();
  const fileInput = useRef<HTMLInputElement>(null);
  const table = useRef<HTMLTableElement>(null);
  const data = project.data;
  const rec = recordObject(project, record) ?? {};

  useEffect(() => {
    if (!focusField) return;
    table.current?.querySelector<HTMLInputElement>(`input[data-col="${CSS.escape(focusField)}"]`)?.focus();
  }, [focusField, record]);

  const loadSample = async () => {
    const name = SAMPLES[project.kind];
    try {
      const response = await fetch(`samples/${name}`);
      if (!response.ok) throw new Error(`HTTP ${response.status}`);
      loadData(parseCsv(await response.text(), `${name} (sample)`));
    } catch (error) {
      toast(`Couldn't load the sample: ${(error as Error).message}`);
    }
  };

  const editValue = (column: string, value: string) => {
    const index = data!.columns.indexOf(column);
    if (data!.rows[record][index] === value) return;
    change((p) => void (p.data!.rows[record][index] = value), "record_edited", { record, field: column });
  };

  return (
    <>
      <h3>Data source</h3>
      {data ? (
        <div>
          <strong>{data.source}</strong>
          <br />
          <span className="muted">{data.rows.length} records · {data.columns.length} fields</span>
        </div>
      ) : (
        <p className="muted" style={{ margin: 0 }}>No data yet. Load a spreadsheet saved as CSV. Each row becomes one {project.kind === "card" ? "card" : "label"}.</p>
      )}
      <div className="row" style={{ flexWrap: "wrap", gap: 6, marginTop: 8 }}>
        <button className="small" onClick={() => fileInput.current?.click()}>{data ? "Replace CSV…" : "Load CSV file…"}</button>
        <button className="small" onClick={() => void loadSample()}>Use sample data</button>
        <input
          ref={fileInput}
          type="file"
          accept=".csv,text/csv"
          hidden
          onChange={async (e) => {
            const file = e.target.files?.[0];
            e.target.value = "";
            if (file) loadData(parseCsv(await file.text(), file.name));
          }}
        />
      </div>
      {data && (
        <>
          <h3>Fields <span className="note">— click to insert</span></h3>
          <div>
            {data.columns.map((c) => (
              <button key={c} className="chip" title={`Insert {{${c}}}`} onMouseDown={(e) => e.preventDefault()} onClick={() => insertField(c)}>
                {c}
              </button>
            ))}
          </div>
          <h3>Record {record + 1}</h3>
          <table className="rec-table" ref={table}>
            <tbody>
              {data.columns.map((c) => {
                const empty = !rec[c]?.trim() && !project.optional.includes(c);
                return (
                  <tr key={c}>
                    <td><label htmlFor={`rec-${c}`}>{c}</label></td>
                    <td>
                      <input
                        id={`rec-${c}`}
                        key={`${record}:${c}:${rec[c]}`}
                        type="text"
                        data-col={c}
                        defaultValue={rec[c] ?? ""}
                        className={empty ? "empty" : ""}
                        onBlur={(e) => editValue(c, e.target.value)}
                        onKeyDown={(e) => e.key === "Enter" && (e.target as HTMLInputElement).blur()}
                      />
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
          <p className="muted small-text">Edits change the data used for export. Your original file is not modified.</p>
        </>
      )}
    </>
  );
}

export function LeftPanel() {
  const tab = useEditor((s) => s.leftTab);
  const setTab = useEditor((s) => s.setLeftTab);
  const records = useEditor((s) => s.project?.data?.rows.length ?? 0);
  const choose = (next: "elements" | "data") => {
    setTab(next);
    track("tab", { tab: next });
  };
  return (
    <aside className="left">
      <div className="tabs" role="tablist">
        <button role="tab" aria-selected={tab === "elements"} className={tab === "elements" ? "active" : ""} onClick={() => choose("elements")}>Elements</button>
        <button role="tab" aria-selected={tab === "data"} className={tab === "data" ? "active" : ""} onClick={() => choose("data")}>
          Data {records > 0 && <span className="badge ok">{records}</span>}
        </button>
      </div>
      {tab === "elements" ? <ElementsTab /> : <DataTab />}
    </aside>
  );
}
