//! `termmd-forms`: the program's side of termmd's Forms Library
//! (docs/FORMS.md). It makes the requests a program writes to its terminal
//! and reads the answers termmd writes back on its input. Std only; reading
//! the terminal (raw mode, a timeout) is the program's.
//!
//! ```
//! use termmd_forms::{Ask, Kind, Answer};
//! let request = Ask::new("q1", Kind::YesNoCancel, "Delete the old logs?").request();
//! assert!(request.starts_with("\x1b]7701;form;ask;tag=q1;kind=yesnocancel;"));
//! let input = b"\x1b]7701;form;answer;tag=q1;button=YNC_YES\x1b\\";
//! let (answer, _) = Answer::find(input, "q1").unwrap();
//! assert_eq!(answer, Answer::Pressed { button: termmd_forms::ids::YNC_YES.into(), value: None, values: vec![] });
//! ```
//!
//! Buttons and an `enum`'s options are IDs, their texts looked up in the
//! language termmd uses (FORMS.md "Language"). A program sends texts for its
//! own IDs first, [`texts_request`], perhaps read from a file, [`read_lang_file`].
//!
//! A form is described a control at a time and answered with every value:
//!
//! ```
//! use termmd_forms::{Answer, Control, Form};
//! let form = Form::new("box")
//!     .title("Box")
//!     .control(Control::f64("length").label_text("Length (mm)").value(100).range(0.1, 1000.0))
//!     .control(Control::choice("edge", &["EDGE_NONE", "EDGE_BEVEL", "EDGE_FILLET"]).label("BOX_EDGE"));
//! assert!(form.requests().ends_with("\x1b]7701;form;show;tag=box\x1b\\"));
//! let input = b"\x1b]7701;form;answer;tag=box;button=FORM_OK;v.length=120;v.edge=EDGE_FILLET\x1b\\";
//! let (answer, _) = Answer::find(input, "box").unwrap();
//! assert_eq!((answer.f64_of("length"), answer.value_of("edge")), (Some(120.0), Some("EDGE_FILLET")));
//! ```

pub mod picker;

/// The IDs of the standard boxes' buttons: what an answer's `button` is.
pub mod ids {
    pub const YNC_YES: &str = "YNC_YES";
    pub const YNC_NO: &str = "YNC_NO";
    pub const YNC_CANCEL: &str = "YNC_CANCEL";
    pub const OKC_OK: &str = "OKC_OK";
    pub const OKC_CANCEL: &str = "OKC_CANCEL";
    /// `message`, `info` and `error`.
    pub const MSG_OK: &str = "MSG_OK";
    /// GetX (spec 2.6): each type's own.
    pub const GETBOOL_OK: &str = "GETBOOL_OK";
    pub const GETBOOL_CANCEL: &str = "GETBOOL_CANCEL";
    pub const GETENUM_OK: &str = "GETENUM_OK";
    pub const GETENUM_CANCEL: &str = "GETENUM_CANCEL";
    pub const GETF32_OK: &str = "GETF32_OK";
    pub const GETF32_CANCEL: &str = "GETF32_CANCEL";
    pub const GETF64_OK: &str = "GETF64_OK";
    pub const GETF64_CANCEL: &str = "GETF64_CANCEL";
    pub const GETSTRING_OK: &str = "GETSTRING_OK";
    pub const GETSTRING_CANCEL: &str = "GETSTRING_CANCEL";
    pub const GETTEXT_OK: &str = "GETTEXT_OK";
    pub const GETTEXT_CANCEL: &str = "GETTEXT_CANCEL";
    /// A form's.
    pub const FORM_OK: &str = "FORM_OK";
    pub const FORM_CANCEL: &str = "FORM_CANCEL";
    /// A file or folder chosen ([`super::Ask::get_path`]).
    pub const GETPATH_OK: &str = "GETPATH_OK";
    pub const GETPATH_CANCEL: &str = "GETPATH_CANCEL";
}

/// What a button means, whichever box it's on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Meaning {
    Yes,
    No,
    Ok,
    Cancel,
}

/// The meaning of a standard button's ID.
pub fn meaning(button: &str) -> Option<Meaning> {
    use ids::*;
    Some(match button {
        YNC_YES => Meaning::Yes,
        YNC_NO => Meaning::No,
        OKC_OK | MSG_OK | GETBOOL_OK | GETENUM_OK | GETF32_OK | GETF64_OK | GETSTRING_OK => Meaning::Ok,
        YNC_CANCEL | OKC_CANCEL | GETBOOL_CANCEL | GETENUM_CANCEL | GETF32_CANCEL | GETF64_CANCEL
        | GETSTRING_CANCEL => Meaning::Cancel,
        FORM_OK | GETTEXT_OK | GETPATH_OK => Meaning::Ok,
        FORM_CANCEL | GETTEXT_CANCEL | GETPATH_CANCEL => Meaning::Cancel,
        _ => return None,
    })
}

