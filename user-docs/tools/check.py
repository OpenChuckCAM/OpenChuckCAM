# SPDX-License-Identifier: AGPL-3.0-or-later
"""Style, privacy and safety checks of the user documentation (decision 0400, NFR-19, NFR-12).

    python3 user-docs/tools/check.py --site DIR [--release VERSION] [--screens strict|warn]

DIR is a built site (one version, or the assembled whole). The Markdown source in
user-docs/src/ and the documentation workflows are read from the repository this file is in.
Links, anchors and HTML validity are checked by lychee and the Nu HTML Checker, not here.
Exit status 1 when any error is found; warnings are printed and do not fail.

Python standard library only, so CI needs no package.
"""
import argparse
import html.parser
import os
import re
import subprocess
import sys
import tomllib

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.abspath(os.path.join(HERE, "..", ".."))
SRC = os.path.join(REPO, "user-docs", "src")
IMAGES = os.path.join(SRC, "tutorial", "images")
# Where the documentation tools are pinned and used: an UNVERIFIED pin in any of them fails the check.
WORKFLOWS = [os.path.join(REPO, ".github", "workflows", n) for n in ("docs-site.yml", "release.yml")]
WORKFLOWS.append(os.path.join(REPO, ".github", "actions", "user-docs", "action.yml"))

# The folders whose changes can change what the tutorial screenshots show (decision 0400 section G).
SCREEN_PATHS = ["apps/openchuck-ui", "crates/openchuck-viewport", "crates/openchuck-app/src"]

STUB_SENTENCE = "This page is not written yet."
EM_DASH_LIMIT = 2

# Errors in the Markdown source (user-docs/STYLE.md). Whole words, any case.
PLACEHOLDERS = ["lorem ipsum", "TODO", "TBD", "FIXME", "XXX"]
MARKETING = ["seamless", "seamlessly", "powerful", "robust", "effortless", "effortlessly", "leverage",
             "unlock", "elevate", "supercharge", "cutting-edge", "game-changer", "best-in-class",
             "revolutionary", "blazing"]
PHRASES = ["let's", "let us dive", "dive in", "dive into"]
# NFR-12: nothing may say or suggest that generated output is safe or checked.
UNSAFE = ["safe to run", "ready to run", "guaranteed correct", "guaranteed safe", "verified safe",
          "safe to use on your machine", "no need to check"]


def _words(term):
    return re.compile(r"(?<![\w-])" + re.escape(term) + r"(?![\w-])", re.IGNORECASE)


def _prose(text):
    """The text with code removed: fenced blocks, then inline code."""
    text = re.sub(r"^(```|~~~).*?^\1\s*$", "", text, flags=re.S | re.M)
    return re.sub(r"`[^`\n]*`", "", text)


def text_problems(name, text):
    """Errors and warnings for one Markdown source file."""
    errors, warnings = [], []
    prose = _prose(text)
    for term in PLACEHOLDERS:
        pattern = _words(term) if term != "lorem ipsum" else re.compile("lorem ipsum", re.I)
        if term in ("TODO", "TBD", "FIXME", "XXX"):
            pattern = re.compile(r"(?<![\w-])" + term + r"(?![\w-])")
        if pattern.search(prose):
            errors.append(f"{name}: placeholder text '{term}'; a page that is not written says '{STUB_SENTENCE}'")
    for term in MARKETING:
        if _words(term).search(prose):
            errors.append(f"{name}: marketing word '{term}' (user-docs/STYLE.md)")
    for term in PHRASES:
        if _words(term).search(prose):
            errors.append(f"{name}: '{term}' (user-docs/STYLE.md)")
    for term in UNSAFE:
        if _words(term).search(prose):
            errors.append(f"{name}: '{term}' suggests generated output is safe or checked (NFR-12)")
    if "/examples/" in "/" + name.replace("\\", "/"):
        # A worked example's screenshots are 1920 x 1080 shown about 700 px wide, so each figure
        # links to its full-size image (the owner's choice of 7 Nov 2026; user-docs/STYLE.md).
        for m in re.finditer(r'<img\s+src="([^"]+)"', text):
            before = text[:m.start()].rstrip()
            if not before.endswith(f'<a href="{m.group(1)}">'):
                errors.append(f"{name}: image {m.group(1)} is not a link to its full-size image; "
                              f'wrap it in <a href="{m.group(1)}"> (user-docs/STYLE.md)')
    dashes = prose.count("—")
    if dashes > EM_DASH_LIMIT:
        warnings.append(f"{name}: {dashes} em dashes (more than {EM_DASH_LIMIT}); prefer a full stop, comma or colon")
    return errors, warnings


