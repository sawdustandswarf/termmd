//! The Forms Library: controls termmd draws for a program (docs/FORMS.md).
//! So far prompt boxes: a request read, the box's state as keys change it,
//! and its answer. Pure: drawing and placing are the terminal's.

mod draw;
pub mod lang;
pub mod path;

pub use draw::{Hit, Look, Shape, draw};
pub use lang::{Label, Texts, from_locale};
pub use path::{Browse, Pick};

use crate::input::{Key, Mods};

/// The longest a box's text, a field's value and a title may be, in bytes.
pub const MAX_TEXT: usize = 4096;
/// The longest a `text` field's value may be, in bytes.
pub const MAX_TEXT_AREA: usize = 32 * 1024;
/// The most lines a `text` field shows.
const MAX_LINES: usize = 20;
/// How many it shows unless the request says.
const DEFAULT_LINES: usize = 5;
const MAX_TITLE: usize = 256;
const MAX_OPTIONS: usize = 32;
const MAX_OPTION: usize = 64;
const MAX_NAME: usize = 32;
/// The most controls a form may have.
pub const MAX_CONTROLS: usize = 32;

/// What a control holds (FORMS.md "Types").
#[derive(Debug, Clone, PartialEq)]
pub enum Type {
    Bool,
    /// Its options' IDs.
    Enum(Vec<String>),
    F32,
    F64,
    /// One line of text.
    String,
    /// Text of many lines.
    Text,
}

/// Which prompt box (FORMS.md "Prompt boxes").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    YesNoCancel,
    OkCancel,
    Message,
    Info,
    Error,
    Get,
    /// A form: controls a program added one by one (`form ; open`, `add`,
    /// `show`).
    Form,
    /// A file or folder chosen, from listings the program sends (`path.rs`).
    Path,
}

impl Kind {
    fn parse(s: &str) -> Option<Kind> {
        Some(match s {
            "yesnocancel" => Kind::YesNoCancel,
            "okcancel" => Kind::OkCancel,
            "message" => Kind::Message,
            "info" => Kind::Info,
            "error" => Kind::Error,
            "get" => Kind::Get,
            "path" => Kind::Path,
            _ => return None,
        })
    }

    pub fn buttons(self) -> &'static [Button] {
        match self {
            Kind::YesNoCancel => &[Button::Yes, Button::No, Button::Cancel],
            Kind::OkCancel | Kind::Get | Kind::Form | Kind::Path => &[Button::Ok, Button::Cancel],
            Kind::Message | Kind::Info | Kind::Error => &[Button::Ok],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Yes,
    No,
    Ok,
    Cancel,
}

impl Button {
    /// Its ID on a `kind` of box, a `get`'s by the type of its field: what
    /// the answer names, and what its text is looked up by (FORMS.md
    /// "Language").
    pub fn id(self, kind: Kind, ty: Option<&Type>) -> &'static str {
        let ok = self == Button::Ok;
        match (kind, self) {
            (Kind::YesNoCancel, Button::Yes) => "YNC_YES",
            (Kind::YesNoCancel, Button::No) => "YNC_NO",
            (Kind::YesNoCancel, _) => "YNC_CANCEL",
            (Kind::OkCancel, Button::Ok) => "OKC_OK",
            (Kind::OkCancel, _) => "OKC_CANCEL",
            (Kind::Message | Kind::Info | Kind::Error, _) => "MSG_OK",
            (Kind::Form, Button::Ok) => "FORM_OK",
            (Kind::Form, _) => "FORM_CANCEL",
            (Kind::Path, Button::Ok) => "GETPATH_OK",
            (Kind::Path, _) => "GETPATH_CANCEL",
            (Kind::Get, _) => {
                let (ok_id, cancel_id) = match ty {
                    Some(Type::Bool) => ("GETBOOL_OK", "GETBOOL_CANCEL"),
                    Some(Type::Enum(_)) => ("GETENUM_OK", "GETENUM_CANCEL"),
                    Some(Type::F32) => ("GETF32_OK", "GETF32_CANCEL"),
                    Some(Type::F64) => ("GETF64_OK", "GETF64_CANCEL"),
                    Some(Type::String) | None => ("GETSTRING_OK", "GETSTRING_CANCEL"),
                    Some(Type::Text) => ("GETTEXT_OK", "GETTEXT_CANCEL"),
                };
                if ok { ok_id } else { cancel_id }
            }
        }
    }
}

/// A `bool` field's texts, off then on.
const BOOL_IDS: [&str; 2] = ["BOOL_NO", "BOOL_YES"];

/// Why a request was turned down, as its `error` answer names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Code {
    BadValue,
    Busy,
    Limit,
    /// An ID with no text in any language file.
    NoText,
    /// termmd can't draw it (no font).
    Unsupported,
}

impl Code {
    pub fn as_str(self) -> &'static str {
        match self {
            Code::BadValue => "bad-value",
            Code::Busy => "busy",
            Code::Limit => "limit",
            Code::NoText => "no-text",
            Code::Unsupported => "unsupported",
        }
    }
}

/// A request turned down: its tag, if it could be read, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused {
    pub tag: Option<String>,
    pub code: Code,
    /// What was wrong, for the log.
    pub why: String,
}

impl Refused {
    /// The `error` answer, if the request had a tag to answer to.
    pub fn reply(&self) -> Option<String> {
        let tag = self.tag.as_ref()?;
        Some(format!("\x1b]7701;form;error;tag={tag};code={}\x1b\\", self.code.as_str()))
    }
}

/// A control's field: what it holds and what's typed in it.
#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    pub ty: Type,
    /// The text typed (numbers and strings).
    pub text: String,
    /// The text cursor, a byte offset into `text`.
    pub cursor: usize,
    /// Checked (`bool`).
    pub on: bool,
    /// The option chosen (`enum`).
    pub choice: usize,
    /// An `enum`'s list is open, with this option marked.
    pub open: Option<usize>,
    /// What's shown for its options (`enum`), or for off and on (`bool`);
    /// for a number, what's wrong: not a number, then out of range.
    pub texts: Vec<String>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    /// How many lines it shows (`text`; 1 for the others).
    pub lines: usize,
}

/// What a control's request says it is, before it's read.
#[derive(Debug, Default)]
struct FieldSpec {
    ty: Option<String>,
    value: Option<String>,
    options: Option<Vec<String>>,
    min: Option<Option<f64>>,
    max: Option<Option<f64>>,
    lines: Option<Option<usize>>,
}

impl FieldSpec {
    /// Takes `key=raw` if it's one of a field's; whether it was.
    fn take(&mut self, key: &str, raw: &str) -> bool {
        match key {
            "type" => self.ty = Some(raw.to_owned()),
            "value" => self.value = Some(decode(raw)),
            "options" => self.options = Some(raw.split(',').map(decode).collect()),
            "min" => self.min = Some(raw.parse::<f64>().ok().filter(|v| v.is_finite())),
            "max" => self.max = Some(raw.parse::<f64>().ok().filter(|v| v.is_finite())),
            "lines" => self.lines = Some(raw.parse::<usize>().ok().filter(|n| (1..=MAX_LINES).contains(n))),
            _ => return false,
        }
        true
    }

    fn too_long(&self) -> bool {
        let most = if self.ty.as_deref() == Some("text") { MAX_TEXT_AREA } else { MAX_TEXT };
        self.value.as_ref().is_some_and(|v| v.len() > most)
            || self.options.as_ref().is_some_and(|o| o.len() > MAX_OPTIONS || o.iter().any(|o| o.len() > MAX_OPTION))
    }

