# Simulate step: review and redesign proposal (issue #1293)

A design review of the Simulate step. It changes no code and no project document, and nothing in it is agreed. It is not a source of truth: the accepted documents in `docs/` stand until the project owner accepts a decision record.

Start with **[simulate-step-redesign.md](simulate-step-redesign.md)**, the proposal. It holds the evidence, the fit with the interface design system (issue #1292), the boards, three flow diagrams, 27 user stories, the changes against the specification and the decisions, the phases, and fourteen decisions for the project owner.

| Path | What it is |
| --- | --- |
| `simulate-step-redesign.md` | The proposal |
| `boards/` | The boards as PNG files at twice real size: five boards (`s1` to `s5`), the same main board in the Paper theme at Compact density and in a 1366 by 768 window, and the current build for comparison (`today.png`) |
| `boards/src/` | The boards' HTML sources. `sim.html`, `tray.html`, `inspector.html`, `sim.js` and `sim.css` are this review's. `kit.js`, `kit.css` and `parts.js` are the design system's wireframe kit, copied from its design branch; `kit.css` differs only in loading three static weights of IBM Plex Sans instead of one variable file |
| `flows/` | The three flow diagrams as PNG files |
| `review/simulate-ux-review.md` | The review of the current build at `main` commit `4903025`: 20 findings, F1 to F20 |
| `review/shots/` | Screenshots of that build, running the baluster example |
| `survey/survey-prompt.md` | The brief given to a research agent with wider web access |
| `survey/survey-report.md` | Its report on what users like and dislike about simulation in other CAM software, dated 16 December 2026 |

## Limits

- No user was observed, and nothing is built. The boards are HTML drawings, not egui.
- The design system the boards are drawn in is itself a proposal.
- The totals on the boards are the baluster example's own. The split of time between the operations, the positions of the findings, the clock time and every figure about a rapid in material are illustrative; the example has no rapids in material.
- The survey reached no Reddit or YouTube content and read most sources as search extracts.

## Rendering the boards again

`node render.js` in `boards/src/` renders the boards with Playwright (`SCALE=2` for twice the pixel density). The fonts are not in this folder: put the IBM Plex Sans, Sans Condensed and Mono woff2 files (weights 400, 500 and 600) from the `@ibm/plex-*` npm packages in `boards/src/fonts/`, named as `kit.css` expects.
