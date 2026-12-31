# Air cut on the Makera Z1

An [air cut](../glossary.md#air-cut) runs a program on the machine with **no tool fitted and no material in the chuck**, at reduced feed. Every move happens in the air, so you can watch the program and stop it before anything can be damaged. Run one for every new program, and again whenever you change the machine profile, the post or the setup.

> [!NOTE]
> This page adapts the project's own air-cut procedure, [`docs/z1-air-cut-procedure.md`](https://github.com/OpenChuckCAM/OpenChuckCAM/blob/main/docs/z1-air-cut-procedure.md), for any program you make. That document is the authority: where the two differ, follow it, and tell the project.

> [!WARNING]
> Stay at the machine for the whole run, with the emergency stop within reach of your hand. Any move you did not expect, any alarm or any line the controller rejects ends the air cut: stop, write down the line it happened at, keep the program, and do not go on to a cut.

## Before you start

1. Complete sections 1 and 2 of the [safe-practice checklist](checklist.md).
2. Note the controller's firmware version. The project's checks of the Makera Z1 were made on firmware 1.1.2 and 1.1.3. On another version, do not assume the machine behaves the same way: check which way A turns, what `G92.4 A0 S0` does and how the controller times moves that turn A before you run a program.
3. Measure the height of the rotary axis on your machine with Makera's 4th-axis Z probing routine, and compare it with the value in the machine profile. It holds for the tool or probe fitted when you measure it. If it differs, correct the profile and generate the program again: a wrong axis height moves every Z in the program.
4. Check the travel of your machine against the profile. The built-in Makera Z1 profile holds X −207 to −1, Y −160 to −1 and Z −102 to −1 in machine coordinates, the limits measured on one Z1 with firmware 1.1.3.
5. Set the work offset (G54) with Y0 and Z0 on the centre line of the rotary axis, and X0 at the setup's **Zero at X**, at least 10 mm clear of the jaws.
6. Send `$#` in the controller's console to read G54 and the tool length offset (`TL0`), and write them down, with the face X0 was measured from and the distance.
7. Remove the tool from the spindle. Leave the chuck empty, or close the jaws on nothing.
8. Clear the bed and close the enclosure.
9. Put a piece of tape on one jaw, so you can see which way A turns.

> [!WARNING]
> The Z1 can change G54 without a program running. Its 4-axis setup sets G54 itself, and the work-origin and 4th-axis set-up buttons of the Makera Controller set it again after you have set it by hand. A `G10 L2 P1` command with a Z word also clears the tool length offset, which moves the work Z by that amount. Read `$#` at the start of every session and after any of these.

## Run it

1. Open the program and read it: the header names the project, the setup and the software version; the units are millimetres; the safe Z (`Z45.000` with the built-in Makera Z1 profile's default) suits the measured axis height.
2. Set the feed override to 10 %.
3. Start the program and watch the first 20 lines with your hand near the stop. A tool change line (`T1 M6`) and a spindle start run as written, with no tool fitted: see [What the Z1 does at a tool change and at the end](#what-the-z1-does-at-a-tool-change-and-at-the-end).
4. Compare the motion with the [simulation](../concepts/simulation.md).
5. Watch A. A positive A move turns the top of the chuck towards the front of the machine.
6. Watch for the line `G92.4 A0 S0`, which unwinds A after cuts that turn it more than once. The A reading changes, but **A does not move**, and the next A move goes the short way.
7. If everything matched what you expected, you may run it again at a higher override, in steps (25 %, 50 %, 100 %).

## What the Z1 does at a tool change and at the end

These moves are the controller's own. They were seen on one Z1 with firmware 1.1.3, so watch for them, and do not count on them on another machine or firmware.

- At `T1 M6` the controller shows the tool change, touches off on the tool length switch, then returns to its `G28` position. It asks for the change even with no tool fitted.
- `G28`, also near the end of the program, raises the spindle to machine Z −3 first, then goes to machine X −11.6, Y −14.6.
- The spindle turns at 4000 rpm or more, even where the program asks for a speed from 1000 to 4000 rpm.

## Record it

Write down, for each run: the date, the firmware, the program file, the software version, the override, the axis height you measured and the tool or probe it was measured with, G54 and `TL0` from `$#`, the face X0 was measured from, any alarm or rejected line, the A reading before and after the unwind, and whether the motion matched the simulation. A photo of a filled-in sheet is enough. Keep the record with the program.

## After the air cut

Make the first cut only when the air cut passed. Use soft, low-cost material such as wax, foam or tooling board, and follow sections 3 and 4 of the [safe-practice checklist](checklist.md).

The air cut has no tool fitted, so it does not show whether the spindle has room above a real tool. Check that before the first cut:

1. Fit the program's own tool and let the machine measure it. Keep the chuck empty.
2. Set the feed override to 10 % and keep your hand near the stop.
3. Start the program, and stop it after its first move at the safe Z.
4. Read the machine Z. It must be below the top of the Z travel (−1 on the Z1). With more than one tool, repeat this with the longest one.

On the project owner's Z1, with the tool length offset set from the collet face, the machine Z to expect is −73 plus the tool's stick-out plus the safe Z: at a safe Z of 45 mm, a tool that sticks out up to 27 mm fits. Your machine may differ.