/// The query whose answer says termmd draws forms: [`is_ok`] reads it.
pub const QUERY: &str = "\x1b]7701;form;?\x1b\\";

/// Which prompt box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    YesNoCancel,
    OkCancel,
    Message,
    Info,
    Error,
    /// A value of a type: the GetX series, [`Ask::get_f64`] and the rest.
    Get,
    /// A file or folder chosen: [`Ask::get_path`].
    Path,
}

/// What a path box lets be chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    File,
    Dir,
    /// A file or a folder.
    Any,
}

impl Pick {
    pub fn name(self) -> &'static str {
        match self {
            Pick::File => "file",
            Pick::Dir => "dir",
            Pick::Any => "any",
        }
    }

    pub fn parse(s: &str) -> Option<Pick> {
        Some(match s {
            "file" => Pick::File,
            "dir" | "folder" => Pick::Dir,
            "any" => Pick::Any,
            _ => return None,
        })
    }
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::YesNoCancel => "yesnocancel",
            Kind::OkCancel => "okcancel",
            Kind::Message => "message",
            Kind::Info => "info",
            Kind::Error => "error",
            Kind::Get => "get",
            Kind::Path => "path",
        }
    }

    /// From its name; `yesno` is `yesnocancel`.
    pub fn parse(s: &str) -> Option<Kind> {
        Some(match s {
            "yesnocancel" | "yesno" => Kind::YesNoCancel,
            "okcancel" => Kind::OkCancel,
            "message" => Kind::Message,
            "info" => Kind::Info,
            "error" => Kind::Error,
            "get" => Kind::Get,
            "path" => Kind::Path,
            _ => return None,
        })
    }
}

/// A prompt box to ask for.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Ask {
    pub tag: String,
    pub kind: Option<Kind>,
    pub text: String,
    pub title: Option<String>,
    /// For `get`: `bool`, `enum`, `f32`, `f64` or `string`.
    pub ty: Option<String>,
    pub value: Option<String>,
    /// An `enum`'s options: IDs, with texts termmd has (see [`texts_request`]).
    pub options: Vec<String>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    /// How many lines a `text` field shows (1 to 20; termmd's default 5).
    pub lines: Option<usize>,
    /// A path box's: what may be chosen, the folder it starts in, and what
    /// `~` goes to (paths from `/`).
    pub pick: Option<Pick>,
    pub dir: Option<String>,
    pub home: Option<String>,
}

impl Ask {
    pub fn new(tag: &str, kind: Kind, text: &str) -> Ask {
        Ask { tag: tag.into(), kind: Some(kind), text: text.into(), ..Ask::default() }
    }

    fn get(tag: &str, ty: &str, text: &str) -> Ask {
        Ask { ty: Some(ty.into()), ..Ask::new(tag, Kind::Get, text) }
    }

    /// GetBool: a check box; answered `GETBOOL_OK` or `GETBOOL_CANCEL`, read
    /// with [`Answer::bool`].
    pub fn get_bool(tag: &str, text: &str) -> Ask {
        Ask::get(tag, "bool", text)
    }

    /// GetEnum: one of `options`, IDs with texts termmd has ([`texts_request`]);
    /// answered `GETENUM_OK` with the option's ID, or `GETENUM_CANCEL`.
    pub fn get_enum(tag: &str, text: &str, options: &[&str]) -> Ask {
        Ask { options: options.iter().map(|o| o.to_string()).collect(), ..Ask::get(tag, "enum", text) }
    }

    /// GetF32: a number field; `GETF32_OK` or `GETF32_CANCEL`, read with [`Answer::f32`].
    pub fn get_f32(tag: &str, text: &str) -> Ask {
        Ask::get(tag, "f32", text)
    }

    /// GetF64: a number field; `GETF64_OK` or `GETF64_CANCEL`, read with [`Answer::f64`].
    pub fn get_f64(tag: &str, text: &str) -> Ask {
        Ask::get(tag, "f64", text)
    }

    /// GetString: a one-line text field; `GETSTRING_OK` or `GETSTRING_CANCEL`.
    pub fn get_string(tag: &str, text: &str) -> Ask {
        Ask::get(tag, "string", text)
    }

