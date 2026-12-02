# Keys

Every key, in every mode, comes from one table: the defaults below, then
`[keyboard] bindings` in `termmd.toml`. Code: `core::keybind` (the table),
`core::vi` (what the editing actions do).

## Modes

Bindings belong to [modes](MODES.md): `Shell`, `History` and `Editing`, which is in
one of vim's states, `Normal`, `Insert` or `Visual`. What each is, how you get from one to another, and the status line that
shows which you're in are in [MODES.md](MODES.md).

## Every key, by mode

What each key does in each [mode](MODES.md), as termmd ships. Normal, Insert and
Visual are vim's states while Editing; Form is while a prompt box waits for its
answer. A blank means the key isn't bound there:

- **Shell:** it goes to the program, as in any terminal (`Ctrl+D`, `Up`, letters).
- **History:** it does nothing.
- **Normal, Visual:** it does nothing.
- **Insert:** it types.
- **Form:** it goes to the prompt box waiting for its answer, never to the program:
  `Tab` and the arrows move between the field and the buttons, `Enter` and `Space`
  press, a button's underlined letter presses it (`y`, `n`, `o` and `c` in English:
  from its [language file](FORMS.md#language)), `Escape` cancels, a drop-down list opens with `Space` or `Alt+Down` (`Up`/`Down`
  mark, `Enter` chooses, `Escape` closes it), and in a field the keys type (in a text
  of many lines `Enter` is a line break and `Ctrl+Enter` is OK) ([FORMS.md](FORMS.md#prompt-boxes-spec-20)).
  In a file or folder list (`kind=path`), `Up`/`Down` and the page keys mark a row, `Enter` opens a folder or
  chooses, typing filters (`/` opens the folder marked, `~` goes home), `Backspace` or `Left` goes up, `Ctrl+H`
  shows hidden names and `Ctrl+Enter` chooses ([FORMS.md](FORMS.md#choosing-a-file-or-folder)).

`Escape` and `Ctrl+[` in Normal first drop a count or operator begun, and only with
nothing begun stop editing. In Normal, moving up from a file's first line or down
from its last scrolls on out of it, into History. `[keyboard] bindings` change any
of this ([Binding keys](#binding-keys)); the [Defaults](#defaults) below give each
key's action name. A test keeps this table equal to the key table
(`keybind::tests::every_key_table`).

### Ctrl and Shift keys

| Keys | Shell | History | Normal | Insert | Visual | Form |
| --- | --- | --- | --- | --- | --- | --- |
| `Ctrl+Shift+C` | Copy the selection | Copy the selection | Copy the selection | Copy the selection | Yank the selection | Copy the selection |
| `Ctrl+Insert` | Copy the selection | Copy the selection | Copy the selection | Copy the selection | Yank the selection | Copy the selection |
| `Ctrl+Shift+V` | Paste | Paste | Paste | Paste | Paste | Paste into the field |
| `Shift+Insert` | Paste | Paste | Paste | Paste | Paste | Paste into the field |
| `Ctrl+Plus` | Bigger text | Bigger text | Bigger text | Bigger text | Bigger text | Bigger text |
| `Ctrl+=` | Bigger text | Bigger text | Bigger text | Bigger text | Bigger text | Bigger text |
| `Ctrl+-` | Smaller text | Smaller text | Smaller text | Smaller text | Smaller text | Smaller text |
| `Ctrl+0` | Text size back | Text size back | Text size back | Text size back | Text size back | Text size back |
| `Shift+PageUp` | Into History, a page back | Scroll a page back |  |  |  |  |
| `Shift+Home` | Into History, at the first command | Cursor to the first command |  |  |  |  |
| `Ctrl+Shift+Space` | Into History | Back to Shell |  |  |  |  |
| `Ctrl+Shift+F` | Fold / open the last command | Fold / open the command at the cursor |  |  |  |  |
| `Ctrl+Shift+A` | Fold all / open all | Fold all / open all |  |  |  |  |
| `Ctrl+Shift+E` | Edit a file in view | Edit a file in view |  |  |  |  |
| `Ctrl+Shift+Tab` | Keys to the next embedded app | Keys to the next embedded app |  |  |  |  |
| `Ctrl+Shift+X` | Close the newest fixed panel | Close the newest fixed panel |  |  |  |  |
| `Shift+End` |  | Cursor to the prompt |  |  |  |  |
| `Ctrl+Y` |  | Scroll a line back |  |  |  |  |
| `Ctrl+E` |  | Scroll a line on |  |  |  |  |
| `Ctrl+U` |  | Scroll half a page back | Half a page up |  | Half a page up |  |
| `Ctrl+D` |  | Scroll half a page on | Half a page down |  | Half a page down |  |
| `Ctrl+B` |  | Scroll a page back | Page up |  | Page up |  |
| `Ctrl+F` |  | Scroll a page on | Page down |  | Page down |  |
| `Shift+PageDown` |  | Scroll a page on |  |  |  |  |
| `Ctrl+[` |  |  | Stop editing, to Shell (nothing begun) | To Normal | To Normal |  |
| `Ctrl+Z` |  |  | Undo | Undo | Undo |  |
| `Ctrl+R` |  |  | Redo |  |  |  |
| `Ctrl+Shift+Z` |  |  | Redo | Redo | Redo |  |

### Other keys

| Keys | Shell | History | Normal | Insert | Visual | Form |
| --- | --- | --- | --- | --- | --- | --- |
| `Up` |  | Up a command | Up a line | Up a line | Up a line |  |
| `Down` |  | Down a command | Down a line | Down a line | Down a line |  |
| `PageUp` |  | Scroll a page back | Page up | Page up | Page up |  |
| `PageDown` |  | Scroll a page on | Page down | Page down | Page down |  |
| `Enter` |  | Show the command whole; edit a file in it |  | New line |  |  |
| `Escape` |  | Back to Shell | Stop editing, to Shell (nothing begun) | To Normal | To Normal |  |
| `Left` |  |  | Left | Left | Left |  |
| `Right` |  |  | Right | Right | Right |  |
| `Home` |  |  | Line's start | Line's start | Line's start |  |
| `End` |  |  | Line's end | Line's end | Line's end |  |
| `Insert` |  |  | Insert before |  |  |  |
| `Delete` |  |  | Delete a character | Delete on | Delete the selection |  |
| `Tab` |  |  |  | Tab |  |  |
| `Backspace` |  |  |  | Delete back |  |  |

### Letters

| Keys | Shell | History | Normal | Insert | Visual | Form |
| --- | --- | --- | --- | --- | --- | --- |
| `a` |  |  | Insert after |  |  |  |
| `A` |  |  | Insert at line's end |  |  |  |
| `b` |  |  | Word back |  | Word back |  |
| `B` |  |  | WORD back |  | WORD back |  |
| `c` |  |  | Change … |  | Change the selection |  |
| `C` |  |  | Change to line's end |  | Change the lines |  |
| `d` |  |  | Delete … |  | Delete the selection |  |
| `D` |  |  | Delete to line's end |  | Delete the lines |  |
| `e` |  |  | Word's end |  | Word's end |  |
| `E` |  |  | WORD's end |  | WORD's end |  |
| `G` |  | Cursor to the prompt | File's end |  | File's end |  |
| `h` |  |  | Left |  | Left |  |
| `i` |  |  | Insert before |  |  |  |
| `I` |  |  | Insert at line's start |  |  |  |
| `j` |  | Down a command | Down a line |  | Down a line |  |
| `J` |  |  | Join lines |  |  |  |
| `k` |  | Up a command | Up a line |  | Up a line |  |
| `l` |  |  | Right |  | Right |  |
| `o` |  |  | New line below |  | Other end of the selection |  |
| `O` |  |  | New line above |  |  |  |
| `p` |  |  | Put after |  | Put over the selection |  |
| `P` |  |  | Put before |  | Put over the selection |  |
| `q` |  | Back to Shell | Stop editing, to Shell |  |  |  |
| `s` |  |  | Change a character |  | Change the selection |  |
| `S` |  |  | Change the line |  | Change the lines |  |
| `u` |  |  | Undo |  |  |  |
| `v` |  |  | Visual (again: out) |  | Visual (again: out) |  |
| `V` |  |  | Visual, whole lines (again: out) |  | Visual, whole lines (again: out) |  |
| `w` |  |  | Next word |  | Next word |  |
| `W` |  |  | Next WORD |  | Next WORD |  |
| `x` |  |  | Delete a character |  | Delete the selection |  |
| `X` |  |  | Delete the character before |  |  |  |
| `y` |  |  | Yank … |  | Yank the selection |  |
| `Y` |  |  | Yank the line |  | Yank the lines |  |

### Digits and symbols

| Keys | Shell | History | Normal | Insert | Visual | Form |
| --- | --- | --- | --- | --- | --- | --- |
| `0` |  |  | Count (none begun: line's start) |  | Count (none begun: line's start) |  |
| `1` |  |  | Count |  | Count |  |
| `2` |  |  | Count |  | Count |  |
| `3` |  |  | Count |  | Count |  |
| `4` |  |  | Count |  | Count |  |
| `5` |  |  | Count |  | Count |  |
| `6` |  |  | Count |  | Count |  |
| `7` |  |  | Count |  | Count |  |
| `8` |  |  | Count |  | Count |  |
| `9` |  |  | Count |  | Count |  |
| `$` |  |  | Line's end |  | Line's end |  |
| `^` |  |  | Line's first non-blank |  | Line's first non-blank |  |
| `{` |  |  | Paragraph back |  | Paragraph back |  |
| `}` |  |  | Next paragraph |  | Next paragraph |  |

### Keys pressed in a row

| Keys | Shell | History | Normal | Insert | Visual | Form |
| --- | --- | --- | --- | --- | --- | --- |
| `g g` |  | Cursor to the first command | File's top |  | File's top |  |
| `: w Enter` |  |  | Write |  |  |  |
| `Z Z` |  |  | Write and stop |  |  |  |
| `: w q Enter` |  |  | Write and stop |  |  |  |
| `: x Enter` |  |  | Write and stop |  |  |  |
| `: s a v e a s Space` |  |  | Write as … (name, Enter) |  |  |  |
| `: q Enter` |  |  | Stop (asks if unsaved) |  |  |  |
| `Z Q` |  |  | Stop, dropping changes |  |  |  |
| `: q ! Enter` |  |  | Stop, dropping changes |  |  |  |

## Editing a file

1. `termmd --show notes.md` shows the file as a
   [linked document](GLOSSARY.md#linked-document).
2. Scroll back into it (`Shift+PageUp`, then `Ctrl+Y` or a page key, or the
   wheel): editing starts as soon as the view moves into the file. Or
   `Ctrl+Shift+E`: the document in view, otherwise the newest.
3. The session starts in Normal mode ([MODES.md](MODES.md)).
4. `:w` then `Enter` writes the file. `ZZ` writes it and stops editing.
   `:saveas page.md` then `Enter` writes a copy in the format the name gives
   (an `.html` as Markdown, say).
5. `q` stops editing, or keep moving past its first or last line and you scroll
   on out of it ([MODES.md](MODES.md)).

## Binding keys

```toml
[keyboard]
bindings = [
  # Several keys for one action.
  { key = ["n", "Down", "Ctrl+J"], mode = "Normal|Visual", action = "MoveDown" },
  # Keys pressed one after the other, separated by spaces.
  { key = "j k", mode = "Insert", action = "NormalMode" },
  { key = ": w Enter", mode = "Normal", action = "Save" },
  # Unbound: in Insert it types again, in Shell it reaches the program.
  { key = "x", mode = "Normal", action = "None" },
  # No mode: Shell and History. Alacritty's format works as it is.
  { key = "Insert", mods = "Shift", action = "Paste" },
  { key = "Return", mods = "Alt|Shift", chars = "\u001B[13;4u" },
]
```

- `key` is a name or a list of names. Each name can be one press or several
  separated by spaces, and each press can carry its modifiers: `Ctrl+Shift+E`.
- `mods` holds for every press of the binding.
- `mode` is `Shell`, `History`, `Normal`, `Insert`, `Visual`, `Editing` (all three of
  vim's states) or `All`, joined with `|`. Without it the binding is for
  `Shell|History`. `Scroll` and `Scrollback`, old names for `History`, still work.
- With `mode` and without `mods`, a capital letter means with Shift, as in vim: `G`. A capital
  from a virtual keyboard (`wtype G`), which comes without Shift, matches it too.
  Without `mode`, `C` means the C key whatever its case, as in alacritty.
- A binding replaces what those same keys did in its modes, and nothing else.
- The shortest match wins, with no timeout: binding `g` alone gives up `g g`.
- A key that begins a longer binding waits for the next. If that doesn't finish
  it, the first is dropped; in Shell and Insert modes it's sent or typed instead.

Keys: a single character, `Enter`, `Tab`, `Backspace`, `Escape`, `Space`, `Up`,
`Down`, `Left`, `Right`, `Home`, `End`, `PageUp`, `PageDown`, `Insert`, `Delete`,
`Plus`, `Minus`, `F1`–`F20`. Modifiers: `Ctrl`, `Shift`, `Alt`, `Super`. A symbol is
written as what it produces (`$`, `:`), whichever keys your layout needs for it.

## Defaults

### Everywhere

| Keys                                        | Action                                                    |
| ------------------------------------------- | --------------------------------------------------------- |
| `Ctrl+Shift+C`, `Ctrl+Insert`               | `Copy` (in Visual, the selection)                         |
| `Ctrl+Shift+V`, `Shift+Insert`              | `Paste` (in Visual, over the selection)                   |
| `Ctrl+Plus`, `Ctrl+=` / `Ctrl+-` / `Ctrl+0` | `IncreaseFontSize` / `DecreaseFontSize` / `ResetFontSize` |

### Shell and History

| Keys               | Action                                                                                                              |
| ------------------ | ------------------------------------------------------------------------------------------------------------------- |
| `Ctrl+Shift+Space` | `ToggleHistoryMode`: into [History](MODES.md#history-mode) mode, even with nothing to scroll back to, or out of it |
| `Shift+PageUp`     | `ScrollPageUp`: a page back (from Shell, into History)                                                              |
| `Shift+Home`       | `ScrollToTop`: the first command (from Shell, into History)                                                         |
| `Ctrl+Shift+F`     | `FoldCommand`: fold or open a [command](GLOSSARY.md#command): in History the one at the cursor; in Shell, the last |
| `Ctrl+Shift+A`     | `ToggleAllCommands`: fold every command; when all are folded, open them all                                        |
| `Ctrl+Shift+E`     | `EditDocument`                                                                                                      |
| `Ctrl+Shift+Tab`   | `FocusNext`                                                                                                         |
| `Ctrl+Shift+X`     | `CloseBlock`                                                                                                        |

Also available, unbound: `PasteSelection`, `ClearSelection`, `FoldAllCommands`,
`OpenAllCommands`.

### History

[History mode](MODES.md#history-mode) moves as Normal mode does, a
[command](GLOSSARY.md#command) at a time instead of a line. A key bound to nothing
does nothing.

| Keys                                                       | Action                                                                                               |
| ---------------------------------------------------------- | ---------------------------------------------------------------------------------------------------- |
| `k`, `Up` / `j`, `Down`                                    | `ScrollToPrevCommand` / `ScrollToNextCommand`: the cursor to the command before or after, put at the top; after the last, the prompt |
| `g g` / `G`, `Shift+End`                                   | `ScrollToTop` / `ScrollToBottom`: the cursor to the first command / the prompt                      |
| `Ctrl+Y` / `Ctrl+E`                                        | `ScrollLineUp` / `ScrollLineDown`: the view a line; the cursor stays                                |
| `Ctrl+U` / `Ctrl+D`                                        | `ScrollHalfPageUp` / `ScrollHalfPageDown`                                                            |
| `Ctrl+B`, `PageUp` / `Ctrl+F`, `PageDown`, `Shift+PageDown` | `ScrollPageUp` / `ScrollPageDown`                                                                    |
| `Enter`                                                    | `OpenCommand`: the command at the cursor shown whole, opened if folded; a file in it edited          |
| `q`, `Escape`                                              | `ToggleHistoryMode`: back to Shell                                                                   |

### Moving: Normal and Visual

A count before any of these repeats it. Those marked * work in Insert too.

| Keys                                        | Action                                                             |
| ------------------------------------------- | ------------------------------------------------------------------ |
| `h`, `Left`* / `l`, `Right`*                | `MoveLeft` / `MoveRight`                                           |
| `k`, `Up`* / `j`, `Down`*                   | `MoveUp` / `MoveDown`                                              |
| `w` / `b` / `e`                             | `MoveWordForward` / `MoveWordBackward` / `MoveWordEnd`             |
| `W` / `B` / `E`                             | `MoveBigWordForward` / `MoveBigWordBackward` / `MoveBigWordEnd`    |
| `0`, `Home`* / `^` / `$`, `End`*            | `MoveLineStart` / `MoveLineFirstNonBlank` / `MoveLineEnd`          |
| `g g` / `G`                                 | `MoveDocumentTop` / `MoveDocumentBottom` (with a count, that line) |
| `{` / `}`                                   | `MoveParagraphUp` / `MoveParagraphDown`                            |
| `Ctrl+B`, `PageUp`* / `Ctrl+F`, `PageDown`* | `MovePageUp` / `MovePageDown`                                      |
| `Ctrl+U` / `Ctrl+D`                         | `MoveHalfPageUp` / `MoveHalfPageDown`                              |
| `0`–`9`                                     | `Count0`–`Count9` (`0` with no count begun is the line's start)    |

### Changing vim's state

| State                  | Keys                | Action                                       |
| ---------------------- | ------------------- | -------------------------------------------- |
| Normal, Visual, Insert | `Escape`, `Ctrl+[`  | `NormalMode` (in Normal with nothing begun: `Exit`) |
| Normal, Visual         | `v` / `V`           | `VisualMode` / `VisualLineMode` (again: out) |
| Normal                 | `i`, `Insert` / `a` | `InsertBefore` / `InsertAfter`               |
| Normal                 | `I` / `A`           | `InsertLineStart` / `InsertLineEnd`          |
| Normal                 | `o` / `O`           | `OpenBelow` / `OpenAbove`                    |
| Visual                 | `o`                 | `SwapSelectionEnds`                          |

### Changing text

`d`, `c` and `y` wait for a move and act on what it covers, or on the line if pressed
twice. In Visual they act on the selection at once.

| State          | Keys                                     | Action                                                      |
| -------------- | ---------------------------------------- | ----------------------------------------------------------- |
| Normal, Visual | `d` / `c` / `y`                          | `DeleteOperator` / `ChangeOperator` / `YankOperator`        |
| Normal, Visual | `x`, `Delete`                            | `DeleteChar`                                                |
| Normal         | `X`                                      | `DeleteCharBefore`                                          |
| Normal, Visual | `D` / `C`                                | `DeleteToLineEnd` / `ChangeToLineEnd` (Visual: whole lines) |
| Normal, Visual | `s` / `S` / `Y`                          | `ChangeChar` / `ChangeLine` / `YankLine`                    |
| Normal         | `J`                                      | `JoinLines`                                                 |
| Normal, Visual | `p` / `P`                                | `PutAfter` / `PutBefore` (Visual: over the selection)       |
| Normal         | `u`, `Ctrl+Z` / `Ctrl+R`, `Ctrl+Shift+Z` | `Undo` / `Redo`                                             |
| Visual, Insert | `Ctrl+Z` / `Ctrl+Shift+Z`                | `Undo` / `Redo`                                             |

Yanking also copies to the clipboard. Deleting doesn't, so it can't overwrite what
you copied elsewhere. Everything from entering Insert mode to leaving it undoes as one.

### Typing: Insert

| Keys                   | Action                        |
| ---------------------- | ----------------------------- |
| `Enter` / `Tab`        | `NewLine` / `InsertTab`       |
| `Backspace` / `Delete` | `Backspace` / `DeleteForward` |

### Writing and leaving: Normal

These are keys in a row, shown on the status line and the session row as you type them, not a command line.

| Keys                              | Action                                      |
| --------------------------------- | ------------------------------------------- |
| `: w Enter`                       | `Save`                                      |
| `Z Z`, `: w q Enter`, `: x Enter` | `SaveAndLeave`                              |
| `: q Enter`                       | `Leave` (refuses if anything isn't written) |
| `Z Q`, `: q ! Enter`              | `LeaveDiscarding`                           |
| `q`; `Escape` with nothing begun  | `Exit`: back to the live view (asks first if anything isn't written) |
| `: s a v e a s Space`             | `SaveAs`: then the name, and `Enter`        |

`SaveAs` asks for a file name on the status line: keys type it, `Backspace`
deletes, `Escape` drops it, `Enter` writes. The name's extension says the
format, `.md` or `.html`; relative to the document's folder; none means its
own name in the other format. It never writes over a file, and editing goes
on in the document's own file. See [HTML.md](HTML.md).

## Not there yet

`/` search, `f` and `t`, `r`, `.`, text objects (`diw`), Visual block (`Ctrl+V`), named
registers, macros, marks, and `:` commands other than those above (`:saveas`
takes a name, but nothing else does).