    /// The field, its texts looked up; `Err` is the code and why.
    fn field(self, texts: &Texts) -> Result<Field, (Code, String)> {
        let text_of = |id: &str| texts.get(id).map(str::to_owned).ok_or((Code::NoText, format!("no text for {id}")));
        let bad = |why: String| Err((Code::BadValue, why));
        if self.min.is_some_and(|m| m.is_none()) || self.max.is_some_and(|m| m.is_none()) {
            return bad("min or max not a number".into());
        }
        if self.lines.is_some_and(|n| n.is_none()) {
            return bad(format!("lines: 1 to {MAX_LINES}"));
        }
        let (min, max) = (self.min.flatten(), self.max.flatten());
        let ty = match self.ty.as_deref().unwrap_or("string") {
            "bool" => Type::Bool,
            "enum" => match self.options {
                Some(o) if o.is_empty() || o.iter().any(|o| o.is_empty()) => return bad("an enum needs options".into()),
                Some(o) => match o.iter().find(|o| !valid_name(o)) {
                    Some(b) => return bad(format!("option {b:?} isn't an ID")),
                    None => Type::Enum(o),
                },
                None => return bad("an enum needs options".into()),
            },
            "f32" => Type::F32,
            "f64" => Type::F64,
            "string" => Type::String,
            "text" => Type::Text,
            other => return bad(format!("unknown type {other}")),
        };
        let shown = match &ty {
            Type::Enum(o) => o.iter().map(|id| text_of(id)).collect::<Result<Vec<_>, _>>()?,
            Type::Bool => BOOL_IDS.iter().map(|id| text_of(id)).collect::<Result<Vec<_>, _>>()?,
            Type::F32 | Type::F64 => {
                let range = match (min, max) {
                    (Some(_), Some(_)) => "VAL_RANGE",
                    (Some(_), None) => "VAL_MIN",
                    (None, Some(_)) => "VAL_MAX",
                    (None, None) => "VAL_NUMBER",
                };
                let bound = |b: Option<f64>| b.map(|b| b.to_string()).unwrap_or_default();
                let range = text_of(range)?.replace("{min}", &bound(min)).replace("{max}", &bound(max));
                vec![text_of("VAL_NUMBER")?, range]
            }
            Type::String | Type::Text => Vec::new(),
        };
        let texts = shown.iter().map(|t| one_line(t)).collect();
        let lines = if ty == Type::Text { self.lines.flatten().unwrap_or(DEFAULT_LINES) } else { 1 };
        let mut f =
            Field { ty, text: String::new(), cursor: 0, on: false, choice: 0, open: None, texts, min, max, lines };
        let value = self.value.unwrap_or_default();
        match &f.ty {
            Type::Bool => f.on = matches!(value.as_str(), "1" | "yes" | "true"),
            Type::Enum(o) => f.choice = o.iter().position(|o| *o == value).unwrap_or(0),
            _ => {
                f.text = f.typed(&value);
                f.cursor = f.text.len();
            }
        }
        Ok(f)
    }
}

impl Field {
    /// Whether keys type into it.
    pub fn types(&self) -> bool {
        matches!(self.ty, Type::F32 | Type::F64 | Type::String | Type::Text)
    }

    /// The longest its text may be.
    fn most(&self) -> usize {
        if self.ty == Type::Text { MAX_TEXT_AREA } else { MAX_TEXT }
    }

    /// `s` as it may go into the field: one line, or for `text` its line
    /// breaks kept (`\r\n` and `\r` as `\n`) and tabs as spaces.
    fn typed(&self, s: &str) -> String {
        match self.ty {
            Type::Text => shown(&s.replace("\r\n", "\n").replace('\r', "\n")),
            _ => one_line(s),
        }
    }

    /// Text typed or pasted at the cursor; whether it fit.
    fn insert(&mut self, s: &str) -> bool {
        let typed = self.typed(s);
        if typed.is_empty() || self.text.len() + typed.len() > self.most() {
            return false;
        }
        self.text.insert_str(self.cursor, &typed);
        self.cursor += typed.len();
        true
    }

    /// The cursor moved a line up or down (`text`), to the same column in
    /// characters or the line's end; whether it moved.
    fn line_step(&mut self, down: bool) -> bool {
        let start = self.text[..self.cursor].rfind('\n').map_or(0, |i| i + 1);
        let col = self.text[start..self.cursor].chars().count();
        let (from, to) = if down {
            let Some(end) = self.text[self.cursor..].find('\n').map(|i| self.cursor + i) else { return false };
            let next_end = self.text[end + 1..].find('\n').map_or(self.text.len(), |i| end + 1 + i);
            (end + 1, next_end)
        } else {
            if start == 0 {
                return false;
            }
            let prev_start = self.text[..start - 1].rfind('\n').map_or(0, |i| i + 1);
            (prev_start, start - 1)
        };
        let line = &self.text[from..to];
        self.cursor = from + line.char_indices().nth(col).map_or(line.len(), |(i, _)| i);
        true
    }

    /// What's wrong with a number typed, to show under it: not a number, or
    /// out of range (saying the range). Nothing while it's empty.
    pub fn problem(&self) -> Option<&str> {
        if !matches!(self.ty, Type::F32 | Type::F64) || self.text.trim().is_empty() || self.value().is_some() {
            return None;
        }
        let v = match self.ty {
            Type::F32 => self.text.trim().parse::<f32>().ok().map(f64::from),
            _ => self.text.trim().parse::<f64>().ok(),
        };
        let at = if v.is_some_and(f64::is_finite) { 1 } else { 0 };
        self.texts.get(at).map(String::as_str)
    }

    /// Its value as the answer writes it, if it reads as its type and is in range.
    pub fn value(&self) -> Option<String> {
        let in_range = |v: f64| v.is_finite() && self.min.is_none_or(|m| v >= m) && self.max.is_none_or(|m| v <= m);
        match &self.ty {
            Type::Bool => Some(if self.on { "1" } else { "0" }.into()),
            Type::Enum(options) => options.get(self.choice).cloned(),
            Type::F32 => self.text.trim().parse::<f32>().ok().filter(|&v| in_range(v as f64)).map(|v| v.to_string()),
            Type::F64 => self.text.trim().parse::<f64>().ok().filter(|&v| in_range(v)).map(|v| v.to_string()),
            Type::String | Type::Text => Some(self.text.clone()),
        }
    }
}

/// One of a box's controls: a field, and in a form its name and label.
#[derive(Debug, Clone, PartialEq)]
pub struct Control {
    /// What the answer calls its value (`v.NAME=`); empty in a prompt box.
    pub name: String,
    /// Shown beside it, in a form.
    pub label: Option<String>,
    pub field: Field,
}

/// What has the keyboard within the box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    /// A control, by its place.
    Field(usize),
    Button(usize),
}

/// A prompt box or a form: asked, then answered.
#[derive(Debug, Clone, PartialEq)]
pub struct Prompt {
    pub tag: String,
    pub kind: Kind,
    pub title: Option<String>,
    pub text: String,
    /// A `get` box's one field, or a form's controls, in order.
    pub controls: Vec<Control>,
    /// Its buttons' texts, in the order of [`Prompt::buttons`].
    pub labels: Vec<Label>,
    pub focus: Focus,
    /// A `path` box's list: what has the keyboard as `Focus::Field(0)`.
    pub browse: Option<Browse>,
    /// Once answered: the button, and the values with OK (each control's
    /// name and value).
    pub answer: Option<(Button, Vec<(String, String)>)>,
}

