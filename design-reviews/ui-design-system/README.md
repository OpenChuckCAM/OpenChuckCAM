# The interface design system: design review

An overall review of the OpenChuckCAM window (layout, how workspaces are reached, look and feel) and a proposed design system for it, written on 16 Dec 2026. It builds on the Setup review (issue [#1274](https://github.com/OpenChuckCAM/OpenChuckCAM/issues/1274)) and the Operations review (issue [#1286](https://github.com/OpenChuckCAM/OpenChuckCAM/issues/1286)); the Simulation review was still in progress. It was revised the same day, after the research report came back; the specification's section *What the research changed* lists the fourteen changes.

This is a design exercise. It changes no code and no project document, and it is not a source of truth: the accepted documents in `docs/` stand until the owner decides otherwise. The specification lists seventeen open questions for the owner, each naming the document or decision it touches. The folder is kept on this branch so it can be linked to; it is not meant to be merged as it stands.

## What is here

| File | What it is |
| --- | --- |
| `design-system-specification.pdf` | The specification after the research revision, 57 pages on A4, exported on 16 Dec 2026 |
| `design-system-specification.md` | The same text as Markdown, with the wireframes linked from `wireframes/` |
| `research-prompt.md` | A prompt for an agent with wider internet access: what users like and dislike in CAD and CAM interfaces, and design-system practice. It asks the agent to test twenty statements (H1 to H20), each of which maps to a choice made in the specification |
| `research-report.md` | The report that prompt produced, as the owner supplied it on 16 Dec 2026: 43 searches, 10 pages opened, most sources read from the search extract only, nothing from Reddit, YouTube or Discord. Ranked praise and complaints, pages on SolidCraft and MitCad, verdicts on H1 to H20, and the full list of sources |
| `provisional-research.md` | The earlier notes: 27 web searches, read from search summaries only, findings R1 to R34 with sources. Kept for their sources; where they disagree with the report, the report wins |
| `tokens.draft.json` | The colour, size, shape and font values of the wireframes as draft tokens (semantic tier, both themes, both densities) |
| `wireframes/*.png` | Fourteen boards at 1920 px wide (one at 1366 by 768) |
| `wireframes/src/` | The HTML, CSS and JavaScript the boards are drawn from, and the script that renders them |

The living copy of the specification is a Claude doc: <https://claude.ai/artifact/LdaaqCVu8EyDMQ6C2K7c4o>.

## The boards

| Board | Shows |
| --- | --- |
| `today-annotated.png` | The current Operations screen (from the user guide), with the eleven findings pinned |
| `frame-anatomy.png` | The proposed frame and its regions |
| `home.png`, `model.png`, `setup.png`, `operations.png`, `simulate.png`, `export-sheet.png` | One job in each place of the frame |
| `operations-light-compact.png` | The light theme at compact density |
| `operations-1366.png` | A 1366 by 768 window |
| `search-and-history.png` | Search results, the undo history and the status line after an undo |
| `tokens.png` | Both themes: surfaces, text, action, status, roles in the view, type, sizes, line styles, the three devices |
| `components.png` | The shared components and their rules |
| `workflows.png` | Five high-level flows: a job from start to finish, stale and regenerate, a problem from notice to fix, undo, the kinds of change |

The wireframes are drawings, not the program. What Setup, Operations and Simulate contain belongs to their own reviews; the boards show how the frame would hold them.

## Rendering the boards again

The boards are rendered with Node.js, Playwright and Chromium:

```sh
cd wireframes/src
node render.js              # every board, into wireframes/
node render.js operations   # one board by name
SCALE=2 node render.js      # at twice the pixel density
```

The kit expects seven IBM Plex font files in `wireframes/src/fonts/`, named as in the `@font-face` rules at the top of `kit.css` (Plex Sans variable, Plex Sans Condensed 400, 500 and 600, Plex Mono 400, 500 and 600, as `woff2`). They are not committed. Without them the boards render in the system's fallback fonts and text may not fit.

`today.html` reads `user-docs/src/images/hero-1-toolpaths.png` from the repository.

## Checks made

- Every board was rendered and looked at; layout faults found that way were fixed and the boards rendered again.
- Contrast was computed from the token values with the WCAG 2 formula (the figures are in the specification and on `tokens.png`). Nothing was measured on a screen.
- No user was observed. The persona tests in the specification are walkthroughs in character.
- The research report was not checked against its sources here: this container cannot reach most of them. Its own grades and its list of gaps are carried into the specification.
- No cargo or xtask check was run, because no code or project document was changed.
