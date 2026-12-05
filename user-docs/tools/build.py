# SPDX-License-Identifier: AGPL-3.0-or-later
"""Builds the user guide with mdBook and finishes the pages (decision 0400, NFR-19).

    python3 user-docs/tools/build.py --out DIR [--nightly YYYY-MM-DD | --version X.Y.Z --tag app-vX.Y.Z]

Without --version it builds the development version: with --nightly DATE the published "latest"
(the nightly build of that date), without it a preview. MDBOOK names the mdBook binary
(default `mdbook`, pinned in .github/actions/user-docs/action.yml). After mdBook it:
- makes the contents list work without JavaScript (links relative to the page, the current page
  marked), because mdBook's {{#toc}} writes links relative to the site root;
- fills in the version, the footer stamp and the program's own G-code notice (NFR-12);
- keeps the text between <!--latest-only--> markers in the latest copy and the text between
  <!--release-only--> markers in a release's copy, and fills @@DOWNLOAD_URL@@ (the release's own page,
  or the nightly pre-release) and @@RELEASE_VERSION@@, so a release's guide never sends the reader to
  a development build (issue 1004);
- folds each section of changes on the release notes page, closed, with the number of its bullets
  in its title and its fixes last (decision 0704);
- adds the stylesheet, the version script and the interface's IBM Plex fonts, copied unmodified
  from apps/openchuck-ui/assets/fonts (OFL-1.1) so the repository holds one copy of them.
The date in the stamp is the commit's date, so the same commit always builds the same pages.
"""
import argparse
import html as htmllib
import os
import re
import shutil
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
BOOK = os.path.abspath(os.path.join(HERE, ".."))
REPO = os.path.abspath(os.path.join(BOOK, ".."))
FONTS = os.path.join(REPO, "apps", "openchuck-ui", "assets", "fonts")
# The guide's favicon (decision 0542), written by `cargo xtask icon`. Kept out of theme/, where mdBook
# would copy it under a hashed name the page template cannot link.
FAVICON = os.path.join(BOOK, "favicon")
FONT_FILES = ["IBMPlexSans-Regular.ttf", "IBMPlexSans-SemiBold.ttf", "IBMPlexMono-Regular.ttf", "IBMPlexMono-SemiBold.ttf"]

sys.path.insert(0, HERE)

import check  # noqa: E402

_NAV = re.compile(r'(<nav class="sidebar".*?</nav>)', re.S)
_HREF = re.compile(r'<a href="([^"#:]+\.html)">')
_BANNER = re.compile(r"<!--latest-banner-->.*?<!--/latest-banner-->", re.S)
# Text only one kind of copy shows (issue 1004): the latest copy describes the nightly build, a
# release's copy describes that release, so the pages that tell the reader where to download say so.
_LATEST_ONLY = re.compile(r"<!--latest-only-->.*?<!--/latest-only-->", re.S)
_RELEASE_ONLY = re.compile(r"<!--release-only-->.*?<!--/release-only-->", re.S)
RELEASES = check.RELEASES


def download_tag(version, tag=None):
    """The tag a copy of the guide sends the reader to: the tag it was built for (a release's own, or
    a candidate's, whose pre-release exists before the release does), or the nightly build."""
    return (tag or f"app-v{version}") if version else "nightly"


def download_url(version, tag=None):
    """Where a copy of the guide sends the reader for the program: its own release or candidate, or the nightly build."""
    return f"{RELEASES}/tag/{download_tag(version, tag)}"
# mdBook 0.5.4 writes a part title as an li inside another li, which is not valid HTML.
_PART = re.compile(r'<li class="chapter-item[^"]*"><li class="part-title">(.*?)</li></li>', re.S)
_OL_START = re.compile(r'<ol start="(\d+)">')


def fix_nav(text, rel):
    """Make the contents' links relative to the page at `rel`, mark the current page, and un-nest part titles."""
    prefix = "../" * rel.count("/")

    def nav(m):
        def link(a):
            target = a.group(1)
            current = ' aria-current="page"' if target == rel else ""
            return f'<a href="{prefix}{target}"{current}>'
        return _PART.sub(r'<li class="part-title">\1</li>', _HREF.sub(link, m.group(1)))

    return _NAV.sub(nav, text, count=1)


