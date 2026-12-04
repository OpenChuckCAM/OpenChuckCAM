# SPDX-License-Identifier: AGPL-3.0-or-later
"""Tests of the post-build steps of user-docs/tools/build.py (decision 0400 sections S and V, NFR-19, NFR-12).

Run with `python3 -m unittest discover -s user-docs/tools/tests`.
"""
import os
import sys
import unittest

sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))

import build  # noqa: E402

NAV = ('<nav class="sidebar" aria-label="Contents"><ol class="chapter"><li class="chapter-item">'
       '<span class="chapter-link-wrapper"><a href="index.html">Home</a></span></li>'
       '<li class="chapter-item"><span class="chapter-link-wrapper"><a href="tutorial/index.html">Tutorial</a></span></li>'
       '<li><a href="https://example.org/x.html">elsewhere</a></li></ol></nav>')


class Navigation(unittest.TestCase):
    """NFR-19: the contents work without JavaScript, and the current page is marked."""

    def test_req_nfr_19_links_are_made_relative_to_the_page(self):
        html = build.fix_nav(f"<body>{NAV}<a href=\"index.html\">x</a></body>", "tutorial/05-hold.html")
        self.assertIn('href="../index.html"', html)
        self.assertIn('href="../tutorial/index.html"', html)
        self.assertIn('<a href="index.html">x</a>', html, "links outside the contents are not touched")
        self.assertIn('href="https://example.org/x.html"', html)

    def test_req_nfr_19_the_current_page_is_marked(self):
        html = build.fix_nav(NAV, "tutorial/index.html")
        self.assertIn('<a href="../tutorial/index.html" aria-current="page">', html)
        self.assertEqual(html.count("aria-current"), 1)

    def test_req_nfr_19_part_titles_are_not_nested_list_items(self):
        # mdBook 0.5.4 writes each part title as an li inside another li, which is not valid HTML.
        nav = ('<nav class="sidebar" aria-label="Contents"><ol class="chapter">'
               '<li class="chapter-item expanded "><li class="part-title">Start here</li></li>'
               '<li class="chapter-item expanded "><span class="chapter-link-wrapper"><a href="start/install.html">Install</a></span></li>'
               '</ol></nav>')
        html = build.fix_nav(nav, "index.html")
        self.assertIn('<li class="part-title">Start here</li><li class="chapter-item', html)
        self.assertNotIn("</li></li>", html)

    def test_req_nfr_19_a_page_at_the_root_keeps_root_links(self):
        html = build.fix_nav(NAV, "index.html")
        self.assertIn('href="index.html" aria-current="page"', html)
        self.assertIn('href="tutorial/index.html"', html)


class Procedures(unittest.TestCase):
    """STYLE.md: a procedure interrupted by a figure goes on with its own numbers."""

    def test_req_nfr_19_a_resumed_list_keeps_its_number(self):
        # The theme numbers steps with a CSS counter, which ignores the start attribute.
        html = build.fix_lists('<ol>\n<li>a</li>\n</ol>\n<figure></figure>\n<ol start="3">\n<li>c</li>\n</ol>')
        self.assertIn('<ol start="3" style="counter-reset: step 2">', html)
        self.assertIn("<ol>\n<li>a</li>", html, "a list from 1 is left alone")


TEMPLATE = ('<meta name="docs-version" content="@@DOCS_VERSION@@">'
            '<a class="version">@@VERSION_LABEL@@</a>'
            '<!--latest-banner--><div class="banner">development <span data-newest-release></span></div><!--/latest-banner-->'
            '<!--latest-only--><p>latest text: <a href="https://github.com/OpenChuckCAM/OpenChuckCAM/releases/tag/nightly">nightly</a>, '
            '<a href="https://github.com/OpenChuckCAM/OpenChuckCAM/releases/latest">latest release</a></p><!--/latest-only-->'
            '<!--release-only--><p>release text: <a href="@@DOWNLOAD_URL@@">this release</a></p><!--/release-only-->'
            '<footer class="site-footer"><p class="notice">@@GCODE_NOTICE@@</p><p class="stamp">@@STAMP@@</p></footer>')
NOTICE = "Generated G-code must be verified by the user before it is run on a machine."