    /// GetText: a text field of many lines (Enter a line break, Ctrl+Enter
    /// OK); `GETTEXT_OK` or `GETTEXT_CANCEL`, the value's lines split by `\n`.
    pub fn get_text(tag: &str, text: &str) -> Ask {
        Ask::get(tag, "text", text)
    }

    /// GetPath: a file or folder chosen, starting in `dir` (a path from
    /// `/`). termmd asks for each folder it shows: answer each [`Event::List`]
    /// with [`entries_requests`] (perhaps of [`list_dir`]). Answered
    /// `GETPATH_OK` with the path, or `GETPATH_CANCEL`.
    pub fn get_path(tag: &str, text: &str, pick: Pick, dir: &str) -> Ask {
        Ask { pick: Some(pick), dir: Some(dir.into()), ..Ask::new(tag, Kind::Path, text) }
    }

    /// What `~` goes to in a path box (`$HOME`, say).
    pub fn home(self, home: &str) -> Ask {
        Ask { home: Some(home.into()), ..self }
    }

    /// How many lines a `text` field shows.
    pub fn lines(self, lines: usize) -> Ask {
        Ask { lines: Some(lines), ..self }
    }

    /// With a title over the text.
    pub fn title(self, title: &str) -> Ask {
        Ask { title: Some(title.into()), ..self }
    }

    /// With a value to start from (an option's ID, `1` or `0` for a bool).
    pub fn value(self, value: &str) -> Ask {
        Ask { value: Some(value.into()), ..self }
    }

    /// A number's bounds.
    pub fn range(self, min: Option<f64>, max: Option<f64>) -> Ask {
        Ask { min, max, ..self }
    }

    /// The request, as written to the terminal.
    pub fn request(&self) -> String {
        let mut out = format!(
            "\x1b]7701;form;ask;tag={};kind={};text={}",
            self.tag,
            self.kind.unwrap_or(Kind::Message).name(),
            encode(&self.text)
        );
        let mut field = |k: &str, v: &str| out.push_str(&format!(";{k}={v}"));
        if let Some(t) = &self.title {
            field("title", &encode(t));
        }
        if let Some(t) = &self.ty {
            field("type", &encode(t));
        }
        if let Some(v) = &self.value {
            field("value", &encode(v));
        }
        if !self.options.is_empty() {
            field("options", &self.options.join(","));
        }
        if let Some(m) = self.min {
            field("min", &m.to_string());
        }
        if let Some(m) = self.max {
            field("max", &m.to_string());
        }
        if let Some(n) = self.lines {
            field("lines", &n.to_string());
        }
        if let Some(p) = self.pick {
            field("pick", p.name());
        }
        if let Some(d) = &self.dir {
            field("dir", &encode(d));
        }
        if let Some(h) = &self.home {
            field("home", &encode(h));
        }
        out.push_str("\x1b\\");
        out
    }
}

/// What termmd sent about a request: its answer, or (a path box) a folder
/// it wants listed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Answer(Answer),
    /// Answer with [`entries_requests`] for this folder.
    List(String),
}

impl Event {
    /// The first event for `tag` in `input`, and how many bytes were read up
    /// to its end; other bytes are passed over.
    pub fn find(input: &[u8], tag: &str) -> Option<(Event, usize)> {
        let mut from = 0;
        while let Some((fields, end)) = next_form(input, from) {
            from = end;
            let mut parts = fields.split(';');
            if parts.next() != Some("list") {
                if let Some((a, n)) = Answer::find(&input[..end], tag).filter(|(_, n)| *n == end) {
                    return Some((Event::Answer(a), n));
                }
                continue;
            }
            let (mut t, mut dir) = (None, None);
            for p in parts {
                match p.split_once('=') {
                    Some(("tag", v)) => t = Some(v),
                    Some(("dir", v)) => dir = Some(decode(v)),
                    _ => {}
                }
            }
            if let (Some(t), Some(dir)) = (t, dir)
                && t == tag
            {
                return Some((Event::List(dir), end));
            }
        }
        None
    }
}

/// The most bytes one `entries` request carries; a bigger folder goes in parts.
const ENTRIES_PART: usize = 60 * 1024;