def fix_lists(text):
    """Carry a list's start number into the theme's step counter, which ignores the start attribute.

    A procedure that a figure interrupts goes on in a second list that starts at its next number.
    """
    return _OL_START.sub(lambda m: f'<ol start="{m.group(1)}" style="counter-reset: step {int(m.group(1)) - 1}">', text)


# The sections of changes in the release notes, in their order: the same list as SECTIONS in
# xtask/src/changelog.rs, which an xtask test compares with this one (decision 0704).
SECTIONS = (
    "UI and workflow",
    "Models, setups and workholding",
    "Tools and tool libraries",
    "Operations and strategies",
    "Simulation",
    "G-code generation and posts",
    "Command line",
    "User guide and examples",
)
_SECTION_H3 = re.compile(r'<h3 id="([^"]*)"><a class="header" href="#[^"]*">(.*?)</a></h3>\s*<ul>\n')
_LI = re.compile(r"<(/?)(li|ul|ol)\b[^>]*>")
_FIX = re.compile(r"\s*(<p>)?\s*<strong>Fixed:")


def _items(ul_body):
    """The top-level <li> elements of a list's inner HTML, each whole, and the end of the last."""
    items, depth, start = [], 0, None
    for m in _LI.finditer(ul_body):
        closing, tag = m.group(1) == "/", m.group(2)
        if not closing:
            if tag == "li" and depth == 0:
                start = m.start()
            depth += 1
        else:
            depth -= 1
            if depth < 0:
                return items, m.start()
            if tag == "li" and depth == 0:
                items.append(ul_body[start:m.end()])
    return items, None


def fold_sections(text, rel):
    """On the release notes page, each section of changes (a heading named in SECTIONS directly
    followed by a list) becomes a closed <details> whose title is the heading with the number of its
    bullets, and its fixes (a bold lead starting "Fixed:") move after its other bullets, each group in
    page order (decision 0704). Other pages, print.html among them, and other headings are left as
    they are."""
    if rel != "release-notes.html":
        return text
    out, pos = [], 0
    for m in _SECTION_H3.finditer(text):
        if m.start() < pos or htmllib.unescape(m.group(2)) not in SECTIONS:
            continue
        items, end = _items(text[m.end():])
        if end is None or not items:
            continue
        is_fix = [bool(_FIX.match(i[i.index(">") + 1:])) for i in items]
        fixes = [i for i, f in zip(items, is_fix) if f]
        others = [i for i, f in zip(items, is_fix) if not f]
        close = m.end() + end + len("</ul>")
        out.append(text[pos:m.start()])
        out.append(f'<details class="changes"><summary><h3 id="{m.group(1)}">{m.group(2)} ({len(items)})</h3></summary>\n'
                   f'<ul>\n' + "\n".join(others + fixes) + "\n</ul></details>")
        pos = close
    out.append(text[pos:])
    return "".join(out)


def _release_candidate(version, tag):
    """The candidate number of `tag` (None for the release's own tag), or a ValueError.

    A release's tag is app-v<version>; a release candidate's is app-v<version>-rc<N>, N a positive
    whole number with no leading zero (decision 0717). The version is the release's in both.
    """
    if tag == f"app-v{version}":
        return None
    match = re.fullmatch(re.escape(f"app-v{version}") + r"-rc([1-9][0-9]*)", tag or "")
    if not match:
        raise ValueError(f"a release build needs its tag app-v{version} or app-v{version}-rc<N>, not {tag!r}")
    return int(match.group(1))