/// What a key did to a box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Nothing: the box is as it was.
    Same,
    /// It changed and needs drawing again.
    Changed,
    /// It was answered: [`Prompt::reply`] has the answer.
    Answered,
}

impl Prompt {
    /// Read `form ; ask`'s fields (what follows `ask;`), its buttons' and
    /// options' texts looked up in `texts`.
    pub fn parse(fields: &str, texts: &Texts) -> Result<Prompt, Refused> {
        let mut tag = None;
        let mut kind = None;
        let (mut text, mut title) = (None, None);
        let mut spec = FieldSpec::default();
        let mut fail = None;
        let (mut pick, mut dir, mut home) = (Pick::File, None, None);
        for part in fields.split(';').filter(|p| !p.is_empty()) {
            let Some((key, raw)) = part.split_once('=') else {
                fail = fail.or(Some(format!("{part}: not key=value")));
                continue;
            };
            match key {
                "pick" => match Pick::parse(raw) {
                    Some(p) => pick = p,
                    None => fail = fail.or(Some(format!("pick: file, dir or any, not {raw}"))),
                },
                "dir" => dir = Some(decode(raw)),
                "home" => home = Some(decode(raw)),
                "tag" if valid_name(raw) => tag = Some(raw.to_owned()),
                "tag" => fail = fail.or(Some(format!("bad tag {raw}"))),
                "kind" => kind = Kind::parse(raw).filter(|k| *k != Kind::Form),
                "text" => text = Some(decode(raw)),
                "title" => title = Some(decode(raw)),
                _ if spec.take(key, raw) => {}
                _ => fail = fail.or(Some(format!("unknown key {key}"))),
            }
        }
        let refuse = |code, why: String| Refused { tag: tag.clone(), code, why };
        if let Some(why) = fail {
            return Err(refuse(Code::BadValue, why));
        }
        let Some(kind) = kind else { return Err(refuse(Code::BadValue, "no kind, or one not known".into())) };
        let text = text.unwrap_or_default();
        if text.len() > MAX_TEXT || title.as_ref().is_some_and(|t| t.len() > MAX_TITLE) || spec.too_long() {
            return Err(refuse(Code::Limit, "too long".into()));
        }
        let controls = match kind {
            Kind::Get => {
                let field = spec.field(texts).map_err(|(code, why)| refuse(code, why))?;
                vec![Control { name: String::new(), label: None, field }]
            }
            _ => Vec::new(),
        };
        let Some(tag) = tag.clone() else { return Err(refuse(Code::BadValue, "no tag".into())) };
        let browse = match kind {
            Kind::Path => {
                let absolute =
                    |d: &Option<String>| d.as_ref().is_some_and(|d| d.starts_with('/') && d.len() <= MAX_TEXT);
                if !absolute(&dir) || home.is_some() && !absolute(&home) {
                    return Err(refuse(Code::BadValue, "a path box needs dir=, a path from /".into()));
                }
                let mut t = path::BrowseTexts::default();
                for (slot, id) in [
                    (&mut t.this, "PATH_THIS"),
                    (&mut t.up, "PATH_UP"),
                    (&mut t.loading, "PATH_LOADING"),
                    (&mut t.empty, "PATH_EMPTY"),
                    (&mut t.filter, "PATH_FILTER"),
                    (&mut t.hidden, "PATH_HIDDEN"),
                ] {
                    *slot =
                        texts.get(id).map(one_line).ok_or_else(|| refuse(Code::NoText, format!("no text for {id}")))?;
                }
                Some(Browse::new(pick, dir.as_deref().unwrap_or("/"), home, t))
            }
            _ => None,
        };
        let mut p = Prompt::new(tag, kind, title, &text, controls, texts)?;
        if browse.is_some() {
            p.browse = browse;
            p.focus = Focus::Field(0);
        }
        Ok(p)
    }

    /// A box of `kind` with `controls`, its buttons' texts looked up.
    fn new(
        tag: String,
        kind: Kind,
        title: Option<String>,
        text: &str,
        controls: Vec<Control>,
        texts: &Texts,
    ) -> Result<Prompt, Refused> {
        let mut p = Prompt {
            tag,
            kind,
            title: title.map(|t| one_line(&t)),
            text: shown(text),
            controls,
            labels: Vec::new(),
            focus: Focus::Button(0),
            browse: None,
            answer: None,
        };
        for &b in kind.buttons() {
            let id = p.button_id(b);
            let Some(t) = texts.get(id) else {
                return Err(Refused { tag: Some(p.tag), code: Code::NoText, why: format!("no text for {id}") });
            };
            p.labels.push(Label::parse(&one_line(t)));
        }
        if !p.controls.is_empty() {
            p.focus = Focus::Field(0);
        }
        Ok(p)
    }

