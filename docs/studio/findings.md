# Studio editor — findings and decision record

Issue: PRI-31 · Plan: [prototype-test-plan.md](prototype-test-plan.md) ·
Model: [interaction-model.md](interaction-model.md)

Status: **sessions not yet run.** Everything below the "Pre-research" section
is a template to fill in after each session. Do not mark PRI-31's acceptance
criteria done until the tables contain real data and the decision record is
signed.

## Acceptance criteria tracker

| PRI-31 criterion | Evidence | Status |
| --- | --- | --- |
| Target author personas and their primary jobs are documented | [personas.md](personas.md) (draft; update after synthesis) | Drafted |
| At least three representative users complete moderated sessions | Participants table below | Not started |
| Time-to-first-correct-PDF and major failure points are recorded | Metrics and failure-point tables below | Not started |
| Findings produce explicit scope changes or follow-up issues | Scope decisions table below | Not started |
| MVP interaction model approved before full canvas implementation | Decision record below | Not started |

## Pre-research: engine gaps found while building the prototype

Found on 2026-12-03 by rendering the first (single-file) prototype's exported
templates with the `print-forge` CLI. These are independent of participant
behavior and can be filed now. How the Studio editor works around each one
today is noted in the last column.

| ID | Finding | Evidence | Proposed action |
| --- | --- | --- | --- |
| E1 | `validate --dataset` reports a label job as valid, and `render` then fails it with "text exceeds its absolute bounds". Authors (and Studio) cannot rely on `validate` to predict render failures from text overflow. | Starter label template, 30-up stock, `task2-recipients.csv`: validate exit 0, render exit 4 on `items[8]`. | Follow-up issue: run text measurement during dataset validation. Studio works around it: the Studio server lays out every record on each check (`POST /api/check`), so overflow is caught before export. |
| E2 | Required-field checks do not reach fields inside a repeater item. An empty `postal_code` in the `labels` collection renders a label with no postal code and no warning. | Same job: Dorothy Vaughan's label renders "Newport News, VA". | Follow-up issue: allow declaring item fields (and `required`) for collection fields. Until then the editor enforces it client-side (`studioIssues` in `apps/studio/src/model/checks.ts`). |
| E3 | Repeaters have no gutter: the slot size is the template's width/height. Studio emulates label-stock gaps by widening the group and offsetting its children by half the gap. Works for the three stocks tested but is fragile and invisible in the template. | 2-up shipping stock with 3/16 in gutter renders 2 columns only with the half-gap offset. | Follow-up issue: add `gap_x`/`gap_y` (and possibly `start_index`) to grid repeaters. |
| E4 | No way to start a label run part-way through a sheet (reuse a partly used sheet). | Not supported by `repeater`. | Wait for P3 session evidence before filing. |

## Participants

| ID | Persona | Background (tool today, batch size) | Date | Moderator | T1 | T2 | T3 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| P01 | | | | | | | |
| P02 | | | | | | | |
| P03 | | | | | | | |
| P04 | | | | | | | |
| P05 | | | | | | | |

Outcome codes: ✓ correct unassisted · ✓h correct with help · ✗ incorrect · — gave up.

## Metrics

Copy `summary` from each downloaded session log.

| ID | T1 time-to-first-correct-PDF (s) | T1 first export correct? | T1 blocked exports | T1 assists (L1/L2/L3) | T1 SEQ | T2 time-to-first-correct-PDF (s) | T2 first export correct? | T2 blocked exports | T2 assists | T2 SEQ | Print confidence T1/T2 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| P01 | | | | | | | | | | | |
| P02 | | | | | | | | | | | |
| P03 | | | | | | | | | | | |
| **Median** | | | | | | | | | | | |

## Failure points

One row per distinct problem; add participants to the same row when it recurs.

| ID | Task · step | What happened | Participants | Severity | Likely cause | Proposed change |
| --- | --- | --- | --- | --- | --- | --- |
| F1 | | | | | | |

Severity: Critical · Major · Minor (definitions in the test plan).

## Answers to the open design questions

| # | Question | Evidence | Answer |
| --- | --- | --- | --- |
| 1 | Coordinates and units | | |
| 2 | Field insertion | | |
| 3 | Checks discoverability | | |
| 4 | Overflow fix preference | | |
| 5 | Editing data in Studio | | |
| 6 | Label stock selection / partial sheets | | |
| 7 | Save vs. autosave | | |
| 8 | Proof step | | |

## Scope decisions

Every Critical or Major failure point must end up here as an MVP change, a
deferral with a reason, or a follow-up issue.

| Source | Decision | Type (MVP change · deferred · follow-up) | Linear issue |
| --- | --- | --- | --- |
| E1 | | follow-up | |
| E2 | | follow-up | |
| E3 | | follow-up | |

## Decision record: MVP interaction model

| | |
| --- | --- |
| Decision | Approved · Approved with changes · Re-prototype |
| Thresholds used | (from the test plan, or as amended) |
| Changes required before canvas implementation | |
| Approved by | |
| Date | |
