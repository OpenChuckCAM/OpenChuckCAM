# RECENT-LIST-1: The start card's recent projects are a list, not buttons: two lines a row, the last-opened time, five shown, missing folders kept, Undo on remove and clear (UI-23, UI-15, UI-14, UI-16; issue #706; amends decision 0697 item 1; lane PROJECT-UX-A)

- **Status:** Accepted by the project owner on 28 Nov 2026, relayed by the coordinator (decision 0049). The owner chose from the lane's design proposal of 28 Nov 2026 (the page "Start card recent projects"), one question at a time, relayed by the coordinator:
  - Decision 1, option A: a two-line list. The whole row is the target: the name, the shortened folder under it, muted, the last-opened time at the right, and a remove cross on hover and on focus. Five rows and "Show all 10". "Clear list" a quiet link at the heading. One Tab stop, with the arrow keys, Enter, Delete and a context menu.
  - Decision 2, option A: a missing folder stays in the list, greyed, with "Folder not found", and offers Locate… and Remove. It is never forgotten without the user's word. This changes the rule of issue 381 (the File > Open recent menu forgot a gone folder).
  - Decision 3, option A: the last-opened time at the right of each row. The settings file's recent list keeps a time per entry; an older file without times still loads, and its entries show no time until opened again.
  - Decision 4, option A: five rows, and "Show all 10" opens the rest.
  - Decision 5, option A: removing a row offers Undo.

  With the go-ahead the coordinator also relayed (28 Nov 2026) that "Clear list" asks nothing first and offers the same Undo afterwards. The proposal page had shown a question before clearing; Undo replaces it.
