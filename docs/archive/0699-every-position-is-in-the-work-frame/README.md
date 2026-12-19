# Evidence for decision 0699: the guide's text in work-zero X (WF-3, text only)

Run output cited by [decision 0699](../../decisions/0699-every-position-is-in-the-work-frame.md), *Verification of WF-3, text only* (issue #1300). The runs were made on 18 and 19 Dec 2026 with the release build of the command line (`cargo build --release -p openchuck-cli --locked`) and of the STEP worker (`cargo build --release -p openchuck-import --features kernel --bins --locked`) at `main` a46940f, version 0.93.0, on Linux x86-64 with 4 threads. Each `.out` file is a command's standard output and each `.err` file its messages (warnings, notes, the `summary:` and `estimate:` lines).

The projects were copies of the public examples under `testdata/examples/`, with the operations of each guide page added by `add_operation.rs`, which calls `Application::add_operation` so that an operation gets the defaults the **+ New operation** dialog gives it. Selection sets were written as project files by hand.

- `add_operation.rs`: the helper. It is not built by the workspace; its header says how it was run.
- `finial_ball_region.rs`: the helper that saves the baluster's finial ball as a set and puts it in **Cut on** or **Avoid** of the finish, for the *Limit to a region* page.
- `baluster/`: the baluster example project (`validate`, `simulate`, `regen`: the `regenerate` run with the Makera Z1 post behind the command-line page's sample); `rest` and `rest2`, the rest machining example with and without its Rough and Finish; `tut` and `tutA`, the tutorial's project rebuilt with today's defaults, with adaptive spacing off and on; `r1` and `r2`, the *Limit to a region* page's finish with the finial ball in **Cut on** and in **Avoid**.
- `blisk/`: the blisk example. `f1` to `f3`, face-flow finishing at the stepover, at a 0.02 mm scallop height and with the guide edge set; `s1` to `s4`, swarf with the flat end mill, the ball, the ball with the floor in Avoid, and that with Keep off the end faces off; `g1` to `g3`, the selection sets page (the floor finish with its check set, then the swarf before and after its avoid sets).
- `crankshaft/`: the simultaneous finishing example. `c1` the page's two operations at today's defaults; `c5` with a 10 degree lead; `c3` with Limit tool load off on the finish; `c2` the roughing alone and `c4` the roughing alone with Limit tool load off (both behind item (c) of OI-2363).

The points in the `simulate` output (`most material left`, `deepest overcut`) are in the setup frame, from the rotary reference point; the messages give X from the work zero (OI-2363).
