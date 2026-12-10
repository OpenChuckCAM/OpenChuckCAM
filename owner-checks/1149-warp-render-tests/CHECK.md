# Owner check for #1149: the viewport render tests on the WARP software renderer

**For:** the project owner, on a Windows PC. **Time:** about 10 minutes of your attention, plus a build (about 10 minutes) and an unattended loop (about 1 hour). **Machine:** none. **Needs:** Git and the Rust toolchain (rustup), as for building the project from source. No project file is needed.

> [!WARNING]
> This check runs tests only; it writes no G-code. Generated G-code is yours to verify before it runs on a machine.

## Why a check is needed

On 5 Dec 2026 the `UI smoke test (windows-latest)` job crashed with `STATUS_ACCESS_VIOLATION` (exit code `0xc0000005`) in the viewport render tests, on the WARP software renderer ("Microsoft Basic Render Driver", Dx12). It is rare: of the 157 Windows legs of that job that finished between 1 and 10 Dec 2026, this was the only failure; the other 156 passed.

The render tests ran as threads of one process, and each test opened its own graphics device and drew on it at the same time as the others. The crash came after four tests had opened a device and before any test finished, which points at many devices in use at once. The pull request makes every test share one device and draw on it one test at a time, which is also how the application uses its one device. It changes only the test file; the program is unchanged.

What the tests can show: on Linux (Mesa lavapipe) all 21 render tests pass with one device, and a new test checks that every test gets the same device and takes turns on it. What they cannot show: a crash seen once in 157 runs cannot be proven gone by one green CI run, and the cause in WARP itself was not seen (Windows was not available where the change was made). So the evidence is a long run of passes on WARP.

## What to do

1. Open PowerShell in a checkout of the repository and switch to the pull request's branch (or `main` once it has merged):
   ```powershell
   git fetch origin
   git checkout <the pull request's branch, or main after the merge>
   ```
2. Pick the WARP renderer even if the PC has a graphics card, and make a missing adapter a failure, then build the test once:
   ```powershell
   $env:WGPU_BACKEND = "dx12"
   $env:WGPU_ADAPTER_NAME = "Microsoft Basic Render Driver"
   $env:OPENCHUCK_REQUIRE_ADAPTER = "1"
   cargo test --locked -p openchuck-viewport --test render -- --nocapture
   ```
   The first lines must show `adapter: AdapterInfo { name: "Microsoft Basic Render Driver", ... backend: Dx12 ...}` once, and the end `test result: ok. 21 passed`.
3. Run the tests 200 times and count the failures (unattended, about an hour):
   ```powershell
   $fail = 0
   foreach ($i in 1..200) {
     cargo test --locked -q -p openchuck-viewport --test render *> "run-$i.log"
     if ($LASTEXITCODE -ne 0) { $fail++; "run $i failed (exit $LASTEXITCODE)" }
   }
   "failures: $fail of 200"
   ```
4. If any run failed, keep its `run-<n>.log`.

## Expected

| Check | Expected result |
| --- | --- |
| Step 2 | one `adapter:` line naming Microsoft Basic Render Driver on Dx12; 21 passed |
| Step 3 | `failures: 0 of 200` |

At the rate seen in CI (one crash in 157 runs), 200 runs of the old tests would show a crash about seven times in ten, so 0 of 200 is good but not complete evidence. The rest comes from CI: the issue can close when the `UI smoke test (windows-latest)` leg has passed on every run for two weeks after the merge (about 150 runs).

## What to report

On #1149: the `failures:` line, the Windows version (`winver`), the commit (`git rev-parse --short HEAD`), and any failed run's log. If a run failed with `0xc0000005`, the change did not remove the crash, and the issue stays open for a further look (the next step would be running the tests with `--test-threads=1` on the old code, to tell whether WARP crashes on one device too).
