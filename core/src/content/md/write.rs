//! Content written as Markdown: blocks back to Markdown that reads as the
//! same blocks (docs/PLAN.md 17.3). Text is escaped where Markdown would
//! read it as syntax, and a line that would start another kind of block has
//! its first mark escaped. What termmd's Markdown can't say is written as
//! near as it can: a paragraph line with a `|` in it reads back as a line of
//! its own, and a sub- or superscript with no Unicode characters (or with
//! spaces) as plain text.

use super::super::{Block, Kind, Link, Span, look, subscript, superscript, unsuperscript};
use super::inline::emoji;
use crate::rich::{self, Align};

/// `blocks` as Markdown, a newline after each line.
pub fn write(blocks: &[Block]) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < blocks.len() {
        match &blocks[i] {
            Block::Heading(level, spans) => {
                out.push(format!("{} {}", "#".repeat(*level as usize), inline(spans, Where::Heading)));
            }
            Block::Para(kind, lines) => para(kind, lines, &mut out),
            Block::Rule => out.push("---".into()),
            Block::Code(_) | Block::Raw(Some("md-code"), _) => {
                let start = i;
                while i < blocks.len() && matches!(&blocks[i], Block::Code(_) | Block::Raw(Some("md-code"), _)) {
                    i += 1;
                }
                let lines: Vec<String> = blocks[start..i]
                    .iter()
                    .map(|b| match b {
                        Block::Code(t) => t.clone(),
                        Block::Raw(_, raw) => String::from_utf8_lossy(raw).into_owned(),
                        _ => String::new(),
                    })
                    .collect();
                // Longer than any run of backticks a line starts with, so
                // none closes it.
                let longest = lines
                    .iter()
                    .map(|l| l.trim_start_matches(' ').bytes().take_while(|&b| b == b'`').count())
                    .max()
                    .unwrap_or(0);
                let fence = "`".repeat(longest.max(2) + 1);
                out.push(fence.clone());
                out.extend(lines);
                out.push(fence);
                continue;
            }
            Block::Row { head, aligns, cells, .. } => {
                out.push(row(cells));
                if *head {
                    let marks: Vec<&str> = aligns
                        .iter()
                        .map(|a| match a {
                            Align::Center => ":-:",
                            Align::Right => "--:",
                            Align::Left | Align::Decimal => "---",
                        })
                        .collect();
                    out.push(format!("|{}|", marks.join("|")));
                }
            }
            Block::Image { alt, src, settings, fallback } => {
                let settings = if settings.is_empty() { String::new() } else { format!("{{{settings}}}") };
                let image = format!("![{alt}](<{src}>)");
                // An image inside a link: its fallback, the alt text, links where it does.
                let target = fallback.iter().find_map(|s| match &s.link {
                    Some(Link::Url(u)) if u != src => Some(u),
                    _ => None,
                });
                out.push(match target {
                    Some(t) => format!("[{image}](<{t}>){settings}"),
                    None => format!("{image}{settings}"),
                });
            }
            Block::Blank => out.push(String::new()),
            Block::Reference(key, url) => out.push(format!("[{key}]: {url}")),
            Block::Raw(_, raw) => out.push(String::from_utf8_lossy(raw).into_owned()),
            Block::Term => {}
        }
        i += 1;
    }
    if out.is_empty() {
        return String::new();
    }
    let mut text = out.join("\n");
    text.push('\n');
    text
}

/// A paragraph's lines: each after the first follows a hard break.
fn para(kind: &Kind, lines: &[Vec<Span>], out: &mut Vec<String>) {
    if let Kind::Alert(name, true) = kind {
        out.push(format!("> [!{}]", name.to_ascii_uppercase()));
        if lines.is_empty() {
            return;
        }
    }
    let n = lines.len().max(1);
    let empty = Vec::new();
    for i in 0..n {
        let mut text = inline(lines.get(i).unwrap_or(&empty), Where::Text);
        if i + 1 < n {
            text.push('\\');
        }
        let line = match kind {
            Kind::Quote | Kind::Alert(..) if text.is_empty() => ">".to_owned(),
            Kind::Quote | Kind::Alert(..) => format!("> {text}"),
            Kind::Item(indent, marker) if i == 0 => {
                let marker = match marker.as_str() {
                    "☐" => "- [ ]".to_owned(),
                    "☑" => "- [x]".to_owned(),
                    m if m.starts_with(|c: char| c.is_ascii_digit()) => m.to_owned(),
                    _ => "-".to_owned(),
                };
                format!("{}{marker} {text}", " ".repeat(*indent))
            }
            Kind::Def if i == 0 => format!(": {text}"),
            Kind::Footnote(mark) if i == 0 => {
                format!("[^{}]: {text}", unsuperscript(mark).unwrap_or_else(|| mark.clone()))
            }
            _ => guard(text),
        };
        out.push(line);
    }
}