/// The requests that answer [`Event::List`] for `dir`: its `entries`, each
/// a name and whether it's a folder, or what was wrong (`Err`). Several
/// requests for a big folder, the later ones `more=1`.
pub fn entries_requests(tag: &str, dir: &str, entries: Result<&[(String, bool)], &str>) -> String {
    let head = |more: bool| {
        format!("\x1b]7701;form;entries;tag={tag};dir={}{}", encode(dir), if more { ";more=1" } else { "" })
    };
    let entries = match entries {
        Ok(e) => e,
        Err(why) => return format!("{};error={}\x1b\\", head(false), encode(why)),
    };
    let mut out = head(false);
    let mut part = 0;
    for (name, is_dir) in entries {
        let one = format!(";{}={}", if *is_dir { "d" } else { "f" }, encode(name));
        if part + one.len() > ENTRIES_PART && part > 0 {
            out.push_str("\x1b\\");
            out.push_str(&head(true));
            part = 0;
        }
        part += one.len();
        out.push_str(&one);
    }
    out.push_str("\x1b\\");
    out
}

/// A folder's entries, each a name and whether it's a folder (a link to a
/// folder counts as one), for [`entries_requests`]. Names that aren't
/// UTF-8 are left out.
pub fn list_dir(dir: &str) -> Result<Vec<(String, bool)>, String> {
    let rd = std::fs::read_dir(dir).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for e in rd.flatten() {
        let Ok(name) = e.file_name().into_string() else { continue };
        let is_dir = std::fs::metadata(e.path()).is_ok_and(|m| m.is_dir());
        out.push((name, is_dir));
    }
    Ok(out)
}

/// What termmd answered a request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// A button's ID ([`ids`]); with OK, a `get`'s value (an `enum`'s: the
    /// option's ID), or a form's `values`, each control's name and value.
    Pressed { button: String, value: Option<String>, values: Vec<(String, String)> },
    /// Turned down: `bad-value`, `busy`, `limit`, `no-text`, `unsupported`.
    Refused { code: String },
}

impl Answer {
    /// A GetX's value, if OK was pressed.
    pub fn ok_value(&self) -> Option<&str> {
        match self {
            Answer::Pressed { button, value: Some(v), .. } if meaning(button) == Some(Meaning::Ok) => Some(v),
            _ => None,
        }
    }

    /// A form's control `name`'s value, if OK was pressed.
    pub fn value_of(&self, name: &str) -> Option<&str> {
        match self {
            Answer::Pressed { button, values, .. } if meaning(button) == Some(Meaning::Ok) => {
                values.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str())
            }
            _ => None,
        }
    }

    /// A form's `bool` control's value.
    pub fn bool_of(&self, name: &str) -> Option<bool> {
        self.value_of(name).and_then(|v| match v {
            "1" => Some(true),
            "0" => Some(false),
            _ => None,
        })
    }

    /// A form's `f32` control's value.
    pub fn f32_of(&self, name: &str) -> Option<f32> {
        self.value_of(name)?.parse().ok()
    }

    /// A form's `f64` control's value.
    pub fn f64_of(&self, name: &str) -> Option<f64> {
        self.value_of(name)?.parse().ok()
    }

    /// GetBool's value.
    pub fn bool(&self) -> Option<bool> {
        self.ok_value().and_then(|v| match v {
            "1" => Some(true),
            "0" => Some(false),
            _ => None,
        })
    }

    /// GetF32's value.
    pub fn f32(&self) -> Option<f32> {
        self.ok_value()?.parse().ok()
    }

    /// GetF64's value.
    pub fn f64(&self) -> Option<f64> {
        self.ok_value()?.parse().ok()
    }

    /// The answer to `tag` in `input`, and how many bytes of it were read up
    /// to its end; other bytes are passed over.
    pub fn find(input: &[u8], tag: &str) -> Option<(Answer, usize)> {
        let mut from = 0;
        while let Some((fields, end)) = next_form(input, from) {
            from = end;
            let mut parts = fields.split(';');
            let verb = parts.next().unwrap_or("");
            let (mut t, mut button, mut value, mut code) = (None, None, None, None);
            let mut values = Vec::new();
            for p in parts {
                match p.split_once('=') {
                    Some(("tag", v)) => t = Some(v),
                    Some(("button", v)) => button = Some(v.to_owned()),
                    Some(("value", v)) => value = Some(decode(v)),
                    Some(("code", v)) => code = Some(v.to_owned()),
                    Some((k, v)) if k.starts_with("v.") => values.push((k[2..].to_owned(), decode(v))),
                    _ => {}
                }
            }
            if t != Some(tag) {
                continue;
            }
            match (verb, button, code) {
                ("answer", Some(button), _) => return Some((Answer::Pressed { button, value, values }, end)),
                ("error", _, Some(code)) => return Some((Answer::Refused { code }, end)),
                _ => {}
            }
        }
        None
    }
}

/// A form to describe to termmd and show: [`Form::requests`] writes it, and
/// [`Answer::find`] finds its answer by its tag.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Form {
    pub tag: String,
    pub title: Option<String>,
    /// Text over the controls.
    pub text: Option<String>,
    pub controls: Vec<Control>,
}

