<p align="center">
  <img src="assets/brand/print-forge-logo.png" alt="Print Forge logo" width="720">
</p>

# Print Forge

Print Forge is a Rust workspace for data-driven print and PDF generation.
The template and layout layers are deliberately independent from the PDF library
so additional renderers can be added without changing the project format.

## Workspace

```text
apps/cli           Command-line entry point
apps/studio        Studio web editor (React + TypeScript, Vite)
apps/studio-web    Studio app (Laravel for Rust) serving the editor and its API
crates/application Reusable render-job orchestration and typed outcomes
crates/template    Serializable template schema
crates/dataset     CSV and JSON dataset loading
crates/engine      Renderer-neutral resolved document and draw commands
crates/pdf         PDF renderer boundary and printpdf adapter home
crates/validation  Semantic validation and preflight diagnostics
docs/studio        Studio authoring research: personas, test plan, findings
examples           Example templates and data
```

## CLI

During development, run the CLI through Cargo as `cargo run -- <COMMAND>`.
After installing the binary, use the equivalent `print-forge <COMMAND>` form.
Every command supports `--help`; the root command also supports `--version`.

### Global options

| Option | Default | Description |
| --- | --- | --- |
| `--json` | Off | Emit one machine-readable JSON document on stdout. |
| `-v`, `--verbose` | Off | Include operational details and structured exit information; repeat for more detail. |
| `--warnings <POLICY>` | `allow` | Use `allow`, `deny`, or `ignore` to control validation warnings. |

### Commands

| Command | Usage | Purpose |
| --- | --- | --- |
| `validate` | `validate <TEMPLATE> [--dataset <DATASET>]` | Validate a JSON template and, optionally, every CSV or JSON dataset row, including laying each row out. |
| `inspect-data` | `inspect-data <DATASET>` | Parse a CSV or JSON dataset and report its row count. |
| `render` | `render <TEMPLATE> <DATASET> <OUTPUT> [OPTIONS]` | Render one combined PDF or one PDF per selected dataset row. |

For `render`, `<OUTPUT>` is a PDF path in combined mode and a directory in
separate mode.

`validate --dataset` checks each row against the template's fields and data
sources, then lays out every row that passes, without rendering a PDF. Layout
failures that only the data reveals, such as an address too long for a label
whose text uses `"overflow": "error"`, are reported with the row, the
`text.overflow` or `layout.failed` code, and the innermost element path, such as
`pages[0].elements[0].items[8].template.children[1]`. PDF preflight checks,
such as image resolution and QR module size, still run only during `render`;
use `render --dry-run` to check them without writing files.

### Render options

| Option | Default | Description |
| --- | --- | --- |
| `--output-mode <MODE>` | `combined` | Choose `combined` for one multipage PDF or `separate` for one PDF per row. |
| `--rows <START-END>` | All rows | Select a one-based, inclusive row range. |
| `--limit <COUNT>` | No limit | Limit the number of rows after applying `--rows`. |
| `--continue-on-error` | Off | Continue after row failures; the command still exits unsuccessfully if any row fails. |
| `--output-name <PATTERN>` | `row-{{row}}` | Set filenames in separate mode using fields, dotted paths, and the one-based `{{row}}` value. |
| `--summary <PATH>` | None | Write a JSON job summary with results, warnings, output paths, and elapsed time. |
| `--print-ready` | Off | Enable PDF/X-4, 300 DPI image preflight, and mandatory embedded fonts. |
| `--min-image-dpi <DPI>` | None | Reject images below the specified effective output resolution. |
| `--require-embedded-fonts` | Off | Reject built-in PDF fonts and require embedded external fonts. |
| `--pdf-x <x4>` | None | Generate and validate against the selected PDF/X target. |
| `--dry-run` | Off | Validate, lay out, render, and preflight selected rows without writing files. |

Separate-mode names are made filesystem-safe. Existing or duplicate names get
a numeric suffix instead of being overwritten. `--print-ready` is the complete
prepress preset; `--pdf-x`, `--min-image-dpi`, and
`--require-embedded-fonts` can also be selected independently.

### Examples