/// `line`, its first mark escaped if Markdown would read it as starting a
/// block other than a paragraph's line.
fn guard(line: String) -> String {
    let starts_other = |l: &str| rich::classify(l) != rich::Block::Text || l.trim_start().starts_with(": ");
    // A line with a `|` reads as a table's, escaped or not: left as it is.
    if !starts_other(&line) || line.contains('|') {
        return line;
    }
    let at = line.len() - line.trim_start().len();
    let first = line[at..].chars().next().unwrap_or(' ');
    let at = if first.is_ascii_punctuation() {
        at
    } else {
        // `1. `: before the `.`.
        at + line[at..].bytes().take_while(u8::is_ascii_digit).count()
    };
    format!("{}\\{}", &line[..at], &line[at..])
}

/// A table row's line.
fn row(cells: &[Vec<Span>]) -> String {
    let mut s = String::from("|");
    for c in cells {
        s.push(' ');
        s.push_str(&inline(c, Where::Cell));
        s.push_str(" |");
    }
    s
}

/// Where inline text goes: what more it must escape.
#[derive(Clone, Copy, PartialEq)]
enum Where {
    Text,
    /// `#` (a heading's closing hashes, its `{#id}`).
    Heading,
    /// `|`.
    Cell,
}

/// What a span's text is inside, written as a pair of marks: a look's
/// with `_` for `*` where a `*` is next to it already.
#[derive(Clone, PartialEq)]
enum Mark {
    Look(u16, bool),
    Link(String),
}

impl Mark {
    fn open(&self) -> String {
        match self {
            Mark::Look(l, under) => delimiter(*l, *under),
            Mark::Link(_) => "[".to_owned(),
        }
    }

    fn close(&self) -> String {
        match self {
            Mark::Look(l, under) => delimiter(*l, *under),
            Mark::Link(url) if url.contains([' ', '(', ')', '<']) || url.is_empty() => format!("](<{url}>)"),
            Mark::Link(url) => format!("]({url})"),
        }
    }
}

fn delimiter(look: u16, under: bool) -> String {
    let d = match look {
        look::STRONG => "**",
        look::EM => "*",
        look::STRIKE => "~~",
        _ => "==",
    };
    if under { d.replace('*', "_") } else { d.to_owned() }
}

/// The same mark, whichever character it's written with.
fn same(a: &Mark, b: &Mark) -> bool {
    match (a, b) {
        (Mark::Look(x, _), Mark::Look(y, _)) => x == y,
        _ => a == b,
    }
}

/// The looks written as marks around text, outermost first.
const MARKED: [u16; 4] = [look::STRONG, look::EM, look::STRIKE, look::HIGHLIGHT];

fn marks(span: &Span) -> Vec<Mark> {
    let mut out: Vec<Mark> = MARKED.iter().filter(|&&l| span.look & l != 0).map(|&l| Mark::Look(l, false)).collect();
    if let Some(Link::Url(url)) = &span.link {
        out.push(Mark::Link(url.clone()));
    }
    out
}