- **Date:** 28 Nov 2026.
- **Requirements:** UI-23 (P2: a start page with recent projects), UI-15 (recent projects are a per-user setting on the computer, never in the project), UI-14 (every control by keyboard; what hover shows, focus shows), UI-16 (designed for 1920 by 1080 at 100%; no smaller size promised), NFR-18 (the action log leaves the user's folder names out).
- **Amends:** [decision 0697](0697-start-page-and-dropped-files.md) item 1, the bullets "The recent projects" and "Gone folders and Clear", and the sentence "best effort at 1366 by 768" in "When it shows" (each marked there). Its "Height" bullet stands: the rows scroll inside the card when the view is too short. Decision 0697 stays accepted; its other items are unchanged.
- **Builds on:** issue 381 (the per-user recent list and File > Open recent), [decision 0460](0460-recovery-offered-only-for-the-opened-project.md) (a project opens through Open with its guards), [decision 0677](0677-keyboard-focus-tooltips-and-tool-windows.md) (focus, reading order, tooltips on focus).
- **Open items:** OI-9981 (the wording of the last-opened time: elapsed words, or calendar words that need the local time zone; the owner's answer is awaited, see Decision item 3); OI-9982 (the owner's check of the new look on a native build, the Owner check section).

Numbering: provisional (RECENT-LIST-1, OI-9981 and OI-9982; OI-9971 to OI-9974 are taken on other lanes' branches). The coordinator assigns the record number and the OI numbers at release, in merge order. No project schema change: the settings file is per user and has no schema number. No library-family change (`openchuck-app` and `openchuck-ui` are not in the family), so no version bump.

## Context

The owner found the recent projects on the start card messy (#706, after #942): a heading, then ten small buttons, each with its full path beside it in muted text, a long one cut off at the card's edge, and a "Clear recent list" button under them. Buttons read as ten separate commands rather than one list, the paths are long and ragged, and nothing says how recently a project was opened.

The lane's proposal compared the welcome pages of VS Code and the JetBrains IDEs, Blender's splash screen, the home screens of Fusion and Affinity, and Office's recent list, and drew three options: a two-line list (A), a one-line list (B) and tiles with a picture of the part (C).

## Decision

1. **The list (decision 1 A).** Under the drop zone, the heading "RECENT PROJECTS" with "Clear list" at its right as a quiet link, then one row per project, newest first.
   - **The row** is the whole card width, 40 points tall, with no border and the card's 3-point corner. The whole row is the target: a click or Enter opens the project, as File > Open recent does (the Open dialog with the folder filled in, then the unsaved-changes question and the recovery rules of decision 0460).
   - **First line:** the project's folder name, 12 points, medium weight. **Second line:** the folder that holds it, 11 points, muted, shortened to fit (item 6). **At the right:** when it was last opened, 11 points, muted (item 3), and a remove cross, a 22-point square, shown on hover and while the row has the keyboard.
   - **Hover** fills the row with the raised colour. **The row with the keyboard** has the focus ring and, at once, its tooltip with the full path, beside the row so it covers neither the next row nor the Undo line (UI-14, decision 0677). The tooltip waits while the row's menu is open.
   - **Keyboard.** The list is one Tab stop: Tab enters it on the row that last had the keyboard (the first row the first time, then the last one clicked or moved to), and the next Tab leaves it. Up and Down move between rows, Home and End go to the first and last. Enter opens. Delete (and Backspace) removes the row; while the list has the keyboard, Delete is the list's, not Edit > Delete's. Shift F10, the menu key and a right click open a menu: Open, Copy path, Remove from the list.
   - **Screen readers** read a list, each item as its name, its folder and when it was opened.
   - **The action log** records "Open recent project" and "Remove recent project" without the folder's name (NFR-18).
2. **A missing folder (decision 2 A).** The off-thread check that the menu already uses (issue 381) now marks a folder that is gone instead of forgetting it. Its row keeps its place: the name muted, and "Folder not found · <folder>" on the second line in the warning colour, with no time. Opening it, by click, Enter or the menu, asks: "<name> is not at <folder>. It may have been moved, renamed or deleted, or its drive may not be connected." with Locate…, Remove from the list and Cancel.
   - **Locate…** opens the Open dialog; the project opened from it replaces the missing entry, first in the list.
   - **File > Open recent** shows a missing project the same way, greyed, with the same question.
   - An unplugged drive or an offline share no longer loses its entries; the next check finds them again.
3. **The last-opened time (decision 3 A).** Each entry keeps when it was last opened, in whole seconds since 1970, in the per-user settings file (UI-15). An entry from an older file, which holds the folder alone, loads with no time and shows none until the project is opened again. The time is said in elapsed words: "Just now", "5 min ago", "2 h ago", "1 day ago" to "6 days ago", "2 weeks ago", "3 months ago", "1 year ago". These are right in every time zone with no date library. The owner's own examples ("Yesterday", "12 Nov") are calendar words, which need the local time zone; whether to add a time-zone crate for them is OI-9981.
4. **Five rows, then Show all (decision 4 A).** Five rows show; under them "Show all 10" (the count of the list) opens the rest in place, and "Show fewer" closes them. With five or fewer, there is no link. The card stays short, so the four steps stay in view. When the window leaves too little room for the rows open, they scroll inside the card, and the links, the four steps and the buttons stay in view; the arrow keys bring the row with the keyboard into view. At 1920 by 1080 with the dock open, the room for rows is 373 points: five rows (200) fit whole, and ten (400) scroll by about one row (see Verification).
5. **Remove and clear, with Undo (decision 5 A).**
   - **Removing a row** takes it out of the list only; the project's folder is not touched. In its place the list says "<name> removed from the list." with an Undo link, which puts it back where it was.
   - **Clear list** takes every entry out at once, with no question first, and the list says "Recent list cleared." with an Undo link.
   - The Undo line is under the list. It stays until the next change to the list (a project opened, removed or cleared) or until the card closes. Undo is a Tab stop. It is separate from the project's Edit > Undo, which it does not touch. File > Open recent's Clear recent list offers the same Undo on the card.
6. **Shortened folders.** The second line shows the folder that holds the project (read from the path's text, so a Windows path is split the same on every system), and the first of these that fits the row's width: the whole path; then with the home folder as `~`; then with folders taken out of the middle one at a time, replaced by one "…". The drive or share (`C:`, `\\server\share`, `/`) and the last folder are always kept. The Windows `\\?\` prefix is never shown. The full path is always in the tooltip.
7. **Display.** The card is laid out in points for a 1920 by 1080 window at 100% (UI-16). At 200% it is drawn at twice the size. "Best effort at 1366 by 768" no longer applies, as UI-16 promises no smaller size.
8. **Nothing recent.** The heading and the list are left out, as before.

## Consequences

- Specification section 11.1, the bullet "Recent projects" and the display sentence of "The centre card", is edited to match, in the pull request that builds this.
- The user guide's *Install and first run* describes the list, Show all, removing with Undo and missing folders.
- The release notes gain a bullet under *UI and workflow*. It says the recent list now keeps a missing project instead of forgetting it.
- `openchuck-app`: a module `recent` (the entry with its time, the shortened folder forms, the time words) and the settings operations (opened at a time, remove, restore, relocate, clear for Undo, and the missing answer without forgetting). `openchuck-ui`: the list on the start card, its keyboard and menu, the missing question, and the greyed entries in File > Open recent.
- The settings file's `recent` list changes from bare folder strings to entries with a folder and a time; an older file still loads.

## Verification

Built on branch `claude/lane-project-ux-a-recent-list` from `main` at 2f81ba2, tests first, named by requirement ID. Environment: Linux x86_64 container, Rust 1.97.0, egui 0.37.

- **`openchuck-app`, unit (`recent::tests`):** `req_ui_23_the_folder_is_shortened_home_first_then_from_the_middle` (the proposal's Windows example: `C:\Users\you\Documents\OpenChuckCAM\Projects\2026` to `~\…\2026`), `req_ui_23_a_share_keeps_its_server_and_share_and_the_prefix_is_never_shown`, `req_ui_23_unix_paths_shorten_the_same_way`, `req_ui_23_the_last_opened_time_is_said_in_elapsed_words`, `req_ui_15_an_older_bare_folder_entry_still_reads_with_no_time`.
- **`openchuck-app`, integration (`settings::`):** `req_ui_15_req_ui_23_recent_projects_keep_their_times_and_their_missing_folders`, `req_ui_15_a_folder_answer_reports_only_what_it_was_asked_about`, `req_ui_23_removing_and_clearing_can_be_undone_and_locate_replaces_the_entry`.
- **`openchuck-ui` (`shell::recent_list_tests`):** `req_ui_23_req_ui_14_the_list_is_one_tab_stop_moved_in_with_the_arrows` (no row is its own Tab stop; Up, Down, Home, End; the keyboard stays in the list; the next Tab leaves and Shift Tab returns to the same row; Enter opens), `req_ui_23_the_whole_row_is_the_target` (a click on no text opens the row), `req_ui_23_req_nfr_18_delete_removes_a_row_and_undo_puts_it_back` (the folder untouched, the log line without the name, Undo restores place and time), `req_ui_23_req_ui_14_the_cross_shows_on_hover_and_removes_the_row`, `req_ui_23_req_ui_15_clear_list_asks_nothing_and_offers_undo`, `req_ui_23_req_ui_14_the_rows_menu_opens_copies_and_removes` (right click, Shift F10 and the menu key; Copy path gives the path without the prefix), `req_ui_23_five_rows_show_then_show_all`, `req_ui_23_req_ui_16_the_start_card_fits_1920_by_1080_with_ten_recent_projects`, `req_ui_23_req_ui_16_in_a_short_window_the_rows_scroll_inside_the_card`, `req_ui_23_req_ui_15_a_missing_folder_is_kept_and_locate_replaces_it`, `req_ui_23_the_missing_question_removes_or_cancels`, `req_ui_23_req_ui_15_opening_a_project_puts_it_first_with_the_time_now`.
- **`openchuck-ui`, changed:** `shell::start_page_tests::req_ui_23_req_ui_15_the_start_card_lists_the_recent_projects_newest_first` (the folder under the name, the time at the right), `shell::recent_tests::req_ui_15_req_ui_23_open_recent_keeps_a_folder_that_is_gone_and_asks` (replaces the test that a gone folder is forgotten), `req_ui_15_clear_recent_list_empties_the_list` (and offers Undo on the card); the start-page tests replaced by the ones above are the Tab-stop-per-row, Clear recent list, gone-folder-forgotten and 1366 by 768 fit tests.
- **The fit at 1920 by 1080.** With the dock open the room for rows is 373 points. Five rows (200 points) and "Show all 10" fit whole with the buttons, the drop zone and the four steps; with all ten open, the rows scroll inside the card by about one row and everything else stays in view (the fit test checks both). Rows of 36 points would fit all ten; the record keeps the 40 points of the proposal the owner chose.
- **Not verified:** a native Windows or macOS build (the owner check below, OI-9982); a screen reader reading the list (the accessible roles List and ListItem are set, as for the rest of the UI); a real disconnected network share (the tests delete a generated folder).
- **Results:** see the pull request's description for the suites, timings and coverage of this commit.

## Owner check

On a native build of the pull request, with the public baluster example (`testdata/examples/baluster/baluster-project`) copied to a few made-up folders, for example `C:\cam-check\a\baluster-project`, `C:\cam-check\b\long folder name\for the second line\baluster-copy` and `D:\cam-check\moved\baluster-moved` (any names will do; no real project is needed), each opened once so it is in the list:

1. Close the project (or start the program). Expected: the card lists the projects newest first, two lines a row: the name, and under it the folder that holds it, muted, shortened with "…" if it is long; "Just now" or "N min ago" at the right. Rest the pointer on a row: the full path shows. A long folder keeps its drive and its last folder.
2. Click on empty space in a row (not on its text). Expected: the Open project dialog with that folder filled in.
3. With seven or more projects in the list: five rows, then "Show all N". Click it. Expected: every row, then "Show fewer".
4. Keyboard alone: Tab until the list has the ring. Expected: one Tab stop for the list; Up and Down move the ring, Home and End jump, the full path shows beside the row at once, Enter opens. Shift F10 (or the menu key) opens Open, Copy path, Remove from the list. The next Tab leaves the list.
5. Hover a row and click its ×. Expected: the row goes, "<name> removed from the list." with Undo; Undo puts it back in its place with its time. The folder on disk is untouched.
6. Click "Clear list". Expected: no question; "Recent list cleared." with Undo; Undo brings the whole list back.
7. Rename or move one project folder in Explorer, then come back to the card (or open File > Open recent). Expected: within a few seconds its row is greyed, "Folder not found · <folder>", no time; it is not removed. Click it: "Project not found" with Locate…, Remove from the list and Cancel. Locate… opens Open project near where it was; open the moved folder: it takes the row's place, first in the list.
8. An older settings file (from a build before this one) still loads: the projects show with no time until opened again.

Generated G-code is not part of this check, and nothing here says G-code is safe to run (NFR-12).
