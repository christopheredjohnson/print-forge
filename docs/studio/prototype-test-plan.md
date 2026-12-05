# Studio editor — moderated session plan

Issue: PRI-31 · Editor: [`apps/studio`](../../apps/studio) and
[`apps/studio-server`](../../apps/studio-server)
· Personas: [personas.md](personas.md) · Model under test:
[interaction-model.md](interaction-model.md) · Results: [findings.md](findings.md)

## Goal

Find out whether the people who actually produce business cards and sheet
labels can go from a spreadsheet to a correct PDF with the proposed
interaction model, how long it takes, and where they fail. Use the answers to
change the MVP scope **before** the full canvas is built.

## Research questions

1. Can each primary persona create a project, place and bind elements, and
   export a correct PDF without help?
2. What is the time-to-first-correct-PDF for business cards and for labels?
3. Where do authors fail or need help, and what kind of failure is it
   (discoverability, mental model, terminology, data quality, precision)?
4. Which open questions in [interaction-model.md](interaction-model.md#open-design-questions-the-sessions-must-answer)
   does the evidence settle, and which way?

## Participants

- **Minimum 3, target 5** completed sessions. A pilot session does not count.
- Mix: 2 × P1 operations coordinator, 1–2 × P2 in-house designer,
  1–2 × P3 label producer. Every session runs T1 and T2 so both workflows get
  at least three attempts.
- Representative means: produced business cards or labels from a list in the
  last 6 months, using any tool (word-processor mail merge, a layout tool,
  a label maker's software, a print vendor's web form). Exclude anyone who has
  worked on Print Forge.

Screener:

1. In the last 6 months, have you produced business cards, name badges, or
   labels for more than one person or item at a time? (must be yes)
2. What did you use, and where did the names/addresses come from?
3. Roughly how many items per batch, and how often?
4. Do you design the layout, fill in an existing one, or both?
5. Comfort with spreadsheets, 1–5. Comfort with layout/design software, 1–5.

## Setup (moderator)

Build the editor once and serve it from the Studio server, so the session
machine runs a single process:

```sh
cd apps/studio && npm ci && npm run build && cd ../..
cargo run --release -p print-forge-studio-server -- --static-dir apps/studio/dist
```

Open `http://127.0.0.1:8787/?moderator=1` (or press Ctrl+Shift+M). The
moderator panel and its event log live in the browser; projects live on the
server under `output/studio-projects/`. Before each participant:

- [ ] Download the previous participant's log, then press **New participant**
      (clears the log and deletes every saved project on the server).
- [ ] Enter the participant ID (P01, P02, …).
- [ ] Put `apps/studio/public/samples/task1-team.csv`, `task1-logo.png` and
      `task2-recipients.csv` in the participant's Downloads folder (they use
      *Load CSV file…*; *Use sample data* loads identical CSV content and is
      the fallback if file picking is blocked; there is no fallback for the
      logo, so check the *Image* file picker opens before the session).
- [ ] Confirm the Checks drawer says the engine is connected (not "offline").
- [ ] Confirm the browser can show a PDF inline (the export proof is an
      embedded PDF viewer).
- [ ] Hide the moderator panel before sharing the screen; use the keyboard
      shortcut to bring it back.
- [ ] Recording consent obtained.

Run one internal pilot first and fix anything that breaks the session itself.

## Session outline (60 minutes)

| Time | Block |
| --- | --- |
| 0–5 | Welcome, consent, think-aloud practice. "We're testing the tool, not you." |
| 5–10 | Background: their last batch of cards or labels — tool, data source, what went wrong. |
| 10–30 | **T1 Business cards** |
| 30–48 | **T2 Labels** |
| 48–53 | **T3 Reopen and reprint** |
| 53–60 | Debrief and ratings |

Read each task aloud, hand over the task card, then press **Start task** in the
moderator panel. When the participant says they're done, press **✓ Correct
PDF**, **✗ Incorrect PDF** (the timer keeps running and they may continue), or
**Gave up**.

### T1 — Business cards (start from *Blank*)

> Four people at your company need new business cards. Their details are in
> `task1-team.csv`. Make a card that shows each person's full name, job title
> and email address, plus the company logo in `task1-logo.png`. Katherine
> Johnson's job title is missing from the spreadsheet; it should be
> **Mathematician**. When you're happy, export a PDF you would send to a
> commercial printer.

Correct PDF checklist (all must hold):

- [ ] 4 pages, one per person, each showing the right person's full name,
      title and email.
- [ ] Katherine Johnson's title reads *Mathematician*.
- [ ] Grace Hopper's long title is fully visible (shrunk or box enlarged), not
      cut off.
- [ ] The logo appears on every card, uncropped and inside the safe area.
- [ ] No text outside the safe area.
- [ ] *Print-ready* left on, with no image-resolution problem.

Seeded failure points: a missing required value (record 3) and a title that
overflows a typical title box (record 2). The logo is 360 × 360 px, so it
prints sharply up to 1.2 in wide; Studio places it at that size, and a
participant who enlarges it gets the print-ready resolution error (fix:
*Resize for 300 DPI*). Note whether they enlarge it, whether they understand
the message, and how they resolve it.

