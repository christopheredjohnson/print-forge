import { describe, expect, it } from "vitest";
import type { CheckResponse } from "../api";
import { useEditor } from "../store";
import { allIssues } from "./checks";
import { geometry } from "./geometry";
import { effectiveDpi, imageUrl, initialImageSize, sizeAtDpi } from "./image";
import { createProject, describeElement, isProject, newElement } from "./project";
import { buildJob, buildTemplate, cliCommand } from "./template";
import type { ImageElement, Project } from "./types";

/** A 600 × 300 px logo, 1 × 0.5 in at the top-left of the safe area: 600 DPI. */
const logo = (over: Partial<ImageElement> = {}): ImageElement => ({
  id: "logo", type: "image", x: 0.25, y: 0.25, w: 1, h: 0.5, locked: false,
  src: "uploads/0123456789abcdef.png", format: "png", name: "acme-logo.png", naturalW: 600, naturalH: 300, fit: "contain", keepAspect: true,
  ...over,
});

function card(...elements: ImageElement[]): Project {
  const p = createProject("card", "Cards", "us", false);
  p.elements = elements;
  return p;
}

type Elements = { elements: Record<string, unknown>[] }[];
const num = (value: unknown) => (value as { value: number }).value;

const preflight = (element_path: string, message: string, row_index = 0) => ({
  severity: "error" as const, phase: "preflight" as const, code: "pdf.failed", row_index, element_path, path: element_path,
  message: `failed to render dataset row ${row_index}: PDF preflight failed: page 0, element ${element_path}: ${message}`,
});

describe("image elements", () => {
  it("export as raster `image` or vector `svg` elements with the engine's fit", () => {
    const p = card(logo(), logo({ id: "mark", format: "svg", src: "uploads/fedcba9876543210.svg", fit: "cover" }));
    const [png, svg] = (buildTemplate(p).pages as Elements)[0].elements;
    expect(png).toMatchObject({ type: "image", source: "uploads/0123456789abcdef.png" });
    expect(png.fit).toBeUndefined();
    const position = png.position as Record<string, unknown>;
    // 2 in card − 0.25 in top − 0.5 in height
    expect(num(position.y)).toBeCloseTo(1.25);
    expect(num(position.width)).toBe(1);
    expect(svg).toMatchObject({ type: "svg", source: "uploads/fedcba9876543210.svg", fit: "cover" });
  });

  it("work as label children, placed relative to the label", () => {
    const p = createProject("label", "Labels", "addr30", false);
    p.elements = [logo({ x: 0.1, y: 0.1, w: 0.4, h: 0.2 })];
    const group = ((buildTemplate(p).pages as Elements)[0].elements[0].template as Record<string, unknown>);
    const [child] = group.children as Record<string, Record<string, unknown>>[];
    expect(child.type).toBe("image");
    expect(num(child.position.x)).toBeCloseTo(0.1);
    // 1 in label − 0.1 in top − 0.2 in height
    expect(num(child.position.y)).toBeCloseTo(0.7);
  });

  it("send the project id only when the design uses uploads", () => {
    const p = card(logo());
    expect(buildJob(p).project).toBe(p.id);
    expect(buildJob(card()).project).toBeUndefined();
    expect(cliCommand(p, true)).toContain("examples/uploads/");
  });

  it("are served from the project's uploads and survive a save round-trip", () => {
    expect(imageUrl("abc-123", "uploads/0123456789abcdef.png")).toBe("/api/projects/abc-123/uploads/0123456789abcdef.png");
    const reopened = JSON.parse(JSON.stringify(card(logo()))) as unknown;
    expect(isProject(reopened)).toBe(true);
    expect((reopened as Project).elements[0]).toEqual(logo());
    expect(describeElement(logo())).toBe("Image “acme-logo.png”");
  });

  it("compute resolution the way print-ready preflight does", () => {
    expect(effectiveDpi(logo())).toBe(600);
    // Contain in a wider box: the height limits the scale.
    expect(effectiveDpi(logo({ w: 2, h: 0.5 }))).toBe(600);
    // Cover in the same box spreads the width across 2 in.
    expect(effectiveDpi(logo({ w: 2, h: 0.5, fit: "cover" }))).toBe(300);
    expect(effectiveDpi(logo({ format: "svg" }))).toBeNull();
    expect(sizeAtDpi({ w: 1, h: 0.5 }, 150, 300)).toEqual({ w: 0.5, h: 0.25 });
  });

  it("start in their own proportions, no larger than prints at 300 DPI", () => {
    const g = geometry(card());
    expect(initialImageSize({ format: "png", width: 300, height: 150 }, g)).toEqual({ w: 1, h: 0.5 });
    // Large files and SVGs start at 1¼ in on the long side; tiny files at ½ in.
    expect(initialImageSize({ format: "jpeg", width: 4000, height: 2000 }, g)).toEqual({ w: 1.25, h: 0.625 });
    expect(initialImageSize({ format: "svg", width: 160, height: 160 }, g)).toEqual({ w: 1.25, h: 1.25 });
    expect(initialImageSize({ format: "png", width: 12, height: 8 }, g).w).toBe(0.5);
    // On a 1 in label, a tall image is scaled to fit inside the safe area.
    const label = geometry(createProject("label", "Labels", "addr30", false));
    expect(initialImageSize({ format: "svg", width: 10, height: 100 }, label).h).toBeCloseTo(1 - 2 * label.safe);
    expect(newElement("image", g, { name: "x.png" })).toMatchObject({ type: "image", fit: "contain", keepAspect: true, locked: false });
  });
});

