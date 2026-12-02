# termmd — Modes

What the keys mean depends on the mode: which modes there are, how you get into
and out of each, what you can do in History mode, and the status line that shows
the mode you're in. Every key binding is in [KEYS.md](KEYS.md). Code:
`keybind::Mode`, `App::key_mode`.

## The modes

There are four:

| Mode      | What you're doing                                                                                                                         | Keys bound to nothing                       |
| --------- | ----------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------- |
| `Shell`   | Typing a command: the [live view](GLOSSARY.md#live-view), or an [embedded app](GLOSSARY.md#embedded-app) has the [focus](GLOSSARY.md#focus) | Go to the program                           |
| `History` | Stepping through the history, a [command](GLOSSARY.md#command) at a time (below)                                                          | Do nothing                                  |
| `Editing` | Editing a file: an [edit session](GLOSSARY.md#edit-session), keys working as in vim                                                       | Depend on vim's state (below)               |
| `Form`    | Answering a [prompt box](GLOSSARY.md#prompt-box) a program asked                                                                          | Go to the box                               |

### Editing: vim's states

Editing works as vim does, so it's always in one of vim's three states. Bindings
can differ between them, which is why `[keyboard] bindings` name them
([KEYS.md](KEYS.md)); `Editing` there means all three. Code: `keybind::Vim`.

| State    | Keys                                                      | Keys bound to nothing |
| -------- | --------------------------------------------------------- | --------------------- |
| `Normal` | Move and change; nothing is typed                         | Do nothing            |
| `Insert` | Type                                                      | Type                  |
| `Visual` | Move one end of a [selection](GLOSSARY.md#edit-selection) | Do nothing            |

Programs also turn [terminal modes](GLOSSARY.md#terminal-mode) on and off (the
alternate screen, mouse reporting). Those are a different thing: they change what the
terminal does with program output and how it sends keys, not what a key means to
termmd.

## Getting from one to another

- **Shell → History:** `Ctrl+Shift+Space`, even with nothing to scroll back to, or
  `Shift+PageUp` (a page back) or `Shift+Home` (the first command). Either way it
  stays History, at the bottom too, until a key leaves it. The wheel scrolling back
  also gets there, and the wheel back down to the bottom is Shell again. Code:
  `App::history_mode`.
- **History → Shell:** `q` or `Escape`, as Editing is left, or `Ctrl+Shift+Space`.
  Nothing else: a key bound to nothing does nothing in History.
- **Into Editing (Normal):** scroll into a file shown with `f` (below), or
  `Ctrl+Shift+E`, which takes the document under the pointer, else the one with the
  most rows in view, else the newest. With none to edit, it does nothing in History
  and goes to the program in Shell.
- **Within Editing:**
  - Normal → Insert: `i`, `a`, `I`, `A`, `o`, `O` (and `c`, `s`, `S`, `C`).
  - Normal → Visual: `v`, or `V` for whole lines.
  - Insert or Visual → Normal: `Escape` or `Ctrl+[`. `v` or `V` again leaves Visual.
- **Out of Editing:** `q`, or `Escape` in Normal with nothing begun (a count, an
  operator, `:`), goes back to the live view (Shell). `ZZ` writes the file and does
  the same. Moving past the file's first or last line scrolls on out of it, into
  History.

- **Into Form, and out:** a program asking in a [prompt box](GLOSSARY.md#prompt-box)
  (`termmd --ask`, [FORMS.md](FORMS.md)) puts you in Form, whatever mode you were in;
  answering it (a button, `Enter`, `Escape`) puts you back. Nothing else leaves it:
  the box has the keys until it's answered, and they never go to the program. Code:
  `Terminal::form_waiting`, `App::form_key`.

Full-screen programs (`vim`, `less`) have no history: there `Ctrl+Shift+Space`,
`Shift+PageUp` and `Shift+Home` go to the program.

## History mode

History mode steps through the [commands](GLOSSARY.md#command) you've run, one at a
time. It moves as Normal mode does, a command at a time instead of a line. It has a
cursor: its whole line is highlighted across the window, and the cursor shows at a
column on it. A key bound to nothing does nothing. Code: `App::history_cursor`,
`FrameParams::line_cursor`.

| Keys                                         | Do                                                                                |
| -------------------------------------------- | --------------------------------------------------------------------------------- |
| `k`, `Up` / `j`, `Down`                      | The cursor to the command before or after, on its command line, put at the top |
| `g g` / `G`                                  | The cursor to the first command / to the prompt                                  |
| `Ctrl+Y` / `Ctrl+E`, page keys, the wheel    | Scroll the view; the cursor stays on its line                                    |
| `Enter`                                      | Show the command at the cursor whole; a file in it is edited (below)             |
| `Ctrl+Shift+F`                               | [Fold](GLOSSARY.md#fold) or open the command at the cursor                       |
| `Ctrl+Shift+A`                               | Fold all, or open all when all are folded                                        |
| `q`, `Escape`                                | Back to Shell                                                                     |

- **Where the cursor starts:** on the prompt, at the shell's cursor. The first `k`
  or `Up` goes to the last command.
- **Where it goes:** always to a command's line, the line you typed at the prompt.
  A folded command shows only that line, so stepping over folded commands goes line
  by line; an open one is followed by its output.
- **Its column** stays as it moves, as in vim, on a line too short for it at the
  line's last cell.
- **Past the ends:** up at the first command stays; down from the last goes to the
  prompt, still in History mode.
- **`Enter`** shows the command at the cursor whole, opening it if folded, and
  scrolls only as far as that needs: a command longer than the window goes to the
  top, its output filling the rest. If its output has a file shown with `f`, the
  first is edited, from its first line; `q` (or `Escape` with nothing begun) then
  comes back to History at the command. Code: `App::open_command`.
- **Folding** acts on the command at the cursor once it has moved. Before that, it's
  the command at the top of the view, or at the bottom the last one run; that's also
  what `Ctrl+Shift+F` folds in Shell.
- Commands are only known where termmd saw them start: where Enter was pressed at the
  shell's prompt, or marked by the shell (`OSC 133`).

## Scrolling into a file

With `[editing] scroll-to-edit` on (the default; [CONFIG.md](CONFIG.md)), a
[linked document](GLOSSARY.md#linked-document), Markdown or HTML, is edited as soon
as scrolling moves into it: by `Ctrl+Y`/`Ctrl+E`, a page key or the wheel.
`k`/`j` and the arrows don't: they go from command to command.

- **Into.** The session starts in Normal, the edit cursor on the file's nearest line
  to where the view came from: its last line shown going up, its first going down.
  Code: `App::after_scroll`, `Terminal::md_editable_at`.
- **Through.** `k`, `j`, `Up`, `Down`, `Ctrl+U`/`Ctrl+D` and `Ctrl+B`/`Ctrl+F` move
  the edit cursor, and the view follows it. At the file's first line, a move up goes
  on scrolling the history above it; at its last line, a move down the history below.
  This holds for every session, however it started.
- **Out.** With nothing unsaved the session just ends. With changes, you're asked
  first (below). The wheel taking the file out of view ends a session with nothing
  unsaved, and leaves one with changes as it is. Code: a move past an edge comes back
  from `vi` as `Outcome::Edge` with the scroll it stands for, `q` and a lone `Escape`
  as `Outcome::Exit`; the app then shows the line past the document at that edge
  (`Terminal::md_doc_span`) and scrolls on, or goes back to the live view.
- Only in the history: nothing starts by itself in the live view, where the shell
  has the keys.

## Leaving with changes not written

Leaving a session by any of the ways above, with changes not written, asks first,
on the status line and the session row:

> Not saved: w writes it, d drops it, any other key stays

`w` writes the file and goes on, `d` drops the changes and goes on, any other key
stays in the file. `:q!` leaves dropping them without asking. Code: `Leaving`.

## The status line

A row under the terminal, across the window, saying which mode you're in. The
terminal is a row shorter for it, so programs never draw under it. `[status]
enabled = false` turns it off ([CONFIG.md](CONFIG.md)). Code:
`render::StatusLine`, `render::add_status`, `App::status_line`.

```
 SHELL
 HISTORY  240 lines back  ·  3 folded
 EDITING  NORMAL  notes.md [+]  ·  d2
 EDITING  INSERT  notes.md [+]
 FORM  a prompt box is waiting for an answer
```

On the left the mode's name, on a colour of the theme's: Shell plain, History
yellow, Editing blue, Form magenta. While editing, vim's state follows in bold, in a colour of
its own: Normal blue, Insert green, Visual magenta (`VISUAL LINE` for whole lines).
Then what the mode is on:

| Mode      | Shows                                                                                                                                                                                                      |
| --------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `Shell`   | How many [commands](GLOSSARY.md#command) are [folded](GLOSSARY.md#fold), if any; when an embedded app has the keys, that it has                                                                            |
| `History` | How many lines back the view is (or `at the bottom`), and how many commands are folded                                                                                                                     |
| `Form`    | That a prompt box is waiting for an answer |
| `Editing` | The file's name, `[+]` when it has changes not written, a [conflict](GLOSSARY.md#conflict), what's typed of a command (`d2`, `:saveas pa`), and any message (`Written`, a failed write, the question above) |

## The session row

An edit session also shows vim's state, as `-- NORMAL --`, with what's typed and any
message, in a row under the [active block](GLOSSARY.md#active-block): where you're
looking. It says the same as the status line, and stays when the status line is
off. Code: `Vi::status`, `Terminal::md_session_status`.
