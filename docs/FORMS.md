# termmd — The Forms Library

GUI-like controls drawn by termmd (statement S8 in
[SERVER_APPS.md](SERVER_APPS.md)): buttons, check boxes, fields and the like, for
local programs and for remote ones. Started 2026-11-23. **Prompt boxes** and
**forms** (below) are built (PLAN.md M21): a form is checked by termmd as it's filled
and returns every value at once (Q34, first part); the program checking a form it's
sent, and values sent as they change, are still to come.

## What is wanted

- **Its own document** (this one), not part of HTML: HTML in termmd covers only
  what its Markdown renders ([HTML.md](HTML.md)).
- **Light on traffic** (S3): a program describes its controls once, and only
  changed values travel after that.
- **Works locally and over ssh**, in-band, as the rest of the extended terminal does
  (D3): the controls are an escape sequence in the program's output, and changes come
  back as input.
- DESIGN.md's item 7 had it from the start: a forms library built into the
  terminal, so that a console app, local or on a server, gets a GUI without
  drawing one.
 Specifications
# Specifications
1.0 Supports basic types 

1.1 BOOL  
1.2 ENUM  
1.3 FLOAT32  
1.4 FLOAT64  
1.5 STRING    
2.0 SIMPLE PROMPT BOXES.  
There shall be easily available simple prompt boxes that can be used for inline use.  
2.1. YesNoCancel  
2.2 OK Cancel  
2.3 Message  
2.4 Info  
2.5 Error  
2.6 GetX, Where X is a base class.  
3.0 Modal Forms.  
Model Forms are forms where the user must respond before control  is returned to the calling process.  
4.0 Styling.  
The aim is to provide a more polished look than older forms librarys. It should support rendering using and suitable library that termmd takes advantage of. For the moment we will use the 2d+1 library.  
4.1. Typical simple styling will be used and be sourced from the config file.  
4.2. Current Required features are:  
4.2.1 Frame  
4.2.2 Border  
4.2.3 Background (including alpha channel)
4.2.4 Radio Buttons  
4.2.5 Drop Down List
4.3 Positioning.  
Postioning should use the same positioning logic as the postioning of things in termmd.



## Decided (2026-11-28)

- **termmd draws the controls** (Q29) from a description the program sends once;
  after that only changed values travel (S3). Drawn with view2dplus, the 2D library
  termmd already draws SVG with (spec 4.0).
- **In-band, as 3D scenes are** (D3): requests are `OSC 7701 ; form ; VERB ; ...` in
  the program's output; answers come back as `OSC 7701 ; form ; ...` on its input,
  and only when a request asks (Q30). Nothing a request carries is echoed back but
  names and values, so output `cat`ed from a file can't make the terminal type a
  command.
