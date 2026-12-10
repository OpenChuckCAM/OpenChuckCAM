# SPDX-License-Identifier: AGPL-3.0-or-later
"""Tests of the documentation checks (decision 0400, NFR-19, NFR-12).

Run with `python3 -m unittest discover -s user-docs/tools/tests`.
Each test is named after the requirement or decision section it covers.
"""
import os
import subprocess
import sys
import tempfile
import textwrap
import unittest

sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))

import check  # noqa: E402

NOTICE = (
    "Generated G-code must be verified by the user before it is run on a machine. "
    "OpenChuckCAM does not guarantee that a program is safe or correct for any machine, tool or setup."
)


def page(body="", footer=NOTICE, head="", version="latest", stamp="Describes the development version"):
    return textwrap.dedent(f"""\
        <!DOCTYPE html><html lang="en"><head><meta charset="utf-8">
        <meta name="docs-version" content="{version}">{head}<title>t</title></head>
        <body><main>{body}</main>
        <footer class="site-footer"><p class="notice">{footer}</p><p class="stamp">{stamp}</p></footer></body></html>
        """)


def write(root, rel, text):
    path = os.path.join(root, rel)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8") as f:
        f.write(text)
    return path


class ThirdPartyRequests(unittest.TestCase):
    """NFR-19 (and NFR-09): the site makes no request to any other site."""

    def test_req_nfr_19_local_resources_pass(self):
        html = page('<img src="images/a.png" alt="x">', head='<link rel="stylesheet" href="theme/style.css"><script src="a.js"></script>')
        self.assertEqual(check.third_party_requests(html), [])

    def test_req_nfr_19_remote_script_stylesheet_image_font_and_frame_are_found(self):
        html = page(
            '<img src="https://cdn.example/a.png" alt="x"><iframe src="//evil.example/f"></iframe>'
            '<img srcset="b.png 1x, https://cdn.example/b2.png 2x" alt="y">',
            head='<link rel="stylesheet" href="https://fonts.example/css">'
                 '<script src="http://cdn.example/x.js"></script>'
                 '<style>@font-face { src: url("https://fonts.example/f.woff2"); }</style>',
        )
        found = check.third_party_requests(html)
        for url in ["https://cdn.example/a.png", "//evil.example/f", "https://cdn.example/b2.png",
                    "https://fonts.example/css", "http://cdn.example/x.js", "https://fonts.example/f.woff2"]:
            self.assertIn(url, found)

    def test_req_nfr_19_a_link_to_another_site_is_not_a_request(self):
        html = page('<a href="https://github.com/OpenChuckCAM/OpenChuckCAM">repository</a>',
                    head='<link rel="canonical" href="https://example.org/x">')
        self.assertEqual(check.third_party_requests(html), [])

    def test_req_nfr_19_stylesheet_url_is_found(self):
        self.assertEqual(check.css_requests('a { background: url(https://x.example/i.png) } b { background: url(local.png) }'),
                         ["https://x.example/i.png"])


class FiguresAndAltText(unittest.TestCase):
    """Decision 0400 section S: every image has alt text and sits in a figure with a caption."""

    def test_req_nfr_19_image_in_captioned_figure_passes(self):
        html = page('<figure><img src="a.png" alt="The part"><figcaption>Figure 1. The part.</figcaption></figure>')
        self.assertEqual(check.image_problems(html), [])

    def test_req_nfr_19_missing_or_empty_alt_fails(self):
        html = page('<figure><img src="a.png"><figcaption>c</figcaption></figure>'
                    '<figure><img src="b.png" alt=" "><figcaption>c</figcaption></figure>')
        problems = check.image_problems(html)
        self.assertEqual(len(problems), 2)
        self.assertTrue(all("alt" in p for p in problems))

    def test_req_nfr_19_image_outside_a_captioned_figure_fails(self):
        html = page('<p><img src="a.png" alt="x"></p><figure><img src="b.png" alt="y"></figure>')
        problems = check.image_problems(html)
        self.assertEqual(len(problems), 2)
        self.assertTrue(all("caption" in p for p in problems))


