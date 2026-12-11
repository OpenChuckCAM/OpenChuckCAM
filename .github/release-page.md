{{WHAT}}

{{#candidate}}
**This is a release candidate: a pre-release for testing, not the release.** It is the version {{VERSION}} as it stands before release, and it keeps its settings, machine profiles, tool library and log in the Pre-release folders, separate from a release's. The program says "release candidate {{CANDIDATE}}" in Help > About.

{{/candidate}}
**{{NOTICE}}**

## Before you use it

{{BEFORE}}

The known limitations and known issues of this version are in the [release notes]({{NOTES_URL}}).

## Downloads

Each archive holds `openchuck-cli`, the desktop application (`openchuck-ui`; on macOS `OpenChuckCAM.app`), the STEP reader, the licences, the third-party notices, the tool data credits and a README. `{{NAME}}-examples.zip` holds the example projects. `{{NAME}}-x86_64-pc-windows-msvc-setup.exe` is the Windows installer: it installs for you only, needs no administrator rights, updates an older install in place and leaves your projects, settings and libraries alone.

## The programs are not signed or notarised

macOS blocks them the first time and Windows SmartScreen may warn, for the installer too; the README in each archive says how to open them. The Linux archive's README names the oldest glibc it needs; the macOS archive is for Apple silicon only.