    pub fn buttons(&self) -> &'static [Button] {
        self.kind.buttons()
    }

    /// Button `b`'s ID on this box.
    pub fn button_id(&self, b: Button) -> &'static str {
        b.id(self.kind, self.controls.first().map(|c| &c.field.ty))
    }

    /// The field with the keyboard, if a field has it.
    fn focused_field(&mut self) -> Option<&mut Field> {
        match self.focus {
            Focus::Field(i) => self.controls.get_mut(i).map(|c| &mut c.field),
            Focus::Button(_) => None,
        }
    }

    /// Whether `OK` can be pressed: every field must hold a value of its type.
    pub fn can_press(&self, b: Button) -> bool {
        if let Some(br) = &self.browse {
            return b != Button::Ok || br.choice().is_some();
        }
        b != Button::Ok || self.controls.iter().all(|c| c.field.value().is_some())
    }

    /// Whether a `path` box's list has the keyboard.
    fn on_list(&self) -> bool {
        self.browse.is_some() && self.focus == Focus::Field(0)
    }

    /// A folder a `path` box wants listed: the terminal asks the program
    /// for it (`form ; list`).
    pub fn take_wanted(&mut self) -> Option<String> {
        self.browse.as_mut()?.want.take()
    }

    /// A click on row `n` of a `path` box's list: marked, or if it was
    /// marked already, opened or chosen as Enter would.
    pub fn click_row(&mut self, n: usize) -> Outcome {
        if self.answer.is_some() {
            return Outcome::Same;
        }
        self.focus = Focus::Field(0);
        let Some(b) = self.browse.as_mut() else { return Outcome::Same };
        let rows = b.rows();
        let Some(&r) = rows.get(n) else { return Outcome::Changed };
        if b.marked != n {
            b.mark(n);
            return Outcome::Changed;
        }
        let did = b.activate(r);
        self.after_list(did)
    }

    /// What the list did, as the box's outcome.
    fn after_list(&mut self, did: path::Did) -> Outcome {
        match did {
            path::Did::Same => Outcome::Same,
            path::Did::Changed => Outcome::Changed,
            path::Did::Chose(p) => {
                self.answer = Some((Button::Ok, vec![(String::new(), p)]));
                Outcome::Answered
            }
        }
    }

    /// Press `b`, if the box has it and it can be pressed.
    pub fn press(&mut self, b: Button) -> Outcome {
        if self.answer.is_some() || !self.buttons().contains(&b) || !self.can_press(b) {
            return Outcome::Same;
        }
        let values = match (b, &self.browse) {
            (Button::Ok, Some(br)) => br.choice().map(|c| (String::new(), c)).into_iter().collect(),
            (Button::Ok, None) => {
                self.controls.iter().filter_map(|c| Some((c.name.clone(), c.field.value()?))).collect()
            }
            _ => Vec::new(),
        };
        self.answer = Some((b, values));
        Outcome::Answered
    }

    /// The answer, as it goes on the program's input: a prompt box's value
    /// as `value=`, a form's each as `v.NAME=`.
    pub fn reply(&self) -> Option<String> {
        let (b, values) = self.answer.as_ref()?;
        let mut out = format!("\x1b]7701;form;answer;tag={};button={}", self.tag, self.button_id(*b));
        for (name, v) in values {
            match self.kind {
                Kind::Form => out.push_str(&format!(";v.{name}={}", encode(v))),
                _ => out.push_str(&format!(";value={}", encode(v))),
            }
        }
        out.push_str("\x1b\\");
        Some(out)
    }

    /// The places the focus moves between, in order.
    fn stops(&self) -> Vec<Focus> {
        (0..self.controls.len() + usize::from(self.browse.is_some()))
            .map(Focus::Field)
            .chain((0..self.buttons().len()).map(Focus::Button))
            .collect()
    }

    fn step_focus(&mut self, forward: bool) -> Outcome {
        let stops = self.stops();
        let at = stops.iter().position(|&s| s == self.focus).unwrap_or(0);
        let n = stops.len();
        let next = stops[if forward { (at + 1) % n } else { (at + n - 1) % n }];
        if next == self.focus {
            return Outcome::Same;
        }
        self.close_lists();
        self.focus = next;
        Outcome::Changed
    }

    /// Every open list closed; whether one was.
    fn close_lists(&mut self) -> bool {
        let mut any = false;
        for c in &mut self.controls {
            any |= c.field.open.take().is_some();
        }
        any
    }

    /// Text pasted: typed into the field, if it has the keyboard and types.
    pub fn paste(&mut self, text: &str) -> Outcome {
        if self.answer.is_some() {
            return Outcome::Same;
        }
        if self.on_list() {
            let did = self.browse.as_mut().map_or(path::Did::Same, |b| b.typed(text));
            return self.after_list(did);
        }
        let Some(f) = self.focused_field().filter(|f| f.types()) else { return Outcome::Same };
        if f.insert(text) { Outcome::Changed } else { Outcome::Same }
    }

    /// A click on control `i`: the keyboard given to it; a check box
    /// toggled, a list opened or closed.
    /// Outside every control (`i` past them), an open list closed.
    pub fn click_field(&mut self, i: usize) -> Outcome {
        if self.answer.is_some() {
            return Outcome::Same;
        }
        if self.browse.is_some() && i == 0 {
            self.focus = Focus::Field(0);
            return Outcome::Changed;
        }
        if i >= self.controls.len() {
            return if self.close_lists() { Outcome::Changed } else { Outcome::Same };
        }
        let was_open = self.controls[i].field.open.is_some();
        self.close_lists();
        self.focus = Focus::Field(i);
        let f = &mut self.controls[i].field;
        match f.ty {
            Type::Bool => f.on = !f.on,
            Type::Enum(_) if !was_open => f.open = Some(f.choice),
            _ => {}
        }
        Outcome::Changed
    }

    /// A click on option `n` of control `i`'s open list: chosen, the list closed.
    pub fn click_option(&mut self, i: usize, n: usize) -> Outcome {
        let Some(f) = self.controls.get_mut(i).map(|c| &mut c.field) else { return Outcome::Same };
        if f.open.is_none() || n >= f.texts.len() {
            return Outcome::Same;
        }
        f.choice = n;
        f.open = None;
        Outcome::Changed
    }

    /// A key pressed while the box has the keyboard; `text` is what it types.
    pub fn key(&mut self, key: Key, mods: Mods, text: Option<&str>) -> Outcome {
        if self.answer.is_some() {
            return Outcome::Same;
        }
        // An open list has the keys it uses.
        if let Some(f) = self.focused_field().filter(|f| f.open.is_some()) {
            return list_key(f, key);
        }
        // A path box's list: what it doesn't use, the box does (Tab,
        // Escape with no filter: Cancel).
        if self.on_list() && key != Key::Tab {
            let did = self.browse.as_mut().map_or(path::Did::Same, |b| b.key(key, mods, text));
            if did != path::Did::Same || key == Key::Enter {
                return self.after_list(did);
            }
        }
        let typing = self.focused_field().is_some_and(|f| f.types());
        let in_text = self.focused_field().is_some_and(|f| f.ty == Type::Text);
        match key {
            // In a text of many lines, Enter is a line break; Ctrl+Enter is OK.
            Key::Enter if in_text && !mods.ctrl => {
                let f = self.focused_field().expect("in a text");
                return if f.insert("\n") { Outcome::Changed } else { Outcome::Same };
            }
            Key::Tab => return self.step_focus(!mods.shift),
            Key::Escape => {
                let b = if self.buttons().contains(&Button::Cancel) { Button::Cancel } else { Button::Ok };
                return self.press(b);
            }
            Key::Enter => {
                let b = match self.focus {
                    Focus::Button(i) => self.buttons()[i],
                    Focus::Field(_) => Button::Ok,
                };
                return self.press(b);
            }
            // Between the buttons; in a form, Up and Down between the controls.
            Key::Left | Key::Right if !typing && matches!(self.focus, Focus::Button(_)) => {
                return self.step_focus(key == Key::Right);
            }
            Key::Up | Key::Down
                if self.kind == Kind::Form && !self.focused_field().is_some_and(|f| f.open.is_some()) =>
            {
                let on_list = self.focused_field().is_some_and(|f| matches!(f.ty, Type::Enum(_) | Type::Text));
                if !on_list || mods.ctrl {
                    return self.step_focus(key == Key::Down);
                }
            }
            _ => {}
        }
        if let Focus::Button(i) = self.focus
            && key == Key::Char(' ')
        {
            return self.press(self.buttons()[i]);
        }
        if !typing && mods.is_empty() {
            let letter = text.and_then(|t| t.chars().next()).and_then(|c| c.to_lowercase().next());
            let at = self.labels.iter().position(|l| letter.is_some() && l.key.map(|k| k.0) == letter);
            if let Some(i) = at {
                return self.press(self.buttons()[i]);
            }
        }
        match self.focused_field() {
            Some(f) => field_key(f, key, mods, text),
            None => Outcome::Same,
        }
    }
}

/// A key while a field's list is open: Up and Down mark an option, Enter
/// and Space choose it, Escape closes the list as it was.
fn list_key(f: &mut Field, key: Key) -> Outcome {
    let (Some(at), n) = (f.open, f.texts.len()) else { return Outcome::Same };
    match key {
        Key::Up => f.open = Some(at.saturating_sub(1)),
        Key::Down => f.open = Some((at + 1).min(n.saturating_sub(1))),
        Key::Home => f.open = Some(0),
        Key::End => f.open = Some(n.saturating_sub(1)),
        Key::Enter | Key::Char(' ') | Key::Tab => {
            f.choice = at;
            f.open = None;
        }
        Key::Escape => f.open = None,
        _ => return Outcome::Same,
    }
    Outcome::Changed
}