def is_stub(text):
    return STUB_SENTENCE in text


class _Collector(html.parser.HTMLParser):
    """Collects the elements the checks need, with the figure each image is in."""

    def __init__(self):
        super().__init__(convert_charrefs=True)
        self.requests = []
        self.images = []  # (src, alt or None, figure index or None)
        self.figures = []  # True when the figure has a figcaption
        self.stack = []
        self.footer_depth = 0
        self.footer_text = []
        self.styles = []
        self._in_style = False

    def handle_starttag(self, tag, attrs):
        a = dict(attrs)
        if tag == "figure":
            self.figures.append(False)
            self.stack.append(len(self.figures) - 1)
        elif tag == "figcaption" and self.stack:
            self.figures[self.stack[-1]] = True
        elif tag == "footer":
            self.footer_depth += 1
        elif tag == "style":
            self._in_style = True
        if tag == "img":
            self.images.append((a.get("src"), a.get("alt"), self.stack[-1] if self.stack else None))
        for key in ("src", "data", "poster"):
            if a.get(key):
                self.requests.append(a[key])
        if a.get("srcset"):
            self.requests.extend(part.strip().split()[0] for part in a["srcset"].split(",") if part.strip())
        if tag == "link" and a.get("href"):
            rel = (a.get("rel") or "").lower().split()
            if set(rel) & {"stylesheet", "icon", "preload", "prefetch", "modulepreload", "manifest", "apple-touch-icon"}:
                self.requests.append(a["href"])
        if a.get("style"):
            self.styles.append(a["style"])

    def handle_startendtag(self, tag, attrs):
        self.handle_starttag(tag, attrs)
        if tag == "figure":
            self.handle_endtag(tag)

    def handle_endtag(self, tag):
        if tag == "figure" and self.stack:
            self.stack.pop()
        elif tag == "footer" and self.footer_depth:
            self.footer_depth -= 1
        elif tag == "style":
            self._in_style = False

    def handle_data(self, data):
        if self.footer_depth:
            self.footer_text.append(data)
        if self._in_style:
            self.styles.append(data)


def _parse(text):
    c = _Collector()
    c.feed(text)
    c.close()
    return c


def _remote(url):
    return bool(re.match(r"^(?:[a-z][a-z0-9+.-]*:)?//", url.strip(), re.I)) and not url.strip().lower().startswith("file:")


def css_requests(css):
    """URLs another site would be asked for by a stylesheet (url() and @import)."""
    found = re.findall(r"""url\(\s*['"]?([^'")\s]+)['"]?\s*\)""", css)
    found += re.findall(r"""@import\s+['"]([^'"]+)['"]""", css)
    return [u for u in found if _remote(u)]


def third_party_requests(text):
    """URLs in an HTML page that a browser would fetch from another site (NFR-19)."""
    c = _parse(text)
    found = [u for u in c.requests if _remote(u)]
    for css in c.styles:
        found += css_requests(css)
    return found


def image_problems(text):
    c = _parse(text)
    problems = []
    for src, alt, figure in c.images:
        if alt is None or not alt.strip():
            problems.append(f"image {src} has no alt text")
        if figure is None or not c.figures[figure]:
            problems.append(f"image {src} is not in a figure with a caption")
    return problems