class Notice(unittest.TestCase):
    """NFR-12: every page states that generated G-code must be verified before it is run."""

    def test_req_nfr_12_the_notice_is_read_from_the_program(self):
        repo = tempfile.mkdtemp()
        write(repo, "crates/openchuck-types/src/notice.rs",
              'pub const VERIFY_GCODE_NOTICE: &str = "Generated G-code must be verified by the user before it is run on a machine. \\\n'
              'OpenChuckCAM does not guarantee that a program is safe or correct for any machine, tool or setup.";\n')
        self.assertEqual(check.read_notice(repo), NOTICE)

    def test_req_nfr_12_page_with_the_notice_passes(self):
        self.assertTrue(check.has_notice(page(), NOTICE))

    def test_req_nfr_12_page_without_the_notice_fails(self):
        self.assertFalse(check.has_notice(page(footer="Licensed AGPL-3.0-or-later."), NOTICE))

    def test_req_nfr_12_the_notice_must_be_in_the_footer_not_only_the_text(self):
        html = page(body=f"<p>{NOTICE}</p>", footer="")
        self.assertFalse(check.has_notice(html, NOTICE))


class SourceText(unittest.TestCase):
    """Decision 0400 section S and user-docs/STYLE.md: wording rules checked in the Markdown source."""

    def test_req_nfr_19_plain_text_passes(self):
        errors, warnings = check.text_problems("a.md", "# Hold the work\n\nTick **Held at the start**.\n")
        self.assertEqual((errors, warnings), ([], []))

    def test_req_nfr_19_placeholder_text_fails(self):
        for text in ["Lorem ipsum dolor", "TODO: write this", "FIXME later", "TBD"]:
            errors, _ = check.text_problems("a.md", text)
            self.assertTrue(errors, text)

    def test_req_nfr_19_marketing_words_fail(self):
        for word in ["seamless", "powerful", "robust", "effortless", "leverage", "unlock", "elevate"]:
            errors, _ = check.text_problems("a.md", f"A {word} way to cut.")
            self.assertTrue(errors, word)

    def test_req_nfr_19_a_word_inside_another_is_not_matched(self):
        errors, _ = check.text_problems("a.md", "Robustness tests and the unlocked door.")
        self.assertEqual(errors, [])

    def test_req_nfr_12_wording_that_calls_output_safe_fails(self):
        for text in ["The program is safe to run.", "The G-code is ready to run.", "Output is guaranteed correct."]:
            errors, _ = check.text_problems("a.md", text)
            self.assertTrue(errors, text)

    def test_req_nfr_19_lets_dive_in_fails(self):
        errors, _ = check.text_problems("a.md", "Let's dive in.")
        self.assertTrue(errors)

    def test_req_nfr_19_more_than_two_em_dashes_warn(self):
        errors, warnings = check.text_problems("a.md", "a — b — c — d")
        self.assertEqual(errors, [])
        self.assertTrue(warnings)

    def test_req_nfr_19_code_is_not_checked_for_words(self):
        errors, _ = check.text_problems("a.md", "Use `--robust` here.\n\n```\nTODO powerful\n```\n")
        self.assertEqual(errors, [])

    def test_req_nfr_19_stub_page_must_say_it_is_not_written(self):
        errors, _ = check.text_problems("a.md", "# Tabs\n\nThis page is not written yet. It will cover tabs.\n")
        self.assertEqual(errors, [])
        self.assertTrue(check.is_stub("# Tabs\n\nThis page is not written yet.\n"))
        self.assertFalse(check.is_stub("# Tabs\n\nA tab is a bridge.\n"))