```sh
# Discover the complete API.
cargo run -- --help
cargo run -- render --help

# Validate inputs or inspect a dataset.
cargo run -- validate examples/business-card.json --dataset examples/people.csv
cargo run -- inspect-data examples/people.csv

# Get automation-safe output or reject every warning.
cargo run -- --json validate examples/business-card.json --dataset examples/people.csv
cargo run -- --warnings deny validate examples/business-card.json

# Render every row into one combined PDF.
cargo run -- render examples/business-card.json examples/people.csv \
  output/pdf/business-cards.pdf \
  --summary output/jobs/business-cards.json

# Exercise the complete job without creating PDFs or summaries.
cargo run -- --json render examples/business-card.json examples/people.csv \
  output/pdf/business-cards.pdf --dry-run

# Render selected rows into separate, safely named PDFs.
cargo run -- render examples/business-card.json examples/people.csv \
  output/pdf/business-cards \
  --output-mode separate \
  --output-name '{{last_name}}-{{first_name}}' \
  --rows 1-2 \
  --continue-on-error

# Apply the complete print-ready preset.
cargo run -- render examples/business-card.json examples/people.csv \
  output/pdf/business-cards-print-ready.pdf \
  --print-ready

# Render the flow-layout and pagination fixture.
cargo run -- render examples/flow-layout.json examples/flow-layout-data.json \
  output/pdf/flow-layout.pdf

# Render the paginated invoice-table fixture.
cargo run -- render examples/table-invoice.json examples/table-invoice-data.json \
  output/pdf/table-invoice.pdf

# Render vector SVG, QR, and Code 128 specialty elements.
cargo run -- render examples/specialty-elements.json \
  examples/specialty-elements-data.json \
  output/pdf/specialty-elements.pdf

# Render reusable groups as a repeated label grid.
cargo run -- render examples/label-sheet.json examples/label-sheet-data.json \
  output/pdf/label-sheet.pdf

# Render a nested product array as a paginated catalog.
cargo run -- render examples/product-catalog.json examples/product-catalog-data.json \
  output/pdf/product-catalog.pdf
```

## Output and template behavior

### Print-ready PDFs

The print-ready preset produces PDF/X-4 with a FOGRA39 output intent, 300 DPI
image preflight, mandatory embedded fonts, document metadata, and explicit
media, bleed, crop, and trim boxes. PDF/X output is validated after
serialization and rejected if its version, XMP declaration, output intent, ICC
profile, page boxes, or embedded fonts are incomplete.

Colors use one of three strict forms: `#RRGGBB`, `rgb(R, G, B)` with integer
components from 0 to 255, or `cmyk(C%, M%, Y%, K%)` with percentages from 0 to
100. Template metadata is configured under `document.metadata`; supported
fields are `title`, `author`, `subject`, `keywords`, and `identifier`. When no
identifier is supplied, Print Forge derives a stable one from the resolved
document. Identical inputs produce byte-identical PDFs.

### Flow layout and pagination

A positioned `stack` defines a flow region that can coexist with absolute
elements on the same template page. Vertical stacks place children from top to
bottom and create continuation pages by default; horizontal stacks place one
row from left to right. Both support uniform `padding` and inter-item `gap`.

Within a flow stack, child `position.width` and `position.height` are size
hints; `position.x` and `position.y` are ignored. Vertical text may omit its
position and is measured from its resolved, wrapped content. Images,
rectangles, SVGs, and horizontal text require size hints. Coordinate-based
lines remain absolute elements.

`overflow: "paginate"` is the default. `overflow: "error"` rejects content
that needs an automatic continuation page. A `page_break` starts a continuation
explicitly in a vertical stack or between top-level page elements.
`keep_together: true` requires the entire stack to fit one page and cannot be
combined with an explicit break. `orphans` defaults to 1 and sets the minimum
number of flow items that must precede an automatic break.

Each page may declare absolute-positioned `header` and `footer` arrays. Their
commands are reused on every continuation page generated from that template
page. Flow items are currently atomic across page boundaries; text and images
are moved as units rather than split internally.

### MVP tables

A positioned top-level `table` reads an array of objects from its `source`.
Columns use either a physical fixed width or a percentage of the table region;
all resolved column widths must exactly fill that region. Cell text wraps and
determines row height before pagination. Rows remain atomic, continuation pages
repeat the table header, and the template page's reusable header and footer are
also preserved.

Tables support uniform cell padding, grid borders, header/body/alternating row
backgrounds, and per-column text alignment. Column formats include grouped
numbers, symbol-prefixed currency, and validated ISO `YYYY-MM-DD` dates rendered
as ISO, US, European, or long dates.

The MVP deliberately accepts scalar cell values only. Table rows must be
objects; merged cells, nested tables, arbitrary cell children, and custom cell
layouts are rejected rather than silently simplified.

### Specialty elements

A positioned `svg` reads a local SVG asset relative to the template file and
embeds it as vector PDF content. Its `fit` option uses the same `contain`,
`cover`, and `stretch` behavior as raster images; `contain` is the default.