def read_notice(repo=REPO):
    """The program's own G-code notice (crates/openchuck-types/src/notice.rs), so the site says the same."""
    with open(os.path.join(repo, "crates", "openchuck-types", "src", "notice.rs"), encoding="utf-8") as f:
        rust = f.read()
    m = re.search(r'VERIFY_GCODE_NOTICE: &str = "(.*?)";', rust, re.S)
    if not m:
        raise SystemExit("could not read VERIFY_GCODE_NOTICE from notice.rs")
    return re.sub(r"\\\n\s*", "", m.group(1))


def has_notice(text, notice):
    footer = " ".join("".join(_parse(text).footer_text).split())
    return notice in footer


def unverified_pins(paths):
    problems = []
    for p in paths:
        if not os.path.exists(p):
            continue
        with open(p, encoding="utf-8") as f:
            for n, line in enumerate(f, 1):
                if "UNVERIFIED" in line and not line.lstrip().startswith("#"):
                    problems.append(f"{os.path.relpath(p, REPO)}:{n}: a tool pin is marked UNVERIFIED")
    return problems


def _meta_version(text):
    m = re.search(r'<meta name="docs-version" content="([^"]*)"', text)
    return m.group(1) if m else None


def footer_tags(text):
    """The `app-v...` tags the footer names, whole: `app-v0.31.0-rc20` is one tag, not `app-v0.31.0-rc2`
    followed by a zero, so a stamp is compared with the expected tag exactly."""
    footer = " ".join("".join(_parse(text).footer_text).split())
    return {t.rstrip(".-") for t in re.findall(r"app-v[0-9][0-9A-Za-z.\-]*", footer)}


def release_problems(site, version, tag=None):
    """Section R: the copy for a release names its version, and the release notes have a section for it.

    `tag` is the tag the copy was built for when it is not the release's own `app-v<version>`: a
    release candidate's `app-v<version>-rc<N>` (decision 0717), which its footer stamp names and its
    install page links.
    """
    tag = tag or f"app-v{version}"
    problems = []
    for root, _, files in os.walk(site):
        for name in files:
            if not name.endswith(".html"):
                continue
            path = os.path.join(root, name)
            with open(path, encoding="utf-8") as f:
                text = f.read()
            if "docs-version" not in text:
                continue
            rel = os.path.relpath(path, site)
            if _meta_version(text) != version:
                problems.append(f"{rel}: page version is {_meta_version(text)}, not {version}")
            if tag not in footer_tags(text):
                problems.append(f"{rel}: the footer stamp does not name {tag}")
    notes = os.path.join(site, "release-notes.html")
    if not os.path.exists(notes):
        problems.append("release-notes.html is missing")
    else:
        with open(notes, encoding="utf-8") as f:
            text = f.read()
        heads = [re.sub(r"<[^>]+>", "", h).strip() for h in re.findall(r"<h2[^>]*>(.*?)</h2>", text, re.S)]
        if not any(re.match(re.escape(version) + r"(\s|$|\b)", h) for h in heads):
            problems.append(f"the release notes have no section headed {version}")
    problems += release_download_problems(site, version, tag)
    return problems


_NIGHTLY = "releases/tag/nightly"
_LATEST_RELEASE = "releases/latest"
RELEASES = "https://github.com/OpenChuckCAM/OpenChuckCAM/releases"


class _Anchors(html.parser.HTMLParser):
    """The `href` of every anchor (`a`) of a page: not another element's, and not an attribute
    that only ends in href, such as `data-href`."""

    def __init__(self):
        super().__init__()
        self.hrefs = []

    def handle_starttag(self, tag, attrs):
        if tag == "a":
            self.hrefs.extend(v for k, v in attrs if k == "href" and v is not None)


