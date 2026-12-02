//! A document's content, whatever format it was written in: its blocks, and
//! the spans of text in them, each with its looks (docs/PLAN.md M17). The
//! formats are read into it (`md`; HTML by way of Markdown until 17.2), and
//! `layout` draws it. Nothing here is Markdown: inline formatting is held as
//! spans, not as syntax in strings.

pub mod html;
pub mod layout;
pub mod md;

use std::sync::Arc;

use crate::rich::Align;

/// The looks a span can have, together.
pub mod look {
    pub const STRONG: u16 = 1 << 0;
    pub const EM: u16 = 1 << 1;
    pub const CODE: u16 = 1 << 2;
    pub const STRIKE: u16 = 1 << 3;
    pub const HIGHLIGHT: u16 = 1 << 4;
    /// Drawn in subscript characters, where Unicode has them all.
    pub const SUB: u16 = 1 << 5;
    /// Drawn in superscript characters, where Unicode has them all.
    pub const SUP: u16 = 1 << 6;
    /// A footnote's reference. Its text is the note's label, a number
    /// once the document has counted its notes.
    pub const NOTE: u16 = 1 << 7;
    /// Shown only while its link's reference is undefined: the brackets of
    /// `[text][key]`, which then shows as written.
    pub const UNRESOLVED: u16 = 1 << 8;
    /// Text with a terminal's escape sequences in it (a program's colours),
    /// drawn as the terminal would draw it.
    pub const ESCAPED: u16 = 1 << 9;
}

/// Where a span links to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Link {
    Url(String),
    /// A reference, by its key: a link if the document defines the key
    /// (`[key]: url`, anywhere in it), otherwise none.
    Ref(String),
}

/// A stretch of text with its own looks.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Span {
    pub text: String,
    /// `look::` flags.
    pub look: u16,
    pub link: Option<Link>,
}

impl Span {
    pub fn plain(text: impl Into<String>) -> Span {
        Span { text: text.into(), look: 0, link: None }
    }
}

/// The text of `spans` with their looks left out (a footnote's reference
/// as its label).
pub fn text_of(spans: &[Span]) -> String {
    spans.iter().map(|s| s.text.as_str()).collect()
}

/// What a paragraph is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    Text,
    /// A list item: its indent and marker (`•`, `☐`, `3.`).
    Item(usize, String),
    Quote,
    /// A footnote's definition: its mark (`¹`).
    Footnote(String),
    /// A definition, under its term.
    Def,
    /// A paragraph of a GitHub alert (`> [!NOTE]`): its kind (`note`,
    /// `tip`, `important`, `warning`, `caution`) and whether it is the
    /// alert's first, which shows its title.
    Alert(String, bool),
}

/// The alerts GitHub draws as boxes.
pub const ALERTS: [&str; 5] = ["note", "tip", "important", "warning", "caution"];

/// `[!NOTE]` and the like, alone on a line (any case): the alert's kind.
pub fn alert_marker(line: &str) -> Option<String> {
    let name = line.trim().strip_prefix("[!")?.strip_suffix(']')?.to_ascii_lowercase();
    ALERTS.contains(&name.as_str()).then_some(name)
}

/// An alert's title: its kind, capitalised.
pub fn alert_title(name: &str) -> String {
    let mut c = name.chars();
    c.next().map(|f| f.to_ascii_uppercase().to_string() + c.as_str()).unwrap_or_default()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    /// A heading of level 1 to 6.
    Heading(u8, Vec<Span>),
    /// Its lines: one, unless hard breaks split it.
    Para(Kind, Vec<Vec<Span>>),
    Rule,
    /// A line of code, as it is.
    Code(String),
    /// A table's row: the table (counted from 0 in the region), whether it
    /// is the header, the columns' alignments, and its cells.
    Row {
        table: u32,
        head: bool,
        aligns: Arc<[Align]>,
        cells: Vec<Vec<Span>>,
    },
    /// An image on a line of its own: alt text, source, placement settings,
    /// and what shows if it can't be (its line, as text).
    Image {
        alt: String,
        src: String,
        settings: String,
        fallback: Vec<Span>,
    },
    Blank,
    /// A reference's definition: its key, and the url `Link::Ref(key)`
    /// links to.
    Reference(String, String),
    /// A line with escape sequences, written as it is in its class's style
    /// (`md-code`, `md-text`; none for a plain line).
    Raw(Option<&'static str>, Vec<u8>),
    /// The paragraph before is a definition's term.
    Term,
}

impl Block {
    /// Every span of text in the block.
    pub fn spans(&self) -> impl Iterator<Item = &Span> {
        let lines: Vec<&Vec<Span>> = match self {
            Block::Heading(_, t) => vec![t],
            Block::Para(_, lines) => lines.iter().collect(),
            Block::Row { cells, .. } => cells.iter().collect(),
            _ => Vec::new(),
        };
        lines.into_iter().flatten()
    }

    /// Every span of text in the block, to change.
    pub fn spans_mut(&mut self) -> impl Iterator<Item = &mut Span> {
        let lines: Vec<&mut Vec<Span>> = match self {
            Block::Heading(_, t) => vec![t],
            Block::Para(_, lines) => lines.iter_mut().collect(),
            Block::Row { cells, .. } => cells.iter_mut().collect(),
            _ => Vec::new(),
        };
        lines.into_iter().flatten()
    }
}

/// A list's bullets by nesting level.
pub const BULLETS: [&str; 3] = ["•", "◦", "▪"];

/// The formats a document can be read from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Format {
    #[default]
    Markdown,
    Html,
}

const SUP_FROM: &str = "0123456789+-=()abcdefghijklmnoprstuvwxyzABDEGHIJKLMNOPRTUVW";
const SUP_TO: &str = "⁰¹²³⁴⁵⁶⁷⁸⁹⁺⁻⁼⁽⁾ᵃᵇᶜᵈᵉᶠᵍʰⁱʲᵏˡᵐⁿᵒᵖʳˢᵗᵘᵛʷˣʸᶻᴬᴮᴰᴱᴳᴴᴵᴶᴷᴸᴹᴺᴼᴾᴿᵀᵁⱽᵂ";

/// `t` in superscript characters, if they all have one.
pub fn superscript(t: &str) -> Option<String> {
    map(t, SUP_FROM, SUP_TO)
}

/// `t` from superscript characters back, if they all are.
pub fn unsuperscript(t: &str) -> Option<String> {
    map(t, SUP_TO, SUP_FROM)
}

/// `t` in subscript characters, if they all have one.
pub fn subscript(t: &str) -> Option<String> {
    const FROM: &str = "0123456789+-=()aehijklmnoprstuvx";
    const TO: &str = "₀₁₂₃₄₅₆₇₈₉₊₋₌₍₎ₐₑₕᵢⱼₖₗₘₙₒₚᵣₛₜᵤᵥₓ";
    map(t, FROM, TO)
}

fn map(t: &str, from: &str, to: &str) -> Option<String> {
    t.chars().map(|c| from.chars().position(|f| f == c).and_then(|i| to.chars().nth(i))).collect()
}
