# Command-line output behind the #1035 B pack

Made on 6 Dec 2026 with a release build of the change's branch (0.90.0), Linux x86_64, 4 cores.

| Case | Project | Finish entry |
| --- | --- | --- |
| `rough-ramp` | `project/` as given (Rough, then Finish) | Ramp |
| `rough-plunge` | `project/` with Finish's `entry = "plunge"` | Plunge |
| `alone-ramp` | `project/` without Rough | Ramp |
| `alone-plunge` | `project/` without Rough, Finish's `entry = "plunge"` | Plunge |

```sh
openchuck-cli regenerate <case> --post makera-z1 --tool-numbers keep --grouping operation --acknowledge-collision-warnings --acknowledge-partial-path --out <case>-out
openchuck-cli simulate <case>
```

The "before" figures in `CHECK.md` came from the same commands on `main` at `59538b3`.

Nothing here shows that any program is safe to run.
