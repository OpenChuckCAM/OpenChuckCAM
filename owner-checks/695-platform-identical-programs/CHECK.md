# Owner check for #695: the same program on your Windows PC and your Mac

**For:** the project owner, on your own Windows PC (x86-64) and your Mac (Apple silicon). **Time:** about 10 minutes on each computer. **Machine:** none. **Project:** the baluster example from the nightly's examples zip (public; nothing of yours is needed). Send numbers only.

> [!WARNING]
> Nothing in this check shows that a program is safe to run. Do not run the G-code on a machine from this check. Generated G-code is yours to verify before it runs on a machine.

## Why a check is needed

The same project, post and version must give the same G-code on every platform the release ships (GC-07, NFR-06). CI now shows this on its own runners:

- The platform identity guard (`platform_identity`) passes on Linux x86-64, Windows x86-64 and macOS arm64.
- A new test regenerates the shipped baluster example and compares its Makera Z1 program with a reviewed golden file, `baluster_makera-z1.nc` (in [`programs/`](programs/)), on the same three runners.
- The nightly's shipped Linux binary (release build), run on a different glibc from CI's, writes the same program, except for the version line.

What CI cannot show is your own computers. A program calls the operating system's maths library for `sin`, `cos`, `atan2` and the like: Windows' Universal C Runtime and macOS's system `libm`. Those give different last bits on different versions (decision 0719 measured it between the runners). The toolpath's choices are built so that last-bit differences do not change them (decision 0113), so the program should still be identical, but only a run on your own Windows and macOS versions shows it.

## What to do

On each computer:

1. Download the latest nightly from the Releases page (tag `nightly`): the archive for the computer (`...-x86_64-pc-windows-msvc.zip` on Windows, `...-aarch64-apple-darwin.tar.gz` on the Mac) and `...-examples.zip`. Use the **same nightly** on both computers. Unpack both.
   On the Mac, if macOS refuses to open `openchuck-cli` because it was downloaded, run `xattr -dr com.apple.quarantine .` in the unpacked folder first (the archive is ad-hoc signed, not notarised).
2. Note the build: `openchuck-cli --version` (the `Commit:` line).
3. Copy the folder `baluster/baluster-project` out of the examples to a scratch folder, then regenerate it. The tool-length warning on tool 104 is expected for this example; the flag only lets the file be written for this comparison.
   - Windows (PowerShell, in the unpacked archive folder):
     ```powershell
     .\openchuck-cli.exe regenerate <scratch>\baluster-project --post makera-z1 --tool-numbers keep --acknowledge-collision-warnings --out <scratch>\out
     Get-FileHash <scratch>\out\01-setup-1.nc -Algorithm SHA256
     ```
   - Mac (Terminal, in the unpacked archive folder):
     ```sh
     ./openchuck-cli regenerate <scratch>/baluster-project --post makera-z1 --tool-numbers keep --acknowledge-collision-warnings --out <scratch>/out
     shasum -a 256 <scratch>/out/01-setup-1.nc
     ```
4. Optional, if the nightly is the one of 9 Dec 2026 (commit `15d629e9`) or a later one that has not changed the baluster's path: download [`programs/baluster_makera-z1.nc`](programs/baluster_makera-z1.nc) (use the GitHub **Download raw file** button, so the line endings stay as they are) and compare. Only line 2 may differ: yours says `(OpenChuckCAM 0.90.0)` (or the nightly's version), the golden file says `(OpenChuckCAM <version>)`.
   - Windows: `fc.exe <scratch>\out\01-setup-1.nc baluster_makera-z1.nc`
   - Mac: `diff <scratch>/out/01-setup-1.nc baluster_makera-z1.nc`

## Expected

| Check | Expected result |
| --- | --- |
| The SHA-256 of `01-setup-1.nc`, Windows and Mac, same nightly | the same on both, and the same as the Linux run of that nightly (I run it) |
| For the nightly of 9 Dec 2026 (commit `15d629e9`, version 0.90.0) | `522F229E9B753B90015FA5AD5A63B320923A60CB8D96B97FC54BD03FDEEF8DF1` (the Linux binary's result) |
| The comparison with the golden file (step 4) | one difference: line 2, the version |

**Pass:** the hashes match. **Fail:** they differ. Then send the first differing line from `fc` or `diff` against the other computer's file (or the golden file).

## What to report on #695

- For each computer: the `Commit:` line, the Windows version (`winver`) or macOS version (Apple menu > About This Mac), and the SHA-256.
- Pass or fail, and on a fail the first differing line.

If both match, #695 can close. If one differs, decision 0719 has the fallback the owner pre-approved: route the differing maths through the `libm` crate (OI-2290), with its record for the owner to accept first.

## How the golden program was made

`OPENCHUCK_BLESS=1 cargo nextest run -p openchuck-app -E 'test(~the_tutorial_piece_writes_the_golden_program)'` on Linux x86-64, from `main` at `d60a58e5` (0.90.0) with the new test, 10 Dec 2026. The example project is used as shipped. SHA-256 of [`programs/baluster_makera-z1.nc`](programs/baluster_makera-z1.nc): `17959fd5852d2e48eaf4ded4956ac8577bf1b91dfa2f5045c901322375981c9e`.
