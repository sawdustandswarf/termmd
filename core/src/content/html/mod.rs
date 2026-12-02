//! HTML read into content: the part of HTML that termmd's Markdown renders
//! (docs/HTML.md), read straight into blocks and spans, each block with the
//! source lines it came from. It behaves as Markdown does: a tag outside
//! that part shows as its source, nested blocks are flattened, and an
//! `<img>` takes Markdown's image keys.
//!
//! It reads a line at a time (`Reader::line`), so an `OSC 7701 ; html`
//! region is shown as it arrives; a block is given when it ends.

use std::ops::Range;
use std::sync::Arc;

use super::{Block, Kind, Link, Span, look};
use crate::rich::Align;

mod write;

pub use write::write;

/// Bytes of an unfinished tag kept waiting for its `>`: past this it is text.
const MAX_TAG: usize = 64 << 10;

/// Image keys (`Spec::apply`) an `<img>` may carry as attributes.
const IMAGE_KEYS: [&str; 13] =
    ["place", "at", "fixed", "w", "h", "max-w", "max-h", "wrap", "gap", "min-text", "z", "opacity", "transparency"];

/// Containers with no look of their own, read as their content; these
/// break a paragraph.
const BLOCK_WRAPPERS: [&str; 14] = [
    "html",
    "body",
    "div",
    "section",
    "article",
    "main",
    "header",
    "footer",
    "nav",
    "aside",
    "figure",
    "figcaption",
    "address",
    "hgroup",
];
/// And these don't.
const INLINE_WRAPPERS: [&str; 5] = ["span", "thead", "tbody", "tfoot", "caption"];

/// The whole of `text` as blocks, each with its source lines.
pub fn read(text: &str) -> Vec<(Block, Range<usize>)> {
    let mut r = Reader::default();
    let mut out = Vec::new();
    for line in text.split('\n') {
        out.extend(r.line(line.strip_suffix('\r').unwrap_or(line)));
    }
    out.extend(r.finish());
    out
}

/// A piece of a block's inline content.
#[derive(Debug, Clone)]
enum Tok {
    /// Text with entities read, its spaces not yet collapsed.
    Text(String),
    /// A check box starting a list item: whether it's checked.
    Check(bool),
    /// An inline code span's text.
    Code(String),
    Open(Mark),
    Close(Mark),
    Break,
}

/// What an inline element gives its content.
#[derive(Debug, Clone, PartialEq)]
enum Mark {
    Look(u16),
    Link(String),
}

/// What the block being read is.
#[derive(Debug, Clone, PartialEq)]
enum Ctx {
    Para,
    Heading(u8, Option<String>),
    /// A list item: its indent, and its number in a numbered list.
    Item(usize, Option<u64>),
    Term,
    Def,
}

/// What was last given, so blocks are kept apart as Markdown needs.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Last {
    Nothing,
    Item,
    Term,
    Def,
    Other,
}

#[derive(Debug)]
struct List {
    ordered: bool,
    next: u64,
}

#[derive(Debug, Default)]
struct Table {
    rows: Vec<Vec<Vec<Span>>>,
    /// The first row's alignments: `l`, `r`, `c` or `-`.
    aligns: Vec<char>,
    row: Option<Vec<Vec<Span>>>,
    /// Inside a `<td>` or `<th>`.
    cell: bool,
    /// Tables inside this one, read as their cells' text.
    nested: usize,
    /// Text outside its cells (a caption): a paragraph after it.
    stray: Vec<Tok>,
}

#[derive(Debug, Default)]
struct Pre {
    text: String,
}

/// Reads HTML a line at a time; each call gives the blocks that ended, each
/// with its source lines.
#[derive(Debug)]
pub struct Reader {
    /// Unread input: an unfinished tag or comment.
    pending: String,
    out: Vec<(Block, Range<usize>)>,
    /// Lines read, and the first no block has taken.
    fed: usize,
    from: usize,
    /// Tables in the region so far: the next one's number.
    tables: u32,
    /// The last block given was a plain paragraph (a term, if a definition
    /// follows).
    after_text: bool,
    inline: Vec<Tok>,
    ctx: Ctx,
    lists: Vec<List>,
    quote: usize,
    /// The open quote is a GitHub alert (its first line `[!NOTE]`): its kind.
    alert: Option<String>,
    pre: Option<Pre>,
    table: Option<Table>,
    /// Open links: whether each has a `href`.
    links: Vec<bool>,
    /// Inside `<code>`: its text so far.
    code: Option<String>,
    last: Last,
    /// Inside `<head>`: nothing shows until `</head>`.
    head: bool,
    /// Inside `<script>` or `<style>`: shown as source, to its end tag.
    source: Option<&'static str>,
    /// Inside an inline `<svg>`: its source so far, and how many `<svg>`s
    /// are open in it.
    svg: Option<(String, usize)>,
    /// The page's style sheets so far, `<head>`'s too: given to each inline
    /// SVG, which may use their rules and custom properties.
    css: String,
}