describe("image checks", () => {
  it("turn a low-DPI preflight failure into one issue with the largest 300 DPI size", () => {
    const p = card(logo({ naturalW: 150, naturalH: 75 }));
    const response: CheckResponse = {
      ok: false,
      diagnostics: [],
      rows: [0, 1].map((row) => ({ row_index: row, diagnostics: [preflight(`rows[${row}].pages[0].elements[0]`, "image uploads/0123456789abcdef.png resolves to 150.0 DPI; minimum is 300.0 DPI", row)] })),
    };
    const issues = allIssues(p, p, response).filter((i) => i.code === "image.low_resolution");
    expect(issues).toHaveLength(1);
    expect(issues[0]).toMatchObject({ severity: "error", source: "engine", elementId: "logo" });
    expect(issues[0].message).toBe(
      "Image “acme-logo.png” is 150 DPI at this size; print-ready PDFs need 300 DPI. At 300 DPI it can be at most 0.5 × 0.25 in (12.7 × 6.4 mm). Make it smaller, or replace it with a larger file.",
    );
    expect(issues[0].fixes[0]).toEqual({ label: "Resize for 300 DPI", action: { kind: "fitResolution", elementId: "logo", dpi: 300 } });
  });

  it("point at a label's image through the repeater's children", () => {
    const p = createProject("label", "Labels", "addr30", false);
    p.elements = [logo({ id: "a" }), logo({ id: "b", format: "svg", src: "uploads/fedcba9876543210.svg" })];
    const path = "rows[0].pages[0].elements[0].items[3].template.children[1]";
    const response: CheckResponse = {
      ok: false,
      diagnostics: [],
      rows: [{ row_index: 0, diagnostics: [{ ...preflight(path, ""), phase: "rendering", message: `failed to render dataset row 0: PDF rendering failed: page 0, element ${path}: failed to read SVG uploads/fedcba9876543210.svg: No such file or directory (os error 2)` }] }],
    };
    const missing = allIssues(p, p, response).find((i) => i.code === "image.missing")!;
    expect(missing).toMatchObject({ elementId: "b", message: "Image “acme-logo.png” is missing from the Studio server. Replace it with the original file." });
  });

  it("call out an image the engine cannot decode", () => {
    const p = card(logo());
    const response: CheckResponse = { ok: false, diagnostics: [], rows: [{ row_index: 0, diagnostics: [preflight("rows[0].pages[0].elements[0]", "failed to decode image uploads/0123456789abcdef.png: bad header")] }] };
    expect(allIssues(p, p, response).find((i) => i.elementId === "logo")?.code).toBe("image.invalid");
  });

  it("warn about a logo outside the safe area but not a full-bleed background", () => {
    const g = geometry(card());
    const safe = (p: Project) => allIssues(p, null, null).filter((i) => i.code === "element.outside_safe_area").map((i) => i.elementId);
    expect(safe(card(logo({ x: 0.05 })))).toEqual(["logo"]);
    expect(safe(card(logo({ id: "bg", x: -g.bleed, y: -g.bleed, w: g.w + 2 * g.bleed, h: g.h + 2 * g.bleed, fit: "cover" })))).toEqual([]);
    expect(safe(card(logo()))).toEqual([]);
  });

  it("warn when a label image would print soft, since labels skip the print-ready check", () => {
    const p = createProject("label", "Labels", "addr30", false);
    p.elements = [logo({ naturalW: 100, naturalH: 50 })];
    const issue = allIssues(p, null, null).find((i) => i.code === "image.low_resolution")!;
    expect(issue).toMatchObject({ severity: "warning", source: "studio", elementId: "logo" });
    expect(issue.message).toContain("100 DPI");
    expect(issue.fixes[0].action).toEqual({ kind: "fitResolution", elementId: "logo", dpi: 150 });
    // Cards get the engine's 300 DPI check instead.
    expect(allIssues(card(logo({ naturalW: 100, naturalH: 50 })), null, null).some((i) => i.code === "image.low_resolution")).toBe(false);
  });

  it("resize to the target resolution as one undoable change", () => {
    const p = card(logo({ naturalW: 150, naturalH: 75 }));
    const editor = useEditor.getState();
    editor.open(p, null);
    editor.applyFix({ kind: "fitResolution", elementId: "logo", dpi: 300 });
    const resized = useEditor.getState().project!.elements[0];
    expect([resized.x, resized.y, resized.w, resized.h]).toEqual([0.25, 0.25, 0.5, 0.25]);
    useEditor.getState().undo();
    expect(useEditor.getState().project!.elements[0].w).toBe(1);
  });
});
