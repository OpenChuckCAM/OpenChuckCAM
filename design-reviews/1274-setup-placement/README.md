# Stock, part and work zero placement: design review

The exported report for issue [#1274](https://github.com/OpenChuckCAM/OpenChuckCAM/issues/1274): a competitor review, a map of today's Setup workflow, three redesign options with wireframes, storyboards and flow diagrams, and the open questions for the owner.

- `stock-part-and-zero-placement-review.pdf`: the report, 62 pages on A4 landscape, rendered on 17 Dec 2026.

## Second edition, 16 Dec 2026

This edition aligns the report with the interface design system (issue [#1292](https://github.com/OpenChuckCAM/OpenChuckCAM/issues/1292); its folder, `design-reviews/ui-design-system/`, is on branch `claude/intelligent-franklin-46i131`), which was written after the review. What the review asks, in what order, and what it stores has not changed.

- The three option wireframes are redrawn in the design system's frame: one top bar with a mark on each workspace, the project panel, the view strip, the tray and the bottom bar.
- Option C's inspector uses the shared parts: the selected item's header, five numbered answer cards (clearance and tabs is the fifth), the "At the machine" note, and the exact positions at the foot.
- Stock shape is a list, not four buttons in a row. Option C's drawing has the X scale.
- The proposal uses the design system's words: workspace, project panel, tray, bottom bar.
- A new section 12 shows Option C in the design system's look, maps each element to its shared part, and lists every change.
- The audience, the frame, the badge and the way a typed value is applied are asked once, in #1292, and are no longer repeated as this review's questions.

The research, the account of today's Setup step, the stock cases, the zero and probing section, the flows and the storyboards are unchanged.

## The PDF, rendered again on 17 Dec 2026

The earlier PDFs cut figures, cards and tables in two at page ends. This one has the same content in a print layout that keeps things whole:

- Each section starts a new page, and a heading stays with what follows it.
- A figure, wireframe, card, storyboard frame, paragraph, list item or table row is never cut. A block that does not fit in the space left moves to the next page, which is why the page count rose from 51 to 62.
- A block taller than a page is scaled down to fit one. Seven were, the smallest to 74% (the Option C wireframe).
- Two things are longer than a page at a readable size and continue on the next one: the base case card in section 7 breaks between its drawing and its form, and the table of documents the owner would need to agree breaks between rows, with its header repeated.

An automatic check of the render found none of 819 kept blocks split across a page. The tool that makes the PDF and checks it is in `design-reviews/ui-design-system/pdf/` on branch `claude/intelligent-franklin-46i131`.

The first edition (50 pages, 13 Dec 2026) is commit `847f475` on this branch; the second edition as first exported (51 pages) is commit `cf172c4`.

This is a design exercise. It changes no code and no project document, and it is not a source of truth. The design system it is aligned with is itself a proposal. The file is kept on this branch so the issue can link to it; it is not meant to be merged as it stands.
