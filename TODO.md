# TODO

Smaller open work. Larger design questions are in [docs/TASKS.md](docs/TASKS.md), milestones in [docs/PLAN.md](docs/PLAN.md).

## Publishing

- [ ] On GitHub, check the README: the warning box, the tour animation and the links

## Markdown

- [x] Draw GitHub's warning boxes (`> [!CAUTION]`, `[!NOTE]`, `[!WARNING]`...) as boxes; today the marker shows as text in a quote. Done 2026-11-25: alerts, a bar and a title in the alert's colour (`md-alert-*`)
- [x] Animate animated PNGs (the README's tour plays on GitHub but is a still in termmd). Done 2026-11-25: `png::Player`, frames decoded as they're due while on the screen (the tour: about 15% of a core)
- [ ] An image inside a link shows, but clicking it doesn't follow the link
- [ ] HTML named entities beyond `&lt; &gt; &amp; &quot; &apos; &nbsp;` (`&mdash;`, `&copy;`...) show as written: read the full HTML set?
- [x] `wrap=left` around a placed block: Markdown laid out after it runs under the block instead of beside it. Done 2026-11-25: a document starting beside a block takes the free columns (`free_on_line`, `Doc::beside`), again on relayout

## Embedded apps

- [ ] Investigate display scale settings against text size: on a scale-2 monitor (a headless test one, 2026-11-25) an embedded pane's text drew at half the size of the main window's (`termmd --embed` was told 7×16 cells while the window's are 14×32 pixels at scale 2). Check what each part takes the scale from, on scale 1, 2 and fractional, for the main window, embedded panes and 3D scene panes

- [ ] Check that embedded panes follow the window's size when it changes: a pane sized as a share of the window (`w=40%`) should be resized and its program told its new size (pty rows and columns, `SIGWINCH`) when the window is resized, the font size changes, or the status line is turned on or off (`[status] enabled`, a row less or more). Same for 3D scene panes

- [x] Embedded panes (the tour's clock and labels) don't follow a theme change; the main window does. Done 2026-11-25: `--embed` watches the theme's files and takes SIGUSR1/SIGUSR2, as the main window does

## Docs against the code

Found comparing every doc with the code on 2026-11-27. Code names, file paths, the
key table (KEYS.md against `core::keybind`), the surface protocol (SURFACE.md
against `termmd-surface`) and the scene verbs (SCENE.md against `termmd-scene`)
all match; what follows doesn't.

### New goals with no plan yet

Left until the rest is aligned (2026-11-27).

- [ ] DESIGN.md goal 8, command folding (collapse the history between commands, up/down moving by command). Planned 2026-11-27 as PLAN.md M19. Done 2026-11-27: commands marked (guessed from Enter at the prompt, OSC 133 when sent) and `[`/`]` between them (19.1, 19.2); folding a toggle, `Ctrl+Shift+F` / `z a` (19.3). Left: 19.4 (click to open, folded files into editing)
- [x] DESIGN.md goal 9, scrolling into a file opened with `f` starts editing, and leaving it edited asks to save or cancel. Done 2026-11-27: PLAN.md M18, KEYS.md "Scrolling into a file"
- [ ] DESIGN.md goals 8 and 9 as written: goal 9 has a literal `\n` in it; goal 8's lines need indenting to sit in the list. (Goal 1's "equivlant" is fixed)

### Uncommitted work not in PLAN.md

- [x] GitHub alerts. Done 2026-11-27: PLAN.md 8.7
- [x] Animated PNGs. Done 2026-11-27: under PLAN.md 5.1, whose "Not yet" now says kitty's animation frames (`a=f`)
- [x] Markdown laid out beside a panel. Done 2026-11-27: under M11's "After M11"
- [x] `--embed` follows theme changes. Done 2026-11-27: PLAN.md 10.7

### DESIGN.md

- [x] The "- The mouse over a region" bullet restored. Done 2026-11-27
- [x] Principle 2 and "Event loop": the worker threads and their wake pipe, as AGENTS.md has it. Done 2026-11-27
- [x] "Workspace": `scene/`, and view2dplus and view4d as path dependencies. Done 2026-11-27
- [x] A "3D scenes" section, and SVG with the Markdown images. Done 2026-11-27
- [x] "Embedded surfaces": in-band 3D points to the new section; `adopt`. Done 2026-11-27
- [x] "Placement" (panels): images draw, links and table cells answer; selection and the wheel over a table still wait. Done 2026-11-27
- [x] "Protocol: `OSC 7701`": every verb (`html`, `md-reset`, `close-block`, `3d`, `doc=`). Done 2026-11-27
- [x] "GPU resources" and "Graphics": no more "later" for surfaces and dma-buf handoff. Done 2026-11-27
- [x] "Milestones": a pointer to PLAN.md. Done 2026-11-27
- [x] Also found: "Markdown regions" said `core::md` and that session documents were still to come (M12 is built); alerts added to its list of blocks. Done 2026-11-27

### Other docs

- [x] README.md "Documentation" table: CONFIG, HTML, SCENE, SCENE_DRAWING, SERVER_APPS, FORMS. Done 2026-11-27
- [x] README.md: points to `termmd --help` for the command line. Done 2026-11-27
- [x] A reference for `termmd.toml`. Done 2026-11-27: `docs/CONFIG.md` (the files, their order, every key) and `dist/termmd.toml` (every key at its default, kept so by the test `config::tests::shipped_config`); `core/src/config.rs`'s module comment, which had a stale copy, points to them
- [x] AGENTS.md "Docs map": CONFIG.md and FORMS.md. Done 2026-11-27
- [ ] KEYS.md says every key comes from the one table, but a 3D scene's pane takes view4d's viewer keys (drag, wheel, `f`, `r`, `1`–`4`, `o`, `g`, `q`/Escape). Waits for SCENE_DRAWING.md to be settled, since the two ways differ: with the scene thread `q` gives the keyboard back and the space stays (62da9ee); with a helper, `q` ends the helper (`view4d/viewer/src/show.rs:101`) and the pane shows its placeholder
- [x] MARKDOWN.md "Decisions and limits": no more "`Esc` writes the file" or "`e` needs the view scrolled back". Done 2026-11-27
- [x] MARKDOWN.md "Steps", 4: markers are dimmed (`layout::source_view`). Done 2026-11-27
- [x] MARKDOWN.md "The parser": `content::md::Parser`. Done 2026-11-27
- [x] SERVER_APPS.md: `content::html`. Done 2026-11-27
- [x] GLOSSARY.md: Image, Embedded app, Surface socket, Pane; new Alert, Scene thread, Scene helper, Placeholder. Done 2026-11-27
- [x] OMARCHY.md: "Maturity" up to date; the Markdown theme template. Done 2026-11-27
- [x] TASKS.md: T3 closed; T2 cut to what's open (`.prim` definitions, who draws scenes). Done 2026-11-27

## Issues found in use (2026-11-27)

- [x] 1. A status line showing the mode; modes described in `docs/MODES.md`, out of the other docs. Done 2026-11-27 (PLAN.md M20)
- [x] 2. Three modes, as they're used: Shell, Scroll and Editing (vim's Normal, Insert and Visual within it). Done 2026-11-27 (PLAN.md 20.3)
- [x] 3. Scroll mode hard to get into: it was only while scrolled back, so not with little history, and gone at the bottom. Done 2026-11-27: `Ctrl+Shift+Space` switches it on and off, and scrolling keys keep it on until a key leaves it (PLAN.md 20.4)
- [x] 4. Scroll mode becomes History mode: a cursor on a command's line, highlighted, the arrows stepping command by command. Done 2026-11-27 (PLAN.md 20.5)
- [x] 5. One table of every key and what it does in each mode: KEYS.md, "Every key, by mode", kept equal to the key table by a test. Done 2026-11-27
- [x] 6. Keys consistent across modes; in History a key bound to nothing does nothing. Done 2026-11-27 (PLAN.md 20.6)
- [x] 7. `Enter` in History shows the command whole (to the top only if it needs it), a file in it edited in the space. Done 2026-11-27 (PLAN.md 20.7)
- [x] 8. Markdown drawn over the status line (the last, partly fitting row ran into it). Done 2026-11-28 (PLAN.md 20.8)
- [x] 9. In Insert the rendered view's cursor looked a character behind the source's (a block on the next character against a bar before it). Done 2026-11-28 (PLAN.md 20.9)
