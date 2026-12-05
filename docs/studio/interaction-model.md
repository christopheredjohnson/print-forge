# Proposed Studio MVP interaction model

Status: **proposed — not approved** (PRI-31). This is the model the
[Studio editor](../../apps/studio) embodies. It is
approved only after the moderated sessions in
[prototype-test-plan.md](prototype-test-plan.md) and the decision record in
[findings.md](findings.md). Full canvas implementation must not start before
that sign-off.

## Principles

1. **Product first, canvas second.** Authors start by choosing what they are
   making (business card size, label stock), not a blank page size. Studio
   derives trim, bleed, safe area, and sheet geometry.
2. **Records are first-class.** The author always sees a real record, can step
   through every record, and sees which records have problems.
3. **Problems are found while designing, not at export.** Checks run on every
   change against every record, are written in plain language, and offer a
   one-click fix where one exists.
4. **Export cannot produce a file the engine would reject.** Errors block
   export; warnings are shown but do not block.
5. **The JSON template is an output, not a UI.** Authors never edit schema
   paths, units objects, or lower-left coordinates.

## Workflow

| Step | Interaction | Engine mapping |
| --- | --- | --- |
| Create project | Choose *Business cards* or *Sheet labels*, then a size or stock and *Blank* or *Starter layout*. | `document.width/height/bleed`; labels become a grid `repeater` of one label-sized `group`, with the stock's gutters as `gap_x`/`gap_y` and each data column declared as an item field. |
| Add elements | Text, Line, Box, QR code, Image from the left panel; drag to move, corner handle to resize, arrow keys nudge (⇧ for 1/8 in), snap to 1/32 in (⌥ disables). | `text`, `line`, `rectangle`, `qr_code`, `image`, `svg`. |
| Add a logo or photo | *Image* opens a file picker for a PNG, JPEG or SVG (up to 10 MB). The file is uploaded to the project and placed at the top-left of the safe area in its own proportions, as large as prints at 300 DPI up to 1¼ in. The inspector shows the file, its pixel size and DPI at the current size, *Replace image…*, *Fit in box* (*Fit* / *Fill* / *Stretch*) and *Keep proportions* (on by default; ⇧ while dragging the handle switches it). The same element works on a card and inside a label. | `image` (PNG, JPEG) or `svg` with `source: "uploads/<hash>.<ext>"` and `fit` `contain` / `cover` / `stretch`; the job names its `project` so the server can resolve uploads. |
| Choose a font | Text has a *Font* picker listing each family in its own face (Liberation Sans, Poppins, PT Sans, PT Serif, Barlow Condensed, IBM Plex Mono), with *Bold* and *Italic* below it. New text and projects saved before fonts were choosable use Liberation Sans, which has Helvetica's widths. The canvas draws and measures with the same font files the PDF embeds. A font change is one undo step. | `fonts[]` declares only the families and styles the design uses (`regular` always, as the schema requires); each `text` gets `font` and `font_style` (`bold`, `italic`, `bold_italic`). |
| Edit elements | Right-hand inspector: content, font, size, color, alignment, bold, italic, "When text doesn't fit", and numeric Left/Top/Width/Height in inches or mm from the **top-left of the trimmed card or label**. | Studio converts top-left to the engine's lower-left origin and to points on export. |
| Bind data | Load a CSV (first row = headings). Field chips insert `{{field}}` into the selected text at the cursor, or create a new text box when nothing is selected. | `fields[]` (cards); collection field `labels` (labels). |
| Preview records | Record bar under the canvas: previous/next, a dot per record (red = error), and *Show data* / *Show field names*. Labels add a *Sheet* view that places every record on the stock. | Same resolution rules as `{{field}}` substitution. |
| Validate | 300 ms after each edit the editor sends the job to the Studio server, which runs it through `print_forge_application::render` as a dry run (the same pipeline as `print-forge render`): it validates the template and every record, lays each record out, and runs PDF preflight (print-ready for cards). The *Checks* drawer shows the results in plain language with fix buttons (*Shrink text to fit*, *Edit record*, *Allow empty*, *Move inside*, *Move into safe area*, *Make square*, *Resize for 300 DPI*), plus Studio-only checks (safe area, empty text, small QR codes, unknown fields, label images below 150 DPI). | Engine `validate` diagnostics (`element.outside_bleed`, `dataset.empty_required_field`, `qr_code.not_square`, …), layout failures such as text overflow, and PDF preflight failures such as an image below 300 DPI or a missing image file, mapped back to the element and record. |
| Edit data | Values for the current record are editable in the Data tab; edits affect export only, never the source file. | Exported CSV / JSON dataset. |
| Save | Explicit *Save* (⌘S) with an *Unsaved changes* indicator and a leave-page guard. Projects are stored by the Studio server and listed on the start screen. Undo/redo (⌘Z / ⇧⌘Z) covers every edit. | — |
| Export | *Export PDF* shows a blocking list of errors **or** the export options (print-ready; all cards or only the current record). *Create PDF* has the engine render the file and shows it as a proof before *Download PDF*. Developers can download the template and dataset and see the equivalent CLI command. | `POST /api/render`, equivalent to `print-forge render … [--print-ready]`. |

## Verified engine round trip

On 2026-12-03 the editor was exercised end to end against the Studio server:

- Business cards from *Blank* with `task1-team.csv`: the engine flagged the
  empty title on record 3 and title overflow on records 2 and 4. After
  *Edit record* and *Shrink text to fit* all checks passed and the engine
  rendered a 4-page PDF/X-4.
- Labels on 30-up address stock with `task2-recipients.csv`: Studio flagged the
  empty postal code (record 6) and the engine flagged overflow on label 9.
  After fixes the engine rendered 12 labels on one sheet, 3 across.
- Images (production build served by the Studio server): on the starter
  business card a 12 × 8 px PNG logo was reported by the engine as 24 DPI
  with its largest 300 DPI size; replacing it with an SVG cleared the check,
  and the 4-card PDF/X-4 showed the logo on every card. On 30-up address
  labels the same PNG drew Studio's 150 DPI warning (*Resize for 150 DPI* and
  undo both worked); with the SVG the engine rendered 12 labels with the logo
  on each. Both projects reopened from the server with their images.
- Fonts (2026-12-04, production build): on the starter business card the name
  set in PT Serif bold italic and the title in Barlow Condensed italic showed
  on the canvas, and the narrower title cleared the engine's overflow error
  for record 2. The print-ready PDF embedded exactly PT Serif Bold Italic,
  Barlow Condensed Italic and Liberation Sans. On 30-up labels, Poppins bold
  italic names and an IBM Plex Mono address showed in the Design and Sheet
  views, and the PDF embedded those two fonts. Undo stepped back through the
  italic and font changes one at a time.
- Earlier, with the single-file prototype, a 2-up shipping stock with a column
  gutter rendered 12 labels on 2 sheets of 10 through the CLI.

## Fonts

- **Set.** Six OFL families from `examples/assets/fonts/`, each with all four
  styles. The catalog (`apps/studio/src/model/fonts.json`) is shared with the
  Studio server's API tests, which check and render every family and style
  print-ready. Fonts are not uploadable.
- **Preview.** The editor adds an `@font-face` rule per file, served by the
  Studio server from `--asset-dir`; the browser downloads a face only when
  text uses it, and the canvas re-measures once it arrives.
- **No substitution.** If a family lacks a style, its toggle is disabled. A
  saved design that still asks for that style, or for a font Studio doesn't
  have, gets an error in the Checks drawer (*Use Bold*, *Use Regular*, *Use
  Liberation Sans* …) and blocks export. Studio never falls back to a built-in
  PDF font, which print-ready preflight would reject anyway.
- **Not yet.** Uploaded fonts, letter-spacing and line-height controls.

## Images

- **Storage.** Uploads live beside the project on the Studio server, in
  `<project-dir>/<id>.uploads/<hash>.<ext>`, and are deleted with it. The name
  is a hash of the file, so re-uploading the same logo stores it once. Files
  replaced or deleted in the editor stay until the project is deleted, so undo
  can bring them back.
- **Checks.** The server accepts a file only when its bytes are a PNG, JPEG or
  SVG that the PDF renderer can decode (and, for SVG, without links to other
  files), so an accepted image always renders. With print-ready on (cards by
  default), the engine's 300 DPI preflight reports a low-resolution image;
  Studio words it as "*Image “logo.png” is 72 DPI at this size … At 300 DPI it
  can be at most 0.5 × 0.33 in*" and offers *Resize for 300 DPI*. A missing or
  unreadable file asks the author to replace it. Labels print in the office
  without the 300 DPI check, so Studio warns below 150 DPI instead. A logo
  outside the safe area gets the safe-area warning; an image that reaches the
  bleed edge is treated as an intentional full-bleed background.
- **Exported templates.** The downloaded template refers to images as
  `uploads/<hash>.<ext>`; the export dialog offers each image for download and
  the CLI command says to save them into `examples/uploads/`.
- **Not yet.** Per-record images (a different photo per card from a data
  column), cropping and filters.

## Known limits (do not test these as findings)

- QR codes show a placeholder pattern on the canvas; the engine encodes the
  real value in the PDF.
- The canvas draws text with the same font files as the PDF but approximates
  engine line breaking. Overflow errors come from the engine, so the Checks drawer is
  authoritative, but a borderline label may look as though it fits on the
  canvas while the engine reports overflow (or the reverse).
- One user at a time: the server has no accounts and no conflict handling.
- Per-record images, barcodes, tables, stacks, multi-page layouts, element
  locking beyond position, and import of existing templates are out of scope.

## Open design questions the sessions must answer

1. Do authors expect top-left inches/mm, or do any (P2) expect points or
   lower-left coordinates?
2. Is click-to-insert a field chip discoverable, or do authors expect to drag
   fields onto the canvas or type `{{`?
3. Do authors notice the Checks drawer and dots before pressing Export, or does
   the blocked export become the primary way they discover problems?
4. Is *Shrink text to fit* an acceptable default fix, or do authors want to
   edit the record or resize the box?
5. Is editing data inside Studio wanted, or does it feel risky compared with
   fixing the spreadsheet?
6. Do label authors choose stock from a list successfully, and do they need a
   "start at label N" option for partly used sheets?
7. Explicit save vs. autosave: does anyone lose work or expect autosave?
8. Is a proof step before export valued or skipped?
