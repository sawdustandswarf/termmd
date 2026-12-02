//! Content written as HTML: blocks back to the part of HTML the reader
//! takes (docs/HTML.md), so that blocks read from HTML read back the same
//! (docs/PLAN.md 17.3). The blank lines between blocks are the reader's to
//! put back, so a `Blank` writes nothing. What HTML has no element for is
//! written as near as it can be: a footnote as a paragraph, its reference a
//! superscript; a reference link as a link, if the blocks define its key.

use std::collections::HashMap;

use super::super::{Block, Kind, Link, Span, look};
use crate::rich::Align;

/// `blocks` as HTML, a line or more for each.
pub fn write(blocks: &[Block]) -> String {
    let refs: HashMap<&str, &str> = blocks
        .iter()
        .filter_map(|b| match b {
            Block::Reference(k, u) => Some((k.as_str(), u.as_str())),
            _ => None,
        })
        .collect();
    let mut out: Vec<String> = Vec::new();
    // The lists open, each numbered or not, and whether a `<dl>` is.
    let mut lists: Vec<bool> = Vec::new();
    let mut dl = false;
    let mut i = 0;
    while i < blocks.len() {
        let block = &blocks[i];
        let item = match block {
            Block::Para(Kind::Item(indent, marker), _) => Some((indent / 2 + 1, numbered(marker))),
            // Between items, a blank starts another list.
            _ => Some((0, false)),
        };
        if let Some((depth, ordered)) = item {
            while lists.len() > depth || (lists.len() == depth && depth > 0 && lists[depth - 1] != ordered) {
                out.push(if lists.pop() == Some(true) { "</ol>".into() } else { "</ul>".into() });
            }
            while lists.len() < depth {
                let deeper = lists.len() + 1 < depth;
                out.push(if !deeper && ordered { "<ol>".into() } else { "<ul>".into() });
                lists.push(!deeper && ordered);
            }
        }
        let term =
            matches!(block, Block::Para(Kind::Text | Kind::Quote, _)) && matches!(blocks.get(i + 1), Some(Block::Term));
        let in_dl = term || matches!(block, Block::Term | Block::Para(Kind::Def, _));
        if dl && !in_dl && !matches!(block, Block::Blank) {
            out.push("</dl>".into());
            dl = false;
        }
        if in_dl && !dl {
            out.push("<dl>".into());
            dl = true;
        }
        match block {
            Block::Heading(level, spans) => out.push(format!("<h{level}>{}</h{level}>", inline(spans, &refs))),
            Block::Para(kind, lines) => {
                let text = lines.iter().map(|l| inline(l, &refs)).collect::<Vec<_>>().join("<br>\n");
                out.push(match kind {
                    _ if term => format!("<dt>{text}</dt>"),
                    Kind::Text => format!("<p>{text}</p>"),
                    Kind::Quote => format!("<blockquote><p>{text}</p></blockquote>"),
                    Kind::Def => format!("<dd>{text}</dd>"),
                    Kind::Footnote(mark) => format!("<p>{} {text}</p>", escape(mark)),
                    Kind::Alert(name, first) => {
                        // An alert's paragraphs in one quote, its marker first.
                        let mut quote = String::from("<blockquote>");
                        let marker = format!("[!{}]", name.to_ascii_uppercase());
                        quote.push_str(&match (first, text.is_empty()) {
                            (true, true) => format!("<p>{marker}</p>"),
                            (true, false) => format!("<p>{marker}<br>\n{text}</p>"),
                            (false, _) => format!("<p>{text}</p>"),
                        });
                        let more =
                            |b: Option<&Block>| matches!(b, Some(Block::Para(Kind::Alert(n, false), _)) if n == name);
                        loop {
                            match blocks.get(i + 1) {
                                Some(Block::Blank) if more(blocks.get(i + 2)) => i += 1,
                                b if more(b) => {
                                    i += 1;
                                    if let Block::Para(_, lines) = &blocks[i] {
                                        let text =
                                            lines.iter().map(|l| inline(l, &refs)).collect::<Vec<_>>().join("<br>\n");
                                        if !text.is_empty() {
                                            quote.push_str(&format!("\n<p>{text}</p>"));
                                        }
                                    }
                                }
                                _ => break,
                            }
                        }
                        quote.push_str("</blockquote>");
                        quote
                    }
                    Kind::Item(_, marker) => {
                        let check = match marker.as_str() {
                            "☐" => "<input type=checkbox> ",
                            "☑" => "<input type=checkbox checked> ",
                            _ => "",
                        };
                        let value = marker.strip_suffix(['.', ')']).filter(|n| n.parse::<u64>().is_ok());
                        let value = value.map_or(String::new(), |n| format!(" value={n}"));
                        format!("<li{value}>{check}{text}</li>")
                    }
                });
            }
            Block::Rule => out.push("<hr>".into()),
            Block::Code(_) | Block::Raw(Some("md-code"), _) => {
                let mut pre = String::from("<pre>\n");
                while let Some(b @ (Block::Code(_) | Block::Raw(Some("md-code"), _))) = blocks.get(i) {
                    let line = match b {
                        Block::Code(t) => t.clone(),
                        Block::Raw(_, raw) => String::from_utf8_lossy(raw).into_owned(),
                        _ => String::new(),
                    };
                    pre.push_str(&escape(&line));
                    pre.push('\n');
                    i += 1;
                }
                pre.push_str("</pre>");
                out.push(pre);
                continue;
            }
            Block::Row { .. } => {
                out.push("<table>".into());
                let table = match block {
                    Block::Row { table, .. } => *table,
                    _ => 0,
                };
                let mut first = true;
                while let Some(Block::Row { table: t, aligns, cells, .. }) = blocks.get(i)
                    && *t == table
                {
                    let tag = if first { "th" } else { "td" };
                    let mut row = String::from("<tr>");
                    for (k, cell) in cells.iter().enumerate() {
                        let align = match aligns.get(k) {
                            Some(Align::Right) if first => " align=right",
                            Some(Align::Center) if first => " align=center",
                            _ => "",
                        };
                        row.push_str(&format!("<{tag}{align}>{}</{tag}>", inline(cell, &refs)));
                    }
                    row.push_str("</tr>");
                    out.push(row);
                    first = false;
                    i += 1;
                }
                out.push("</table>".into());
                continue;
            }
            Block::Image { alt, src, settings, .. } => {
                let mut img = format!("<img src=\"{}\" alt=\"{}\"", attr(src), attr(alt));
                for kv in settings.split_whitespace() {
                    if let Some((k, v)) = kv.split_once('=') {
                        img.push_str(&format!(" {k}=\"{}\"", attr(v)));
                    }
                }
                img.push('>');
                out.push(img);
            }
            Block::Raw(_, raw) => out.push(format!("<p>{}</p>", escape(&String::from_utf8_lossy(raw)))),
            Block::Blank | Block::Reference(..) | Block::Term => {}
        }
        i += 1;
    }
    if dl {
        out.push("</dl>".into());
    }
    while let Some(ordered) = lists.pop() {
        out.push(if ordered { "</ol>".into() } else { "</ul>".into() });
    }
    if out.is_empty() {
        return String::new();
    }
    let mut html = out.join("\n");
    html.push('\n');
    html
}