/// `spans` as inline Markdown. Marks nest: one that runs on longer opens
/// first. White space at a mark's ends goes outside it, as Markdown's
/// emphasis needs.
fn inline(spans: &[Span], at: Where) -> String {
    let needs: Vec<Vec<Mark>> = spans.iter().map(marks).collect();
    let mut out = String::new();
    let mut open: Vec<Mark> = Vec::new();
    let mut trailing = String::new();
    let mut i = 0;
    while i < spans.len() {
        let span = &spans[i];
        let need = &needs[i];
        // Close down to the first open mark this span doesn't have.
        if let Some(j) = open.iter().position(|m| !need.iter().any(|n| same(m, n))) {
            for m in open.drain(j..).rev() {
                out.push_str(&m.close());
            }
        }
        out.push_str(&std::mem::take(&mut trailing));
        let mut new: Vec<&Mark> = need.iter().filter(|m| !open.iter().any(|o| same(o, m))).collect();
        let runs = |m: &Mark| needs[i..].iter().take_while(|n| n.contains(m)).count();
        new.sort_by_key(|m| std::cmp::Reverse(runs(m)));
        let atomic = span.look & (look::CODE | look::ESCAPED | look::NOTE | look::UNRESOLVED) != 0;
        let text = span.text.as_str();
        let (lead, body, trail) = if atomic {
            ("", text, "")
        } else {
            let body = text.trim_start();
            let lead = &text[..text.len() - body.len()];
            let trimmed = body.trim_end();
            (lead, trimmed, &body[trimmed.len()..])
        };
        out.push_str(lead);
        for m in new {
            let mut m = m.clone();
            if let Mark::Look(l, under) = &mut m {
                // `**a***b*` pairs wrongly: `**a**_b_`.
                *under = out.ends_with('*') && matches!(*l, look::STRONG | look::EM);
            }
            out.push_str(&m.open());
            open.push(m);
        }
        // `[key]` and `[key][]`: the key is the text as written, so it's
        // written as it is.
        if let Some(Link::Ref(key)) = &span.link
            && span.look & look::UNRESOLVED != 0
            && let Some(end) = spans[i + 1..].iter().position(|s| s.look & look::UNRESOLVED != 0 && s.link == span.link)
            && matches!(spans[i + 1 + end].text.as_str(), "]" | "][]")
        {
            out.push_str(&format!("[{key}{}", spans[i + 1 + end].text));
            i += end + 2;
            continue;
        }
        out.push_str(&atom(span, body, at));
        trailing = trail.to_owned();
        i += 1;
    }
    for m in open.drain(..).rev() {
        out.push_str(&m.close());
    }
    out.push_str(&trailing);
    out
}

/// One span's text, with its own syntax: a code span, a footnote's
/// reference, a sub- or superscript, or escaped text.
fn atom(span: &Span, body: &str, at: Where) -> String {
    let l = span.look;
    if l & (look::ESCAPED | look::UNRESOLVED) != 0 {
        return body.to_owned();
    }
    if l & look::CODE != 0 {
        let longest = body.split(|c| c != '`').map(str::len).max().unwrap_or(0);
        let ticks = "`".repeat(longest + 1);
        let pad = body.starts_with('`')
            || body.ends_with('`')
            || (body.starts_with(' ') && body.ends_with(' ') && !body.trim().is_empty());
        let pad = if pad { " " } else { "" };
        return format!("{ticks}{pad}{body}{pad}{ticks}");
    }
    if l & look::NOTE != 0 {
        return format!("[^{body}]");
    }
    let script = |mark: char, ok: Option<String>| {
        let fits = ok.is_some() && !body.contains(char::is_whitespace) && body.chars().count() <= 32;
        fits.then(|| format!("{mark}{body}{mark}"))
    };
    if l & look::SUP != 0
        && let Some(s) = script('^', superscript(body))
    {
        return s;
    }
    if l & look::SUB != 0
        && let Some(s) = script('~', subscript(body))
    {
        return s;
    }
    escape(body, at)
}