impl Default for Reader {
    fn default() -> Reader {
        Reader {
            pending: String::new(),
            out: Vec::new(),
            fed: 0,
            from: 0,
            tables: 0,
            after_text: false,
            inline: Vec::new(),
            ctx: Ctx::Para,
            lists: Vec::new(),
            quote: 0,
            alert: None,
            pre: None,
            table: None,
            links: Vec::new(),
            code: None,
            last: Last::Nothing,
            head: false,
            source: None,
            svg: None,
            css: String::new(),
        }
    }
}

impl Reader {
    /// The reader for a new section of a document: its tables number on
    /// from `tables`.
    pub fn section(tables: u32) -> Reader {
        Reader { tables, ..Reader::default() }
    }

    /// The next section's tables number on from this.
    pub fn tables(&self) -> u32 {
        self.tables
    }

    /// One line of HTML (without its newline): the blocks it ended.
    pub fn line(&mut self, line: &str) -> Vec<(Block, Range<usize>)> {
        self.pending.push_str(line);
        self.pending.push('\n');
        self.fed += 1;
        self.read();
        std::mem::take(&mut self.out)
    }

    /// The end of the input: what is still open, ended.
    pub fn finish(&mut self) -> Vec<(Block, Range<usize>)> {
        let rest = std::mem::take(&mut self.pending);
        if !rest.is_empty() {
            self.text(&rest);
        }
        self.source = None;
        if self.pre.is_some() {
            self.end_pre();
        }
        if self.table.is_some() {
            self.end_table();
        }
        self.flush();
        std::mem::take(&mut self.out)
    }

    fn read(&mut self) {
        let input = std::mem::take(&mut self.pending);
        let mut at = 0;
        while at < input.len() {
            let rest = &input[at..];
            if let Some((text, depth)) = &mut self.svg {
                // An inline SVG: its source as it is, to its own end tag.
                let open = find_ci(rest, "<svg");
                let close = find_ci(rest, "</svg");
                let next = match (open, close) {
                    (Some(o), Some(c)) => Some((o.min(c), o < c)),
                    (Some(o), None) => Some((o, true)),
                    (None, Some(c)) => Some((c, false)),
                    (None, None) => None,
                };
                let Some((i, opens)) = next else {
                    text.push_str(rest);
                    break;
                };
                let Some(e) = tag_end(&rest[i..]) else {
                    text.push_str(&rest[..i]);
                    self.pending = rest[i..].to_owned();
                    return;
                };
                text.push_str(&rest[..i + e]);
                at += i + e;
                if opens {
                    *depth += !rest[i..i + e].ends_with("/>") as usize;
                } else {
                    *depth -= 1;
                    if *depth == 0 {
                        let (text, _) = self.svg.take().expect("in an svg");
                        self.svg_image(&text);
                    }
                }
                continue;
            }
            if let Some(end) = self.source {
                // Script or style: its text as it is, to the end tag.
                let Some(i) = find_ci(rest, &format!("</{end}")) else {
                    if end == "style" {
                        self.css.push_str(rest);
                    }
                    self.source_text(rest);
                    break;
                };
                if end == "style" {
                    self.css.push_str(&rest[..i]);
                }
                self.source_text(&rest[..i]);
                self.source = None;
                at += i;
                continue;
            }
            let Some(lt) = rest.find('<') else {
                self.text(rest);
                break;
            };
            self.text(&rest[..lt]);
            at += lt;
            let rest = &input[at..];
            if rest.starts_with("<!--") {
                match rest.find("-->") {
                    Some(e) => at += e + 3,
                    None if rest.len() < MAX_TAG => {
                        self.pending = rest.to_owned();
                        return;
                    }
                    None => at += 4,
                }
                continue;
            }
            let next = rest[1..].chars().next();
            if !next.is_some_and(|c| c.is_ascii_alphabetic() || matches!(c, '/' | '!' | '?')) {
                self.text("<");
                at += 1;
                continue;
            }
            match tag_end(rest) {
                Some(e) => {
                    self.tag(&rest[..e]);
                    at += e;
                }
                None if rest.len() < MAX_TAG => {
                    self.pending = rest.to_owned();
                    return;
                }
                None => {
                    self.text("<");
                    at += 1;
                }
            }
        }
    }

    fn text(&mut self, raw: &str) {
        if !raw.is_empty() {
            self.literal(&entities(raw));
        }
    }

    /// Text as it is: to the fence, the code span or the block.
    fn literal(&mut self, text: &str) {
        if text.is_empty() || self.head {
            return;
        }
        if let Some(pre) = &mut self.pre {
            pre.text.push_str(text);
        } else if let Some(code) = &mut self.code {
            code.push_str(text);
        } else {
            self.inline.push(Tok::Text(text.to_owned()));
        }
    }

    fn source_text(&mut self, raw: &str) {
        let raw = raw.to_owned();
        self.literal(&raw);
    }