class Pins(unittest.TestCase):
    """Decision 0400 section P: a tool pin that could not be verified fails the check."""

    def test_req_nfr_19_unverified_pin_fails(self):
        d = tempfile.mkdtemp()
        p = write(d, "w.yml", "env:\n  VNU_SHA256: UNVERIFIED\n")
        self.assertEqual(len(check.unverified_pins([p])), 1)

    def test_req_nfr_19_the_shared_action_holding_the_pins_is_scanned(self):
        self.assertIn(os.path.join(check.REPO, ".github", "actions", "user-docs", "action.yml"), check.WORKFLOWS)

    def test_req_nfr_19_verified_pins_pass(self):
        d = tempfile.mkdtemp()
        p = write(d, "w.yml", "env:\n  VNU_SHA256: 3925f07364f5e5a111cef54a7baefa575b22d05c70f8ced048f0616d4579b7ab\n")
        self.assertEqual(check.unverified_pins([p]), [])


class ReleaseChecks(unittest.TestCase):
    """Decision 0400 section R: the checks the release workflow adds for an app-v tag."""

    RELEASE = "https://github.com/OpenChuckCAM/OpenChuckCAM/releases/tag/app-v{}"
    NIGHTLY = "https://github.com/OpenChuckCAM/OpenChuckCAM/releases/tag/nightly"

    def site(self, version, notes, install=None):
        d = tempfile.mkdtemp()
        if install is None:
            install = f'<p><a href="{self.RELEASE.format(version)}">this release</a></p>'
        write(d, "start/install.html", page(body=install, version=version,
                                           stamp=f"Describes OpenChuckCAM {version} (app-v{version}, commit abc1234)"))
        write(d, "index.html", page(version=version, stamp=f"Describes OpenChuckCAM {version} (app-v{version}, commit abc1234)"))
        write(d, "release-notes.html", page(body=notes, version=version,
                                            stamp=f"Describes OpenChuckCAM {version} (app-v{version}, commit abc1234)"))
        return d

    def test_req_nfr_19_release_with_notes_and_stamp_passes(self):
        d = self.site("0.31.0", '<h2 id="0310">0.31.0</h2><p>Changes.</p>')
        self.assertEqual(check.release_problems(d, "0.31.0"), [])

    def test_req_nfr_19_release_notes_without_a_section_for_the_version_fail(self):
        d = self.site("0.31.0", '<h2 id="0300">0.30.0</h2>')
        problems = check.release_problems(d, "0.31.0")
        self.assertTrue(any("release notes" in p for p in problems))

    def test_req_nfr_19_stamp_that_does_not_match_the_tag_fails(self):
        d = self.site("0.31.0", '<h2>0.31.0</h2>')
        problems = check.release_problems(d, "0.32.0")
        self.assertTrue(any("stamp" in p or "version" in p for p in problems))


    def test_req_nfr_19_a_release_copy_that_links_the_nightly_build_fails(self):
        # Issue 1004: a reader of a release's guide is sent to its own binaries, never a development build.
        d = self.site("0.31.0", '<h2>0.31.0</h2>',
                      install=f'<a href="{self.RELEASE.format("0.31.0")}">r</a> <a href="{self.NIGHTLY}">nightly</a>')
        problems = check.release_problems(d, "0.31.0")
        self.assertTrue(any("nightly" in p for p in problems), problems)

    def test_req_nfr_19_a_nightly_link_on_any_page_of_a_release_copy_fails(self):
        d = self.site("0.31.0", '<h2>0.31.0</h2>')
        write(d, "examples/create-a-post.html", page(body=f'<a href="{self.NIGHTLY}">n</a>', version="0.31.0",
                                                     stamp="Describes OpenChuckCAM 0.31.0 (app-v0.31.0, commit abc1234)"))
        problems = check.release_problems(d, "0.31.0")
        self.assertTrue(any("create-a-post.html" in p and "nightly" in p for p in problems), problems)

    def test_req_nfr_19_a_release_install_page_without_its_own_release_link_fails(self):
        d = self.site("0.31.0", '<h2>0.31.0</h2>', install="<p>No link.</p>")
        problems = check.release_problems(d, "0.31.0")
        self.assertTrue(any("app-v0.31.0" in p and "install" in p for p in problems), problems)
        d = self.site("0.31.0", '<h2>0.31.0</h2>', install=f'<a href="{self.RELEASE.format("0.30.0")}">old</a>')
        self.assertTrue(any("app-v0.31.0" in p for p in check.release_problems(d, "0.31.0")))

    def test_req_nfr_19_a_longer_version_does_not_stand_for_the_release_link(self):
        # app-v0.55.10 starts with app-v0.55.1: the link must be exactly the release's own page.
        d = self.site("0.55.1", '<h2>0.55.1</h2>', install=f'<a href="{self.RELEASE.format("0.55.10")}">other</a>')
        self.assertTrue(any("app-v0.55.1" in p and "install" in p for p in check.release_problems(d, "0.55.1")))
        d = self.site("0.55.1", '<h2>0.55.1</h2>', install=f'<a href="{self.RELEASE.format("0.55.1")}">r</a>')
        self.assertEqual(check.release_problems(d, "0.55.1"), [])
        d = self.site("0.55.1", '<h2>0.55.1</h2>', install=f'<a href="{self.RELEASE.format("0.55.1")}#assets">r</a>')
        self.assertEqual(check.release_problems(d, "0.55.1"), [])

    def test_req_nfr_19_only_a_real_link_to_the_release_page_stands_for_the_release_link(self):
        # Issue #1105: the address must be the href of an anchor and the
        # release's own page, not text that contains it.
        own = self.RELEASE.format("0.55.1")
        for tag, why in (
            (f'<a data-href="{own}">r</a>', "an attribute that only ends in href"),
            ('<a href="https://example.com/x/releases/tag/app-v0.55.1">r</a>', "another host"),
            (f'<p>{own}</p>', "plain text"),
            (f'<link rel="canonical" href="{own}">', "an element that is not a link to follow"),
        ):
            d = self.site("0.55.1", "<h2>0.55.1</h2>", install=tag)
            self.assertTrue(
                any("app-v0.55.1" in p and "install" in p for p in check.release_problems(d, "0.55.1")),
                why,
            )
        for tag in (f'<a href="{own}">r</a>', f'<a class="x" href="{own}#assets">r</a>', f'<a href="{own}?x=1">r</a>'):
            d = self.site("0.55.1", "<h2>0.55.1</h2>", install=tag)
            self.assertEqual(check.release_problems(d, "0.55.1"), [], tag)

    def candidate_site(self, tag, link_tag):
        """A candidate's copy: the version of the release, stamped and linked with the candidate's tag."""
        d = tempfile.mkdtemp()
        stamp = f"Describes OpenChuckCAM 0.31.0 release candidate 2 ({tag}, commit abc1234)"
        link = f'<a href="https://github.com/OpenChuckCAM/OpenChuckCAM/releases/tag/{link_tag}">this candidate</a>'
        write(d, "start/install.html", page(body=link, version="0.31.0", stamp=stamp))
        write(d, "index.html", page(version="0.31.0", stamp=stamp))
        write(d, "release-notes.html", page(body="<h2>0.31.0</h2>", version="0.31.0", stamp=stamp))
        return d

    def test_release_candidate_copy_is_checked_against_its_own_tag(self):
        """Decision 0717 (CodeRabbit on #1093): a candidate's install page links the candidate's tag, and
        the check takes that tag, so the guide check passes for a candidate; the plain release check is
        as strict as before."""
        tag = "app-v0.31.0-rc2"
        d = self.candidate_site(tag, tag)
        self.assertEqual(check.release_problems(d, "0.31.0", tag), [])
        # Without the tag the check is the plain release's, and a candidate's link is not that page.
        self.assertTrue(any("app-v0.31.0" in p and "install" in p for p in check.release_problems(d, "0.31.0")))
        # A candidate's copy that links the plain release page, or another candidate, is refused.
        for wrong in ("app-v0.31.0", "app-v0.31.0-rc3", "app-v0.31.0-rc20"):
            d = self.candidate_site(tag, wrong)
            problems = check.release_problems(d, "0.31.0", tag)
            self.assertTrue(any(tag in p and "install" in p for p in problems), (wrong, problems))
        # The footer stamp must name the candidate's tag.
        d = self.candidate_site("app-v0.31.0", tag)
        self.assertTrue(any("footer stamp" in p and tag in p for p in check.release_problems(d, "0.31.0", tag)))

    def test_release_candidate_footer_tag_is_compared_exactly(self):
        """A footer stamped rc20 must not pass for rc2 (the tag is a prefix of the stamped one), and the
        install link must still match; a footer stamped rc2 with the rc2 link stays valid."""
        tag = "app-v0.31.0-rc2"
        d = self.candidate_site("app-v0.31.0-rc20", tag)
        problems = check.release_problems(d, "0.31.0", tag)
        self.assertTrue(any("footer stamp" in p and tag in p for p in problems), problems)
        d = self.candidate_site(tag, tag)
        self.assertEqual(check.release_problems(d, "0.31.0", tag), [])
        # The plain release's tag is a prefix of every candidate's, so it is compared exactly as well.
        d = self.candidate_site("app-v0.31.0-rc2", "app-v0.31.0")
        self.assertTrue(any("footer stamp" in p for p in check.release_problems(d, "0.31.0")))

    def test_release_candidate_the_action_passes_the_tag_to_the_check(self):
        with open(os.path.join(check.REPO, ".github", "actions", "user-docs", "action.yml"), encoding="utf-8") as f:
            action = f.read()
        self.assertIn('check.py --site "$guide" --release "$VERSION" --tag "${TAG:-app-v$VERSION}"', action)

    def test_req_nfr_19_a_release_copy_without_an_install_page_fails(self):
        d = self.site("0.31.0", '<h2>0.31.0</h2>')
        os.remove(os.path.join(d, "start", "install.html"))
        self.assertTrue(any("install.html is missing" in p for p in check.release_problems(d, "0.31.0")))

    def test_req_nfr_12_a_release_copy_does_not_call_itself_a_development_build(self):
        d = self.site("0.31.0", '<h2>0.31.0</h2>', install=f'<a href="{self.RELEASE.format("0.31.0")}">r</a> A development build has passed none.')
        self.assertTrue(any("development build" in p for p in check.release_problems(d, "0.31.0")))
        # The release notes may name it, and so may another page of a screenshot or a past event.
        d = self.site("0.31.0", f'<h2>0.31.0</h2><p>The nightly build, a development build, <a href="{self.NIGHTLY}">n</a>.</p>')
        write(d, "start/limitations.html", page(body="<p>Development builds exist for Linux.</p> A development build.", version="0.31.0",
                                                stamp="Describes OpenChuckCAM 0.31.0 (app-v0.31.0, commit abc1234)"))
        self.assertEqual(check.release_problems(d, "0.31.0"), [])


