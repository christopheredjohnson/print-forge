# Print Forge Studio research

Validation work for the Studio authoring MVP (PRI-31): prove the business-card
and label workflows with real authors before building the full canvas.

| Document | Purpose |
| --- | --- |
| [personas.md](personas.md) | Target author personas and their primary jobs |
| [interaction-model.md](interaction-model.md) | The proposed MVP interaction model the Studio editor embodies |
| [prototype-test-plan.md](prototype-test-plan.md) | Recruiting, setup, tasks, moderation rules, and measures |
| [findings.md](findings.md) | Session results, failure points, scope decisions, and the approval record |

## The editor under test

Sessions use the Studio web editor:

- [`apps/studio`](../../apps/studio) — React + TypeScript editor (Vite).
- [`apps/studio-web`](../../apps/studio-web) — a Laravel for Rust app that
  wraps the Print Forge validation, layout and PDF crates, keeps projects in
  SQLite, and stores uploaded images on a storage disk. Every check and every
  PDF in a session comes from the real engine.

First time only (see the [README](../../README.md#studio)):

```sh
cd apps/studio-web && cp .env.example .env && cargo run -- key:generate && cargo run -- migrate
```

Development (two terminals, hot reload):

```sh
cd apps/studio-web && cargo run -- serve
```

```sh
cd apps/studio && npm install && npm run dev
# then open http://localhost:5173/?moderator=1
```

Session machine (one process, no Node needed at run time):

```sh
cd apps/studio && npm ci && npm run build
cd ../studio-web && cargo run --release -- serve
# then open http://127.0.0.1:8787/?moderator=1
```

Projects are saved in `apps/studio-web/storage/app/database.sqlite` and
uploaded images in `apps/studio-web/storage/app/private/` (both gitignored);
change them with `DATABASE_URL` and `FILESYSTEM_DISK` in
`apps/studio-web/.env`. Font paths in templates resolve against
`STUDIO_ASSET_DIR` (default: the repository's `examples` directory). Task datasets live in
[`apps/studio/public/samples/`](../../apps/studio/public/samples/).
