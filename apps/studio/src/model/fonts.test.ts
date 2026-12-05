import { describe, expect, it } from "vitest";
import type { CheckResponse } from "../api";
import { useEditor } from "../store";
import { allIssues, fontIssue } from "./checks";
import { parseCsv } from "./csv";
import { DEFAULT_FONT, fontFaceCss, FONTS, fontUrl } from "./fonts";
import { createProject, migrateProject, newElement } from "./project";
import { buildJob, buildTemplate, cliCommand } from "./template";
import { cssFont } from "./textFit";
import type { Project, TextElement } from "./types";
import { geometry } from "./geometry";

type Json = Record<string, unknown>;

const text = (over: Partial<TextElement>): TextElement => ({
  id: "t", type: "text", x: 0.3, y: 0.3, w: 2, h: 0.3, locked: false, value: "Hi",
  fontFamily: DEFAULT_FONT, fontSize: 10, bold: false, italic: false, align: "left", color: "#000000", overflow: "error", ...over,
});

function card(elements: TextElement[]): Project {
  const p = createProject("card", "Fonts", "us", false);
  p.elements = elements;
  return p;
}

const elementsOf = (template: Json) => (template.pages as { elements: Json[] }[])[0].elements;
const family = (id: string) => FONTS.find((f) => f.id === id)!;

/** Run `body` with a catalog family temporarily lacking one style. */
function withoutStyle(id: string, style: "bold" | "italic" | "bold_italic", body: () => void) {
  const files = family(id).files;
  const saved = files[style];
  delete files[style];
  try {
    body();
  } finally {
    files[style] = saved;
  }
}

describe("font catalog", () => {
  it("offers a curated set with every style, served from /api/fonts", () => {
    expect(FONTS.map((f) => f.name)).toEqual(["Liberation Sans", "Poppins", "PT Sans", "PT Serif", "Barlow Condensed", "IBM Plex Mono"]);
    for (const f of FONTS) expect(Object.keys(f.files).sort()).toEqual(["bold", "bold_italic", "italic", "regular"]);
    expect(fontUrl("assets/fonts/pt-sans/PT_Sans-Web-Regular.ttf")).toBe("/api/fonts/pt-sans/PT_Sans-Web-Regular.ttf");
    const css = fontFaceCss();
    expect(css.match(/@font-face/g)).toHaveLength(FONTS.length * 4);
    expect(css).toContain(`font-family: "pf-pt-serif"; src: url("/api/fonts/pt-serif/PT_Serif-Web-BoldItalic.ttf") format("truetype"); font-weight: 700; font-style: italic;`);
  });

  it("measures with the element's family and style", () => {
    expect(cssFont(text({ fontFamily: "pt-serif", bold: true, italic: true }), 9)).toBe(`italic bold 9px "pf-pt-serif", Georgia, serif`);
    expect(cssFont(text({}), 12)).toBe(`12px "pf-liberation-sans", Helvetica, Arial, sans-serif`);
  });
});