/// One of a form's controls.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Control {
    /// What the answer calls its value: letters, digits, `-` and `_`.
    pub name: String,
    /// `bool`, `enum`, `f32`, `f64` or `string`.
    pub ty: String,
    /// Its label: an ID looked up in the language files ...
    pub label: Option<String>,
    /// ... or the text itself.
    pub label_text: Option<String>,
    pub value: Option<String>,
    /// An `enum`'s options: IDs.
    pub options: Vec<String>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    /// How many lines a `text` control shows.
    pub lines: Option<usize>,
}

impl Form {
    pub fn new(tag: &str) -> Form {
        Form { tag: tag.into(), ..Form::default() }
    }

    pub fn title(self, title: &str) -> Form {
        Form { title: Some(title.into()), ..self }
    }

    pub fn text(self, text: &str) -> Form {
        Form { text: Some(text.into()), ..self }
    }

    pub fn control(mut self, c: Control) -> Form {
        self.controls.push(c);
        self
    }

    /// `form ; open`, a `form ; add` for each control, then `form ; show`.
    pub fn requests(&self) -> String {
        let mut out = format!("\x1b]7701;form;open;tag={}", self.tag);
        if let Some(t) = &self.title {
            out.push_str(&format!(";title={}", encode(t)));
        }
        if let Some(t) = &self.text {
            out.push_str(&format!(";text={}", encode(t)));
        }
        out.push_str("\x1b\\");
        for c in &self.controls {
            out.push_str(&format!("\x1b]7701;form;add;tag={};ctl={};type={}", self.tag, c.name, c.ty));
            if let Some(l) = &c.label {
                out.push_str(&format!(";label={l}"));
            }
            if let Some(l) = &c.label_text {
                out.push_str(&format!(";label-text={}", encode(l)));
            }
            if let Some(v) = &c.value {
                out.push_str(&format!(";value={}", encode(v)));
            }
            if !c.options.is_empty() {
                out.push_str(&format!(";options={}", c.options.join(",")));
            }
            if let Some(m) = c.min {
                out.push_str(&format!(";min={m}"));
            }
            if let Some(m) = c.max {
                out.push_str(&format!(";max={m}"));
            }
            if let Some(n) = c.lines {
                out.push_str(&format!(";lines={n}"));
            }
            out.push_str("\x1b\\");
        }
        out.push_str(&format!("\x1b]7701;form;show;tag={}\x1b\\", self.tag));
        out
    }
}

impl Control {
    fn of(name: &str, ty: &str) -> Control {
        Control { name: name.into(), ty: ty.into(), ..Control::default() }
    }

    /// A check box: `1` or `0`.
    pub fn bool(name: &str) -> Control {
        Control::of(name, "bool")
    }

    /// One of `options` (IDs), from a drop-down list: the option's ID.
    pub fn choice(name: &str, options: &[&str]) -> Control {
        Control { options: options.iter().map(|o| o.to_string()).collect(), ..Control::of(name, "enum") }
    }

    pub fn f32(name: &str) -> Control {
        Control::of(name, "f32")
    }

    pub fn f64(name: &str) -> Control {
        Control::of(name, "f64")
    }

    /// One line of text.
    pub fn string(name: &str) -> Control {
        Control::of(name, "string")
    }

    /// Text of many lines, `lines` shown (Enter a line break).
    pub fn text(name: &str, lines: usize) -> Control {
        Control { lines: Some(lines), ..Control::of(name, "text") }
    }

    /// Its label by ID, its text from the language files.
    pub fn label(self, id: &str) -> Control {
        Control { label: Some(id.into()), label_text: None, ..self }
    }

    /// Its label as text.
    pub fn label_text(self, text: &str) -> Control {
        Control { label_text: Some(text.into()), label: None, ..self }
    }

    /// The value it starts with (an option's ID; `1` or `0` for a bool).
    pub fn value(self, value: impl ToString) -> Control {
        Control { value: Some(value.to_string()), ..self }
    }

    /// A number's bounds.
    pub fn range(self, min: f64, max: f64) -> Control {
        Control { min: Some(min), max: Some(max), ..self }
    }
}

/// The request giving termmd texts for a program's IDs in language `lang`
/// (`en`, `de`, `pt-BR`): sent before the boxes that use them. IDs are
/// letters, digits, `-` and `_`; a text is up to 256 bytes.
pub fn texts_request<'a>(lang: &str, texts: impl IntoIterator<Item = (&'a str, &'a str)>) -> String {
    let mut out = format!("\x1b]7701;form;text;lang={lang}");
    for (id, text) in texts {
        out.push_str(&format!(";{id}={}", encode(text)));
    }
    out.push_str("\x1b\\");
    out
}

