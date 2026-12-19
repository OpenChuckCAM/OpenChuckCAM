# SPDX-License-Identifier: AGPL-3.0-or-later
"""Screens of the worked example "Rest machining" (user-docs/src/examples/rest-machining.md).

Run with `python3 user-docs/tools/capture_example.py rest`. The click positions belong to the
layout of the build they were taken with, at 1920 x 1080; change them and the page together.
"""

# Generate waits, bounded, until the status bar reads Ready again (issue 629). The three operations
# take about a minute on an idle machine and several on a busy one, so the wait is generous.


def run(cap, work):
    cap.click(1630, 54, 2)                     # + New operation
    cap.click(958, 379, 1.5)                   # Strategy
    cap.click(796, 652, 1.5)                   # Rest machining
    cap.click(913, 515, 2)                     # From the library...
    cap.click(430, 573, 1.5)                   # MAKERA Z1 > BALL END MILLS > Z1 ball 2x12
    cap.click(1496, 883, 2)                    # Add to project
    cap.fill(868, 327, "Rest")                 # Name
    cap.shot("01-add-rest")
    cap.click(1212, 785, 3)                    # Add (bottom right)
    cap.generate(1800, at=(1855, 1057))        # Generate: Rough, Finish and Rest
    cap.click(1640, 804, 1)                    # fold TOOL AND FEEDS (below the Result summary): its feed-limit note is under review (#600)
    cap.click(452, 789, 2)                     # Results
    cap.click(806, 831, 1)                     # Information off: warnings only (the feed-limit lines, #600)
    cap.shot("02-rest-after-finish")
    cap.click(806, 831, 1)                     # Information on again
    cap.scroll(900, 950, 10)                   # the Results list down to the volumes
    cap.shot("03-rest-results")
    cap.click(57, 550, 1)                      # untick 1 Rough
    cap.click(57, 578, 1)                      # untick 2 Finish
    cap.generate(1800, at=(1855, 1057))        # Generate: Rest alone
    cap.scroll(900, 950, 10, down=False)
    cap.click(806, 831, 1)                     # Information off: warnings only (#600)
    cap.shot("04-no-earlier-operation")        # the whole window: the four warnings fit in the list