class TrialCopy(unittest.TestCase):
    """Issue 1004: a pull request builds a throwaway release copy and runs only the download-link checks on it."""

    def test_req_nfr_19_the_trial_check_passes_a_copy_with_its_own_links_and_fails_a_stray_nightly_link(self):
        release = "https://github.com/OpenChuckCAM/OpenChuckCAM/releases/tag/app-v0.0.0"
        nightly = "https://github.com/OpenChuckCAM/OpenChuckCAM/releases/tag/nightly"
        good = tempfile.mkdtemp()
        write(good, "start/install.html", page(body=f'<a href="{release}">r</a>', version="0.0.0"))
        bad = tempfile.mkdtemp()
        write(bad, "start/install.html", page(body=f'<a href="{release}">r</a><a href="{nightly}">n</a>', version="0.0.0"))
        self.assertEqual(check.main(["--site", good, "--release-downloads", "0.0.0"]), 0)
        self.assertEqual(check.main(["--site", bad, "--release-downloads", "0.0.0"]), 1)


class LatestChecks(unittest.TestCase):
    """Issue 1004: the latest copy keeps the nightly download and also links the newest release."""

    LATEST = "https://github.com/OpenChuckCAM/OpenChuckCAM/releases/latest"
    NIGHTLY = "https://github.com/OpenChuckCAM/OpenChuckCAM/releases/tag/nightly"

    def site(self, install, version="latest"):
        d = tempfile.mkdtemp()
        write(d, "start/install.html", page(body=install, version=version))
        return d

    def test_req_nfr_19_latest_with_both_links_passes(self):
        d = self.site(f'<a href="{self.NIGHTLY}">n</a> <a href="{self.LATEST}">r</a>')
        self.assertEqual(check.latest_problems(d), [])

    def test_req_nfr_19_latest_without_the_nightly_link_fails(self):
        problems = check.latest_problems(self.site(f'<a href="{self.LATEST}">r</a>'))
        self.assertTrue(any("nightly" in p for p in problems), problems)

    def test_req_nfr_19_latest_without_the_latest_release_link_fails(self):
        problems = check.latest_problems(self.site(f'<a href="{self.NIGHTLY}">n</a>'))
        self.assertTrue(any("releases/latest" in p for p in problems), problems)

    def test_req_nfr_19_a_released_copy_in_the_site_is_not_judged_as_latest(self):
        # The assembled site holds the published copies as they were released (decision 0400 section V).
        d = self.site("<p>No links.</p>", version="0.55.1")
        self.assertEqual(check.latest_problems(d), [])