A `qr_code` resolves its `value` from job data and supports `low`, `medium`,
`quartile`, and `high` error correction. Its quiet zone defaults to the
required four modules and may be increased. QR bounds must be square. A
`barcode` currently supports `format: "code128"`; its quiet zones default to
ten narrow modules on both sides. Both elements accept strict `color` and
`background` print colors and remain vector shapes in the PDF.

Scan preflight rejects QR and Code 128 modules narrower than 0.5pt, QR quiet
zones below four modules, Code 128 quiet zones below ten modules, non-square QR
bounds, and Code 128 bars shorter than 14.4pt. Payload-dependent module width
is checked after template variables resolve, so long values cannot silently
produce an unreadably dense symbol.

### Reusable composition and repetition

A positioned `group` is a reusable local coordinate system. Child coordinates
are relative to the group's lower-left origin, so moving the group translates
all of its text, images, rectangles, lines, nested groups, and non-paginating
stacks together. A group used as a flow child requires position width and
height as its size hint.

A top-level `repeater` resolves its dotted `source` path to a JSON array and
copies one positioned template for each item. The template's position defines
the first slot and its width and height define the repeating step. `vertical`
fills downward, `horizontal` fills to the right, and `grid` fills rows from
left to right before moving downward. When no more complete slots fit on the
page, Print Forge creates a continuation page and repeats that template page's
header and footer.

Optional `gap_x` and `gap_y` lengths, such as `{ "value": 0.125, "unit":
"inches" }`, add space between adjacent slots for label stock with gutters.
`gap_x` applies between columns in `horizontal` and `grid` layouts, and `gap_y`
between rows in `vertical` and `grid` layouts. Both default to zero and must be
nonnegative. A gap is only placed between slots, so the last column or row only
needs its own width or height to fit on the page.

A template's optional `fields` list declares the dataset values it expects.
Each field has a dotted `name`, a `field_type` (`text`, `number`, `image`,
`boolean`, or `collection`), and an optional `required` flag. `validate
--dataset` and `render` report missing or empty required values at paths such as
`rows[0].customer.name`. A `collection` field can declare the fields of each of
its items in its own `fields` list, using names relative to the item:

```json
{
  "name": "labels",
  "field_type": "collection",
  "required": true,
  "fields": [{ "name": "postal_code", "field_type": "text", "required": true }]
}
```

Every item is then checked, and an empty postal code in the sixth label is
reported as `dataset.empty_required_field` at `rows[0].labels[5].postal_code`.
Items must be objects when item fields are declared. Collections without item
fields accept any array, as before.

Object fields in the current item are available directly, such as `{{name}}`.
The same value is always available under `{{item.name}}`, `{{index}}` is the
one-based item number, and original job data remains available under paths such
as `{{root.customer.name}}`. Scalar array items are available as `{{item}}`.
Repeaters currently remain top-level elements, and repeated templates cannot
contain tables, page breaks, or nested repeaters.

The current renderer supports measured and wrapped text, embedded font
families, local PNG/JPEG images, rectangles, lines, stacks, tables, and
pagination, translated groups, vertical/horizontal/grid repeaters, vector SVG,
QR codes, and Code 128 barcodes. Asset paths are resolved relative to the
template file.

### Automation and exit codes

`--json` reserves stdout for exactly one JSON document and suppresses text
progress and diagnostics. Successful renders return the job summary. Failures
return an object containing `status`, `exit_code`, and `error`.

| Exit code | Meaning |
| --- | --- |
| `0` | Command completed successfully. |
| `2` | CLI syntax or option parsing failed. |
| `3` | A validation or inspection input could not be loaded, parsed, or validated. |
| `4` | A render job, including its inputs, preflight, or output operation failed. |

CSV and top-level JSON-array datasets are streamed during render jobs rather
than retained as one in-memory dataset. Combined output still retains resolved
pages until the final multipage PDF is assembled; separate mode keeps only the
current row's document.

## Library API

`print-forge-application` is the shared in-process entry point used by the CLI
and available to services, workers, and interactive applications. A
`RenderRequest` accepts a parsed `Template`, a `DatasetSource`, assets, render
options, row limits, and warning policy. `DatasetSource::InMemory` accepts a
`Dataset`; `DatasetSource::Streaming` accepts any repeatable `RowSource` and is
used by the CLI to preserve bounded-memory row processing. Callers choose an
`OutputWriter`; the included `MemoryOutputWriter` returns PDF bytes without
filesystem output, and `AssetSource::Bundled` accepts asset bytes without
requiring caller-managed paths. `render_with_progress` reports typed progress events while
`RenderOutcome`, `JobSummary`, `RecordSummary`, `JobDiagnostic`, and `JobError`
preserve machine-readable status and row/page/element context.

