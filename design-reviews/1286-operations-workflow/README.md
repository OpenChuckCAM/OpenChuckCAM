# The Operations workflow: design review

The exported report for issue [#1286](https://github.com/OpenChuckCAM/OpenChuckCAM/issues/1286): a review of how other CAM programs handle operations and what their users complain about and praise, a map of today's Operations step with fourteen findings, and a redesign with flow diagrams, wireframes, storyboards and user stories, ending in a proposed design update and the open questions for the owner.

- `operations-workflow-review.pdf`: the report, 148 pages on A4 landscape, rendered on 17 Dec 2026. The report itself is the first 70 pages; Appendix A (from page 71) and Appendix B (from page 94) are the two research passes in full.

## Revision of 16 Dec 2026

This revision aligns the report with the interface design system (issue [#1292](https://github.com/OpenChuckCAM/OpenChuckCAM/issues/1292); its folder, `design-reviews/ui-design-system/`, is on branch `claude/intelligent-franklin-46i131`), which was written after the review and takes its question cards, outcome strip and levels as parts every workspace shares. What the review proposes for operations has not changed.

- Figure 7, the whole window, is redrawn in the design system's frame: one top bar with a mark on each workspace, the project panel as a plan, the view strip, the tray and the bottom bar. The workflow bar and the "Needs attention" badge are gone from it.
- The operation has the shared header in figures 7 and 9: name, a line saying what it is, the outcome strip with the operation's own Generate, and the needs line.
- Fine tuning is described as the last group of a card under All, not as a third position of the switch.
- Stages 4 and 5 use the design system's words: workspace, project panel, tray, bottom bar, and "window" for Add operation.
- A new section after stage 5 shows the design in the design system's look, maps each of the twelve elements to its shared part, and lists every change.
- The audience, the frame and the badge are asked once, in #1292. Question 5 (accepted warnings) is reworded for a window with no badge.

Stages 1 to 3, the sources and both appendices are unchanged.

## The PDF, rendered again on 17 Dec 2026

The earlier PDFs cut figures, cards and tables in two at page ends. This one has the same content in a print layout that keeps things whole:

- Each section starts a new page, and a heading stays with what follows it.
- A figure, wireframe, card, storyboard panel, note, paragraph, list item or table row is never cut. A block that does not fit in the space left moves to the next page, which is most of why the page count rose from 118 to 148; the text is also a little larger.
- A block taller than a page is scaled down to fit one. Eleven were, the smallest to 82%.
- Some things are longer than a page at a readable size and continue on the next one. Figures 3, 7 and 9 keep the drawing and its caption on one page and put the numbered notes on the next. Eight long tables, most of them in the appendices, break between rows with the header repeated.

An automatic check of the render found none of 1,883 kept blocks split across a page. The tool that makes the PDF and checks it is in `design-reviews/ui-design-system/pdf/` on branch `claude/intelligent-franklin-46i131`.

The first export (149 pages, 15 Dec 2026) is commit `a4ee531` on this branch; the revision as first exported (118 pages) is commit `03f1f39`.

This is a design exercise. It changes no code and no project document, and it is not a source of truth. The design system it is aligned with is itself a proposal. The file is kept on this branch so the issue can link to it; it is not meant to be merged as it stands.