/// A language and its texts, `(ID, text)`.
pub type Language = (String, Vec<(String, String)>);

/// A program's language file: `ID = "text"` lines in English, then a
/// `[de]`, `[pt-BR]`... section for each other language. `#` starts a
/// comment; a text may hold `\"`, `\\`, `\n` and `\t`. Each language's
/// texts, English first.
pub fn read_lang_file(src: &str) -> Result<Vec<Language>, String> {
    let mut out = vec![("en".to_owned(), Vec::new())];
    let mut at = 0;
    for (n, line) in src.lines().enumerate() {
        let line = line.trim();
        let bad = |why: &str| format!("line {}: {why}", n + 1);
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(lang) = line.strip_prefix('[') {
            let lang =
                lang.split('#').next().unwrap_or("").trim_end().strip_suffix(']').ok_or_else(|| bad("no `]`"))?;
            let lang = lang.trim();
            if !valid_id(lang) {
                return Err(bad("a language is letters, digits and -"));
            }
            at = out.iter().position(|(l, _)| l == lang).unwrap_or_else(|| {
                out.push((lang.to_owned(), Vec::new()));
                out.len() - 1
            });
            continue;
        }
        let (id, rest) = line.split_once('=').ok_or_else(|| bad("not ID = \"text\""))?;
        let id = id.trim();
        if !valid_id(id) {
            return Err(bad("an ID is letters, digits, - and _"));
        }
        let rest = rest.trim().strip_prefix('"').ok_or_else(|| bad("a text is in double quotes"))?;
        let mut text = String::new();
        let mut chars = rest.chars();
        loop {
            match chars.next().ok_or_else(|| bad("no closing quote"))? {
                '"' => break,
                '\\' => text.push(match chars.next() {
                    Some('n') => '\n',
                    Some('t') => '\t',
                    Some(c @ ('"' | '\\')) => c,
                    _ => return Err(bad("unknown escape")),
                }),
                c => text.push(c),
            }
        }
        let after = chars.as_str().trim();
        if !after.is_empty() && !after.starts_with('#') {
            return Err(bad("something after the text"));
        }
        out[at].1.push((id.to_owned(), text));
    }
    Ok(out)
}

/// Whether `s` can be an ID or a language: letters, digits, `-` and `_`, up to 32.
pub fn valid_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= 32 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Whether `input` holds termmd's answer to [`QUERY`].
pub fn is_ok(input: &[u8]) -> bool {
    let mut from = 0;
    while let Some((fields, end)) = next_form(input, from) {
        if fields.split(';').next() == Some("ok") {
            return true;
        }
        from = end;
    }
    false
}

/// The next `ESC ] 7701 ; form ; ... ESC \` at or after `from`: what's
/// between `form;` and the end, and where it ends.
fn next_form(input: &[u8], from: usize) -> Option<(String, usize)> {
    const START: &[u8] = b"\x1b]7701;form;";
    let start = from + input.get(from..)?.windows(START.len()).position(|w| w == START)? + START.len();
    let rest = &input[start..];
    let (len, term) = match rest.iter().position(|&b| b == 0x1b || b == 0x07)? {
        i if rest[i] == 0x07 => (i, 1),
        i if rest.get(i + 1) == Some(&b'\\') => (i, 2),
        _ => return None,
    };
    Some((String::from_utf8_lossy(&rest[..len]).into_owned(), start + len + term))
}