def fill(text, version, tag, commit, date, notice, nightly=None):
    """Fill the template's placeholders.

    version None: the development version. With `nightly` (the date of the nightly build it was
    built for) it is the published "latest"; without, a preview (a pull request or a local build).
    """
    if version is None:
        if nightly:
            stamp = f"Describes the nightly build of {nightly}, commit {commit}."
        else:
            stamp = f"Describes the development version at commit {commit} of {date} (a preview, not a published build)."
        text = text.replace("<!--latest-banner-->", "").replace("<!--/latest-banner-->", "")
        text = _RELEASE_ONLY.sub("", text).replace("<!--latest-only-->", "").replace("<!--/latest-only-->", "")
        meta, label = "latest", "latest"
    else:
        if nightly:
            raise ValueError("a release build is not a nightly build")
        candidate = _release_candidate(version, tag)
        label = f" release candidate {candidate}" if candidate else ""
        stamp = f"Describes OpenChuckCAM {version}{label} ({tag}, commit {commit}), built {date}."
        text = _BANNER.sub("", text)
        text = _LATEST_ONLY.sub("", text).replace("<!--release-only-->", "").replace("<!--/release-only-->", "")
        # The release's download heading takes the id the latest copy's has, so the links to it
        # (the release notes' history and the published address of the install page) work in both.
        text = text.replace("download-release", "download-a-development-build")
        meta, label = version, version
    return (text.replace("@@DOCS_VERSION@@", meta)
                .replace("@@DOWNLOAD_URL@@", download_url(version, tag))
                .replace("@@DOWNLOAD_TAG@@", download_tag(version, tag))
                .replace("@@RELEASE_VERSION@@", version or "")
                .replace("@@VERSION_LABEL@@", f"Version: {label}")
                .replace("@@STAMP@@", stamp)
                .replace("@@GCODE_NOTICE@@", notice))


def _git(*args):
    return subprocess.run(["git", *args], cwd=REPO, capture_output=True, text=True, check=True).stdout.strip()


def build(out, version=None, tag=None, nightly=None):
    mdbook = os.environ.get("MDBOOK", "mdbook")
    if os.path.exists(out):
        shutil.rmtree(out)
    subprocess.run([mdbook, "build", BOOK, "--dest-dir", out], check=True)
    commit = _git("rev-parse", "--short=7", "HEAD")
    date = _git("log", "-1", "--format=%cs")
    notice = check.read_notice(REPO)
    for root, _, files in os.walk(out):
        for name in files:
            path = os.path.join(root, name)
            if name.startswith("searchindex") and name.endswith(".js"):
                # The search index holds the page text too, placeholders included.
                with open(path, encoding="utf-8") as f:
                    text = f.read()
                with open(path, "w", encoding="utf-8") as f:
                    f.write(text.replace("@@VERSION_LABEL@@", "Version: " + (version or "latest")))
                continue
            if not name.endswith(".html"):
                continue
            rel = os.path.relpath(path, out).replace(os.sep, "/")
            with open(path, encoding="utf-8") as f:
                text = f.read()
            text = fill(fold_sections(fix_lists(fix_nav(text, rel)), rel), version, tag, commit, date, notice, nightly)
            with open(path, "w", encoding="utf-8") as f:
                f.write(text)
    # mdBook's contents frame for readers without JavaScript; this theme puts the contents in each
    # page instead, so nothing links to it, and mdBook writes it without a <title>.
    toc = os.path.join(out, "toc.html")
    if os.path.exists(toc):
        os.remove(toc)
    os.makedirs(os.path.join(out, "fonts"), exist_ok=True)
    for name in FONT_FILES:
        shutil.copyfile(os.path.join(FONTS, name), os.path.join(out, "fonts", name))
    # The OFL asks for the licence and the copyright notice to travel with the fonts.
    for name in ("OFL-1.1.txt", "IBM-Plex-NOTICE.txt"):
        shutil.copyfile(os.path.join(REPO, "LICENSES", name), os.path.join(out, "fonts", name))
    for name in ("style.css", "versions.js"):
        shutil.copyfile(os.path.join(BOOK, "theme", name), os.path.join(out, name))
    copy_favicons(out)


def copy_favicons(out):
    """Copy the guide's favicon files to the site's root, unchanged, as the page template links them."""
    for name in ("favicon.svg", "favicon.png"):
        shutil.copyfile(os.path.join(FAVICON, name), os.path.join(out, name))


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--out", required=True)
    ap.add_argument("--version", help="a release version (X.Y.Z); without it, the development version")
    ap.add_argument("--tag", help="the release tag, app-v<version> or, for a release candidate, app-v<version>-rc<N>")
    ap.add_argument("--nightly", metavar="DATE", help="the date of the nightly build this development version is published for")
    args = ap.parse_args(argv)
    try:
        build(os.path.abspath(args.out), args.version, args.tag, args.nightly)
    except (ValueError, subprocess.CalledProcessError) as e:
        print(f"error: {e}", file=sys.stderr)
        return 1
    print(f"Built the {'development version' if not args.version else args.version} in {args.out}.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