/// A key in the field.
fn field_key(f: &mut Field, key: Key, mods: Mods, text: Option<&str>) -> Outcome {
    match &f.ty {
        Type::Bool if key == Key::Char(' ') => f.on = !f.on,
        Type::Enum(options) => {
            let n = options.len();
            match key {
                // A drop-down list: Space or Alt+Down opens it; Up and Down
                // change the choice without.
                Key::Char(' ') => f.open = Some(f.choice),
                Key::Down if mods.alt => f.open = Some(f.choice),
                Key::Up => f.choice = (f.choice + n - 1) % n,
                Key::Down => f.choice = (f.choice + 1) % n,
                _ => return Outcome::Same,
            }
        }
        Type::F32 | Type::F64 | Type::String | Type::Text => {
            let before = f.text[..f.cursor].chars().next_back().map_or(0, char::len_utf8);
            let after = f.text[f.cursor..].chars().next().map_or(0, char::len_utf8);
            let many = f.ty == Type::Text;
            let line_start = f.text[..f.cursor].rfind('\n').map_or(0, |i| i + 1);
            let line_end = f.text[f.cursor..].find('\n').map_or(f.text.len(), |i| f.cursor + i);
            match key {
                Key::Left if before > 0 => f.cursor -= before,
                Key::Right if after > 0 => f.cursor += after,
                Key::Up | Key::Down if many => {
                    if !f.line_step(key == Key::Down) {
                        return Outcome::Same;
                    }
                }
                Key::Home if many && !mods.ctrl => f.cursor = line_start,
                Key::End if many && !mods.ctrl => f.cursor = line_end,
                Key::Home => f.cursor = 0,
                Key::End => f.cursor = f.text.len(),
                Key::Backspace if before > 0 => {
                    f.cursor -= before;
                    f.text.remove(f.cursor);
                }
                Key::Delete if after > 0 => {
                    f.text.remove(f.cursor);
                }
                Key::Char('u') if mods.ctrl => {
                    let from = if many { line_start } else { 0 };
                    f.text.replace_range(from..f.cursor, "");
                    f.cursor = from;
                }
                _ if !mods.ctrl && !mods.alt && !mods.super_ => {
                    if !f.insert(text.unwrap_or("")) {
                        return Outcome::Same;
                    }
                }
                _ => return Outcome::Same,
            }
        }
        _ => return Outcome::Same,
    }
    Outcome::Changed
}

/// A form being described: `form ; open`, then a `form ; add` for each
/// control, until `form ; show` puts it up.
#[derive(Debug, Clone, PartialEq)]
pub struct Draft {
    pub tag: String,
    title: Option<String>,
    text: String,
    controls: Vec<Control>,
}

impl Draft {
    /// `form ; open ; tag=T [; title=T] [; text=T]`.
    pub fn open(fields: &str) -> Result<Draft, Refused> {
        let (mut tag, mut title, mut text, mut fail) = (None, None, String::new(), None);
        for part in fields.split(';').filter(|p| !p.is_empty()) {
            match part.split_once('=') {
                Some(("tag", raw)) if valid_name(raw) => tag = Some(raw.to_owned()),
                Some(("title", raw)) => title = Some(decode(raw)),
                Some(("text", raw)) => text = decode(raw),
                _ => fail = fail.or(Some(format!("{part}: not one of tag, title, text"))),
            }
        }
        let refuse = |code, why: String| Refused { tag: tag.clone(), code, why };
        if let Some(why) = fail {
            return Err(refuse(Code::BadValue, why));
        }
        if text.len() > MAX_TEXT || title.as_ref().is_some_and(|t: &String| t.len() > MAX_TITLE) {
            return Err(refuse(Code::Limit, "too long".into()));
        }
        let Some(tag) = tag.clone() else { return Err(refuse(Code::BadValue, "no tag".into())) };
        Ok(Draft { tag, title, text, controls: Vec::new() })
    }

    /// `form ; add ; tag=T ; ctl=NAME ; type=TYPE ; label=ID | label-text=TEXT
    /// [; value=V ; options=ID,ID ; min=N ; max=N]` (what follows `add;`,
    /// the tag already read).
    pub fn add(&mut self, fields: &str, texts: &Texts) -> Result<(), Refused> {
        let refuse = |code, why: String| Refused { tag: Some(self.tag.clone()), code, why };
        let (mut name, mut label, mut spec) = (None, None, FieldSpec::default());
        for part in fields.split(';').filter(|p| !p.is_empty()) {
            let Some((key, raw)) = part.split_once('=') else {
                return Err(refuse(Code::BadValue, format!("{part}: not key=value")));
            };
            match key {
                "tag" => {}
                "ctl" if valid_name(raw) => name = Some(raw.to_owned()),
                "label" => match texts.get(raw) {
                    Some(t) => label = Some(t.to_owned()),
                    None => return Err(refuse(Code::NoText, format!("no text for {raw}"))),
                },
                "label-text" => label = Some(decode(raw)),
                _ if spec.take(key, raw) => {}
                _ => return Err(refuse(Code::BadValue, format!("unknown key {key}"))),
            }
        }
        let Some(name) = name else { return Err(refuse(Code::BadValue, "no ctl, or not a name".into())) };
        if self.controls.iter().any(|c| c.name == name) {
            return Err(refuse(Code::BadValue, format!("{name} is there already")));
        }
        if self.controls.len() >= MAX_CONTROLS || spec.too_long() || label.as_ref().is_some_and(|l| l.len() > MAX_TITLE)
        {
            return Err(refuse(Code::Limit, "too many controls, or too long".into()));
        }
        let field = spec.field(texts).map_err(|(code, why)| refuse(code, why))?;
        self.controls.push(Control { name, label: label.map(|l| one_line(&l)), field });
        Ok(())
    }

    /// The form, to show.
    pub fn show(self, texts: &Texts) -> Result<Prompt, Refused> {
        if self.controls.is_empty() {
            return Err(Refused { tag: Some(self.tag), code: Code::BadValue, why: "a form with no controls".into() });
        }
        Prompt::new(self.tag, Kind::Form, self.title, &self.text, self.controls, texts)
    }
}

/// A request's tag, if it has one that reads.
pub fn tag_of(fields: &str) -> Option<&str> {
    fields.split(';').find_map(|p| p.strip_prefix("tag=")).filter(|t| valid_name(t))
}