/// A value as requests and answers write it: `%`, `;` and control
/// characters as `%XX` of their UTF-8 bytes.
pub fn encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if c == '%' || c == ';' || c.is_control() {
            let mut buf = [0; 4];
            for b in c.encode_utf8(&mut buf).bytes() {
                out.push_str(&format!("%{b:02X}"));
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// A value as written, read back.
pub fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = |c: u8| (c as char).to_digit(16);
        match (b[i], b.get(i + 1).copied().and_then(hex), b.get(i + 2).copied().and_then(hex)) {
            (b'%', Some(h), Some(l)) => {
                out.push((h * 16 + l) as u8);
                i += 3;
            }
            (c, _, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_path_box_is_asked_listed_and_answered() {
        let ask = Ask::get_path("p", "Pin a file", Pick::Any, "/home/me").home("/home/me").request();
        assert!(ask.ends_with(";pick=any;dir=/home/me;home=/home/me\x1b\\"), "{ask}");
        let input =
            b"x\x1b]7701;form;list;tag=other;dir=/a\x1b\\\x1b]7701;form;list;tag=p;dir=/home/me/a%3Bb\x1b\\rest";
        let (ev, n) = Event::find(input, "p").unwrap();
        assert_eq!(ev, Event::List("/home/me/a;b".into()));
        assert_eq!(&input[n..], b"rest");
        let input = b"\x1b]7701;form;answer;tag=p;button=GETPATH_OK;value=/home/me/x%20y\x1b\\";
        let (ev, _) = Event::find(input, "p").unwrap();
        let Event::Answer(a) = ev else { panic!() };
        assert_eq!(a.ok_value(), Some("/home/me/x y"));
        assert_eq!(meaning(ids::GETPATH_CANCEL), Some(Meaning::Cancel));
    }

    #[test]
    fn entries_go_in_parts_and_errors_say_why() {
        let few = vec![("docs".to_string(), true), ("a;b.md".to_string(), false)];
        assert_eq!(
            entries_requests("p", "/x", Ok(&few)),
            "\x1b]7701;form;entries;tag=p;dir=/x;d=docs;f=a%3Bb.md\x1b\\"
        );
        assert_eq!(
            entries_requests("p", "/x", Err("No such folder")),
            "\x1b]7701;form;entries;tag=p;dir=/x;error=No such folder\x1b\\"
        );
        let many: Vec<(String, bool)> = (0..20_000).map(|i| (format!("file-number-{i}"), false)).collect();
        let out = entries_requests("p", "/x", Ok(&many));
        let parts: Vec<&str> = out.split("\x1b\\").filter(|p| !p.is_empty()).collect();
        assert!(parts.len() > 1 && parts[1..].iter().all(|p| p.contains(";more=1;")) && !parts[0].contains("more"));
        assert!(parts.iter().all(|p| p.len() < ENTRIES_PART + 200));
        let listed = list_dir(env!("CARGO_MANIFEST_DIR")).unwrap();
        assert!(listed.contains(&("src".into(), true)) && listed.contains(&("Cargo.toml".into(), false)));
        assert!(list_dir("/no/such/folder").is_err());
    }

    use super::*;

    #[test]
    fn a_request_is_written() {
        let mut a = Ask::new("n", Kind::Get, "Speed; in m/s");
        a.ty = Some("f64".into());
        a.min = Some(0.0);
        a.max = Some(10.5);
        a.options = vec!["A".into(), "B_2".into()];
        assert_eq!(
            a.request(),
            "\x1b]7701;form;ask;tag=n;kind=get;text=Speed%3B in m/s;type=f64;options=A,B_2;min=0;max=10.5\x1b\\"
        );
    }

    #[test]
    fn texts_are_sent_and_read_from_a_file() {
        assert_eq!(
            texts_request("de", [("COL_RED", "Rot; dunkel"), ("COL_BLUE", "Blau")]),
            "\x1b]7701;form;text;lang=de;COL_RED=Rot%3B dunkel;COL_BLUE=Blau\x1b\\"
        );
        let file = "# colours\nCOL_RED = \"Red\"  # a comment\n\n[de]\nCOL_RED = \"Rot \\\"tief\\\"\"\n[en]\nCOL_BLUE=\"Blue\"";
        let langs = read_lang_file(file).unwrap();
        let pairs = |v: &[(&str, &str)]| v.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect::<Vec<_>>();
        assert_eq!(langs[0], ("en".into(), pairs(&[("COL_RED", "Red"), ("COL_BLUE", "Blue")])));
        assert_eq!(langs[1], ("de".into(), pairs(&[("COL_RED", "Rot \"tief\"")])));
        assert!(read_lang_file("A = Red").unwrap_err().contains("line 1"));
        assert!(read_lang_file("A = \"Red").is_err());
        assert!(read_lang_file("a b = \"x\"").is_err());
    }

    #[test]
    fn buttons_mean_the_same_on_every_box() {
        assert_eq!(meaning(ids::GETF64_OK), Some(Meaning::Ok));
        assert_eq!(meaning(ids::GETENUM_CANCEL), Some(Meaning::Cancel));
        assert_eq!(meaning(ids::YNC_NO), Some(Meaning::No));
        assert_eq!(meaning("yes"), None);
    }

    #[test]
    fn answers_are_found_among_other_input() {
        let input = b"typed\x1b]7701;form;answer;tag=other;button=YNC_NO\x1b\\\x1b]7701;form;answer;tag=g;button=GETSTRING_OK;value=a%3Bb\x07x";
        let (a, end) = Answer::find(input, "g").unwrap();
        assert_eq!(a, Answer::Pressed { button: "GETSTRING_OK".into(), value: Some("a;b".into()), values: vec![] });
        assert_eq!(&input[end..], b"x");
        let refused = b"\x1b]7701;form;error;tag=g;code=busy\x1b\\";
        assert_eq!(Answer::find(refused, "g").unwrap().0, Answer::Refused { code: "busy".into() });
        assert_eq!(Answer::find(b"\x1b]7701;form;answer;tag=g;butt", "g"), None, "not all here yet");
        assert!(is_ok(b"\x1b]7701;form;ok;v=0\x1b\\"));
        assert!(!is_ok(b"\x1b]7701;ok;v=1\x1b\\"));
    }

    #[test]
    fn the_get_series() {
        let a = Ask::get_f64("s", "Speed").range(Some(0.0), None).value("2.5").title("Car");
        assert_eq!(
            a.request(),
            "\x1b]7701;form;ask;tag=s;kind=get;text=Speed;title=Car;type=f64;value=2.5;min=0\x1b\\"
        );
        let e = Ask::get_enum("c", "Colour", &["COL_RED", "COL_BLUE"]);
        assert!(e.request().contains(";type=enum;options=COL_RED,COL_BLUE"));
        let answer = |input: &[u8]| Answer::find(input, "s").unwrap().0;
        assert_eq!(answer(b"\x1b]7701;form;answer;tag=s;button=GETF64_OK;value=2.5\x1b\\").f64(), Some(2.5));
        assert_eq!(answer(b"\x1b]7701;form;answer;tag=s;button=GETBOOL_OK;value=1\x1b\\").bool(), Some(true));
        let t = Ask::get_text("s", "Notes").lines(8);
        assert!(t.request().ends_with(";type=text;lines=8\x1b\\"));
        let text = answer(b"\x1b]7701;form;answer;tag=s;button=GETTEXT_OK;value=a%0Ab\x1b\\");
        assert_eq!(text.ok_value(), Some("a\nb"));
        let cancelled = answer(b"\x1b]7701;form;answer;tag=s;button=GETF32_CANCEL\x1b\\");
        assert_eq!((cancelled.f32(), cancelled.ok_value()), (None, None));
    }

    #[test]
    fn a_form_is_written_and_answered() {
        let form = Form::new("box")
            .title("Box; mm")
            .control(Control::f64("length").label("BOX_LENGTH").value(100).range(0.1, 1000.0))
            .control(Control::bool("hollow").label_text("Hollow?"))
            .control(Control::text("notes", 4))
            .control(Control::choice("edge", &["EDGE_NONE", "EDGE_FILLET"]).value("EDGE_NONE"));
        assert_eq!(
            form.requests(),
            "\x1b]7701;form;open;tag=box;title=Box%3B mm\x1b\\\
             \x1b]7701;form;add;tag=box;ctl=length;type=f64;label=BOX_LENGTH;value=100;min=0.1;max=1000\x1b\\\
             \x1b]7701;form;add;tag=box;ctl=hollow;type=bool;label-text=Hollow?\x1b\\\
             \x1b]7701;form;add;tag=box;ctl=notes;type=text;lines=4\x1b\\\
             \x1b]7701;form;add;tag=box;ctl=edge;type=enum;value=EDGE_NONE;options=EDGE_NONE,EDGE_FILLET\x1b\\\
             \x1b]7701;form;show;tag=box\x1b\\"
        );
        let ok = b"\x1b]7701;form;answer;tag=box;button=FORM_OK;v.length=2.5;v.hollow=1;v.edge=EDGE_FILLET\x1b\\";
        let a = Answer::find(ok, "box").unwrap().0;
        assert_eq!(
            (a.f64_of("length"), a.bool_of("hollow"), a.value_of("edge")),
            (Some(2.5), Some(true), Some("EDGE_FILLET"))
        );
        assert_eq!(a.value_of("nope"), None);
        let cancel = Answer::find(b"\x1b]7701;form;answer;tag=box;button=FORM_CANCEL\x1b\\", "box").unwrap().0;
        assert_eq!((cancel.f64_of("length"), meaning(ids::FORM_CANCEL)), (None, Some(Meaning::Cancel)));
    }

    #[test]
    fn kinds_by_name() {
        assert_eq!(Kind::parse("yesno"), Some(Kind::YesNoCancel));
        assert!(
            ["yesnocancel", "okcancel", "message", "info", "error", "get"]
                .iter()
                .all(|k| Kind::parse(k).map(Kind::name) == Some(k))
        );
    }
}
