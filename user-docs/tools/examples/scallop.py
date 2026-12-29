# SPDX-License-Identifier: AGPL-3.0-or-later
"""Screens of the worked example "Stepover, stock to leave and scallop" (user-docs/src/examples/stepover-and-scallop.md).

Run with `python3 user-docs/tools/capture_example.py scallop`. The click positions belong to the
layout of the build they were taken with, at 1920 x 1080; change them and the page together.
"""

# Generate waits, bounded, until the status bar reads Ready again (issue 629): the finish at a 0.01
# mm scallop height takes the longest, under 30 s here.


def wait_ready(cap, ready, timeout=300):
    """Wait, bounded, until the status bar looks as it did when the project was opened. After the
    simulation it says "Preparing deviation colours..." for a while; a generation started then would
    wait for that text to come back."""
    waited = 0
    while cap.crop(cap.STATUS) != ready:
        if waited >= timeout:
            raise TimeoutError(f"the status bar did not return to Ready within {timeout} s")
        cap.pause(2)
        waited += 2


def export_times(cap, name, ready):
    cap.generate(3000, at=(1855, 1057))   # Generate
    cap.click(1847, 1057, 5)                   # Continue to simulate
    cap.click(1855, 1057, 4)                   # Post and export...
    cap.click(486, 556, 2)                     # One file per operation
    wait_ready(cap, ready)
    cap.shot(name)
    cap.click(1433, 207, 3)                    # close the dialog (nothing is written)


def run(cap, work):
    ready = cap.crop(cap.STATUS)
    cap.click(148, 578, 2)                     # 2 Finish
    cap.fill(1810, 889, "0.9")                 # Stepover
    cap.shot("01-stepover")
    export_times(cap, "02-time-stepover-0.9", ready)
    cap.click(300, 54, 3)                      # 3 Operations
    cap.click(300, 54, 3)
    cap.click(148, 578, 2)                     # 2 Finish
    cap.scroll(1740, 700, 3)                   # the Inspector keeps its scroll: bring Scallop height into view
    cap.fill(1810, 889, "0.01")                # Scallop height; the Inspector now has the Last run note
    cap.click(1640, 582, 1)                    # fold TOOL AND FEEDS: its feed-limit note is under review (#600)
    cap.shot("03-scallop-height")
    export_times(cap, "04-time-scallop-0.01", ready)