    fn tag(&mut self, source: &str) {
        let Some(tag) = Tag::parse(source) else {
            // `<!DOCTYPE>`, `<?xml?>`: not content.
            return;
        };
        let name = tag.name.as_str();
        if self.head {
            if tag.close && name == "head" {
                self.head = false;
            } else if !tag.close && !tag.empty && name == "style" {
                // Not shown, but kept for inline SVGs.
                self.source = Some("style");
            }
            return;
        }
        if let Some(pre) = &mut self.pre {
            // In `<pre>`, tags are dropped: code shows text only.
            match (name, tag.close) {
                ("pre", true) => self.end_pre(),
                ("br", false) => pre.text.push('\n'),
                _ => {}
            }
            return;
        }
        if self.code.is_some() {
            // A code span shows text only.
            if tag.close && name == "code" {
                let code = self.code.take().unwrap_or_default();
                self.inline.push(Tok::Code(code));
            }
            return;
        }
        if tag.close {
            self.close(name, source);
        } else {
            self.open(&tag, source);
        }
    }

    fn open(&mut self, tag: &Tag, source: &str) {
        let name = tag.name.as_str();
        match name {
            "head" => self.head = !tag.empty,
            "script" | "style" => {
                self.source_text(source);
                if !tag.empty {
                    self.source = Some(if name == "script" { "script" } else { "style" });
                }
            }
            "p" | "dl" => self.flush(),
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                self.flush();
                self.ctx = Ctx::Heading(name.as_bytes()[1] - b'0', tag.attr("id").map(str::to_owned));
            }
            "br" => self.inline.push(Tok::Break),
            "hr" => {
                self.flush();
                self.give(Last::Other, Block::Rule);
            }
            "blockquote" => {
                self.flush();
                self.quote += 1;
            }
            "pre" => {
                self.flush();
                self.pre = Some(Pre::default());
            }
            "ul" | "ol" => {
                self.flush();
                let next = tag.attr("start").and_then(|s| s.trim().parse().ok()).unwrap_or(1);
                self.lists.push(List { ordered: name == "ol", next });
            }
            "li" => {
                self.flush();
                let indent = self.lists.len().saturating_sub(1) * 2;
                let number = match self.lists.last_mut() {
                    Some(l) if l.ordered => {
                        let n = tag.attr("value").and_then(|v| v.trim().parse().ok()).unwrap_or(l.next);
                        l.next = n + 1;
                        Some(n)
                    }
                    _ => None,
                };
                self.ctx = Ctx::Item(indent, number);
            }
            "input" if tag.attr("type").is_some_and(|t| t.eq_ignore_ascii_case("checkbox")) => {
                // A check box starting a list item: `[ ]` or `[x]`.
                let blank = self.inline.iter().all(|t| matches!(t, Tok::Text(s) if s.trim_ascii().is_empty()));
                if matches!(self.ctx, Ctx::Item(..)) && blank {
                    self.inline.clear();
                    self.inline.push(Tok::Check(tag.has("checked")));
                } else {
                    self.source_text(source);
                }
            }
            "dt" => {
                self.flush();
                self.ctx = Ctx::Term;
            }
            "dd" => {
                self.flush();
                self.ctx = Ctx::Def;
            }
            "table" => match &mut self.table {
                Some(t) => t.nested += 1,
                None => {
                    self.flush();
                    self.table = Some(Table::default());
                }
            },
            "tr" if self.table.as_ref().is_some_and(|t| t.nested == 0) => {
                self.end_row();
                if let Some(t) = &mut self.table {
                    t.row = Some(Vec::new());
                }
            }
            "td" | "th" if self.table.as_ref().is_some_and(|t| t.nested == 0) => {
                self.end_cell();
                // Text before the first cell is the caption's, or stray: it
                // goes after the table.
                let t = self.table.as_mut().expect("a table");
                let row = t.row.get_or_insert_with(Vec::new);
                if t.rows.is_empty() {
                    let at = row.len();
                    let align = match tag.attr("align").map(str::to_ascii_lowercase).as_deref() {
                        Some("left") => 'l',
                        Some("right") => 'r',
                        Some("center" | "centre") => 'c',
                        _ => '-',
                    };
                    t.aligns.resize(at + 1, '-');
                    t.aligns[at] = align;
                }
                t.cell = true;
                let before = std::mem::take(&mut self.inline);
                if before.iter().any(|x| !matches!(x, Tok::Text(s) if s.trim_ascii().is_empty())) {
                    t.stray.extend(before);
                }
            }
            "tr" | "td" | "th" if self.table.is_some() => self.inline.push(Tok::Text(" ".into())),
            "img" => self.image(tag),
            "svg" if tag.empty => self.svg_image(source),
            "svg" => self.svg = Some((source.to_owned(), 1)),
            "a" => match tag.attr("href") {
                Some(href) => {
                    self.inline.push(Tok::Open(Mark::Link(url(href))));
                    self.links.push(true);
                }
                None => self.links.push(false),
            },
            "code" if !tag.empty => self.code = Some(String::new()),
            n => match span(n) {
                Some(look) => self.inline.push(Tok::Open(Mark::Look(look))),
                None if BLOCK_WRAPPERS.contains(&n) => self.flush(),
                None if INLINE_WRAPPERS.contains(&n) => {}
                None => self.source_text(source),
            },
        }
    }

    fn close(&mut self, name: &str, source: &str) {
        match name {
            "head" | "br" | "hr" | "img" | "input" | "tr" | "thead" | "tbody" | "tfoot" => {
                if name == "tr" && self.table.as_ref().is_some_and(|t| t.nested == 0) {
                    self.end_row();
                }
            }
            "p" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "li" | "dt" | "dd" | "dl" => self.flush(),
            "blockquote" => {
                self.flush();
                self.quote = self.quote.saturating_sub(1);
                if self.quote == 0 {
                    self.alert = None;
                }
            }
            "ul" | "ol" => {
                self.flush();
                self.lists.pop();
                // The next list is another, not more of this one.
                if self.lists.is_empty() && self.last == Last::Item {
                    self.last = Last::Other;
                }
            }
            "table" => match &mut self.table {
                Some(t) if t.nested > 0 => t.nested -= 1,
                Some(_) => self.end_table(),
                None => {}
            },
            "td" | "th" => {
                if self.table.as_ref().is_some_and(|t| t.nested == 0) {
                    self.end_cell();
                }
            }
            "a" => {
                if self.links.pop() == Some(true) {
                    self.inline.push(Tok::Close(Mark::Link(String::new())));
                }
            }
            n => match span(n) {
                Some(look) => self.inline.push(Tok::Close(Mark::Look(look))),
                None if BLOCK_WRAPPERS.contains(&n) => self.flush(),
                None if INLINE_WRAPPERS.contains(&n) => {}
                None => self.source_text(source),
            },
        }
    }

    /// An image: a block of its own, as Markdown has it; in a table cell,
    /// its alt text.
    fn image(&mut self, tag: &Tag) {
        let alt = tag.attr("alt").unwrap_or("");
        if self.table.as_ref().is_some_and(|t| t.cell) {
            self.inline.push(Tok::Text(alt.to_owned()));
            return;
        }
        let Some(src) = tag.attr("src") else {
            self.inline.push(Tok::Text(alt.to_owned()));
            return;
        };
        let settings: Vec<String> = tag
            .attrs
            .iter()
            .filter(|(k, v)| IMAGE_KEYS.contains(&k.as_str()) && !v.is_empty() && !v.contains(['}', ' ']))
            .map(|(k, v)| format!("{k}={v}"))
            .collect();
        self.image_block(collapse(alt), src.replace(['<', '>', '\n'], ""), settings.join(" "));
    }

    /// An inline SVG, as an image whose source is a `data:` URL.
    fn svg_image(&mut self, source: &str) {
        if self.table.as_ref().is_some_and(|t| t.cell) {
            return;
        }
        // The page's styles go in, just inside the `<svg>`.
        let source = match tag_end(source) {
            Some(e) if !self.css.trim().is_empty() && !source[..e].ends_with("/>") => {
                let css = self.css.replace("]]>", "]]]]><![CDATA[>");
                format!("{}<style><![CDATA[{css}]]></style>{}", &source[..e], &source[e..])
            }
            _ => source.to_owned(),
        };
        let src = format!("data:image/svg+xml;base64,{}", base64(source.as_bytes()));
        self.image_block(String::new(), src, String::new());
    }

    /// An image's block: the paragraph so far ends, and what follows is a
    /// paragraph again. If it can't be shown, its alt text links to it.
    fn image_block(&mut self, alt: String, src: String, settings: String) {
        let mut fallback = Vec::new();
        if !alt.is_empty() {
            fallback.push(Span { link: Some(Link::Url(src.clone())), ..Span::plain(alt.clone()) });
        }
        if !settings.is_empty() {
            fallback.push(Span::plain(format!("{{{settings}}}")));
        }
        let ctx = self.ctx.clone();
        self.flush();
        self.give(Last::Other, Block::Image { alt, src, settings, fallback });
        if matches!(ctx, Ctx::Item(..)) {
            self.ctx = Ctx::Para;
        }
    }

    /// A `<pre>`: a line of code each of its lines.
    fn end_pre(&mut self) {
        let Some(pre) = self.pre.take() else { return };
        let text = pre.text.strip_prefix('\n').unwrap_or(&pre.text);
        let text = text.strip_suffix('\n').unwrap_or(text);
        for (i, line) in text.split('\n').enumerate() {
            let line = line.strip_suffix('\r').unwrap_or(line);
            let block = if line.contains('\x1b') {
                Block::Raw(Some("md-code"), line.as_bytes().to_vec())
            } else {
                Block::Code(line.to_owned())
            };
            if i == 0 {
                self.give(Last::Other, block);
            } else {
                self.push(block);
            }
        }
    }

    fn end_cell(&mut self) {
        let Some(t) = &mut self.table else { return };
        if !std::mem::take(&mut t.cell) {
            return;
        }
        let cell = joined(spans(&std::mem::take(&mut self.inline)));
        let t = self.table.as_mut().expect("a table");
        t.row.get_or_insert_with(Vec::new).push(cell);
    }

    fn end_row(&mut self) {
        self.end_cell();
        let Some(t) = &mut self.table else { return };
        if let Some(row) = t.row.take()
            && !row.is_empty()
        {
            t.rows.push(row);
        }
    }

    /// A table: its rows, the first the header; columns as many as the
    /// widest row has.
    fn end_table(&mut self) {
        self.end_row();
        let Some(Table { rows, aligns, stray, .. }) = self.table.take() else { return };
        let cols = rows.iter().map(Vec::len).max().unwrap_or(0);
        if cols > 0 {
            let table = self.tables;
            self.tables += 1;
            let aligns: Arc<[Align]> = (0..cols)
                .map(|i| match aligns.get(i) {
                    Some('r') => Align::Right,
                    Some('c') => Align::Center,
                    _ => Align::Left,
                })
                .collect();
            for (i, mut cells) in rows.into_iter().enumerate() {
                cells.resize(cols, Vec::new());
                let row = Block::Row { table, head: i == 0, aligns: aligns.clone(), cells };
                if i == 0 {
                    self.give(Last::Other, row);
                } else {
                    self.push(row);
                }
            }
        }
        // A caption or stray text: a paragraph after it.
        let mut stray = stray;
        stray.append(&mut self.inline);
        self.inline = stray;
        self.flush();
    }

    /// The block being read, ended and given.
    fn flush(&mut self) {
        if let Some(code) = self.code.take() {
            self.inline.push(Tok::Code(code));
        }
        for open in std::mem::take(&mut self.links) {
            if open {
                self.inline.push(Tok::Close(Mark::Link(String::new())));
            }
        }
        let ctx = std::mem::replace(&mut self.ctx, Ctx::Para);
        if self.table.is_some() && !self.inline.is_empty() {
            // Inside a table, outside its cells: kept for after it.
            if !matches!(ctx, Ctx::Para) {
                self.ctx = ctx;
            }
            return;
        }
        // A check box starts a bulleted item: its marker.
        let checked = match (&ctx, self.inline.first()) {
            (Ctx::Item(_, None), Some(Tok::Check(c))) => Some(*c),
            _ => None,
        };
        if checked.is_some() {
            self.inline.remove(0);
        }
        let mut lines = spans(&std::mem::take(&mut self.inline));
        if lines.is_empty() {
            return;
        }
        let text = match (self.quote > 0, &self.alert) {
            (false, _) => Kind::Text,
            (true, Some(name)) => Kind::Alert(name.clone(), false),
            (true, None) => {
                let first: String = lines[0].iter().map(|s| s.text.as_str()).collect();
                match super::alert_marker(&first).filter(|_| matches!(ctx, Ctx::Para)) {
                    Some(name) => {
                        lines.remove(0);
                        self.alert = Some(name.clone());
                        Kind::Alert(name, true)
                    }
                    None => Kind::Quote,
                }
            }
        };
        match ctx {
            Ctx::Heading(level, _) => self.give(Last::Other, Block::Heading(level, joined(lines))),
            Ctx::Item(indent, number) => {
                let marker = match (number, checked) {
                    (Some(n), _) => format!("{n}."),
                    (None, Some(true)) => "☑".into(),
                    (None, Some(false)) => "☐".into(),
                    (None, None) => super::BULLETS[indent / 2 % super::BULLETS.len()].into(),
                };
                self.give(Last::Item, Block::Para(Kind::Item(indent, marker), lines));
            }
            Ctx::Term => self.give(Last::Term, Block::Para(text, lines)),
            Ctx::Def => {
                // Under its term, as Markdown's `: ` after a paragraph.
                if self.last == Last::Term && self.after_text {
                    self.push_empty(Block::Term);
                }
                self.give(Last::Def, Block::Para(Kind::Def, lines));
            }
            Ctx::Para => self.give(Last::Other, Block::Para(text, lines)),
        }
    }

    /// A new block, apart from the last as Markdown would have it: a blank
    /// between them, except between list items and between a term and its
    /// definitions.
    fn give(&mut self, last: Last, block: Block) {
        let together =
            matches!((self.last, last), (Last::Item, Last::Item) | (Last::Term, Last::Def) | (Last::Def, Last::Def));
        if self.last != Last::Nothing && !together {
            self.push_empty(Block::Blank);
        }
        self.push(block);
        self.last = last;
    }

    /// A block that takes the source lines read since the last.
    fn push(&mut self, block: Block) {
        self.after_text = matches!(block, Block::Para(Kind::Text, _));
        let range = self.from.min(self.fed)..self.fed;
        self.from = self.fed;
        self.out.push((block, range));
    }

    /// A block with no source lines of its own.
    fn push_empty(&mut self, block: Block) {
        self.after_text = false;
        self.out.push((block, self.from..self.from));
    }
}