class Screens(unittest.TestCase):
    """Decision 0400 sections G and R: tutorial screenshots older than the last change to the screens."""

    def repo(self):
        d = tempfile.mkdtemp()
        env = dict(os.environ, GIT_AUTHOR_NAME="t", GIT_AUTHOR_EMAIL="t@e", GIT_COMMITTER_NAME="t", GIT_COMMITTER_EMAIL="t@e")

        def git(*args):
            return subprocess.run(["git", *args], cwd=d, env=env, check=True, capture_output=True, text=True).stdout.strip()

        git("init", "-q")
        write(d, "apps/openchuck-ui/src/main.rs", "fn main() {}\n")
        git("add", ".")
        git("commit", "-q", "-m", "one")
        first = git("rev-parse", "HEAD")
        write(d, "README.md", "unrelated\n")
        git("add", ".")
        git("commit", "-q", "-m", "two")
        return d, git, first

    def test_req_nfr_19_screens_captured_after_the_last_ui_change_pass(self):
        d, git, first = self.repo()
        images = write(d, "user-docs/src/tutorial/images/CAPTURED.toml", f'captured_at = "{first}"\n')
        self.assertEqual(check.stale_screens(d, os.path.dirname(images)), None)

    def test_req_nfr_19_screens_older_than_a_ui_change_are_stale(self):
        d, git, first = self.repo()
        images = write(d, "user-docs/src/tutorial/images/CAPTURED.toml", f'captured_at = "{first}"\n')
        write(d, "crates/openchuck-viewport/src/lib.rs", "// changed\n")
        git("add", ".")
        git("commit", "-q", "-m", "ui change")
        self.assertIn("crates/openchuck-viewport", check.stale_screens(d, os.path.dirname(images)))

    def test_req_nfr_19_a_later_review_makes_them_current(self):
        d, git, first = self.repo()
        write(d, "crates/openchuck-app/src/lib.rs", "// changed\n")
        git("add", ".")
        git("commit", "-q", "-m", "ui change")
        reviewed = git("rev-parse", "HEAD")
        images = write(d, "user-docs/src/tutorial/images/CAPTURED.toml",
                       f'captured_at = "{first}"\nreviewed_at = "{reviewed}"\n')
        self.assertEqual(check.stale_screens(d, os.path.dirname(images)), None)

    def test_req_nfr_19_images_without_a_capture_record_are_stale(self):
        d, git, first = self.repo()
        images = os.path.join(d, "user-docs/src/tutorial/images")
        os.makedirs(images)
        open(os.path.join(images, "01.png"), "wb").close()
        self.assertIn("CAPTURED.toml", check.stale_screens(d, images))

    def test_req_nfr_19_a_capture_commit_not_in_the_history_is_stale(self):
        # A commit from another branch, or one missing from a shallow clone, cannot show the
        # screenshots are current: the check reports them stale and does not crash.
        d, git, first = self.repo()
        unknown = "0123456789abcdef0123456789abcdef01234567"
        images = write(d, "user-docs/src/tutorial/images/CAPTURED.toml", f'captured_at = "{unknown}"\n')
        stale = check.stale_screens(d, os.path.dirname(images))
        self.assertIn(unknown[:12], stale)
        self.assertIn("not in this checkout's history", stale)

    def test_req_nfr_19_the_capture_record_is_what_the_check_reads(self):
        # capture.py writes CAPTURED.toml; check.py must find the commit it names.
        import capture
        d, git, first = self.repo()
        images = os.path.join(d, "user-docs/src/tutorial/images")
        os.makedirs(images)
        open(os.path.join(images, "01.png"), "wb").close()
        capture.record(images, first, "2026-11-01")
        self.assertEqual(check.stale_screens(d, images), None)
        write(d, "apps/openchuck-ui/src/main.rs", "fn main() { }\n")
        git("add", ".")
        git("commit", "-q", "-m", "ui change")
        self.assertIn("apps/openchuck-ui", check.stale_screens(d, images))

    def test_req_nfr_07_capture_never_deletes_an_existing_folder(self):
        # --work and --keep-project are the user's own paths: an existing one is refused, not removed.
        import capture
        d = tempfile.mkdtemp()
        keep = os.path.join(d, "keep.txt")
        open(keep, "w").close()
        with self.assertRaises(SystemExit) as e:
            capture.new_folder(d, "--work")
        self.assertIn("already exists", str(e.exception))
        self.assertTrue(os.path.exists(keep), "the existing folder is left as it was")
        fresh = os.path.join(d, "new")
        self.assertEqual(capture.new_folder(fresh, "--work"), capture.Path(fresh))
        self.assertTrue(os.path.isdir(fresh))

    def test_req_nfr_19_no_tutorial_images_is_not_stale(self):
        d, git, first = self.repo()
        self.assertEqual(check.stale_screens(d, os.path.join(d, "user-docs/src/tutorial/images")), None)


class ExampleFigures(unittest.TestCase):
    """A worked example's figures link to their full-size image (user-docs/STYLE.md)."""

    IMG = '<img src="images/x/01.png" width="1920" height="1080" alt="A view.">'

    def test_a_linked_figure_passes(self):
        errors, _ = check.text_problems("examples/x.md", f'<figure>\n<a href="images/x/01.png">{self.IMG}</a>\n</figure>')
        self.assertEqual(errors, [])

    def test_an_unlinked_figure_fails(self):
        errors, _ = check.text_problems("examples/x.md", f"<figure>\n{self.IMG}\n</figure>")
        self.assertTrue(any("not a link to its full-size image" in e for e in errors), errors)

    def test_a_link_to_another_file_fails(self):
        errors, _ = check.text_problems("examples/x.md", f'<a href="images/x/02.png">{self.IMG}</a>')
        self.assertTrue(errors)

    def test_other_pages_are_not_checked(self):
        errors, _ = check.text_problems("tutorial/x.md", f"<figure>\n{self.IMG}\n</figure>")
        self.assertEqual(errors, [])


if __name__ == "__main__":
    unittest.main()