/// A list item's marker is a number's.
fn numbered(marker: &str) -> bool {
    marker.starts_with(|c: char| c.is_ascii_digit())
}

/// What a span's text is inside: an element.
#[derive(Clone, PartialEq)]
enum Mark {
    Look(&'static str),
    Link(String),
}

impl Mark {
    fn open(&self) -> String {
        match self {
            Mark::Look(tag) => format!("<{tag}>"),
            Mark::Link(url) => format!("<a href=\"{}\">", attr(url)),
        }
    }

    fn close(&self) -> String {
        match self {
            Mark::Look(tag) => format!("</{tag}>"),
            Mark::Link(_) => "</a>".into(),
        }
    }
}

/// The looks written as elements, and their tags.
const TAGS: [(u16, &str); 6] = [
    (look::STRONG, "strong"),
    (look::EM, "em"),
    (look::STRIKE, "del"),
    (look::HIGHLIGHT, "mark"),
    (look::SUB, "sub"),
    (look::SUP, "sup"),
];

/// `spans` as inline HTML. Elements nest: one that runs on longer opens
/// first.
fn inline(spans: &[Span], refs: &HashMap<&str, &str>) -> String {
    let url = |s: &Span| match &s.link {
        Some(Link::Url(u)) => Some(u.clone()),
        Some(Link::Ref(k)) => refs.get(k.as_str()).map(|u| u.to_string()),
        None => None,
    };
    let marks = |s: &Span| {
        let mut m: Vec<Mark> = TAGS.iter().filter(|(l, _)| s.look & l != 0).map(|(_, t)| Mark::Look(t)).collect();
        if s.look & look::NOTE != 0 {
            m.push(Mark::Look("sup"));
        }
        if let Some(u) = url(s) {
            m.push(Mark::Link(u));
        }
        m
    };
    let needs: Vec<Vec<Mark>> = spans.iter().map(marks).collect();
    let mut out = String::new();
    let mut open: Vec<Mark> = Vec::new();
    for (i, span) in spans.iter().enumerate() {
        // A reference's brackets show only while its key is undefined.
        if span.look & look::UNRESOLVED != 0 && url(span).is_some() {
            continue;
        }
        let need = &needs[i];
        if let Some(j) = open.iter().position(|m| !need.contains(m)) {
            for m in open.drain(j..).rev() {
                out.push_str(&m.close());
            }
        }
        let mut new: Vec<&Mark> = need.iter().filter(|m| !open.contains(m)).collect();
        let runs = |m: &Mark| needs[i..].iter().take_while(|n| n.contains(m)).count();
        new.sort_by_key(|m| std::cmp::Reverse(runs(m)));
        for m in new {
            out.push_str(&m.open());
            open.push(m.clone());
        }
        let text = if span.look & look::ESCAPED != 0 { span.text.clone() } else { escape(&span.text) };
        if span.look & look::CODE != 0 {
            out.push_str(&format!("<code>{text}</code>"));
        } else {
            out.push_str(&text);
        }
    }
    for m in open.drain(..).rev() {
        out.push_str(&m.close());
    }
    out
}

/// Text with `&`, `<` and `>` as entities.
fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// An attribute's value, for between `"`s.
fn attr(s: &str) -> String {
    escape(s).replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::super::read;
    use super::*;

    fn blocks(html: &str) -> Vec<Block> {
        read(html).into_iter().map(|(b, _)| b).collect()
    }

    /// Read, written, read again: the same blocks.
    fn round(html: &str) {
        let b = blocks(html);
        let written = write(&b);
        assert_eq!(blocks(&written), b, "\n--- from\n{html}\n--- written\n{written}");
    }

    #[test]
    fn blocks_round_trip() {
        round("<h2>Title</h2><p>One\ntwo<br>three</p><hr><blockquote><p>Said</p></blockquote>");
        round(
            "<ul><li>a<ul><li>b</li></ul></li><li><input type=checkbox checked> c</li></ul><ol start=3><li>d<li>e</ol>",
        );
        round("<ul><li>a</li></ul><ul><li>b</li></ul>");
        round("<dl><dt>Term</dt><dd>Means</dd><dd>More</dd></dl><p>after</p>");
        round("<pre>fn x() {\n    &lt;a&gt;\n\n}</pre><pre></pre>");
        round("<table><tr><th>A</th><th align=right>B</th></tr><tr><td>1|2</td><td><b>3</b></td></tr></table>");
        round("<p>Look<img src=\"a b.png\" alt=Pic w=50%>after</p><svg><rect/></svg>");
    }

    #[test]
    fn alerts_round_trip() {
        round(
            "<blockquote><p>[!TIP]<br>Do this.</p><p>And this.</p></blockquote><blockquote><p>[!CAUTION]</p></blockquote>",
        );
        let md = crate::content::md::Parser::default();
        let mut b = Vec::new();
        let mut p = md;
        for l in ["> [!WARNING]", "> Hot.", ">", "> Very."] {
            p.line(l.as_bytes(), &mut b);
        }
        p.finish(&mut b);
        assert_eq!(write(&b), "<blockquote><p>[!WARNING]<br>\nHot.</p>\n<p>Very.</p></blockquote>\n");
    }

    #[test]
    fn spans_round_trip() {
        round("<p>a <b>bold <i>and it</i></b> <code>x*y &amp; z</code> <a href=\"/p q\">a <b>link</b></a></p>");
        round("<p><del>no</del><mark>hi</mark>H<sub>2</sub>x<sup>2</sup> *not* &lt;b&gt; &amp; :x:</p>");
    }

    #[test]
    fn markdown_written_as_html() {
        let md = "# T\n\nSee [the guide][g] and [none][x].[^1]\n\n[g]: https://g.org\n[^1]: A note.\n";
        let mut p = crate::content::md::Parser::default();
        let mut b = Vec::new();
        for l in md.lines() {
            p.line(l.as_bytes(), &mut b);
        }
        p.finish(&mut b);
        assert_eq!(
            write(&b),
            "<h1>T</h1>\n<p>See <a href=\"https://g.org\">the guide</a> and [none][x].<sup>1</sup></p>\n<p>¹ A note.</p>\n"
        );
    }
}
