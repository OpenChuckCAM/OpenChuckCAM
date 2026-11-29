# Command-line output behind the #779 pack

Made on 29 Nov 2026 with a release build of `main` at `80e87962` (0.79.0), Linux x86_64. Each variant is a copy of [`../project/`](../project/), changed only in the Finish operation's three settings:

| Variant | Face free ends | Finish to a point | Adaptive spacing |
| --- | --- | --- | --- |
| A (the project as given) | on | on | on |
| B | off | on | on |
| C (before the change, with the old default) | on | off | on |
| D | off | off | on |
| E | on | on | off |

Commands, from the folder holding the copies:

```sh
openchuck-cli regenerate <variant> --post linuxcnc --tool-numbers keep --grouping operation --acknowledge-collision-warnings --out <variant>-out
openchuck-cli simulate <variant>
```

`--acknowledge-collision-warnings` is needed only because of the baluster's existing warning about tool 104's length. It has nothing to do with this check.

## Files

- `regenerate-A.txt` to `regenerate-E.txt`: the output of `regenerate`.
- `simulate-A.txt` to `simulate-D.txt`: the output of `simulate` at the default 0.1 mm cell.
- `radius-left-past-the-point.txt`: the radius the Finish's swept ball leaves on the axis side, read from each LinuxCNC program.
  - The program has Y 0, so Z is the ball's tip height above the rotary axis.
  - At each X, the figure is the lowest underside of any ball centre within one radius (1.5875 mm).
  - The columns are X 60, 60.5, 60.75, 61 (the point), 61.25, 61.5, 61.75, 62, 62.5 and 63 mm.
  - The last figure on each line is the lowest tip height at or past X 61.
  - This is a measure of the program only. It is not a simulation, and it compares with the record's own table (decision 0695, "#779: the finial's tip").
- `turns-per-band.txt`: how many turns of the Finish's helix cross A = 0 in each band of X, with adaptive spacing off (E) and on (A).

The helper scripts that read the programs were throwaway and are not kept. Nothing here shows that any program is safe to run.