- **One request per control** for forms (`form ; add`), not one block of text.
- **A FORM mode**: while a form or a prompt box has the keyboard, the status line
  says `FORM`, and its keys are its own ([MODES.md](MODES.md), [KEYS.md](KEYS.md)).
  Bindings for `All` modes (copy, paste, the text's size) work there too.
- **`termmd --ask`** gives scripts the prompt boxes; a std-only crate,
  `termmd-forms`, gives programs the requests and answers.
- **Placed by the same logic as everything else** (spec 4.3, Q31): `place::Spec`'s
  keys. A prompt box is a popup over the terminal (2026-11-28), not placed in the
  text: gone once answered.
- **Styled from the settings file** (spec 4.1), its colours the theme's (Q32).
- **Buttons and options are IDs, their texts from language files** (2026-11-28):
  a button's or an `enum` option's text is never written in the request, but looked
  up by its ID (`YNC_YES`) in the language termmd uses. Every ID needs a text; one
  without is an error, never shown as the ID ([Language](#language)).

## Encoding

A request is `ESC ] 7701 ; form ; VERB` and then fields, each `key=value`, split on
`;`. A value is UTF-8 with `%`, `;` and control characters written `%XX` (so
`text=Save changes%3B or not?`); spaces are written as they are. Names (`tag`,
`id`, `ctl`) are letters, digits, `-` and `_`, up to 32. Answers are written the
same way. A request termmd can't read is ignored as any bad sequence is (its tag
answers `error`, below).

## Types (spec 1.0)

| `type`   | Holds                        | Written as                          | Shown as                                     |
| -------- | ---------------------------- | ----------------------------------- | -------------------------------------------- |
| `bool`   | yes or no                    | `1`, `0`                            | A check box                                  |
| `enum`   | one of `options=A,B,C`, IDs  | the option's ID                     | Its options' [texts](#language): radio buttons, or `view=list` a drop-down list |
| `f32`    | a 32-bit float               | decimal, as Rust's `f32` reads      | A number field; `min=`, `max=` bound it      |
| `f64`    | a 64-bit float               | decimal, as Rust's `f64` reads      | The same                                     |
| `string` | text, one line               | the text (encoded as above)         | A text field, the box growing to show what's in it while the window has room; past that it scrolls sideways to keep the cursor in view |
| `text`   | text of many lines           | the text, lines split by `%0A`      | A text field `lines=N` lines tall (1–20, default 5), long lines wrapped; up to 32 KiB |

## Prompt boxes (spec 2.0)

A box with a message and buttons, a popup over the middle of the terminal (a little
above the centre), that has the keyboard until it's answered (it's modal, spec 3.0), for a question a program or script needs
answered before it goes on.

```
ESC ] 7701 ; form ; ask ; tag=TAG ; kind=KIND ; text=TEXT [; title=TITLE]
             [; type=TYPE ; value=DEFAULT ; options=ID,ID ; min=N ; max=N] ST
```

| `kind`        | Buttons, by ID                         | Spec |
| ------------- | -------------------------------------- | ---- |
| `yesnocancel` | `YNC_YES`, `YNC_NO`, `YNC_CANCEL`      | 2.1  |
| `okcancel`    | `OKC_OK`, `OKC_CANCEL`                 | 2.2  |
| `message`     | `MSG_OK`                               | 2.3  |
| `info`        | `MSG_OK`, marked as information        | 2.4  |
| `error`       | `MSG_OK`, marked as an error           | 2.5  |
| `get`         | OK and Cancel, each type's own (below), and a field for `type` (default `string`) | 2.6 |
| `path`        | `GETPATH_OK`, `GETPATH_CANCEL`: a file or folder chosen ([below](#choosing-a-file-or-folder)) | 2.6 |

`get` is the GetX series (spec 2.6), one for each type, each with buttons of its own,
so an answer says which it was:

| GetX        | `type`   | Buttons                              | Value                    |
| ----------- | -------- | ------------------------------------ | ------------------------ |
| GetBool     | `bool`   | `GETBOOL_OK`, `GETBOOL_CANCEL`       | `1` or `0`               |
| GetEnum     | `enum`   | `GETENUM_OK`, `GETENUM_CANCEL`       | the chosen option's ID   |
| GetF32      | `f32`    | `GETF32_OK`, `GETF32_CANCEL`         | a number                 |
| GetF64      | `f64`    | `GETF64_OK`, `GETF64_CANCEL`         | a number                 |
| GetString   | `string` | `GETSTRING_OK`, `GETSTRING_CANCEL`   | the text                 |
| GetText     | `text`   | `GETTEXT_OK`, `GETTEXT_CANCEL`       | the text, of many lines  |

An `enum`'s `options` and its `value` are IDs (letters, digits, `-` and `_`); a
`bool`'s two states are shown as `BOOL_NO` and `BOOL_YES`.

The answer, on the program's input:

```
ESC ] 7701 ; form ; answer ; tag=TAG ; button=BUTTON [; value=VALUE] ST
ESC ] 7701 ; form ; error ; tag=TAG ; code=CODE ST
```

- `button` is the pressed button's ID; `value` comes with a GetX's OK (`GETF64_OK`;
  an `enum`'s is the option's ID).
- `code` is `bad-value` (a field or value that can't be read, an option that isn't
  an ID), `busy` (another box is waiting for its answer), `limit` (text too long),
  `no-text` (an ID with no text in any [language](#language)) or `unsupported`
  (termmd has no font to draw it with).
- **Keys** (FORM mode): `Tab` and `Shift+Tab` (or `Left`/`Right`) between the
  buttons and the field, `Enter` presses the button with the focus (from the field,
  `OK`), `Space` too on a button or check box, a button's letter (the one its text
  marks with `&`, underlined: `y`, `n`, `o`, `c` in English) presses it when the
  field doesn't have the focus, `Escape` is Cancel (`OK` when
  that's the only button). In a field, the keys type and edit as in a one-line text
  box; an `f32` or `f64` field takes only what reads as a number in range, `OK`
  waiting until it does (in a `text` field `Enter` is a line break, `Up`/`Down`
  go between its lines, `Home`/`End` to a line's ends, and `Ctrl+Enter` is `OK`),
  and a line under a number says what's wrong (`VAL_NUMBER`
  "Not a number", `VAL_RANGE` "Out of range: 0 to 10", or `VAL_MIN`/`VAL_MAX` with
  one bound: `{min}` and `{max}` in the text are the bounds); `bool` toggles with `Space`, `enum` moves with `Up`/`Down`.
- **The mouse**: a click on a button presses it; on the field, focuses it.
- **Once answered** the popup is gone, leaving nothing in the output or the history,
  and the keyboard goes back to where it was. The text under it never moves: the
  program's output carries on beneath it while it's up. It's opaque, over
  everything of the terminal's (Markdown blocks and the cursor too), and drawn again
  for a narrower window, as it changes, and when the theme does.
- **Only one at a time** waits for an answer; another answers `busy`.
- A terminal without forms doesn't answer: a program waits a short time and falls
  back to asking in text. `OSC 7701 ; form ; ?` answers `ESC ] 7701 ; form ; ok ;
  v=0 ST` when forms are there.

## Choosing a file or folder

GetPath: a box with a list of a folder's entries, to choose a file or a folder.
termmd draws it, but **the program lists the folders**: termmd asks for each one it
shows and the program answers, so a program on a server (over ssh) shows the
server's files, never the machine termmd runs on.

```
ESC ] 7701 ; form ; ask ; tag=TAG ; kind=path ; dir=DIR ; text=TEXT
             [; pick=file|dir|any] [; home=DIR] [; title=TITLE] ST
```

- `dir` is where it starts, a path from `/` (required). `pick` is what may be
  chosen: `file` (the default), `dir` (a folder) or `any`. `home` is where `~`
  goes.
- termmd asks for a folder on the program's input, at once for `dir` and again
  each time the box goes to another:

  ```
  ESC ] 7701 ; form ; list ; tag=TAG ; dir=DIR ST
  ```

- The program answers in its output with the folder's entries, `d=` for a folder
  (a link to one too) and `f=` for anything else, names `%XX`-encoded as values
  are; a big folder in several requests, the later ones `more=1`; or what's
  wrong, `error=TEXT` (shown in the list). termmd sorts them, folders first. A
  listing for a folder the box isn't showing any more is passed over:

  ```
  ESC ] 7701 ; form ; entries ; tag=TAG ; dir=DIR [; more=1] ; d=NAME ; f=NAME ... ST
  ESC ] 7701 ; form ; entries ; tag=TAG ; dir=DIR ; error=TEXT ST
  ```

- The answer: `button=GETPATH_OK ; value=PATH` (the whole path) or
  `button=GETPATH_CANCEL`.
- **Shown**: the folder (`~` for `home`), a filter field, 12 rows (with `pick=dir`
  or `any` first **This folder**, then **Up a folder**, then the entries, a folder
  with its icon and a `/`), a line saying how many names starting with `.` are
  hidden, and Choose and Cancel. Its texts are `PATH_*` in the language files.
- **Keys**: `Up`/`Down`, `PageUp`/`PageDown`, `Home`/`End` mark a row; `Enter`
  opens a folder (or Up a folder) and chooses a file, or This folder; `Right` opens
  a folder too; `Backspace` (with nothing typed) and `Left` go up; typing filters
  the list by part of a name (This folder and Up a folder are left out while it
  does), `Escape` clearing it and, with nothing typed, cancelling; `/` after part
  of a name opens the folder marked; `/…` or `~/…` typed at the start, or pasted,
  goes there (the last part, if it doesn't end in `/`, as the filter); `Ctrl+H`
  shows hidden names; `Ctrl+Enter` and Choose choose the row marked if it can be
  chosen, else (picking folders) the folder shown; `Tab` goes to the buttons.
- **The mouse**: a click marks a row; a click on the row marked opens or chooses it.
- Limits: 20000 entries, names up to 1024 bytes and without `/`.

`termmd --ask get_path TEXT [--pick file|dir|any] [--dir DIR]` lists the folders
from where it runs (`DIR` from here by default) and prints `GETPATH_OK PATH`. A
program uses `termmd-forms`:

```rust
use termmd_forms::{Ask, Event, Pick, entries_requests, list_dir};
let ask = Ask::get_path("pin", "Pin a file", Pick::Any, "/home/me").home("/home/me");
// write ask.request(), then read the input until the answer:
// match Event::find(&input, "pin") {
//     Some((Event::List(dir), n)) => write entries_requests("pin", &dir, list_dir(&dir).as_deref().map_err(String::as_str)),
//     Some((Event::Answer(a), n)) => a.ok_value() is the path (None after Cancel),
//     None => read more,
// }
```

Without termmd's box (another terminal, or an older termmd that answers `error`),
a program can draw the same list itself: `termmd_forms::picker::Picker` keeps its
state, reads folders with `list_dir`, takes keys as `PickKey` and gives the box as
lines of text (`Picker::lines`); raw mode, reading keys and drawing are the
program's. `Tab` chooses there, since most terminals send `Ctrl+Enter` as `Enter`.

Code: `core::forms::path` (`Browse`), `term::forms` (`list`, `entries`),
`forms/src/picker.rs`.

## Language

The texts boxes show are looked up by ID, in the language termmd uses: buttons
(`YNC_YES`), a `bool`'s states (`BOOL_YES`) and an `enum`'s options (a program's
own IDs). An ID with no text is an error (`no-text`), never shown as the ID.

- **termmd's own** are built in: [`dist/lang/en.toml`](../dist/lang/en.toml) has
  every one, `ID = "text"`. `&` marks the letter that presses a button (`&&` is a
  `&`): `YNC_YES = "&Ja"` in German, and `j` presses it.
- **The user's**: `lang/<language>.toml` beside termmd.toml (`~/.config/termmd/lang/de.toml`),
  over termmd's, read again when they change.
- **Which language**: `[forms] language` in termmd.toml, else the locale's
  (`$LC_ALL`, `$LC_MESSAGES`, `$LANG`: `de_AT.UTF-8` is `de-AT`). A text is looked for
  in the language (`de-AT`), then without its region (`de`), then in English; in
  each, the user's file, then termmd's, then programs'.
- **A program's own** are sent in-band, before the boxes that use them, since a
  program on a server can't write the user's files:

  ```
  ESC ] 7701 ; form ; text ; lang=LANG ; ID=TEXT [; ID=TEXT ...] ST
  ```

  `lang` defaults to `en`; a program may send several languages, and termmd keeps
  the ones it looks in. No answer; what's wrong (a bad ID, a text over 256 bytes,
  more than 1024 texts) is logged. They last until a reset, and can't change
  termmd's own IDs.

Code: `core::forms::lang` (`Texts`, `Label`), `app/src/config.rs` (the files).

### `termmd --ask`

```
termmd --ask yesno "Delete the old logs?" --title Logs   # prints YNC_YES; exit 0 yes, 1 no, 2 cancel
termmd --ask okcancel "Overwrite notes.md?"
termmd --ask message|info|error "Backup finished"
termmd --ask get_f64 "Speed" --min 0 --max 10 --value 2.5   # prints GETF64_OK 2.5
termmd --ask get_f32 "Scale" --value 1
termmd --ask get_enum "Colour" --options COL_RED,COL_GREEN --lang-file colours.toml
termmd --ask get_bool "Run it again tomorrow?"               # prints GETBOOL_OK 1, or GETBOOL_OK 0
termmd --ask get_string "Name" --value draft
termmd --ask get_text "Notes" --lines 8                      # GETTEXT_OK line%0Aanother
```

`--lang-file` gives texts for the options' IDs: `ID = "text"` lines in English,
then a `[de]`, `[pt-BR]`... section for each other language, all sent with
`form ; text` before the box:

```toml
COL_RED = "Red"
COL_GREEN = "Green"

[de]
COL_RED = "Rot"
COL_GREEN = "Grün"
```

It writes the request to its terminal, reads the answer in raw mode, and prints
one line on stdout: the pressed button's ID, and with a GetX's OK a space and the value
(an `enum`'s option ID), `%XX`-encoded as the protocol writes values, spaces too, so
the value is one word (`GETSTRING_OK Sky%20blue`). In a shell:

```sh
read -r button value < <(termmd --ask get_string "Name")
value=$(printf '%b' "${value//%/\\x}")    # %XX decoded
```

It exits 0 for Yes or OK, 1 for
No, 2 for Cancel, 3 if the terminal didn't answer (not termmd, or too old), 4 if it
turned the box down (or the `--lang-file` can't be read). It
asks with `form ; ?` first, waiting a second for the answer. It runs anywhere termmd
is installed, so over ssh too, on the server. An option, not a word of its own
(`termmd ask`): termmd takes its first plain word as the program to run
(`termmd vim`). Code: `app/src/ask.rs`, `termmd_linux::tty::RawTty`.

### The `termmd-forms` crate

For programs: `Ask` makes a request (`Ask::request`), `Answer::find` finds its
answer among the program's input, `is_ok` reads the answer to `QUERY`, and
`encode`/`decode` write and read values. The GetX series: `Ask::get_bool`,
`get_enum`, `get_f32`, `get_f64`, `get_string` (with `title`, `value`, `range`), and
the answer read as its type with `Answer::bool`, `f32`, `f64` (`ok_value` for any;
`None` after Cancel). `ids` has the standard buttons' IDs and
`meaning` what one means (Yes, No, OK, Cancel); `texts_request` sends a program's
texts, and `read_lang_file` reads them from a file as `--lang-file` takes it. Std only: putting the terminal in raw mode
and waiting are the program's.

### In termmd

`core::forms` reads a request (`Prompt::parse`, its texts looked up in
`forms::Texts`), keeps the box's state as keys
change it (`Prompt::key`, `paste`, `press`) and writes its answer (`Prompt::reply`);
`forms::draw` draws it with view2dplus, a size of whole cells, and says where its
buttons and field are for a click (`Shape::hit`). The terminal keeps it as the
popup (`term::forms`, `Terminal::form_popup`), draws it again as it changes, when
the theme does and when the window narrows, answers on the program's input, and
drops it once answered. A frame has it as an image on a layer of its own over
everything else (`render::ImageLayer::Popup`). The font is the one SVG text
is drawn with (the proportional one), so without it a box answers `unsupported`.

## Forms

Several controls in one box, each with a label, described a request at a time
(one request per control) and then shown, as a popup like a prompt box:

```
ESC ] 7701 ; form ; open ; tag=TAG [; title=T] [; text=T] ST
ESC ] 7701 ; form ; add  ; tag=TAG ; ctl=NAME ; type=TYPE ; label=ID | label-text=TEXT
             [; value=V ; options=ID,ID ; min=N ; max=N] ST
ESC ] 7701 ; form ; show ; tag=TAG ST
```

- `open` starts describing a form (again, if it was begun); `add` adds a control,
  up to 32; `show` puts it up. Up to 4 forms may be being described at once.
- A control's `ctl` is the name its value goes by (letters, digits, `-` and `_`).
  Its label is an ID looked up in the [language files](#language) (`label=`) or the
  text itself (`label-text=`). `type` and the rest are as a `get` box's.
- An `enum` is a **drop-down list**: `Space`, `Alt+Down` or a click opens it,
  `Up`/`Down` mark an option, `Enter`, `Space` or a click chooses it, `Escape`
  closes the list as it was. Closed, `Up`/`Down` change the choice.
- **Keys** otherwise as a prompt box's; `Tab` and `Shift+Tab` go from control to
  control and the buttons, and `Up`/`Down` too (`Ctrl+Up`/`Down` from a list or a
  `text` field, where they move through it).
- **Checked as it's filled** (Q34, way 1): each number says what's wrong under it;
  `FORM_OK` waits until every control reads.
- **The answer**, every value at once with `FORM_OK`, none with `FORM_CANCEL`:

  ```
  ESC ] 7701 ; form ; answer ; tag=TAG ; button=FORM_OK ; v.NAME=VALUE ; ... ST
  ```

- What can't be (an unknown tag, a name used twice, an option with no text) is
  answered `error` by its tag, as for a prompt box.

A program builds one with `termmd-forms`:

```rust
use termmd_forms::{Answer, Control, Form};
let form = Form::new("box")
    .title("Box")
    .control(Control::f64("length").label_text("Length (mm)").value(100).range(0.1, 1000.0))
    .control(Control::f64("width").label_text("Width (mm)").value(50).range(0.1, 1000.0))
    .control(Control::f64("height").label_text("Height (mm)").value(20).range(0.1, 1000.0))
    .control(Control::choice("edge", &["EDGE_NONE", "EDGE_BEVEL", "EDGE_FILLET"]).label("BOX_EDGE"));
// texts_request("en", [("BOX_EDGE", "Edge"), ("EDGE_NONE", "None"), ...]), then form.requests()
// ... and from the input:
let (answer, _) = Answer::find(input, "box").unwrap();
answer.f64_of("length"); answer.value_of("edge"); // None after Cancel
```

### `termmd --form FILE`

A script describes the form in a TOML file:

```toml
title = "Box"

[[control]]
name = "length"
type = "f64"
label = "Length (mm)"          # or label-id = "BOX_LENGTH"
value = 100
min = 0.1
max = 1000

[[control]]
name = "notes"
type = "text"                  # many lines
label = "Notes"
lines = 6

[[control]]
name = "edge"
type = "enum"
label = "Edge"
options = ["EDGE_NONE", "EDGE_BEVEL", "EDGE_FILLET"]
value = "EDGE_NONE"

[texts]                        # the IDs' texts in English
EDGE_NONE = "None"
EDGE_BEVEL = "Bevel"
EDGE_FILLET = "Fillet"

[texts.de]                     # and other languages
EDGE_NONE = "Keine"
```

It prints the button's ID, then with OK a line for each control, its name and
value, the value encoded as `--ask`'s (spaces as `%20`), and exits as `--ask` does:

```
FORM_OK
length 100
edge EDGE_FILLET
```

Still to come: `set` (the program changing a value), `close`, the program checking
a form it's sent (`form ; invalid`), values sent as they change (`events=change`),
radio buttons, and a form taller than the window scrolling.

## Questions

- **Q34 (part answered 2026-11-28) How a form is filled, changed, checked and
  returned, and where that happens.** Built: way 1, every value returned at once
  when OK is pressed; way 3's second half, the program checking, is next. Three ways:
  1. **In termmd**: the request declares each control's rules (`min`, `max`,
     `required`, a pattern) and termmd checks them; the program gets the values once,
     when a button is pressed. The least traffic, works on a slow link, but the rules
     are only what the protocol can say.
  2. **In the program**: every change is sent (`events=change`), and the program
     checks it and answers with `set` or a message on the control. Any rule at all,
     but a round trip per change, which is slow over a slow link.
  3. **Both**: termmd checks the declared rules as you type; the program checks the
     whole form when it's sent and can send it back with messages on controls
     (`form ; invalid ; ctl=C ; text=T`), the form staying open until it accepts.
  Also open with it: whether values are sent all together or only those changed,
  and whether a form can be filled again after it's sent.
- **Q28** Which controls: answered for now by the types above, buttons, radio
  buttons and drop-down lists; tables and tabs later.
- **Q33** Can a control drive a 3D scene directly: a slider bound to a primitive's
  `length`, sending only the new value? (SERVER_APPS.md Q70: spaces talking to
  each other.) Waits for forms.