### T2 — Address labels (start from *Blank*)

> You need to post 12 orders listed in `task2-recipients.csv`. Print address
> labels on Letter sheets of **30 address labels (1 × 2⅝ in)**. Each label
> needs the recipient's name, street address, and city, state and postal code.
> Dorothy Vaughan's postal code is missing; it's **23607**.

Correct PDF checklist:

- [ ] Correct stock: 30-up address labels, one sheet, 12 labels filled.
- [ ] Every label shows name, street, and city/state/postal code for the right
      recipient.
- [ ] Dorothy Vaughan's label includes 23607.
- [ ] Evelyn Boyd Granville's long address is fully visible.

Seeded failure points: missing postal code (record 6) and a long address that
overflows a two-line address box (record 9).

### T3 — Reopen and reprint (start from the start screen)

> Grace Hopper has just been promoted. Her title is now **Commodore**. Reopen
> your business card project and produce a PDF for Grace's new card.

Correct: a PDF in which Grace's card shows *Commodore*. Note whether they
look for and use *Only Grace Hopper* in the export options or export every
card, and how they found the saved project. This task probes saving, reopening, record
editing and subset reprints.

## Moderation rules

- Think aloud; don't answer "how do I…" questions. Respond with "What would you
  expect to do?"
- Assist only after 60 seconds of no progress or two failed attempts at the
  same step. Log every assist with **+ Assist** and its level:
  - **L1 neutral prompt** — "What are you looking for?" / "What would you try next?"
  - **L2 directional hint** — "Have a look at the left-hand panel."
  - **L3 instruction** — "Click *Data*, then *Load CSV file…*."
- A task with any L3 assist counts as *completed with help*, not unassisted.
- Type observations into the moderator panel (Enter logs them with a
  timestamp) so they can be lined up with the event log.

## Measures

| Measure | Definition | Source |
| --- | --- | --- |
| Task outcome | Correct unassisted · correct with help (L2/L3) · incorrect · gave up | Moderator |
| **Time-to-first-correct-PDF** | Seconds from **Start task** to the last PDF the engine created before the moderator pressed *✓ Correct PDF* | Log summary `seconds_to_first_correct_pdf` |
| Time to first PDF | Seconds from start to the first PDF the engine created, correct or not | Log summary `seconds_to_first_pdf` |
| PDFs created | Engine renders during the task | Log summary `pdfs_created` |
| First-export correctness | Whether the first exported PDF passed the checklist | Log + moderator |
| Blocked exports | Export attempts stopped by errors | Log summary `exports_blocked_by_errors` |
| Assists | Count and level | Log + notes |
| Failure points | Each failure, error or assist: step, description, severity | Notes → [findings.md](findings.md) |
| Ease | Single Ease Question after each task: "Overall, this task was…" 1 (very difficult) – 7 (very easy) | Moderator |
| Print confidence | "How confident are you this PDF would print correctly?" 1–7 after T1 and T2 | Moderator |

Failure-point severity:

- **Critical** — prevents completion or produces a wrong PDF the participant
  believes is right.
- **Major** — needs an L2/L3 assist or costs more than 60 seconds.
- **Minor** — hesitation or error the participant recovers from alone.

## Debrief questions

1. What was the hardest part? What was easier than you expected?
2. How does this compare to how you make these today?
3. Did you notice the *Checks* panel before you tried to export? What did you
   make of the red dots under the card?
4. When text didn't fit, what did you want to happen?
5. How did adding the logo go? If you saw a resolution message, what did you
   think it meant?
6. Did you expect your work to save automatically?
7. (P2) Were the position numbers in the units and origin you expected?
8. (P3) How do you handle a sheet that's already partly used?
9. What would stop you using this for real?

## After each session

1. Press **Download log** (`studio-session-<participant>-<date>.json`).
2. Optional cross-check: in the export dialog use *For developers → Download
   template* and *Download data*, save them into `examples/`, and run the shown
   CLI command. It should match the PDF from the session, because both come
   from the same engine; note any difference.
3. Fill in the participant's row, metrics and failure points in
   [findings.md](findings.md) the same day.
4. Store recordings and logs in the team's research folder, not in this
   repository; they contain participant voices and screens.

## Proposed decision thresholds

Proposed for agreement before the first session (adjust in
[findings.md](findings.md) if changed):

- Approve the interaction model as-is when, for both T1 and T2, at least 2 of
  3 (or 4 of 5) participants produce a correct PDF without an L3 assist,
  median time-to-first-correct-PDF is **≤ 10 min for T1** and **≤ 8 min for
  T2**, and no Critical failure point affects 2 or more participants.
- Approve with changes when targets are missed but every Critical/Major
  failure point has an agreed scope change or follow-up issue.
- Re-prototype when a Critical failure point affects most participants and its
  fix changes the core model (for example, record-first preview or the Checks
  drawer itself).