def _links_to_release(page, version, tag=None):
    """True when `page` has an anchor whose address is the release's own page (or, for a release
    candidate, the candidate's: `tag`), with or without a fragment or a query (issue #1105): not a
    longer version, another host or text."""
    parser = _Anchors()
    parser.feed(page)
    parser.close()
    own = f"{RELEASES}/tag/{tag or f'app-v{version}'}"
    return any(h == own or h.startswith((own + "#", own + "?")) for h in parser.hrefs)


def _page(site, rel):
    path = os.path.join(site, *rel.split("/"))
    if not os.path.exists(path):
        return None
    with open(path, encoding="utf-8") as f:
        return f.read()


def _visible(text):
    """The page's text without its tags, for wording checks."""
    return re.sub(r"<[^>]+>", " ", text)


def release_download_problems(site, version, tag=None):
    """Issue 1004: a release's copy sends the reader to its own binaries, never to the nightly build.
    A release candidate's copy (`tag`, decision 0717) sends the reader to the candidate's own page."""
    tag = tag or f"app-v{version}"
    problems = []
    for root, _, files in os.walk(site):
        for name in files:
            if not name.endswith(".html"):
                continue
            path = os.path.join(root, name)
            rel = os.path.relpath(path, site).replace(os.sep, "/")
            with open(path, encoding="utf-8") as f:
                text = f.read()
            if "docs-version" not in text:
                continue
            # The release notes (and the print page, which holds them) tell the project's history, where a
            # link to the nightly pre-release belongs; every other page sends the reader to the release.
            if rel not in ("release-notes.html", "print.html") and _NIGHTLY in text:
                problems.append(f"{rel}: links the nightly build, which a release's guide must not (issue 1004)")
            # The install page is where the reader chooses what to download, so it does not call the
            # release a development build. Other pages may say it of a screenshot or a past event.
            if rel == "start/install.html" and "development build" in _visible(text).lower():
                problems.append(f"{rel}: calls the program a development build, which a release is not (issue 1004)")
    install = _page(site, "start/install.html")
    if install is None:
        problems.append("start/install.html is missing")
    elif not _links_to_release(install, version, tag):
        problems.append(f"start/install.html does not link the release page releases/tag/{tag}")
    return problems


def latest_problems(site):
    """Issue 1004: the latest copy keeps the nightly download and links the newest release. Only a page
    of the latest copy is judged: the published copies of released versions stay as they were released."""
    install = _page(site, "start/install.html")
    if install is None and _page(site, "latest/start/install.html") is not None:
        install, rel = _page(site, "latest/start/install.html"), "latest/start/install.html"
    else:
        rel = "start/install.html"
    if install is None or _meta_version(install) != "latest":
        return []
    problems = []
    if _NIGHTLY not in install:
        problems.append(f"{rel}: the latest copy does not link the nightly pre-release ({_NIGHTLY})")
    if _LATEST_RELEASE not in install:
        problems.append(f"{rel}: the latest copy does not link the newest release ({_LATEST_RELEASE})")
    return problems


def _git(repo, *args):
    return subprocess.run(["git", *args], cwd=repo, capture_output=True, text=True, check=True).stdout.strip()


def stale_screens(repo, images):
    """None when the tutorial screenshots are current, otherwise the reason (section G)."""
    if not os.path.isdir(images):
        return None
    pictures = [n for n in os.listdir(images) if n.lower().endswith((".png", ".jpg", ".jpeg", ".webp"))]
    record = os.path.join(images, "CAPTURED.toml")
    if not os.path.exists(record):
        return f"{len(pictures)} tutorial images have no CAPTURED.toml" if pictures else None
    with open(record, "rb") as f:
        data = tomllib.load(f)
    marks = [data[k] for k in ("captured_at", "reviewed_at") if data.get(k)]
    if not marks:
        return "CAPTURED.toml names no captured_at or reviewed_at commit"
    latest_change = _git(repo, "log", "-1", "--format=%H", "--", *SCREEN_PATHS)
    if not latest_change:
        return None
    unknown = [m for m in marks if subprocess.run(["git", "cat-file", "-e", f"{m}^{{commit}}"], cwd=repo,
                                                   capture_output=True).returncode != 0]
    if len(unknown) == len(marks):
        return (f"the commit in CAPTURED.toml ({', '.join(m[:12] for m in unknown)}) is not in this checkout's "
                "history, so the screenshots cannot be shown to be current")
    marks = [m for m in marks if m not in unknown]
    for mark in marks:
        try:
            if subprocess.run(["git", "merge-base", "--is-ancestor", latest_change, mark], cwd=repo).returncode == 0:
                return None
        except OSError:
            break
    changed = _git(repo, "diff", "--name-only", f"{marks[-1]}..HEAD", "--", *SCREEN_PATHS).splitlines()
    where = sorted({"/".join(p.split("/")[:2]) for p in changed}) or SCREEN_PATHS
    return f"the screens changed after the tutorial screenshots were taken or reviewed ({', '.join(where)})"