/// Plain text, escaped where Markdown would read it as syntax.
fn escape(text: &str, at: Where) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    for (i, &c) in chars.iter().enumerate() {
        let escaped = match c {
            '\\' | '`' | '*' | '_' | '~' | '^' | '[' | ']' | '<' => true,
            '=' => chars.get(i + 1) == Some(&'=') || (i > 0 && chars[i - 1] == '='),
            '#' => at == Where::Heading,
            '|' => at == Where::Cell,
            // A written-out URL's, or an emoji's shortcode.
            ':' => url_colon(&chars, i) || shortcode(&chars, i),
            _ => false,
        };
        if escaped {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// The `:` at `i` ends a URL's scheme the inline reader would link.
fn url_colon(chars: &[char], i: usize) -> bool {
    let start = chars[..i].iter().rposition(|c| !c.is_ascii_alphabetic()).map_or(0, |p| p + 1);
    if start == i || (start > 0 && chars[start - 1].is_alphanumeric()) {
        return false;
    }
    let rest: String = chars[start..chars.len().min(start + 10)].iter().collect();
    crate::link::SCHEMES.iter().any(|s| rest.starts_with(s))
}

/// The `:` at `i` opens an emoji's shortcode, `:joy:`.
fn shortcode(chars: &[char], i: usize) -> bool {
    let rest = &chars[i + 1..];
    let Some(len) = rest.iter().take(32).position(|&c| c == ':' || c.is_whitespace()) else { return false };
    len > 0 && rest[len] == ':' && emoji::lookup(&rest[..len].iter().collect::<String>()).is_some()
}

#[cfg(test)]
mod tests {
    use super::super::Parser;
    use super::*;

    fn read(md: &str) -> Vec<Block> {
        let mut p = Parser::default();
        let mut out = Vec::new();
        for line in md.strip_suffix('\n').unwrap_or(md).split('\n') {
            p.line(line.as_bytes(), &mut out);
        }
        p.finish(&mut out);
        out
    }

    /// Read, written, read again: the same blocks.
    fn round(md: &str) {
        let blocks = read(md);
        let written = write(&blocks);
        assert_eq!(read(&written), blocks, "\n--- from\n{md}\n--- written\n{written}");
    }

    #[test]
    fn blocks_round_trip() {
        round("# Title\n\nA paragraph over **two\nlines**.\n\nHard\\\nbreak\n\n---\n\n> quoted\n>\n\n```\n# not\n```");
        round("- a\n  - b\n- [x] c\n\n3. d\n4) e\n\nterm\n: def\n: more\n\n[^1]: The note.\n\nSee[^1].");
        round(
            "| a | b |\n|:--|--:|\n| **1** | `2` |\n| x\\|y | |\n\n![Tux](<a b.png>){w=40%}\n\n[g]: https://g.org\nA [link][g] and [another](<x y.md>).",
        );
    }

    #[test]
    fn alerts_round_trip() {
        round("> [!NOTE]\n> Read this.\n>\n> More.\n\n> [!CAUTION]\n\nafter");
    }

    #[test]
    fn spans_round_trip() {
        round("**bold *and it*** ~~gone~~ ==hot== H~2~O x^2^ `a`b`` and ``a`b``");
        round("The option **-alpha=**_pgm_. And **a**_b_ c.");
        round("Escaped: \\* \\_ \\` \\[x\\] \\<b> 2 * 3 a_b_c ~ ^ == :joy: \\:joy\\: 10:30 https\\://x.org");
        round("A link [with **bold** in it](https://x.org) and <https://y.org> and https://z.org.");
        round("# Heading with C# and \\{#not an id}");
    }

    #[test]
    fn lines_that_would_start_blocks() {
        let para = |t: &str| Block::Para(Kind::Text, vec![vec![Span::plain(t)]]);
        for t in ["# x", "- x", "1. x", "> x", "---", "```", ": x", "+ x", "3) x"] {
            let written = write(&[para(t)]);
            assert_eq!(read(&written), [para(t)], "{t} -> {written}");
        }
    }

    #[test]
    fn the_repositorys_documents_round_trip() {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
        let mut files = vec![format!("{root}/README.md"), format!("{root}/TODO.md")];
        for dir in ["docs", "docs/samples"] {
            for e in std::fs::read_dir(format!("{root}/{dir}")).unwrap().flatten() {
                let path = e.path();
                if path.extension().is_some_and(|x| x == "md") {
                    files.push(path.display().to_string());
                }
            }
        }
        for f in files {
            let text = std::fs::read_to_string(&f).unwrap();
            let blocks = read(&text);
            let written = write(&blocks);
            let again = read(&written);
            for (i, (a, b)) in blocks.iter().zip(&again).enumerate() {
                assert_eq!(a, b, "{f}: block {i}");
            }
            assert_eq!(blocks.len(), again.len(), "{f}");
        }
    }

    #[test]
    fn marks_go_round_spaces() {
        let s = |text: &str, look: u16| Span { look, ..Span::plain(text) };
        let line = vec![s("a ", 0), s(" bold ", look::STRONG), s("b", 0)];
        assert_eq!(inline(&line, Where::Text), "a  **bold** b");
    }
}