class Stamp(unittest.TestCase):
    """Section V: every page names its version; NFR-12: the footer carries the program's own notice."""

    def test_req_nfr_19_development_build(self):
        html = build.fill(TEMPLATE, version=None, tag=None, commit="abc1234", date="2026-11-02", notice=NOTICE)
        self.assertIn('content="latest"', html)
        self.assertIn("Version: latest", html)
        self.assertIn("Describes the development version at commit abc1234 of 2026-11-02 (a preview, not a published build).", html)
        self.assertIn('<span data-newest-release></span>', html, "the assembler fills in the newest release")
        self.assertNotIn("@@", html)

    def test_req_nfr_19_nightly_build(self):
        html = build.fill(TEMPLATE, version=None, tag=None, commit="abc1234", date="2026-11-02", notice=NOTICE,
                          nightly="2026-11-03")
        self.assertIn('content="latest"', html)
        self.assertIn("Describes the nightly build of 2026-11-03, commit abc1234.", html)
        self.assertNotIn("@@", html)

    def test_req_nfr_19_a_release_is_not_a_nightly_build(self):
        with self.assertRaises(ValueError):
            build.fill(TEMPLATE, version="0.31.0", tag="app-v0.31.0", commit="abc1234", date="2026-11-02",
                       notice=NOTICE, nightly="2026-11-03")

    def test_req_nfr_19_release_build(self):
        html = build.fill(TEMPLATE, version="0.31.0", tag="app-v0.31.0", commit="abc1234", date="2026-11-02", notice=NOTICE)
        self.assertIn('content="0.31.0"', html)
        self.assertIn("Version: 0.31.0", html)
        self.assertIn("Describes OpenChuckCAM 0.31.0 (app-v0.31.0, commit abc1234), built 2026-11-02.", html)
        self.assertNotIn("development", html, "a release has no development-version banner")
        self.assertNotIn("@@", html)

    def test_release_candidate_guide_names_its_candidate(self):
        """Decision 0717: a candidate's guide is the release's version, stamped with the candidate's tag."""
        html = build.fill(TEMPLATE, version="0.31.0", tag="app-v0.31.0-rc2", commit="abc1234", date="2026-11-02", notice=NOTICE)
        self.assertIn('content="0.31.0"', html)
        self.assertIn("Describes OpenChuckCAM 0.31.0 release candidate 2 (app-v0.31.0-rc2, commit abc1234), built 2026-11-02.", html)
        self.assertNotIn("@@", html)
        # The release's own stamp is unchanged.
        plain = build.fill(TEMPLATE, version="0.31.0", tag="app-v0.31.0", commit="abc1234", date="2026-11-02", notice=NOTICE)
        self.assertNotIn("release candidate", plain)

    def test_release_candidate_tags_that_are_refused(self):
        for tag in ("app-v0.31.0-rc0", "app-v0.31.0-rc01", "app-v0.31.0-RC1", "app-v0.31.0-rc",
                    "app-v0.31.0-rc-1", "app-v0.31.0-rc1-x", "app-v0.31.1-rc1", "lib-v0.31.0-rc1", "v0.31.0-rc1"):
            with self.subTest(tag=tag):
                with self.assertRaises(ValueError):
                    build.fill(TEMPLATE, version="0.31.0", tag=tag, commit="abc1234", date="2026-11-02", notice=NOTICE)

    def test_req_nfr_12_the_notice_is_the_programs(self):
        html = build.fill(TEMPLATE, version=None, tag=None, commit="abc1234", date="2026-11-02", notice=NOTICE)
        self.assertIn(f'<p class="notice">{NOTICE}</p>', html)

    def test_req_nfr_19_a_release_needs_its_tag(self):
        with self.assertRaises(ValueError):
            build.fill(TEMPLATE, version="0.31.0", tag=None, commit="abc1234", date="2026-11-02", notice=NOTICE)
        with self.assertRaises(ValueError):
            build.fill(TEMPLATE, version="0.31.0", tag="app-v0.32.0", commit="abc1234", date="2026-11-02", notice=NOTICE)

def _h3(name, slug):
    return f'<h3 id="{slug}"><a class="header" href="#{slug}">{name}</a></h3>'


