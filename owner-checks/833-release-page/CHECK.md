# Owner check: the release page text (issue #833)

Tests show the page text is built from the template, has the notice word for word and names no internal number. They cannot show the page reads right to you or that the workflow step runs on a real run.

1. Write a `### Before you use it` subsection in the next version's release notes section (what to know first, which Makera Z1 values are unconfirmed), with full web addresses only.
2. Run the Release workflow by hand on the branch with the change, `dry_run` ticked.
3. Open the run's summary, section **Release page text**. Read it as a user would:
   - one sentence says what the release is;
   - the G-code notice is there, in bold, unchanged;
   - *Before you use it* has your text and a link to the release notes;
   - *Downloads* and the not-signed notice are separate headings;
   - no decision, open item or requirement number, and no "passed the release gate".
4. Delete the subsection and run again: the step must fail (on a dry run the run goes on) and say the text is missing.
5. After the first real tag, check the published page has the same text plus the user guide heading with the manifest line.

Report what you saw on the issue.