/// Whether `s` can be a tag, a form's or a control's name.
pub fn valid_name(s: &str) -> bool {
    !s.is_empty() && s.len() <= MAX_NAME && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// A value as a request or answer writes it: `%`, `;` and control
/// characters (C0, DEL and C1) as `%XX` of their UTF-8 bytes.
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

/// A value as written: `%XX` read back into bytes, then UTF-8 (bad
/// sequences replaced).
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

/// Text to show: line breaks kept, tabs as spaces, other control characters gone.
fn shown(s: &str) -> String {
    s.chars().filter_map(|c| if c == '\t' { Some(' ') } else { (!c.is_control() || c == '\n').then_some(c) }).collect()
}

/// Text for one line: control characters, line breaks too, gone.
fn one_line(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// termmd's texts, and a program's for colours.
    pub(super) fn texts() -> Texts {
        let mut t = Texts::default();
        for (id, text) in [("red", "Red"), ("green", "Green"), ("blue", "Blue"), ("x", "X")] {
            t.send("en", id, text).unwrap();
        }
        t
    }

    fn ask(fields: &str) -> Prompt {
        Prompt::parse(fields, &texts()).unwrap()
    }

    fn parse(fields: &str) -> Result<Prompt, Refused> {
        Prompt::parse(fields, &texts())
    }

    fn typed(p: &mut Prompt, s: &str) {
        for c in s.chars() {
            p.key(Key::Char(c), Mods::NONE, Some(&c.to_string()));
        }
    }

    #[test]
    fn values_are_encoded_and_read_back() {
        let s = "Save changes; 100% sure?\x1b]0;x\x07\u{9b}é";
        let e = encode(s);
        assert_eq!(e, "Save changes%3B 100%25 sure?%1B]0%3Bx%07%C2%9Bé");
        assert!(!e.chars().any(|c| c.is_control()), "nothing a terminal would act on");
        assert_eq!(decode(&e), s);
        assert_eq!(decode("50%"), "50%", "a lone % stays");
    }

    #[test]
    fn a_request_is_read() {
        let p = ask("tag=q1;kind=yesnocancel;text=Delete the old logs?;title=Logs");
        assert_eq!((p.tag.as_str(), p.kind, p.title.as_deref()), ("q1", Kind::YesNoCancel, Some("Logs")));
        assert_eq!(p.text, "Delete the old logs?");
        assert_eq!((p.controls.is_empty(), p.focus), (true, Focus::Button(0)));
        let p = ask("tag=n;kind=get;type=f64;text=Speed;value=2.5;min=0;max=10");
        let f = p.controls[0].field.clone();
        assert_eq!((f.ty, f.text.as_str(), f.min, f.max), (Type::F64, "2.5", Some(0.0), Some(10.0)));
        assert_eq!(p.focus, Focus::Field(0));
        let p = ask("tag=c;kind=get;type=enum;options=red,green,blue;value=green;text=Colour");
        let f = p.controls[0].field.clone();
        assert_eq!((f.choice, f.texts), (1, vec!["Red".to_owned(), "Green".into(), "Blue".into()]));
        assert_eq!(p.labels.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), ["OK", "Cancel"]);
    }

    #[test]
    fn every_id_needs_a_text() {
        let r = parse("tag=c;kind=get;type=enum;options=red,mauve;text=Colour").unwrap_err();
        assert_eq!((r.code, r.why.as_str()), (Code::NoText, "no text for mauve"));
        assert_eq!(r.reply().as_deref(), Some("\x1b]7701;form;error;tag=c;code=no-text\x1b\\"));
        let r = parse("tag=c;kind=get;type=enum;options=red,dark red;text=Colour").unwrap_err();
        assert_eq!(r.code, Code::BadValue, "an option is an ID");
        let mut t = Texts::new("en");
        t.add_file("en", "YNC_NO = \"\"");
        assert!(Prompt::parse("tag=q;kind=yesnocancel", &t).is_ok(), "an empty text is a text");
    }

    /// The box form: length, width, height and an edge.
    pub(super) fn box_form(t: &Texts) -> Prompt {
        let mut d = Draft::open("tag=box;title=Box").unwrap();
        for ctl in ["length", "width", "height"] {
            d.add(&format!("tag=box;ctl={ctl};type=f64;label-text={ctl} (mm);value=10;min=0.1;max=1000"), t).unwrap();
        }
        d.add("tag=box;ctl=edge;type=enum;label-text=Edge;options=red,green,blue;value=green", t).unwrap();
        d.show(t).unwrap()
    }

    #[test]
    fn a_form_is_described_a_control_at_a_time() {
        let t = texts();
        let mut p = box_form(&t);
        assert_eq!((p.kind, p.controls.len(), p.focus), (Kind::Form, 4, Focus::Field(0)));
        assert_eq!(p.controls[0].label.as_deref(), Some("length (mm)"));
        assert_eq!(p.labels.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), ["OK", "Cancel"]);
        // Tab, or Down, from control to control.
        p.key(Key::Tab, Mods::NONE, None);
        p.key(Key::Down, Mods::NONE, None);
        assert_eq!(p.focus, Focus::Field(2));
        p.key(Key::End, Mods::NONE, None);
        typed(&mut p, "5");
        assert_eq!(p.controls[2].field.text, "105");
        p.key(Key::Up, Mods::NONE, None);
        assert_eq!(p.focus, Focus::Field(1), "Up back");
        p.key(Key::Tab, Mods::SHIFT, None);
        p.key(Key::Tab, Mods::SHIFT, None);
        assert_eq!(p.focus, Focus::Button(1), "round to the last button");
    }

    #[test]
    fn a_forms_answer_has_every_value_by_name() {
        let t = texts();
        let mut p = box_form(&t);
        p.focus = Focus::Field(1);
        p.key(Key::Backspace, Mods::NONE, None);
        p.key(Key::Backspace, Mods::NONE, None);
        assert!(!p.can_press(Button::Ok), "every field must read");
        assert_eq!(p.key(Key::Enter, Mods::NONE, None), Outcome::Same);
        typed(&mut p, "2500");
        assert_eq!(p.controls[1].field.problem(), Some("Out of range: 0.1 to 1000"));
        p.key(Key::Backspace, Mods::NONE, None);
        p.key(Key::Backspace, Mods::NONE, None);
        assert_eq!(p.key(Key::Enter, Mods::NONE, None), Outcome::Answered);
        assert_eq!(
            p.reply().unwrap(),
            "\x1b]7701;form;answer;tag=box;button=FORM_OK;v.length=10;v.width=25;v.height=10;v.edge=green\x1b\\"
        );
        let mut p = box_form(&t);
        p.key(Key::Escape, Mods::NONE, None);
        assert_eq!(p.reply().unwrap(), "\x1b]7701;form;answer;tag=box;button=FORM_CANCEL\x1b\\");
    }

    #[test]
    fn a_form_is_refused_what_it_cant_be() {
        let t = texts();
        let mut d = Draft::open("tag=f").unwrap();
        let code = |r: Result<(), Refused>| r.unwrap_err().code;
        assert_eq!(code(d.add("tag=f;ctl=a;type=f64;label=NOPE", &t)), Code::NoText);
        assert_eq!(code(d.add("tag=f;ctl=a b;type=f64", &t)), Code::BadValue, "a name");
        assert_eq!(code(d.add("tag=f;ctl=a;type=date", &t)), Code::BadValue);
        d.add("tag=f;ctl=a;type=f64;label=red", &t).unwrap();
        assert_eq!(d.controls[0].label.as_deref(), Some("Red"), "a label by its ID");
        assert_eq!(code(d.add("tag=f;ctl=a;type=bool", &t)), Code::BadValue, "there already");
        for i in 1..MAX_CONTROLS {
            d.add(&format!("tag=f;ctl=c{i};type=bool"), &t).unwrap();
        }
        assert_eq!(code(d.add("tag=f;ctl=more;type=bool", &t)), Code::Limit);
        assert_eq!(Draft::open("tag=e").unwrap().show(&t).unwrap_err().code, Code::BadValue, "no controls");
        assert_eq!(Draft::open("title=x").unwrap_err().code, Code::BadValue, "no tag");
        assert!(Prompt::parse("tag=x;kind=form", &t).is_err(), "a form isn't asked in one go");
    }

    #[test]
    fn a_choice_is_a_drop_down_list() {
        let t = texts();
        let mut p = box_form(&t);
        p.focus = Focus::Field(3);
        let f = |p: &Prompt| p.controls[3].field.clone();
        p.key(Key::Char(' '), Mods::NONE, Some(" "));
        assert_eq!(f(&p).open, Some(1), "Space opens it at the choice");
        p.key(Key::Down, Mods::NONE, None);
        p.key(Key::Down, Mods::NONE, None);
        assert_eq!((f(&p).open, f(&p).choice), (Some(2), 1), "marked, not yet chosen");
        assert_eq!(p.key(Key::Escape, Mods::NONE, None), Outcome::Changed);
        assert_eq!((f(&p).open, f(&p).choice, p.answer.is_none()), (None, 1, true), "Escape closes the list only");
        p.key(Key::Down, Mods { alt: true, ..Mods::NONE }, None);
        p.key(Key::Up, Mods::NONE, None);
        p.key(Key::Enter, Mods::NONE, None);
        assert_eq!((f(&p).open, f(&p).choice, p.answer.is_none()), (None, 0, true), "Enter chooses");
        p.key(Key::Down, Mods::NONE, None);
        assert_eq!(f(&p).choice, 1, "closed, Down changes it");
        // By the mouse: the field opens it, an option chooses.
        assert_eq!(p.click_field(3), Outcome::Changed);
        assert_eq!(p.click_option(3, 2), Outcome::Changed);
        assert_eq!((f(&p).open, f(&p).choice), (None, 2));
        p.click_field(3);
        assert_eq!(p.click_field(usize::MAX), Outcome::Changed, "a click elsewhere closes it");
        assert_eq!(f(&p).open, None);
    }

    #[test]
    fn each_get_has_its_own_buttons() {
        let ids = |f: &str| {
            let p = ask(f);
            p.buttons().iter().map(|&b| p.button_id(b)).collect::<Vec<_>>()
        };
        assert_eq!(ids("tag=g;kind=get;type=bool"), ["GETBOOL_OK", "GETBOOL_CANCEL"]);
        assert_eq!(ids("tag=g;kind=get;type=enum;options=red"), ["GETENUM_OK", "GETENUM_CANCEL"]);
        assert_eq!(ids("tag=g;kind=get;type=f32"), ["GETF32_OK", "GETF32_CANCEL"]);
        assert_eq!(ids("tag=g;kind=get;type=f64"), ["GETF64_OK", "GETF64_CANCEL"]);
        assert_eq!(ids("tag=g;kind=get"), ["GETSTRING_OK", "GETSTRING_CANCEL"]);
        assert_eq!(ids("tag=g;kind=info"), ["MSG_OK"]);
    }

    #[test]
    fn buttons_read_and_press_in_the_language() {
        let mut t = Texts::new("de");
        t.add_file("de", "YNC_YES = \"&Ja\"\nYNC_NO = \"&Nein\"\nYNC_CANCEL = \"Abbre&chen\"");
        let mut p = Prompt::parse("tag=q;kind=yesnocancel;text=Weiter?", &t).unwrap();
        assert_eq!(p.labels[2], Label { text: "Abbrechen".into(), key: Some(('c', 5)) });
        assert_eq!(p.key(Key::Char('y'), Mods::NONE, Some("y")), Outcome::Same, "y isn't Ja");
        assert_eq!(p.key(Key::Char('J'), Mods::SHIFT, Some("J")), Outcome::Same, "a letter with no modifiers");
        assert_eq!(p.key(Key::Char('j'), Mods::NONE, Some("j")), Outcome::Answered);
        assert_eq!(p.reply().as_deref(), Some("\x1b]7701;form;answer;tag=q;button=YNC_YES\x1b\\"));
    }

    #[test]
    fn bad_requests_are_refused_by_their_tag() {
        let r = parse("tag=t;kind=maybe;text=x").unwrap_err();
        assert_eq!(r.reply().as_deref(), Some("\x1b]7701;form;error;tag=t;code=bad-value\x1b\\"));
        assert_eq!(parse("tag=t;kind=get;type=enum").unwrap_err().code, Code::BadValue);
        assert_eq!(parse("tag=t;kind=get;type=f32;min=x").unwrap_err().code, Code::BadValue);
        let long = format!("tag=t;kind=message;text={}", "a".repeat(MAX_TEXT + 1));
        assert_eq!(parse(&long).unwrap_err().code, Code::Limit);
        let r = parse("kind=message;text=x").unwrap_err();
        assert_eq!(r.reply(), None, "no tag, nothing to answer");
        let r = parse("tag=a;b;kind=message").unwrap_err();
        assert_eq!(r.tag.as_deref(), Some("a"));
        assert!(parse("tag=x\x1b;kind=message").unwrap_err().tag.is_none(), "a tag is a name");
    }

    #[test]
    fn text_shown_has_no_control_characters() {
        let p = ask("tag=t;kind=message;text=one%0Atwo%1B[31m%09three;title=a%0Ab");
        assert_eq!(p.text, "one\ntwo[31m three");
        assert_eq!(p.title.as_deref(), Some("ab"));
    }

    #[test]
    fn buttons_answer_by_key() {
        let mut p = ask("tag=q;kind=yesnocancel;text=Go?");
        assert_eq!(p.key(Key::Right, Mods::NONE, None), Outcome::Changed);
        assert_eq!(p.focus, Focus::Button(1));
        assert_eq!(p.key(Key::Enter, Mods::NONE, None), Outcome::Answered);
        assert_eq!(p.reply().as_deref(), Some("\x1b]7701;form;answer;tag=q;button=YNC_NO\x1b\\"));
        assert_eq!(p.key(Key::Enter, Mods::NONE, None), Outcome::Same, "answered once");

        let mut p = ask("tag=q;kind=yesnocancel;text=Go?");
        assert_eq!(p.key(Key::Char('y'), Mods::NONE, Some("y")), Outcome::Answered);
        assert_eq!(p.answer, Some((Button::Yes, vec![])));
        let mut p = ask("tag=q;kind=yesnocancel;text=Go?");
        assert_eq!(p.key(Key::Escape, Mods::NONE, None), Outcome::Answered);
        assert_eq!(p.answer, Some((Button::Cancel, vec![])));
        let mut p = ask("tag=m;kind=error;text=Failed");
        p.key(Key::Escape, Mods::NONE, None);
        assert_eq!(p.answer, Some((Button::Ok, vec![])), "Escape is OK with only OK");
        let mut p = ask("tag=m;kind=okcancel;text=Sure?");
        p.key(Key::Tab, Mods::SHIFT, None);
        assert_eq!(p.focus, Focus::Button(1), "round to the last");
        assert_eq!(p.key(Key::Char(' '), Mods::NONE, Some(" ")), Outcome::Answered);
        assert_eq!(p.answer, Some((Button::Cancel, vec![])));
    }

    #[test]
    fn a_number_field_takes_only_a_number_in_range() {
        let mut p = ask("tag=n;kind=get;type=f32;text=Speed;min=0;max=10");
        typed(&mut p, "1o");
        assert_eq!(p.controls[0].field.text, "1o", "letters type in the field");
        assert_eq!(p.key(Key::Enter, Mods::NONE, None), Outcome::Same, "not a number");
        p.key(Key::Backspace, Mods::NONE, None);
        typed(&mut p, "2");
        assert_eq!(p.key(Key::Enter, Mods::NONE, None), Outcome::Same, "12 is out of range");
        p.key(Key::Left, Mods::NONE, None);
        typed(&mut p, ".");
        assert_eq!(p.controls[0].field.text, "1.2");
        assert_eq!(p.key(Key::Enter, Mods::NONE, None), Outcome::Answered);
        assert_eq!(p.reply().as_deref(), Some("\x1b]7701;form;answer;tag=n;button=GETF32_OK;value=1.2\x1b\\"));
    }

    #[test]
    fn a_number_says_whats_wrong_with_it() {
        let problem = |fields: &str, typed_: &str| {
            let mut p = ask(fields);
            typed(&mut p, typed_);
            p.controls[0].field.problem().map(str::to_owned)
        };
        let both = "tag=n;kind=get;type=f64;min=0;max=10.5";
        assert_eq!(problem(both, ""), None, "nothing typed yet");
        assert_eq!(problem(both, "3"), None);
        assert_eq!(problem(both, "12").as_deref(), Some("Out of range: 0 to 10.5"));
        assert_eq!(problem(both, "-1").as_deref(), Some("Out of range: 0 to 10.5"));
        assert_eq!(problem(both, "1x").as_deref(), Some("Not a number"));
        assert_eq!(problem("tag=n;kind=get;type=f32;min=-2", "-3").as_deref(), Some("Out of range: at least -2"));
        assert_eq!(problem("tag=n;kind=get;type=f32;max=1", "2").as_deref(), Some("Out of range: at most 1"));
        assert_eq!(problem("tag=n;kind=get;type=f32", "1e40").as_deref(), Some("Not a number"), "too big for an f32");
        assert_eq!(problem("tag=n;kind=get;type=string", "x"), None);
        let mut t = Texts::new("de");
        t.add_file("de", "VAL_RANGE = \"Zwischen {min} und {max}\"");
        let mut p = Prompt::parse("tag=n;kind=get;type=f64;min=1;max=2", &t).unwrap();
        typed(&mut p, "5");
        assert_eq!(p.controls[0].field.problem(), Some("Zwischen 1 und 2"), "in the language");
    }

    #[test]
    fn a_text_of_many_lines() {
        let mut p = ask("tag=t;kind=get;type=text;lines=3;text=Notes;value=ab%0Acdef");
        assert_eq!(p.buttons().iter().map(|&b| p.button_id(b)).collect::<Vec<_>>(), ["GETTEXT_OK", "GETTEXT_CANCEL"]);
        let f = |p: &Prompt| p.controls[0].field.clone();
        assert_eq!((f(&p).text.as_str(), f(&p).lines, f(&p).cursor), ("ab\ncdef", 3, 7));
        // Enter is a line break; Up and Down go between lines, by column.
        assert_eq!(p.key(Key::Enter, Mods::NONE, None), Outcome::Changed);
        typed(&mut p, "xyz");
        p.key(Key::Up, Mods::NONE, None);
        assert_eq!(f(&p).cursor, "ab\ncde".len(), "column 3 on the line above");
        p.key(Key::Up, Mods::NONE, None);
        assert_eq!(f(&p).cursor, 2, "the end of a shorter line");
        assert_eq!(p.key(Key::Up, Mods::NONE, None), Outcome::Same, "the first line");
        p.key(Key::End, Mods::NONE, None);
        p.key(Key::Down, Mods::NONE, None);
        p.key(Key::Home, Mods::NONE, None);
        assert_eq!(f(&p).cursor, 3, "Home: the line's start");
        p.key(Key::End, Mods { ctrl: true, ..Mods::NONE }, None);
        assert_eq!(f(&p).cursor, f(&p).text.len(), "Ctrl+End: the text's");
        // Pasted text keeps its lines; letters aren't buttons.
        p.paste("1\r\n2\t3");
        typed(&mut p, "o");
        assert_eq!(f(&p).text, "ab\ncdef\nxyz1\n2 3o");
        assert!(p.answer.is_none());
        assert_eq!(p.key(Key::Enter, Mods { ctrl: true, ..Mods::NONE }, None), Outcome::Answered, "Ctrl+Enter is OK");
        assert_eq!(
            p.reply().unwrap(),
            "\x1b]7701;form;answer;tag=t;button=GETTEXT_OK;value=ab%0Acdef%0Axyz1%0A2 3o\x1b\\"
        );
        assert_eq!(parse("tag=t;kind=get;type=text;lines=99").unwrap_err().code, Code::BadValue);
        assert_eq!(ask("tag=t;kind=get;type=text").controls[0].field.lines, 5);
        // A string stays one line.
        let mut s = ask("tag=s;kind=get;type=string");
        s.paste("a\nb");
        assert_eq!(s.controls[0].field.text, "ab");
    }

    #[test]
    fn in_a_form_up_and_down_stay_in_a_text() {
        let t = texts();
        let mut d = Draft::open("tag=f").unwrap();
        d.add("tag=f;ctl=name;type=string", &t).unwrap();
        d.add("tag=f;ctl=notes;type=text;value=a%0Ab", &t).unwrap();
        let mut p = d.show(&t).unwrap();
        p.key(Key::Down, Mods::NONE, None);
        assert_eq!(p.focus, Focus::Field(1));
        p.key(Key::Up, Mods::NONE, None);
        assert_eq!((p.focus, p.controls[1].field.cursor), (Focus::Field(1), 1), "up a line, not out");
        p.key(Key::Up, Mods { ctrl: true, ..Mods::NONE }, None);
        assert_eq!(p.focus, Focus::Field(0), "Ctrl+Up out");
    }

    #[test]
    fn a_string_field_types_and_edits() {
        let mut p = ask("tag=s;kind=get;text=Name;value=ab");
        typed(&mut p, "c;é");
        p.key(Key::Home, Mods::NONE, None);
        p.key(Key::Delete, Mods::NONE, None);
        p.key(Key::End, Mods::NONE, None);
        p.key(Key::Backspace, Mods::NONE, None);
        assert_eq!(p.controls[0].field.text, "bc;");
        // In a typing field the letters are text, not buttons.
        typed(&mut p, "y");
        assert!(p.answer.is_none());
        p.key(Key::Enter, Mods::NONE, None);
        assert_eq!(p.reply().unwrap(), "\x1b]7701;form;answer;tag=s;button=GETSTRING_OK;value=bc%3By\x1b\\");
        let mut p = ask("tag=s;kind=get;text=Name");
        p.key(Key::Tab, Mods::NONE, None);
        p.key(Key::Tab, Mods::NONE, None);
        p.key(Key::Enter, Mods::NONE, None);
        assert_eq!(p.answer, Some((Button::Cancel, vec![])), "no value with Cancel");
    }

    #[test]
    fn bool_and_enum_fields() {
        let mut p = ask("tag=b;kind=get;type=bool;text=Again?");
        p.key(Key::Char(' '), Mods::NONE, Some(" "));
        p.key(Key::Enter, Mods::NONE, None);
        assert_eq!(p.answer, Some((Button::Ok, vec![(String::new(), "1".into())])));
        let mut p = ask("tag=e;kind=get;type=enum;options=red,green,x;text=Colour");
        p.key(Key::Up, Mods::NONE, None);
        assert_eq!(p.controls[0].field.choice, 2, "round to the last");
        p.key(Key::Up, Mods::NONE, None);
        p.key(Key::Char('o'), Mods::NONE, Some("o"));
        assert_eq!(
            p.answer,
            Some((Button::Ok, vec![(String::new(), "green".into())])),
            "o presses OK off a typing field; the ID"
        );
    }
}