class DownloadLinks(unittest.TestCase):
    """Issue 1004: each copy of the guide links the downloads that match what it describes."""

    def build(self, **kw):
        base = dict(version=None, tag=None, commit="abc1234", date="2026-11-02", notice=NOTICE)
        return build.fill(TEMPLATE, **{**base, **kw})

    def test_req_nfr_19_a_release_copy_links_its_own_release_and_not_the_nightly_build(self):
        html = self.build(version="0.31.0", tag="app-v0.31.0")
        self.assertIn('href="https://github.com/OpenChuckCAM/OpenChuckCAM/releases/tag/app-v0.31.0"', html)
        self.assertIn("release text", html)
        self.assertNotIn("releases/tag/nightly", html)
        self.assertNotIn("latest text", html)
        self.assertNotIn("<!--", html.replace("<!--latest-banner-->", ""), "no marker is left behind")
        self.assertNotIn("@@", html)

    def test_req_nfr_19_the_latest_copy_links_the_nightly_build_and_the_latest_release(self):
        for nightly in (None, "2026-11-03"):
            html = self.build(nightly=nightly)
            self.assertIn("releases/tag/nightly", html)
            self.assertIn("https://github.com/OpenChuckCAM/OpenChuckCAM/releases/latest", html)
            self.assertNotIn("release text", html)
            self.assertNotIn("app-v", html)
            self.assertNotIn("@@", html)

    def test_req_nfr_19_the_download_link_names_the_tag_of_the_version(self):
        self.assertEqual(build.download_url("0.31.0"), "https://github.com/OpenChuckCAM/OpenChuckCAM/releases/tag/app-v0.31.0")
        self.assertEqual(build.download_url(None), "https://github.com/OpenChuckCAM/OpenChuckCAM/releases/tag/nightly")

    # mdBook rewrites a link whose target is a bare placeholder as a relative path (the print page
    # prefixes it with a chapter folder), so the guide writes the whole address and fills the tag.
    PAGE = ('<!--latest-only--><h2 id="download-a-development-build">Download a development build</h2>'
            '<a href="https://github.com/OpenChuckCAM/OpenChuckCAM/releases/tag/@@DOWNLOAD_TAG@@">p</a><!--/latest-only-->'
            '<!--release-only--><h2 id="download-release">Download release</h2>'
            '<a href="https://github.com/OpenChuckCAM/OpenChuckCAM/releases/tag/@@DOWNLOAD_TAG@@">p</a><!--/release-only-->')

    def test_req_nfr_19_the_tag_in_an_address_is_the_release_or_the_nightly_build(self):
        release = build.fill(self.PAGE, version="0.31.0", tag="app-v0.31.0", commit="c", date="d", notice=NOTICE)
        self.assertIn("releases/tag/app-v0.31.0", release)
        latest = build.fill(self.PAGE, version=None, tag=None, commit="c", date="d", notice=NOTICE)
        self.assertIn("releases/tag/nightly", latest)
        self.assertNotIn("@@", release + latest)

    def test_release_candidate_guide_links_its_own_prerelease(self):
        """Decision 0717 (CodeRabbit on #1093): the release page of the plain version does not exist
        until the release, so a candidate's guide links the candidate's own tag."""
        page = build.fill(self.PAGE, version="0.31.0", tag="app-v0.31.0-rc2", commit="c", date="d", notice=NOTICE)
        self.assertIn("releases/tag/app-v0.31.0-rc2", page)
        self.assertNotIn("releases/tag/app-v0.31.0\"", page)
        self.assertEqual(build.download_url("0.31.0", "app-v0.31.0-rc2"),
                         "https://github.com/OpenChuckCAM/OpenChuckCAM/releases/tag/app-v0.31.0-rc2")
        self.assertEqual(build.download_url("0.31.0", "app-v0.31.0"),
                         "https://github.com/OpenChuckCAM/OpenChuckCAM/releases/tag/app-v0.31.0")

    def test_req_nfr_19_the_download_heading_keeps_one_id_in_both_copies(self):
        # The release notes and the published address link install.html#download-a-development-build.
        release = build.fill(self.PAGE, version="0.31.0", tag="app-v0.31.0", commit="c", date="d", notice=NOTICE)
        latest = build.fill(self.PAGE, version=None, tag=None, commit="c", date="d", notice=NOTICE)
        self.assertEqual(release.count('id="download-a-development-build"'), 1)
        self.assertEqual(latest.count('id="download-a-development-build"'), 1)
        self.assertNotIn("download-release", release + latest)