/// An inline element's look.
fn span(name: &str) -> Option<u16> {
    Some(match name {
        "strong" | "b" => look::STRONG,
        "em" | "i" => look::EM,
        "del" | "s" => look::STRIKE,
        "mark" => look::HIGHLIGHT,
        "sub" => look::SUB,
        "sup" => look::SUP,
        _ => return None,
    })
}

/// A block's inline content as lines of spans (more than one after
/// `<br>`): spaces collapsed, and spaces just inside an element moved out of
/// it. An element with no text gives nothing.
fn spans(toks: &[Tok]) -> Vec<Vec<Span>> {
    let mut lines = Vec::new();
    let mut line: Vec<Span> = Vec::new();
    // Elements open with text in them, and those opened since the last
    // text: theirs from the next text on.
    let mut active: Vec<Mark> = Vec::new();
    let mut opens: Vec<Mark> = Vec::new();
    let mut space = false;
    let style = |active: &[Mark]| {
        let mut l = 0;
        let mut link = None;
        for m in active {
            match m {
                Mark::Look(x) => l |= x,
                Mark::Link(url) => link = Some(Link::Url(url.clone())),
            }
        }
        (l, link)
    };
    for t in toks {
        match t {
            Tok::Text(s) | Tok::Code(s) => {
                let collapsed = collapse(s);
                if collapsed.is_empty() {
                    continue;
                }
                let lead = collapsed.starts_with(' ');
                // Collapsed, its white space is ' ': others (a figure space) are text.
                let body = collapsed.trim_start_matches(' ');
                space |= lead;
                if body.is_empty() {
                    continue;
                }
                if space && !line.is_empty() && !line.last().is_some_and(|s: &Span| s.text.ends_with(' ')) {
                    let (l, link) = style(&active);
                    add(&mut line, " ", l, link);
                }
                active.append(&mut opens);
                let trail = body.ends_with(' ');
                let body = body.trim_end_matches(' ');
                let (mut l, link) = style(&active);
                if matches!(t, Tok::Code(_)) {
                    l |= look::CODE;
                }
                if body.contains('\x1b') {
                    l |= look::ESCAPED;
                }
                add(&mut line, body, l, link);
                space = trail;
            }
            Tok::Check(checked) => {
                active.append(&mut opens);
                let (l, link) = style(&active);
                add(&mut line, if *checked { "[x] " } else { "[ ] " }, l, link);
                space = false;
            }
            Tok::Open(m) => opens.push(m.clone()),
            Tok::Close(m) => {
                let same = |a: &Mark| matches!((a, m), (Mark::Link(_), Mark::Link(_))) || a == m;
                if opens.last().is_some_and(same) {
                    opens.pop();
                } else if let Some(i) = active.iter().rposition(same) {
                    active.remove(i);
                }
            }
            Tok::Break => {
                opens.clear();
                lines.push(trimmed(std::mem::take(&mut line)));
                space = false;
            }
        }
    }
    lines.push(trimmed(line));
    while lines.last().is_some_and(Vec::is_empty) {
        lines.pop();
    }
    while lines.first().is_some_and(Vec::is_empty) {
        lines.remove(0);
    }
    lines
}