describe("font export", () => {
  it("declares only the families and styles the text uses", () => {
    const p = card([
      text({ id: "a", fontFamily: "pt-serif", italic: true }),
      text({ id: "b", fontFamily: "barlow-condensed", bold: true }),
      text({ id: "c", fontFamily: "barlow-condensed", bold: true, italic: true }),
      text({ id: "d", fontFamily: "pt-serif" }),
    ]);
    const template = buildTemplate(p);
    // Catalog order; `regular` is always declared because the schema requires it.
    expect(template.fonts).toEqual([
      { name: "PT Serif", regular: "assets/fonts/pt-serif/PT_Serif-Web-Regular.ttf", italic: "assets/fonts/pt-serif/PT_Serif-Web-Italic.ttf" },
      {
        name: "Barlow Condensed",
        regular: "assets/fonts/barlow-condensed/BarlowCondensed-Regular.ttf",
        bold: "assets/fonts/barlow-condensed/BarlowCondensed-Bold.ttf",
        bold_italic: "assets/fonts/barlow-condensed/BarlowCondensed-BoldItalic.ttf",
      },
    ]);
    const els = elementsOf(template);
    expect(els.map((e) => [e.font, e.font_style])).toEqual([
      ["PT Serif", "italic"],
      ["Barlow Condensed", "bold"],
      ["Barlow Condensed", "bold_italic"],
      ["PT Serif", undefined],
    ]);
  });

  it("declares no fonts for a design without text", () => {
    const p = createProject("card", "Shapes", "us", false);
    p.elements = [newElement("rect", geometry(p))];
    expect(buildTemplate(p).fonts).toEqual([]);
  });

  it("declares label fonts once for the whole sheet", () => {
    const p = createProject("label", "Labels", "addr30", false);
    p.elements = [text({ id: "name", fontFamily: "poppins", bold: true, value: "{{name}}" }), text({ id: "addr", fontFamily: "ibm-plex-mono", italic: true, y: 0.6 })];
    p.data = parseCsv("name\nAda\n", "l.csv");
    const template = buildJob(p).template;
    expect((template.fonts as Json[]).map((f) => Object.keys(f))).toEqual([["name", "regular", "bold"], ["name", "regular", "italic"]]);
    const repeater = elementsOf(template)[0] as { template: { children: Json[] } };
    expect(repeater.template.children.map((c) => [c.font, c.font_style])).toEqual([["Poppins", "bold"], ["IBM Plex Mono", "italic"]]);
  });

  it("keeps the CLI command's font paths resolvable from examples/", () => {
    const p = card([text({ fontFamily: "pt-sans" })]);
    expect(cliCommand(p, true)).toContain("Save both downloads into examples/ so font paths resolve.");
    expect((buildTemplate(p).fonts as { regular: string }[])[0].regular).toMatch(/^assets\/fonts\//);
  });

  it("leaves a missing style undeclared and reports it to the author", () => {
    withoutStyle("pt-serif", "bold_italic", () => {
      const el = text({ fontFamily: "pt-serif", bold: true, italic: true });
      const p = card([el]);
      const font = (buildTemplate(p).fonts as Json[])[0];
      expect(font.bold_italic).toBeUndefined();
      expect(elementsOf(buildTemplate(p))[0].font_style).toBe("bold_italic");

      const issue = fontIssue(el)!;
      expect(issue).toMatchObject({ code: "font.style_unavailable", severity: "error", elementId: "t" });
      expect(issue.message).toBe("Text “Hi”: PT Serif has no Bold Italic style. Turn off italic or choose another font.");
      expect(issue.fixes.map((f) => f.label)).toEqual(["Use Bold", "Use Italic", "Use Regular"]);

      // The engine's own error for the undeclared style is not repeated.
      const response: CheckResponse = {
        ok: false, diagnostics: [],
        rows: [{ row_index: 0, diagnostics: [], layout: { code: "layout.failed", message: 'font family "PT Serif" does not declare its BoldItalic variant', element_path: "pages[0].elements[0]", element_index: 0 } }],
      };
      expect(allIssues(p, p, response).filter((i) => i.elementId === "t").map((i) => i.code)).toEqual(["font.style_unavailable"]);
    });
  });

  it("never substitutes a built-in font for one Studio doesn't have", () => {
    const el = text({ fontFamily: "helvetica" });
    const template = buildTemplate(card([el]));
    expect(template.fonts).toEqual([]);
    expect(elementsOf(template)[0].font).toBe("helvetica");
    const issue = fontIssue(el)!;
    expect(issue).toMatchObject({ code: "font.unavailable", severity: "error" });
    expect(issue.fixes).toEqual([{ label: "Use Liberation Sans", action: { kind: "defaultFont", elementId: "t" } }]);
  });
});

describe("font migration", () => {
  it("opens projects saved before fonts were choosable in Liberation Sans", () => {
    const saved = JSON.parse(JSON.stringify(card([text({ id: "old", bold: true }), text({ id: "kept", fontFamily: "poppins", italic: true })])));
    delete saved.elements[0].fontFamily;
    delete saved.elements[0].italic;
    const project = migrateProject(saved)!;
    expect(project.elements[0]).toMatchObject({ id: "old", fontFamily: "liberation-sans", bold: true, italic: false });
    expect(project.elements[1]).toMatchObject({ id: "kept", fontFamily: "poppins", italic: true });
    expect(buildTemplate(project).fonts).toEqual([
      { name: "Liberation Sans", regular: "assets/fonts/liberation-sans/LiberationSans-Regular.ttf", bold: "assets/fonts/liberation-sans/LiberationSans-Bold.ttf" },
      { name: "Poppins", regular: "assets/fonts/poppins/Poppins-Regular.ttf", italic: "assets/fonts/poppins/Poppins-Italic.ttf" },
    ]);
    expect(allIssues(project, null, null).some((i) => i.code.startsWith("font."))).toBe(false);
  });

  it("rejects values that aren't projects", () => {
    expect(migrateProject({ version: 2 })).toBeNull();
    expect(migrateProject(null)).toBeNull();
  });

  it("starts new text in the default font", () => {
    const p = createProject("card", "New", "us", true);
    const texts = p.elements.filter((e): e is TextElement => e.type === "text");
    expect(texts.length).toBeGreaterThan(0);
    for (const t of texts) expect(t).toMatchObject({ fontFamily: DEFAULT_FONT, italic: false });
  });
});

describe("font editing", () => {
  it("undoes a font change, and a style fix, in one step each", () => {
    const editor = useEditor.getState();
    editor.open(card([text({ id: "e" })]), null);
    const font = () => useEditor.getState().project!.elements[0] as TextElement;
    const setFont = (id: string) => useEditor.getState().change((p) => {
      const t = p.elements[0];
      if (t.type === "text") t.fontFamily = id;
    }, "style_changed", { prop: "fontFamily" });

    setFont("pt-serif");
    useEditor.getState().applyFix({ kind: "fontStyle", elementId: "e", bold: true, italic: true });
    expect(font()).toMatchObject({ fontFamily: "pt-serif", bold: true, italic: true });
    useEditor.getState().undo();
    expect(font()).toMatchObject({ fontFamily: "pt-serif", bold: false, italic: false });
    useEditor.getState().undo();
    expect(font().fontFamily).toBe("liberation-sans");
    useEditor.getState().redo();
    expect(font().fontFamily).toBe("pt-serif");

    useEditor.getState().change((p) => void ((p.elements[0] as TextElement).fontFamily = "gone"));
    useEditor.getState().applyFix({ kind: "defaultFont", elementId: "e" });
    expect(font().fontFamily).toBe(DEFAULT_FONT);
  });
});
