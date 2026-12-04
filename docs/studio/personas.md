# Studio author personas and primary jobs

Status: **draft for validation** (PRI-31). These personas are hypotheses drawn
from the business-card and label workflows Print Forge already renders. The
moderated sessions in [prototype-test-plan.md](prototype-test-plan.md) exist to
confirm, merge, or drop them. Update this file with evidence after synthesis;
do not treat an unvalidated persona as a requirement.

Studio is **not** a general-purpose design tool. Every persona below is
measured by one outcome: a correct, print-ready PDF produced from a Print Forge
template and a dataset, without the author having to read template JSON.

## Primary personas (MVP targets)

### P1 — Operations coordinator ("the batch runner")

| | |
| --- | --- |
| Context | Office manager, HR or operations staff. Orders cards for new hires and refreshes cards when titles change. Works from a spreadsheet exported from an HR system. |
| Design skill | Low. Comfortable in spreadsheets, slides, and word processors. Not fluent in bleed, CMYK, or points. |
| Frequency | Monthly to quarterly, 1–25 records per run. |
| Primary job | *When someone joins or changes role, I want to produce their business card from our approved layout so that I can send a correct file to the printer the same day.* |
| Secondary jobs | Reuse last quarter's project; fix one person's record without touching the layout; check every record before sending. |
| Success looks like | Every record fits, names and titles are spelled right, nothing is cut off, file accepted by the printer first time. |
| Main fears | Text silently cut off; a wrong or missing title; accidentally moving the logo; not knowing whether the file is "print ready". |
| Hypotheses to test | Thinks in records ("Ada's card"), not fields; expects to preview each person before export; will not read diagnostics written as schema paths. |

### P2 — In-house designer ("the template owner")

| | |
| --- | --- |
| Context | Brand or marketing designer who owns the layout. Usually designs in a professional layout or vector tool and hands the result to others to fill. |
| Design skill | High. Fluent in trim, bleed, safe area, CMYK, typographic sizes. |
| Frequency | Occasional setup and revisions; rarely runs batches. |
| Primary job | *When a layout is approved, I want to rebuild it as a data-driven template with exact placement so that others can produce on-brand output without me.* |
| Secondary jobs | Bind each variable slot to a named field; set overflow behavior per slot (shrink vs. fail); verify long names against the layout. |
| Success looks like | Positions and sizes match their source file within 1/64 in; output passes print-ready preflight. |
| Main fears | Imprecise placement; RGB-only color; fonts substituted; colleagues breaking the layout. |
| Hypotheses to test | Expects numeric top-left coordinates in inches or millimeters; expects snapping and guides for trim/bleed/safe; wants to lock elements. |

### P3 — Label producer ("the sheet printer")

| | |
| --- | --- |
| Context | Fulfillment, events, facilities, or small-business owner printing address, asset, or product labels onto pre-cut sheet stock in an office printer. |
| Design skill | Low to medium. Knows their label stock by its pack description, not by its grid geometry. |
| Frequency | Weekly to daily, 10–500 records per run, often a reprint of a subset. |
| Primary job | *When I have a list of shipments or attendees, I want to fill a sheet of labels from it so that every label lines up with the die-cut stock.* |
| Secondary jobs | Print a test sheet on plain paper; reprint rows 31–40 after a jam; add a QR code or barcode carrying an ID. |
| Success looks like | Labels align with the stock, nothing overflows, no blank or duplicated labels, the run starts at the right row. |
| Main fears | Wasting label sheets on misalignment; a long address that overflows; skipped records. |
| Hypotheses to test | Picks stock from a list rather than entering margins and gaps; designs one label and expects the sheet to fill itself; does not think in "collections" or JSON. |

## Secondary persona (consumer of Studio output, not an author)

### S1 — Integrator

Developer or automation owner who runs `print-forge render` in a pipeline.
They do not author in Studio but depend on it emitting a template that
validates with `print-forge validate` and renders identically from the CLI.
Studio must never produce a template the CLI rejects. They are not recruited
for moderated sessions; their requirement is covered by the export check in
the test plan.

## Explicit non-targets for the MVP

- Freeform illustration, multi-page brochures, or marketing layouts.
- Authors who expect a full replacement for a professional layout tool.
- Authoring tables, flow stacks, and paginated catalogs (supported by the
  engine; deferred from the Studio MVP unless sessions show demand).

## Persona → workflow coverage in the Studio editor

| Workflow step | P1 | P2 | P3 |
| --- | --- | --- | --- |
| Project creation (choose product/stock) | ● | ● | ● |
| Add and edit elements | ◐ | ● | ◐ |
| Data binding (load CSV, insert fields) | ● | ● | ● |
| Record preview | ● | ◐ | ● |
| Validation and fixing | ● | ● | ● |
| Saving and reopening | ● | ● | ◐ |
| Export PDF / template | ● | ◐ | ● |

● primary path tested in sessions · ◐ exercised but not the persona's main job
