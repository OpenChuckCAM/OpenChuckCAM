# SPDX-License-Identifier: AGPL-3.0-or-later
"""Screens of the worked example "Limit an operation to a region" (user-docs/src/examples/limit-to-a-region.md).

Run with `python3 user-docs/tools/capture_example.py region`. The click positions belong to the
layout of the build they were taken with, at 1920 x 1080; change them and the page together.
"""

# Generate waits, bounded, until the status bar reads Ready again (issue 629): the Finish limited by
# an avoid set takes the longest, about 40 s here.


def results_end(cap):
    """The Results list scrolled to its end: the volumes, past the notes of each operation (#600)."""
    cap.scroll(900, 950, 12)


def run(cap, work):
    cap.click(243, 460, 2)                     # SELECTION SETS +: starts picking
    cap.click(577, 98, 2)                      # Front view
    cap.click(1085, 445, 2)                    # the ball of the finial, By angle 30 degrees
    cap.fill(1658, 277, "Finial ball")         # the set's name
    cap.shot("01-pick-the-ball")
    cap.click(1787, 277, 2)                    # Save as new set
    cap.key("Escape")                          # stop picking
    cap.click(148, 578, 2)                     # 2 Finish
    cap.click(90, 550, 2)                      # hide 1 Rough's path, before generating (#607)
    cap.generate(at=(1855, 1057))              # Generate: the whole part, as in the tutorial
    # A generated operation shows its Result summary above Geometry, so the Inspector's rows below
    # it stand 108 px lower than before generation (18 px more while the operation is stale).
    cap.click(1640, 932, 1)                    # fold TOOL AND FEEDS: its feed-limit note is under review (#600)
    cap.click(452, 789, 2)                     # Results
    results_end(cap)
    cap.shot("02-before")
    cap.click(1817, 505, 1.5)                  # Cut on: Add a set...
    cap.click(1807, 538, 2)                    # Finial ball
    cap.generate(at=(1855, 1057))
    results_end(cap)
    cap.shot("03-cut-on")
    cap.click(1879, 537, 2)                    # the x at the end of Finial ball's line: Cut on is empty again (#759)
    cap.click(1817, 587, 1.5)                  # Avoid: Add a set...
    cap.click(1807, 620, 2)                    # Finial ball
    cap.generate(at=(1855, 1057))
    results_end(cap)
    cap.shot("04-avoid")