/// `text` on the end of `line`: on its last span if it looks the same.
fn add(line: &mut Vec<Span>, text: &str, look: u16, link: Option<Link>) {
    match line.last_mut() {
        Some(s) if s.look == look && s.link == link => s.text.push_str(text),
        _ => line.push(Span { text: text.to_owned(), look, link }),
    }
}

/// A line without white space at its ends.
fn trimmed(mut line: Vec<Span>) -> Vec<Span> {
    if let Some(s) = line.first_mut() {
        s.text = s.text.trim_start_matches(' ').to_owned();
    }
    if let Some(s) = line.last_mut() {
        s.text = s.text.trim_end_matches(' ').to_owned();
    }
    line.retain(|s| !s.text.is_empty());
    line
}

/// Lines as one, a space between them.
fn joined(lines: Vec<Vec<Span>>) -> Vec<Span> {
    let mut out = Vec::new();
    for (i, line) in lines.into_iter().enumerate() {
        if i > 0 {
            add(&mut out, " ", 0, None);
        }
        for s in line {
            add(&mut out, &s.text, s.look, s.link);
        }
    }
    out
}

/// Runs of white space as one space (no-break spaces kept).
fn collapse(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut space = false;
    for c in s.chars() {
        if c.is_ascii_whitespace() {
            space = true;
        } else {
            if space {
                out.push(' ');
                space = false;
            }
            out.push(c);
        }
    }
    if space {
        out.push(' ');
    }
    out
}

