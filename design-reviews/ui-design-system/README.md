# The interface design system: design review

An overall review of the OpenChuckCAM window (layout, how workspaces are reached, look and feel) and a proposed design system for it, written on 16 Dec 2026. It builds on the Setup review (issue [#1274](https://github.com/OpenChuckCAM/OpenChuckCAM/issues/1274)) and the Operations review (issue [#1286](https://github.com/OpenChuckCAM/OpenChuckCAM/issues/1286)); the Simulation review was still in progress. It was revised the same day, after the research report came back; the specification's section *What the research changed* lists the fourteen changes. A second revision, also on 16 Dec 2026, restored the indicators the view has today (unreachable areas and their numbered markers among them) to the wireframes and added the section *What the view shows*. A third revision, also on 16 Dec 2026, records that the Setup and Operations reports and their issues have been revised to follow this design system: the section *How the Setup, Operations and Simulate reviews fit* now says what changed in them, and the sources name the branches and commits of the revised reports.

This is a design exercise. It changes no code and no project document, and it is not a source of truth: the accepted documents in `docs/` stand until the owner decides otherwise. The specification lists eighteen open questions for the owner, each naming the document or decision it touches. The folder is kept on this branch so it can be linked to; it is not meant to be merged as it stands.

## What is here

| File | What it is |
| --- | --- |
| `design-system-specification.pdf` | The specification after its three revisions, 65 pages on A4 landscape, rendered from the Markdown on 17 Dec 2026 (see *Making the PDFs*) |
| `design-system-specification.md` | The same text as Markdown, with the wireframes linked from `wireframes/` |
| `research-prompt.md` | A prompt for an agent with wider internet access: what users like and dislike in CAD and CAM interfaces, and design-system practice. It asks the agent to test twenty statements (H1 to H20), each of which maps to a choice made in the specification |
| `research-report.md` | The report that prompt produced, as the owner supplied it on 16 Dec 2026: 43 searches, 10 pages opened, most sources read from the search extract only, nothing from Reddit, YouTube or Discord. Ranked praise and complaints, pages on SolidCraft and MitCad, verdicts on H1 to H20, and the full list of sources |
| `provisional-research.md` | The earlier notes: 27 web searches, read from search summaries only, findings R1 to R34 with sources. Kept for their sources; where they disagree with the report, the report wins |
| `tokens.draft.json` | The colour, size, shape and font values of the wireframes as draft tokens (semantic tier, both themes, both densities) |
| `wireframes/*.png` | Fifteen boards at 1920 px wide (one at 1366 by 768) |
| `wireframes/src/` | The HTML, CSS and JavaScript the boards are drawn from, and the script that renders them |
| `pdf/` | The scripts and print rules that make this PDF and the two review PDFs, and the check that nothing is cut at a page end |

The living copy of the specification is a Claude doc: <https://claude.ai/artifact/LdaaqCVu8EyDMQ6C2K7c4o>.

## The boards

| Board | Shows |
| --- | --- |
| `today-annotated.png` | The current Operations screen (from the user guide), with the eleven findings pinned |
| `frame-anatomy.png` | The proposed frame and its regions |
| `home.png`, `model.png`, `setup.png`, `operations.png`, `simulate.png`, `export-sheet.png` | One job in each place of the frame |
| `operations-light-compact.png` | The light theme at compact density |
| `operations-1366.png` | A 1366 by 768 window |
| `view-marks.png` | What the view draws today, kept: the legend with tick boxes, unreachable areas hatched with numbered markers, “Show in view”, the “Hidden:” chip, the A0 mark, the cube’s caption and the axes gadget |
| `search-and-history.png` | Search results, the undo history and the status line after an undo |
| `tokens.png` | Both themes: surfaces, text, action, status, every role in the view with the accepted colours (deviation bands included), type, sizes, line styles, the three devices |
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

## Making the PDFs

The first PDFs cut figures, cards and tables in two at page ends. Since 17 Dec 2026 all three (this specification, the Setup review and the Operations review) are made by the scripts in `pdf/`, which lay each document out for A4 landscape under these rules:

- A main section starts a new page, and a heading stays with what follows it.
- A figure, wireframe, card, paragraph, list item or table row is never cut. A block that does not fit in the space left moves to the next page.
- A block taller than a page is scaled down to fit one, down to a limit set for each kind of block. In the specification ten boards and tables were scaled, the smallest to 79%.
- Something still too tall at that limit continues on the next page at a natural place: a long table between rows with its header repeated, a figure between its drawing and its numbered notes. In the specification that is three tables (the view's indicators, the components and the open questions).

Each document is rendered twice. The first render carries invisible markers at the top and bottom of every kept block, and `check.js` reads them back from the PDF and reports any block whose two ends are on different pages. The second render has no markers and is the file that is kept; the check confirms it has the same characters on every page as the first. On 17 Dec 2026 the check found no split block in any of the three (782 blocks in the specification, 819 in the Setup review, 1,883 in the Operations review).

```sh
# this specification (needs: npm install markdown-it; the fonts named below; pdftotext for the check)
node pdf/spec-to-html.js design-system-specification.md /tmp/spec.html
node pdf/mkpdf.js /tmp/spec.html /tmp/spec-checked.pdf pdf/spec.json --markers
node pdf/mkpdf.js /tmp/spec.html design-system-specification.pdf pdf/spec.json
node pdf/check.js /tmp/spec-checked.pdf design-system-specification.pdf

# a review report, from its saved HTML page
node pdf/mkpdf.js /path/to/index.html review.pdf pdf/setup.json   # or pdf/ops.json
```

The specification's Markdown is still exported from the Claude doc; only the PDF is made here. The review reports' HTML pages are Claude artifacts and are not in the repository; their PDFs are on the reviews' own branches.

## Checks made

- Every board was rendered and looked at; layout faults found that way were fixed and the boards rendered again.
- Contrast was computed from the token values with the WCAG 2 formula (the figures are in the specification and on `tokens.png`). Nothing was measured on a screen.
- The view's indicators were listed from the accepted UI specification (sections 7.2 to 7.5 and 11.2 to 11.5), not from the running program. The specification's table is the list to check against; the boards show a sample.
- Each PDF was checked for blocks cut at a page end as described under *Making the PDFs*, and every page was looked at as a small image; a few were looked at at reading size.
- No user was observed. The persona tests in the specification are walkthroughs in character.
- The research report was not checked against its sources here: this container cannot reach most of them. Its own grades and its list of gaps are carried into the specification.
- No cargo or xtask check was run, because no code or project document was changed.
