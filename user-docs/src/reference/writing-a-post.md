# Writing a post-processor

A post is a folder with two files: `post.toml`, which holds the post's name and options, and a template, which says how each line of G-code is written. You can copy a built-in post, change it, and load it from its folder without rebuilding the program.

> [!WARNING]
> Every program written by a post you made is yours to check on your machine before you run it, as for any program. The program's checks know only the LinuxCNC and Makera Z1 dialects. See [Checking G-code before you run it](../safety/checking-gcode.md).

## Start from a built-in post

The built-in posts are in the source repository, in [`crates/openchuck-post/posts/`](https://github.com/OpenChuckCAM/OpenChuckCAM/tree/main/crates/openchuck-post/posts): `makera-z1/` and `linuxcnc/`. The program carries its own copy of them, so take them from the repository, from the version that matches your program.

1. Copy the folder of the post closest to your controller to a folder of your own.
2. Change the `name` in `post.toml`, so you can tell your post from the built-in one.
3. Change the options you need (below).
4. Export with your post: in the export panel, set **Post** to **A post folder** and type the folder in **Post folder**. On the command line, use `openchuck-cli regenerate PROJECT --post FOLDER --out OUT`.
5. Read the program it writes, and compare it with one from the post you started from.

If the folder cannot be read, the export panel shows why, in red.

## `post.toml`

Every key is checked when the post is loaded. An unknown or misspelt key is refused, and the message names it, for example `options.decimals.pos`.

| Key | Values | What it does |
| --- | --- | --- |
| `schema` | `1` | The file format. This version of the program reads 1 only. |
| `name` | text | The name shown in the export panel. |
| `template` | a file name | The template file, in the same folder. |
| `feed_rule` | `linuxcnc`, `makera`, `inverse_time`, `contact` | How the F word is computed for a move that turns A. `contact` is the plain feed at the cutter and is wrong on rotary moves; it is only for tests. |

Each file can be at most 1 MiB.

### `[options]`

| Option | Values | What it does |
| --- | --- | --- |
| `units` | `"mm"` | Millimetres (`G21`). There is no other choice. |
| `a_letter` | `"A"`, `"B"`, `"C"` | The letter of the rotary axis. |
| `a_direction` | `"same"`, `"reversed"` | `reversed` turns every A value round, for a controller whose A runs the other way to the machine profile. |
| `unwind` | `"drop_turns"`, `"rotate"` | `drop_turns` writes `unwind_command` between operations to drop whole turns from the controller's count, as the Makera Z1 post does. `rotate`, which the LinuxCNC post uses, writes nothing between operations: the controller keeps A's full value, and the A values of the next operation carry on from it, so A is never turned back by whole turns. |
| `unwind_command` | text | The command for `drop_turns`, for example `"G92.4 A0 S0"`. |
| `header` | list of lines | Lines written after the opening comments. |
| `footer` | list of lines | The last lines of the program. |
| `work_offset` | `"G54"` to `"G59"` | Optional. The setup's own work offset replaces it. |
| `tool_change.stop_spindle_first` | `true`, `false` | Write `M5` before `T<n> M6`. |
| `tool_change.length_offset` | `true`, `false` | Add `G43 H<n>` to the tool change line. |
| `coolant` | `"off"`, `"flood"`, `"mist"` | `off`, as both built-in posts have it, writes no coolant codes. `flood` writes `M8` and `mist` writes `M7` on the line after each `S<rpm> M3`; once coolant is on, `M9` turns it off before the next tool change and before the footer, so no tool change or program end leaves it running. |
| `line_numbers.enabled`, `.start`, `.step` | `true` or `false`, then whole numbers | Write `N` numbers. |
| `decimals.pos`, `.a`, `.f` | 0 to 9 | Decimal places for X, Y and Z, for A, and for F. |
| `max_feed` | a number above 0 | Optional. The highest F to write; a higher feed is lowered, and the export says how many were. |
| `feed_mode` | `"g94"`, `"g93"` | Must agree with `feed_rule`: `g93` with `inverse_time`, `g94` with the others. |
| `combine_rotary_runs` | `true`, `false` | Optional, off when left out. Joins moves in a row that turn only A, in the same direction at the same feed, into one line. |
| `comments` | `true`, `false` | Write comments. |
| `safety_notice` | `true`, `false` | Optional, off when left out. Write the two lines of the safety notice after the version line. It needs `comments = true`. Both built-in posts have it on. |
| `max_line_length` | 20 to 4096 | Optional, no limit when left out. The most characters a line of the program may have, for a controller that cuts longer lines short. A longer comment is wrapped onto more comment lines; any other longer line stops the export with a message naming the line. The Makera Z1 post sets 63, the LinuxCNC post 255. |
| `active_comment_prefixes` | list of up to 64 texts | Optional, empty when left out. The starts of comments your controller acts on instead of skipping, such as LinuxCNC's `"MSG,"` (shows a message) or `"LOGOPEN,"` (opens a file on the controller). A comment made from your project's names, or a line of a wrapped comment, that would start with one of them, in any case and after spaces, is written with `_` in front, so the controller reads it as an ordinary comment: a project named `MSG,front` gives `(_MSG,front)`, and the run shows a warning naming the text and where it came from. Your own `header` and `footer` lines are written as they are; a later line of one that is wrapped is marked too. Each entry is 1 to 32 characters without spaces or parentheses, and none may start with `_` or, with `safety_notice` on, start a word of the notice. The LinuxCNC post lists LinuxCNC's; the Makera Z1 post lists none, because the Z1 acts on no comment. |
| `file_extension` | 1 to 8 lower-case letters or digits | The file's extension, without the dot. |
| `min_block_ms`, `block_window`, `short_block_mode` | as in the machine profile | Optional. Override the machine's [short move settings](../how-to/short-block-settings.md) for this post. |

Each `header`, `footer` and `unwind_command` line is plain ASCII, at most 200 characters.

## The template

The template uses the [minijinja](https://docs.rs/minijinja) language, which is like Jinja2. It cannot read files or include other templates, and a misspelt name is an error rather than empty text. The template only arranges the output: the A direction, the turn dropping and each F value are worked out before it runs, so it cannot change them.

It receives:

`title`, `generator`, `revision`
: The opening comments: the project and setup, the program's version, and a revision when there is one.

`safety_notice`
: The two notice lines when the option is on; otherwise empty. If the option is on, the template must write each line, in order, as a whole comment line in the comments at the top of the program (an `N` number in front is allowed); otherwise the export is refused.

`opt`
: Every option from `post.toml`, for example `opt.decimals.pos`.

`steps`
: The program, one step at a time. `step.step` says what kind it is:

  - `comment`, with `text`;
  - `tool_change`, with `number` and `name`;
  - `spindle_on`, with `rpm`;
  - `rapid`, with `target` (`x`, `y`, `z` in millimetres and `a` in degrees);
  - `feed`, with `kind` (`linking`, `cutting`, `plunge`, `lead_in`, `lead_out`), `target` and `feed` (`mode` and `value`);
  - `rotary_boundary`, with `at`, where whole turns can be dropped (only for `drop_turns` posts).

To keep a value from one step to the next, use `namespace`, as the built-in `main.post` does. Each key of a namespace must be a name (letters, digits and `_`, not starting with a digit): `namespace(at="")` works, while `namespace({"a b": 1})` is an error.

Besides the usual filters, the template can use `fixed(d)` (a number with `d` decimal places, never `-0`), `feed(d)` (at least 4 significant figures), `rounded(d)`, `sqrt`, `floor` and `trunc`, and the value `pi`. The built-in `main.post` shows how to write an axis word, the F word and the G code only when they change.

## Modal state: write a word only when it changes

G-code is modal: a controller keeps the last G code, the last position of each axis and the last F word until a line changes them. A program that repeats `G1` and every axis on every line is longer and slower to read, and a controller that cuts long lines short may lose the end of it. The built-in posts write a word only when its value changes.

The template does this with a `namespace`, which keeps values from one step to the next. Before the loop over `steps`, it is set up with the last value written of each word, empty at the start:

```jinja
{% set st = namespace(motion="", x="", y="", z="", a="", f="") %}
```

For each move, format the new values first, then compare them with the kept ones. Compare the formatted text, not the numbers: two positions that round to the same text are the same word, so no line is written for a move that does not change the output.

```jinja
{% set x = t.x|fixed(opt.decimals.pos) %}
{% set w = "" %}
{% if x != st.x %}{% set w = w ~ " X" ~ x %}{% set st.x = x %}{% endif %}
```

The new value is stored when its word is chosen (`{% set st.x = x %}`), and the line is written only if some word was chosen. Building the line as one text, with each word after a space, is faster than building a list for a program of many thousands of moves; remove the leading space from the line when no G code goes in front of it. The G code is handled the same way: write `G0` or `G1` only when it differs from `st.motion`, and never on a line of its own.

Two cases need care:

- **The first move.** Nothing has been written yet, so every axis word is written: the kept values start empty, so the first value always differs.
- **A step that changes a position without a move.** The turn dropping between operations (below) changes the controller's A, so the template stores the new A as the kept value, once a move has been written (before the first move the kept A stays empty, so that move writes A). If it did not, the next move would compare against a stale value and could leave A out when the controller needs it.

Coolant is kept the same way: a flag says whether it is on, so `M9` is written before the next tool change and before the footer, and never when it is already off.

## The A axis: wrapping and turn dropping

A is written as a continuous angle that is never wrapped to 0 to 360 degrees, so a program that turns ten times says `A3600.000`. Two options say how the controller deals with the growing number, and the post settles them before the template runs. The template cannot change them.

`a_direction`
: `same` writes A as the machine profile has it. `reversed` turns every value round, for a controller whose A runs the other way. Use `reversed` only when your controller's A+ direction differs from the profile's, and check it on the machine with an air cut.

`unwind`
: `drop_turns` is for a controller that lets the program drop whole turns from its count of A, for example with `G92.4 A0 S0` on the Makera Z1. The program writes that command (your `unwind_command`) between operations, never in the middle of a cut, with the tool at or above the safe height, and only when the count is more than one turn either way. In the template it is a step of kind `rotary_boundary`: write the command, and store `it.at.a` as the kept A, because the controller now holds that remainder. `rotate` is for a controller that keeps the full count, as the built-in LinuxCNC post does. No such step is ever sent, A carries on from one operation to the next, and the template writes nothing for it.

Pick the one that matches what your controller does with A. If it keeps a full count and you choose `drop_turns`, the command you write may be refused or mean something else on that controller. A controller that cannot drop turns with a command needs `rotate`, and its A will grow for as long as the program runs.

## Feed modes and the F word

The `feed` value of each cutting step (`feed.mode` and `feed.value`) is already computed for your controller. The post cannot change it in the template, but you choose the rule with `feed_rule` and the mode with `feed_mode`:

`feed_mode = "g94"`
: Feed in units per minute. The template writes `F` only when the value changes. This is the mode to use for the Makera Z1, which ignores `G93`, and for most controllers.

`feed_mode = "g93"`
: Inverse-time feed. A move's F is how many of that move fit in a minute, so it is different on every line, and the template must write it on every feed move. It also writes `G93` once, before the first move. This works only with `feed_rule = "inverse_time"`; the two are checked together when the post is loaded.

`feed_rule`
: How the F value is worked out for a move that turns A and moves X, Y or Z at the same time, because controllers count the rotary part differently. `linuxcnc` applies F to the X, Y and Z distance, and to degrees per minute on a move that turns only A. `makera` follows the Z1 firmware's rule, which also counts the A movement. `inverse_time` goes with `g93`. `contact` is only for tests; it is wrong on rotary moves.

If you are not sure which rule your controller uses, make a short program that turns A while it moves X, and time it in an air cut. A rule that does not match the controller gives moves that are faster or slower than planned. `max_feed` lowers any F above the limit you give, and the export says how many were lowered. `combine_rotary_runs` writes consecutive moves that only turn A, in the same direction at the same feed, as one line, so the controller plans one rotation instead of many.

## A worked example: the Makera Z1 post with line numbers and flood coolant

This example changes the built-in Makera Z1 post in three ways: it numbers the lines, it turns flood coolant on, and it has its own name. It changes options only, so the template stays as it is. It was run on the cone example project that comes with the repository, and the lines below are copied from the program it wrote.

1. Copy `crates/openchuck-post/posts/makera-z1/` to a folder of your own, for example `my-post/`. Keep `post.toml` and `main.post` in it.
2. In `my-post/post.toml`, change three things:

   ```toml
   name = "My Z1 with line numbers"
   coolant = "flood"

   [options.line_numbers]
   enabled = true
   start = 10
   step = 10
   ```

   Leave `unwind = "drop_turns"`, the unwind command, `feed_rule = "makera"` and `feed_mode = "g94"` as they are: they match what the Z1 does with A and F.
3. Write the program with your post:

   ```text
   openchuck-cli regenerate PROJECT --post my-post --out OUT
   ```

   In the program window, set **Post** to **A post folder** and type the folder in **Post folder**.
4. Compare the new program with one from the built-in post. Only the `N` numbers and the coolant lines should differ. The first moves, after the opening comments:

   ```text
   N50 G90 G21 G17
   N60 G54
   N70 (operation Finish, tool T1 3 mm ball, about 459 s)
   N80 M5
   N90 T1 M6
   N100 S12000 M3
   N110 M8
   N120 G0 X0.000 Y0.000 Z45.000 A0.000
   N130 Z12.000
   N140 G1 Z10.000 F150.0
   N150 X0.188 Z9.988 F1189.5
   ```

   and the end:

   ```text
   N6180 Z12.000 F149.9
   N6190 G0 Z45.000
   N6200 M9
   N6210 M5
   N6220 G53 G0 Z-3
   N6230 G28
   N6240 M2
   ```

   Every line has its `N` number, `M8` comes on the line after `S12000 M3`, and `M9` is written before the footer. The positions, the F words and the A values are the same as in the built-in program: they were worked out before the template ran, and an option cannot change them.

Before you use the program on a machine, read it through and run it in a simulation and an air cut, as for any program. Coolant on the Z1 is your own setting: the built-in post writes none, and whether your machine has a coolant output is for you to check.

## Checks

When the post is loaded, the program checks every key and option and compiles the template, so a mistake is reported with its line. When it writes a program, an error in the template is reported with the template's name and line. Every program is then read back and checked, as for the built-in posts (see [G-code and posts](gcode-and-posts.md#checks-when-you-export)). The reader knows the LinuxCNC and Makera Z1 dialects: a post for another controller can write codes it does not understand, and those parts are not checked.
