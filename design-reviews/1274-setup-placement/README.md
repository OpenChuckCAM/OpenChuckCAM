# Stock, part and work zero placement: design review

The exported report for issue [#1274](https://github.com/OpenChuckCAM/OpenChuckCAM/issues/1274): a competitor review, a map of today's Setup workflow, three redesign options with wireframes, storyboards and flow diagrams, and the open questions for the owner.

- `stock-part-and-zero-placement-review.pdf`: the report, 51 pages, exported on 16 Dec 2026.

## Second edition, 16 Dec 2026

This edition aligns the report with the interface design system (issue [#1292](https://github.com/OpenChuckCAM/OpenChuckCAM/issues/1292); its folder, `design-reviews/ui-design-system/`, is on branch `claude/intelligent-franklin-46i131`), which was written after the review. What the review asks, in what order, and what it stores has not changed.

- The three option wireframes are redrawn in the design system's frame: one top bar with a mark on each workspace, the project panel, the view strip, the tray and the bottom bar.
- Option C's inspector uses the shared parts: the selected item's header, five numbered answer cards (clearance and tabs is the fifth), the "At the machine" note, and the exact positions at the foot.
- Stock shape is a list, not four buttons in a row. Option C's drawing has the X scale.
- The proposal uses the design system's words: workspace, project panel, tray, bottom bar.
- A new section 12 shows Option C in the design system's look, maps each element to its shared part, and lists every change.
- The audience, the frame, the badge and the way a typed value is applied are asked once, in #1292, and are no longer repeated as this review's questions.

The research, the account of today's Setup step, the stock cases, the zero and probing section, the flows and the storyboards are unchanged.

The first edition (50 pages, 13 Dec 2026) is the previous commit on this branch, `847f475`.

This is a design exercise. It changes no code and no project document, and it is not a source of truth. The design system it is aligned with is itself a proposal. The file is kept on this branch so the issue can link to it; it is not meant to be merged as it stands.