A `JobDiagnostic` carries a stable `code`, its `phase`, and, when known, the
zero-based `row_index` and `page_index`, the `element_path`, and the
`innermost_element_path`. For layout failures, `element_path` names the
top-level page element and `innermost_element_path` names the nested element
that failed inside a group, stack, or repeater item, such as
`pages[0].elements[0].items[8].template.children[1]`. For other phases both
fields hold the same path. Text that does not fit its bounds under its
`overflow` policy uses the `text.overflow` code; other layout failures use
`layout.failed`. `LayoutError::innermost_element_path()` and
`LayoutError::root_cause()` expose the same information to engine callers.
`validate_job_with_layout` runs the same validation and per-row layout as
`validate --dataset` and returns a `ValidationReport`.

The renderer-neutral `LayoutEngine` trait accepts `LayoutOptions`, and the
`DocumentRenderer` trait returns the stable `PdfResult`/`PdfError` boundary.
`PdfError` distinguishes preflight, rendering, and conformance failures, and
`PdfError::location()` returns the typed page index and source path of the draw
command that failed, when there is one. The
dataset crate exposes `DatasetError`, `DatasetFormat`, `visit_path`,
`visit_csv_reader`, and `visit_json_reader` for typed failures and bounded-memory
row processing. Public error enums are non-exhaustive so new variants can be
added compatibly.

## Studio

Studio is a browser editor for data-driven business cards and sheet labels,
with text, lines, boxes, QR codes and images (PNG, JPEG or SVG logos and
photos). The editor (`apps/studio`) talks to the Studio app
(`apps/studio-web`), a [Laravel for Rust](https://laravel.com/rust)
application that checks every record and renders PDFs with the same crates as
the CLI, keeps projects in SQLite, and stores uploaded images on a Laravel
storage disk. Laravel for Rust needs Rust 1.99, so the Studio app is its own
Cargo workspace; its `rust-toolchain.toml` selects that toolchain.

Set it up once:

```sh
cd apps/studio-web
cp .env.example .env
cargo run -- key:generate
cargo run -- migrate
```

Run both for development (Node 18+), then open http://localhost:5173:

```sh
cd apps/studio-web && cargo run -- serve
```

```sh
cd apps/studio && npm install && npm run dev
```

Or build the editor into `apps/studio-web/public/` and serve everything from
one process on http://127.0.0.1:8787:

```sh
cd apps/studio && npm ci && npm run build
cd ../studio-web && cargo run --release -- serve
```

Settings live in `apps/studio-web/.env`: `SERVER_HOST` and `SERVER_PORT`
(default `127.0.0.1:8787`), `STUDIO_ASSET_DIR` for fonts and other assets
referenced by templates (default `../../examples`, relative to
`apps/studio-web`), `DATABASE_URL` for projects (default
`storage/app/database.sqlite`), and `FILESYSTEM_DISK` for uploaded images
(default `local`, in `storage/app/private`). Run its tests with `cargo test`
in `apps/studio-web`. Projects saved by the earlier Studio server as JSON files
import with `cargo run -- studio:import [directory]` (default
`../../output/studio-projects`). Research and session material for the Studio
MVP is in [docs/studio](docs/studio/README.md).

Images authors add are uploaded with `POST /api/projects/{id}/uploads` (the
request body is the file, at most 10 MB and 40 megapixels; the type is taken
from the bytes) and served back from `GET /api/projects/{id}/uploads/{name}`.
They are stored on the storage disk under `projects/<id>/uploads/` and deleted
with the project. Templates refer to them as `uploads/<name>`, a reserved
prefix; a check or render job that uses them names its `project`, and the
server bundles those files together with the fonts from `STUDIO_ASSET_DIR` for
the engine. Every other asset path must stay inside the asset directory.

## Development

The workspace requires Rust 1.88 or newer (the Studio app in
`apps/studio-web` requires 1.99).

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo bench --workspace --no-run
```

Benchmarks exercise 50,000-row CSV/JSON streams, 1,000-row table layout, and
24-page image-heavy PDF rendering. CI runs formatting, Clippy, the full test
suite, benchmark compilation, and representative PDF renders.

Project work is tracked in [Linear](https://linear.app/cdj-personal-projects/team/PRI/all).