class ChangeSections(unittest.TestCase):
    """Decision 0704: on the release notes page, each section of changes folds, closed, with the
    number of its bullets in its title, and its fixes (a bold lead starting "Fixed:") come last."""

    UI = _h3("UI and workflow", "ui-and-workflow")
    OPS = _h3("Operations and strategies", "operations-and-strategies")

    def fold(self, html):
        return build.fold_sections(html, "release-notes.html")

    def test_changelog_sections_a_section_folds_closed_with_its_count(self):
        html = self.fold(f'{self.UI}\n<ul>\n<li><strong>A.</strong> One.</li>\n<li><strong>B.</strong> Two.</li>\n</ul>\n<p>After.</p>')
        self.assertIn('<details class="changes"><summary><h3 id="ui-and-workflow">UI and workflow (2)</h3></summary>\n<ul>\n'
                      '<li><strong>A.</strong> One.</li>\n<li><strong>B.</strong> Two.</li>\n</ul></details>\n<p>After.</p>', html)
        self.assertNotIn("<details open", html)
        self.assertNotIn('class="header"', html, "a link in the title would stop it opening the section")

    def test_changelog_sections_the_fixes_come_last_in_page_order(self):
        html = self.fold(f'{self.OPS}\n<ul>\n<li><strong>Fixed: a marker.</strong> One.</li>\n<li><strong>Facing.</strong> Two.</li>\n'
                         '<li><p><strong>Fixed: a label.</strong> Three.</p>\n<p>More.</p>\n</li>\n<li><strong>Swarf.</strong> Four.</li>\n</ul>')
        order = [html.index(x) for x in ("Facing.", "Swarf.", "Fixed: a marker.", "Fixed: a label.")]
        self.assertEqual(order, sorted(order), html)
        self.assertIn("Operations and strategies (4)", html)

    def test_changelog_sections_a_nested_list_is_part_of_its_bullet(self):
        html = self.fold(f'{self.UI}\n<ul>\n<li><strong>A.</strong> One.\n<ul>\n<li>sub</li>\n<li>sub</li>\n</ul>\n</li>\n'
                         '<li><strong>B.</strong> Two.</li>\n</ul>')
        self.assertIn("UI and workflow (2)", html)
        self.assertIn("<li><strong>A.</strong> One.\n<ul>\n<li>sub</li>\n<li>sub</li>\n</ul>\n</li>", html)

    def test_changelog_sections_every_section_on_the_page_folds(self):
        html = self.fold(f'<h2 id="development-version">Dev</h2>\n{self.UI}\n<ul>\n<li>a</li>\n</ul>\n{self.OPS}\n<ul>\n<li>b</li>\n</ul>')
        self.assertEqual(html.count('<details class="changes">'), 2)

    def test_changelog_sections_other_headings_are_left_as_they_are(self):
        for html in (
            f'{_h3("Known limitations", "known-limitations")}\n<ul>\n<li>a</li>\n</ul>',
            f'{_h3("Fixed", "fixed")}\n<ul>\n<li>a</li>\n</ul>',
            f'{self.UI}\n<p>A paragraph, not a list.</p>\n<ul>\n<li>a</li>\n</ul>',
        ):
            self.assertEqual(self.fold(html), html)

    def test_changelog_sections_only_the_release_notes_page_folds(self):
        html = f'{self.UI}\n<ul>\n<li>a</li>\n</ul>'
        for rel in ("print.html", "concepts/simulation.html", "index.html"):
            self.assertEqual(build.fold_sections(html, rel), html)

    def test_changelog_sections_the_names_are_the_eight_in_order(self):
        self.assertEqual(len(build.SECTIONS), 8)
        self.assertEqual(build.SECTIONS[0], "UI and workflow")


class Favicon(unittest.TestCase):
    """Decision 0542: the guide's favicon files reach the site unchanged, under the names the page
    template links (mdBook would rename theme favicons with a content hash)."""

    def test_the_favicons_are_copied_to_the_site_root(self):
        import tempfile
        out = tempfile.mkdtemp()
        build.copy_favicons(out)
        for name in ("favicon.svg", "favicon.png"):
            with open(os.path.join(build.FAVICON, name), "rb") as a, open(os.path.join(out, name), "rb") as b:
                self.assertEqual(a.read(), b.read(), name)

    def test_the_template_links_the_copied_favicons(self):
        with open(os.path.join(build.BOOK, "theme", "index.hbs"), encoding="utf-8") as f:
            template = f.read()
        self.assertIn('href="{{ path_to_root }}favicon.svg"', template)
        self.assertIn('href="{{ path_to_root }}favicon.png"', template)
        self.assertFalse(os.path.exists(os.path.join(build.BOOK, "theme", "favicon.svg")))
        self.assertFalse(os.path.exists(os.path.join(build.BOOK, "theme", "favicon.png")))


if __name__ == "__main__":
    unittest.main()