/// Standard base64, padded.
fn base64(b: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            if i <= c.len() {
                out.push(A[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// A link's address, spaces and parentheses escaped.
fn url(href: &str) -> String {
    href.trim().replace(' ', "%20").replace('(', "%28").replace(')', "%29")
}

/// Where `needle` (ASCII) is in `hay`, ignoring case.
fn find_ci(hay: &str, needle: &str) -> Option<usize> {
    let (h, n) = (hay.as_bytes(), needle.as_bytes());
    (0..=h.len().checked_sub(n.len())?).find(|&i| h[i..i + n.len()].eq_ignore_ascii_case(n))
}

/// The end of the tag at the start of `s` (just past its `>`), quotes
/// respected.
fn tag_end(s: &str) -> Option<usize> {
    let mut quote = None;
    for (i, c) in s.char_indices().skip(1) {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(c),
            (None, '>') => return Some(i + 1),
            _ => {}
        }
    }
    None
}

/// The entities read: `&lt; &gt; &amp; &quot; &apos; &nbsp;` and numeric
/// ones. Any other is shown as written.
fn entities(s: &str) -> String {
    if !s.contains('&') {
        return s.to_owned();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let end = rest.find(';').filter(|&e| e <= 10);
        let named = end.and_then(|e| match &rest[1..e] {
            "lt" => Some('<'),
            "gt" => Some('>'),
            "amp" => Some('&'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some('\u{a0}'),
            n => {
                let n = n.strip_prefix('#')?;
                let v = match n.strip_prefix(['x', 'X']) {
                    Some(h) => u32::from_str_radix(h, 16).ok()?,
                    None => n.parse().ok()?,
                };
                Some(char::from_u32(v).filter(|&c| c != '\0').unwrap_or('\u{fffd}'))
            }
        });
        match (named, end) {
            (Some(c), Some(e)) => {
                out.push(c);
                rest = &rest[e + 1..];
            }
            _ => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// A tag: its name (lower case), attributes (names lower case, values with
/// entities read), and whether it closes or closes itself.
#[derive(Debug)]
struct Tag {
    name: String,
    attrs: Vec<(String, String)>,
    close: bool,
    empty: bool,
}

impl Tag {
    /// `None` for a declaration or processing instruction.
    fn parse(source: &str) -> Option<Tag> {
        let inner = source.strip_prefix('<')?.strip_suffix('>')?;
        if inner.starts_with(['!', '?']) {
            return None;
        }
        let (close, inner) = match inner.strip_prefix('/') {
            Some(i) => (true, i),
            None => (false, inner),
        };
        let (inner, slash) = match inner.trim_end().strip_suffix('/') {
            Some(i) => (i, true),
            None => (inner, false),
        };
        let name_end = inner.find(|c: char| c.is_ascii_whitespace()).unwrap_or(inner.len());
        let name = inner[..name_end].to_ascii_lowercase();
        let mut attrs = Vec::new();
        let mut rest = inner[name_end..].trim_start();
        while !rest.is_empty() {
            let end = rest.find(|c: char| c.is_ascii_whitespace() || c == '=').unwrap_or(rest.len());
            let key = rest[..end].to_ascii_lowercase();
            rest = rest[end..].trim_start();
            let value = match rest.strip_prefix('=') {
                Some(r) => {
                    let r = r.trim_start();
                    let (v, after) = match r.chars().next() {
                        Some(q @ ('"' | '\'')) => match r[1..].find(q) {
                            Some(e) => (&r[1..1 + e], &r[e + 2..]),
                            None => (&r[1..], ""),
                        },
                        _ => {
                            let e = r.find(|c: char| c.is_ascii_whitespace()).unwrap_or(r.len());
                            (&r[..e], &r[e..])
                        }
                    };
                    rest = after.trim_start();
                    entities(v)
                }
                None => String::new(),
            };
            if !key.is_empty() {
                attrs.push((key, value));
            } else {
                // A stray `=`: past it.
                rest = rest.get(1..).unwrap_or("");
            }
        }
        let empty = slash || matches!(name.as_str(), "br" | "hr" | "img" | "input" | "meta" | "link");
        Some(Tag { name, attrs, close, empty })
    }

    fn attr(&self, key: &str) -> Option<&str> {
        self.attrs.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }

    fn has(&self, key: &str) -> bool {
        self.attrs.iter().any(|(k, _)| k == key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // What Markdown reads from the same: the spans to expect.
    use crate::content::md::text as md;

    fn blocks(html: &str) -> Vec<Block> {
        read(html).into_iter().map(|(b, _)| b).collect()
    }

    fn para(kind: Kind, lines: &[&str]) -> Block {
        Block::Para(kind, lines.iter().map(|l| md(l)).collect())
    }

    fn plain(text: &str) -> Block {
        Block::Para(Kind::Text, vec![vec![Span::plain(text)]])
    }

    #[test]
    fn blocks_read() {
        assert_eq!(
            blocks("<h2 id=x>Title</h2><p>One\ntwo</p><p>Three</p>"),
            [Block::Heading(2, md("Title")), Block::Blank, plain("One two"), Block::Blank, plain("Three")]
        );
        assert_eq!(
            blocks("<hr><blockquote><p>Said</p></blockquote>"),
            [Block::Rule, Block::Blank, para(Kind::Quote, &["Said"])]
        );
        assert_eq!(blocks("a<br>b"), [para(Kind::Text, &["a", "b"])]);
    }

    #[test]
    fn spans_read() {
        assert_eq!(
            blocks("<p>a <b>bold </b>and<i> it</i> <code>x*y</code> <a href=\"/p q\">link</a></p>"),
            [para(Kind::Text, &["a **bold** and *it* `x*y` [link](/p%20q)"])]
        );
        assert_eq!(
            blocks("<p><del>no</del><mark>hi</mark>H<sub>2</sub>x<sup>2</sup></p>"),
            [para(Kind::Text, &["~~no~~==hi==H~2~x^2^"])]
        );
        assert_eq!(blocks("<p><b></b>x</p>"), [plain("x")]);
        // An element across a break, and one never closed, still apply.
        assert_eq!(blocks("<p><b>a<br>b</p>"), [para(Kind::Text, &["**a**", "**b**"])]);
    }

    #[test]
    fn text_stays_text() {
        assert_eq!(blocks("<p>*not* &lt;b&gt; &amp; # 1. :x:</p>"), [plain("*not* <b> & # 1. :x:")]);
        assert_eq!(blocks("<p>- a</p><p>2. b</p>"), [plain("- a"), Block::Blank, plain("2. b")]);
        assert_eq!(blocks("<p>&#65;&#x42;&nbsp;&copy;</p>"), [plain("AB\u{a0}&copy;")]);
    }

    #[test]
    fn lists() {
        let item = |indent: usize, marker: &str, text: &str| para(Kind::Item(indent, marker.into()), &[text]);
        assert_eq!(
            blocks(
                "<ul><li>a<ul><li>b</li></ul></li><li><input type=checkbox checked> c</li></ul><ol start=3><li>d<li>e</ol>"
            ),
            [
                item(0, "•", "a"),
                item(2, "◦", "b"),
                item(0, "☑", "c"),
                Block::Blank,
                item(0, "3.", "d"),
                item(0, "4.", "e"),
            ]
        );
        assert_eq!(
            blocks("<dl><dt>Term</dt><dd>Means</dd></dl>"),
            [plain("Term"), Block::Term, para(Kind::Def, &["Means"])]
        );
    }

    #[test]
    fn code() {
        let code = |s: &str| Block::Code(s.into());
        assert_eq!(
            blocks("<pre><code class=\"language-rust\">fn x() {\n    &lt;a&gt;\n}\n</code></pre>"),
            [code("fn x() {"), code("    <a>"), code("}")]
        );
    }

    #[test]
    fn tables() {
        let aligns: Arc<[Align]> = vec![Align::Left, Align::Right].into();
        let row = |head: bool, cells: Vec<Vec<Span>>| Block::Row { table: 0, head, aligns: aligns.clone(), cells };
        assert_eq!(
            blocks("<table><tr><th>A</th><th align=right>B</th></tr><tr><td>1|2</td><td><b>3</b></td></tr></table>"),
            [row(true, vec![md("A"), md("B")]), row(false, vec![vec![Span::plain("1|2")], md("**3**")])]
        );
    }

    #[test]
    fn images() {
        assert_eq!(
            blocks("<p>Look<img src=\"a b.png\" alt=Pic w=50% class=x>after</p>"),
            [
                plain("Look"),
                Block::Blank,
                Block::Image {
                    alt: "Pic".into(),
                    src: "a b.png".into(),
                    settings: "w=50%".into(),
                    fallback: md("[Pic](<a b.png>){w=50%}"),
                },
                Block::Blank,
                plain("after"),
            ]
        );
    }

    #[test]
    fn outside_the_part_read() {
        assert_eq!(
            blocks(
                "<!DOCTYPE html><html><head><title>T</title></head><body><!-- c --><div><p>a <u>b</u></p></div></body></html>"
            ),
            [plain("a <u>b</u>")]
        );
        assert_eq!(blocks("<script>if (a < b) x();</script>"), [plain("<script>if (a < b) x();</script>")]);
        assert_eq!(blocks("a < b"), [plain("a < b")]);
    }

    fn svg_of(block: &Block) -> String {
        let Block::Image { src, .. } = block else { panic!("{block:?}") };
        let data = src.strip_prefix("data:image/svg+xml;base64,").unwrap();
        String::from_utf8(crate::term::base64_for_test(data.as_bytes()).unwrap()).unwrap()
    }

    #[test]
    fn inline_svg_is_an_image() {
        let b = blocks("<p>Look</p><svg viewBox=\"0 0 2 1\">\n<svg/><rect width=\"1\"/></svg><p>after</p>");
        assert_eq!((&b[0], &b[4]), (&plain("Look"), &plain("after")));
        assert_eq!(svg_of(&b[2]), "<svg viewBox=\"0 0 2 1\">\n<svg/><rect width=\"1\"/></svg>");
        assert_eq!(base64(b"ab"), "YWI=");
    }

    #[test]
    fn inline_svg_gets_the_page_styles() {
        let b = blocks("<html><head><style>:root { --fg: red }</style></head><body><svg><rect/></svg></body></html>");
        assert_eq!(svg_of(&b[0]), "<svg><style><![CDATA[:root { --fg: red }]]></style><rect/></svg>");
    }

    #[test]
    fn figure_spaces_are_text() {
        // Numbers lined up on the point, as primlib's pages pad them.
        let rows = blocks(
            "<table><tr><th>v</th></tr><tr><td>\u{2007}5\u{2008}\u{2007}</td></tr>\
             <tr><td><code>\u{2007}30</code></td></tr></table>",
        );
        let cell = |i: usize| match &rows[i] {
            Block::Row { cells, .. } => cells[0].clone(),
            b => panic!("{b:?}"),
        };
        assert_eq!(cell(1), vec![Span::plain("\u{2007}5\u{2008}\u{2007}")]);
        assert_eq!(cell(2), md("`\u{2007}30`"));
    }

    #[test]
    fn a_line_at_a_time() {
        let mut r = Reader::default();
        assert!(r.line("<p>one <a").is_empty());
        assert!(r.line("href=x>two</a>").is_empty());
        assert_eq!(r.line("</p><p>"), [(para(Kind::Text, &["one [two](x)"]), 0..3)]);
        assert_eq!(r.finish(), []);
    }

    #[test]
    fn source_lines() {
        let ranges: Vec<Range<usize>> =
            read("<h1>A</h1>\n<p>b\nc</p>\n\n<p>d</p>").into_iter().map(|(_, r)| r).collect();
        assert_eq!(ranges, [0..1, 1..1, 1..3, 3..3, 3..5]);
    }
}