def _html_files(site):
    for root, _, files in os.walk(site):
        for name in sorted(files):
            if name.endswith(".html"):
                yield os.path.join(root, name)


def _source_files():
    for root, _, files in os.walk(SRC):
        for name in sorted(files):
            if name.endswith(".md"):
                yield os.path.join(root, name)


def _is_content_page(text):
    """A page built from the guide's template (not a redirect or the versions list)."""
    return 'name="docs-version"' in text


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--site", required=True, help="a built site")
    ap.add_argument("--release", metavar="VERSION", help="also run the release checks for this version")
    ap.add_argument("--tag", metavar="TAG",
                    help="with --release: the tag the copy was built for when it is a release candidate's (app-v<version>-rc<N>)")
    ap.add_argument("--release-downloads", metavar="VERSION",
                    help="only the download-link checks of a release's copy for this version (a pull request's trial copy, issue 1004)")
    ap.add_argument("--screens", choices=["strict", "warn"], default="warn",
                    help="stale tutorial screenshots fail (strict, the release) or warn (pull requests)")
    args = ap.parse_args(argv)
    errors, warnings = [], []

    if args.release_downloads:
        # A trial copy built for a pull request: only whether its download links are the release's own.
        for e in release_download_problems(args.site, args.release_downloads):
            print(f"error: {e}")
        return 1 if release_download_problems(args.site, args.release_downloads) else 0

    for path in _source_files():
        rel = os.path.relpath(path, REPO)
        with open(path, encoding="utf-8") as f:
            e, w = text_problems(rel, f.read())
        errors += e
        warnings += w

    notice = read_notice()
    for path in _html_files(args.site):
        rel = os.path.relpath(path, args.site)
        with open(path, encoding="utf-8") as f:
            text = f.read()
        errors += [f"{rel}: requests {u} from another site (NFR-19)" for u in third_party_requests(text)]
        if _is_content_page(text):
            errors += [f"{rel}: {p}" for p in image_problems(text)]
            if not has_notice(text, notice) and not rel.endswith("print.html") and not rel.endswith("toc.html"):
                errors.append(f"{rel}: the footer does not carry the G-code notice (NFR-12)")
    for root, _, files in os.walk(args.site):
        for name in files:
            if name.endswith(".css"):
                with open(os.path.join(root, name), encoding="utf-8") as f:
                    errors += [f"{os.path.relpath(os.path.join(root, name), args.site)}: requests {u} from another site (NFR-19)"
                               for u in css_requests(f.read())]

    errors += unverified_pins(WORKFLOWS)
    errors += latest_problems(args.site)
    if args.release:
        errors += release_problems(args.site, args.release, args.tag)
    stale = stale_screens(REPO, IMAGES)
    if stale:
        (errors if args.screens == "strict" else warnings).append(f"tutorial screenshots: {stale}")

    for w in warnings:
        print(f"warning: {w}")
    for e in errors:
        print(f"error: {e}")
    print(f"{len(errors)} errors, {len(warnings)} warnings")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
