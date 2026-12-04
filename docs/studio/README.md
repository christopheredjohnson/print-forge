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
- [`apps/studio-server`](../../apps/studio-server) — a small axum server that
  wraps the Print Forge validation, layout and PDF crates, and stores projects
  as JSON files. Every check and every PDF in a session comes from the real
  engine.

Development (two terminals, hot reload):

```sh
cargo run -p print-forge-studio-server
```

```sh
cd apps/studio && npm install && npm run dev
# then open http://localhost:5173/?moderator=1
```

Session machine (one process, no Node needed at run time):

```sh
cd apps/studio && npm ci && npm run build && cd ../..
cargo run --release -p print-forge-studio-server -- --static-dir apps/studio/dist
# then open http://127.0.0.1:8787/?moderator=1
```

Projects are saved under `output/studio-projects/` (gitignored); change it with
`--project-dir`. Font and image paths in templates resolve against
`--asset-dir` (default `examples`). Task datasets live in
[`apps/studio/public/samples/`](../../apps/studio/public/samples/).
