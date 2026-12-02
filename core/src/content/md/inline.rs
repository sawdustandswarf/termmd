//! Inline Markdown read into spans: emphasis, code spans, strikethrough,
//! highlights, sub- and superscripts, footnote references and links within
//! one line, as runs of text with their looks.
//!
//! Emphasis follows CommonMark's delimiter runs (flanking, the rule of
//! three), simplified to one line; `~~` and `==` pair like `**`.

pub(crate) mod emoji;

use crate::content::{Link, Span, look, subscript, superscript};

#[derive(Debug, Clone)]
struct Node {
    text: String,
    look: u16,
    link: Option<Link>,
    /// A delimiter run still open to matching: its character, how many
    /// are left, and whether it can open and close.
    delim: Option<Delim>,
}

#[derive(Debug, Clone, Copy)]
struct Delim {
    ch: char,
    n: usize,
    /// The run's length before matching (for the rule of three).
    len: usize,
    open: bool,
    close: bool,
}

impl Node {
    fn text(text: String, look: u16) -> Node {
        Node { text, look, link: None, delim: None }
    }

    fn linked(text: String, look: u16, link: &Link) -> Node {
        Node { link: Some(link.clone()), ..Node::text(text, look) }
    }
}

/// `line` as spans, the syntax taken out.
pub fn parse(line: &str) -> Vec<Span> {
    if !has_syntax(line) {
        return if line.is_empty() { Vec::new() } else { vec![Span::plain(line)] };
    }
    let mut nodes = tokenize(line);
    emphasis(&mut nodes);
    let mut runs: Vec<Span> = Vec::new();
    for n in nodes {
        let text = match n.delim {
            Some(d) => n.text.repeat(d.n),
            None => n.text,
        };
        if text.is_empty() {
            continue;
        }
        // Spans that are one thing each, a footnote's reference or a
        // reference's brackets, are never joined to their neighbours.
        let alone = |l: u16| l & (look::NOTE | look::UNRESOLVED | look::SUB | look::SUP) != 0;
        match runs.last_mut() {
            Some(r) if r.look == n.look && r.link == n.link && !alone(n.look) => r.text.push_str(&text),
            _ => runs.push(Span { text, look: n.look, link: n.link }),
        }
    }
    runs
}

/// A line that is just an image, `![alt](src)`, perhaps with placement
/// settings after it (`{place=right w=40%}`): its alt text, source and
/// settings. An image that is a link's whole text, `[![alt](src)](url)` as
/// READMEs have, is the image: it is shown, and the link around it dropped.
pub fn image_only(line: &str) -> Option<(String, String, String)> {
    let chars: Vec<char> = line.trim().chars().collect();
    let (label, src, end) = link(&chars, 0)?;
    let rest: String = chars[end..].iter().collect();
    let attrs = match rest.trim() {
        "" => "",
        r => r.strip_prefix('{')?.strip_suffix('}')?,
    };
    if chars.first() == Some(&'!') {
        return Some((label, src, attrs.trim().to_owned()));
    }
    let (alt, src, inner) = image_only(&label).filter(|_| label.trim_start().starts_with('!'))?;
    Some((alt, src, [inner.as_str(), attrs.trim()].join(" ").trim().to_owned()))
}

/// Whether `line` has anything for [`parse`] to take out.
pub fn has_syntax(line: &str) -> bool {
    line.contains(['*', '_', '`', '~', '=', '[', '<', '\\', '^', ':'])
}

fn is_punct(c: char) -> bool {
    c.is_ascii_punctuation() || (!c.is_alphanumeric() && !c.is_whitespace() && !c.is_control())
}

fn tokenize(line: &str) -> Vec<Node> {
    let chars: Vec<char> = line.chars().collect();
    let mut nodes = Vec::new();
    let mut text = String::new();
    let flush = |text: &mut String, nodes: &mut Vec<Node>| {
        if !text.is_empty() {
            nodes.push(Node::text(std::mem::take(text), 0));
        }
    };
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            '\\' if chars.get(i + 1).is_some_and(|n| n.is_ascii_punctuation()) => {
                text.push(chars[i + 1]);
                i += 2;
            }
            '`' => {
                let n = run_len(&chars, i, '`');
                match find_backticks(&chars, i + n, n) {
                    Some(end) => {
                        flush(&mut text, &mut nodes);
                        let mut code: String = chars[i + n..end].iter().collect();
                        // One space each side is padding, unless it's all spaces.
                        if code.len() >= 2 && code.starts_with(' ') && code.ends_with(' ') && code.trim() != "" {
                            code = code[1..code.len() - 1].to_owned();
                        }
                        nodes.push(Node::text(code, look::CODE));
                        i = end + n;
                    }
                    None => {
                        text.extend(&chars[i..i + n]);
                        i += n;
                    }
                }
            }
            // A footnote's reference, `[^1]`.
            '[' if chars.get(i + 1) == Some(&'^')
                && let Some((label, end)) = note(&chars, i + 2) =>
            {
                flush(&mut text, &mut nodes);
                nodes.push(Node::text(label, look::NOTE));
                i = end;
            }
            // `^2^`, `~2~`: where Unicode has the characters.
            '^' | '~'
                if run_len(&chars, i, c) == 1
                    && let Some((t, end)) = enclosed(&chars, i + 1, c)
                    && (if c == '^' { superscript(&t) } else { subscript(&t) }).is_some() =>
            {
                flush(&mut text, &mut nodes);
                nodes.push(Node::text(t, if c == '^' { look::SUP } else { look::SUB }));
                i = end;
            }
            ':' if let Some((name, end)) = enclosed(&chars, i + 1, ':')
                && let Some(e) = emoji::lookup(&name) =>
            {
                text.push_str(e);
                i = end;
            }
            '[' | '!' => {
                let (label, target, end) = match link(&chars, i) {
                    Some((label, url, end)) => (label, (Link::Url(url), None), end),
                    None => match reference(&chars, i) {
                        Some((label, key, close, end)) => (label, (Link::Ref(key), Some(close)), end),
                        None => {
                            text.push(c);
                            i += 1;
                            continue;
                        }
                    },
                };
                flush(&mut text, &mut nodes);
                let (link, close) = target;
                if close.is_some() {
                    nodes.push(Node::linked("[".into(), look::UNRESOLVED, &link));
                }
                let mut inner = tokenize(&label);
                emphasis(&mut inner);
                for mut n in inner {
                    if let Some(d) = n.delim.take() {
                        n.text = n.text.repeat(d.n);
                    }
                    n.link = Some(link.clone());
                    nodes.push(n);
                }
                if let Some(close) = close {
                    nodes.push(Node::linked(close, look::UNRESOLVED, &link));
                }
                i = end;
            }
            '<' => {
                let Some((url, end)) = autolink(&chars, i) else {
                    text.push(c);
                    i += 1;
                    continue;
                };
                flush(&mut text, &mut nodes);
                nodes.push(Node::linked(url.clone(), 0, &Link::Url(url)));
                i = end;
            }
            c if c.is_ascii_alphabetic() && !chars[..i].last().is_some_and(|p| p.is_alphanumeric()) => {
                let Some(end) = bare_url(&chars, i) else {
                    text.push(c);
                    i += 1;
                    continue;
                };
                flush(&mut text, &mut nodes);
                let url: String = chars[i..end].iter().collect();
                nodes.push(Node::linked(url.clone(), 0, &Link::Url(url)));
                i = end;
            }
            '*' | '_' | '~' | '=' => {
                let n = run_len(&chars, i, c);
                let paired = c == '~' || c == '=';
                if paired && n < 2 {
                    text.push(c);
                    i += 1;
                    continue;
                }
                let before = if i == 0 { ' ' } else { chars[i - 1] };
                let after = chars.get(i + n).copied().unwrap_or(' ');
                let left = !after.is_whitespace() && (!is_punct(after) || before.is_whitespace() || is_punct(before));
                let right = !before.is_whitespace() && (!is_punct(before) || after.is_whitespace() || is_punct(after));
                let (open, close) = if c == '_' {
                    (left && (!right || is_punct(before)), right && (!left || is_punct(after)))
                } else {
                    (left, right)
                };
                flush(&mut text, &mut nodes);
                let delim = Delim { ch: c, n, len: n, open, close };
                nodes.push(Node { delim: Some(delim), ..Node::text(c.to_string(), 0) });
                i += n;
            }
            _ => {
                text.push(c);
                i += 1;
            }
        }
    }
    flush(&mut text, &mut nodes);
    nodes
}

/// Text from `from` up to the next `close`, if it's there and has no
/// spaces: the text and where it ends (after `close`).
fn enclosed(chars: &[char], from: usize, close: char) -> Option<(String, usize)> {
    let len = chars.get(from..)?.iter().take(32).position(|&c| c == close || c.is_whitespace())?;
    (len > 0 && chars[from + len] == close).then(|| (chars[from..from + len].iter().collect(), from + len + 1))
}

/// A footnote's label, `1` of `[^1]`, from `from` (after `[^`): up to the
/// `]`, with no spaces. The label and where it ends (after `]`).
fn note(chars: &[char], from: usize) -> Option<(String, usize)> {
    let len = chars.get(from..)?.iter().position(|&c| c == ']' || c.is_whitespace())?;
    (len > 0 && chars[from + len] == ']').then(|| (chars[from..from + len].iter().collect(), from + len + 1))
}

/// `[text][key]`, `[key][]` or `[key]` at `i`, not an image's or a
/// footnote's: the text, the key, what closes it as written (`][key]`,
/// `][]`, `]`) and where it ends. Whether the key is defined is the
/// document's to say.
fn reference(chars: &[char], i: usize) -> Option<(String, String, String, usize)> {
    let image = i.checked_sub(1).is_some_and(|p| chars[p] == '!');
    if chars.get(i) != Some(&'[') || image || chars.get(i + 1) == Some(&'^') {
        return None;
    }
    let close = i + chars[i..].iter().position(|&c| c == ']')?;
    let label: String = chars[i + 1..close].iter().collect();
    let after = &chars[close + 1..];
    if after.first() == Some(&'(') {
        return None;
    }
    let full = (after.first() == Some(&'[')).then(|| after.iter().position(|&c| c == ']')).flatten();
    let (key, end) = match full {
        Some(1) => (label.clone(), close + 3),
        Some(k) => (after[1..k].iter().collect(), close + 2 + k),
        None => (label.clone(), close + 1),
    };
    let closing: String = chars[close..end].iter().collect();
    (!key.is_empty()).then_some((label, key, closing, end))
}

fn run_len(chars: &[char], i: usize, c: char) -> usize {
    chars[i..].iter().take_while(|&&x| x == c).count()
}

/// The start of a run of exactly `n` backticks at or after `from`.
fn find_backticks(chars: &[char], from: usize, n: usize) -> Option<usize> {
    let mut i = from;
    while i < chars.len() {
        if chars[i] == '`' {
            let m = run_len(chars, i, '`');
            if m == n {
                return Some(i);
            }
            i += m;
        } else {
            i += 1;
        }
    }
    None
}

/// `[label](url "title")` or `![alt](url)` at `i`: the label, the url and
/// where it ends.
fn link(chars: &[char], i: usize) -> Option<(String, String, usize)> {
    let open = if chars.get(i) == Some(&'!') { i + 1 } else { i };
    if chars.get(open) != Some(&'[') {
        return None;
    }
    let mut depth = 0;
    let mut close = None;
    let mut j = open;
    while j < chars.len() {
        match chars[j] {
            '\\' => j += 1,
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if depth == 0 {
                    close = Some(j);
                    break;
                }
            }
            _ => {}
        }
        j += 1;
    }
    let close = close?;
    if chars.get(close + 1) != Some(&'(') {
        return None;
    }
    // `<...>` may hold spaces and parentheses (CommonMark).
    let start = close + 2;
    let angled = (chars.get(start) == Some(&'<'))
        .then(|| chars[start + 1..].iter().position(|&c| c == '>'))
        .flatten()
        .map(|n| start + 1 + n);
    let after = angled.map_or(start, |a| a + 1);
    let end = after + chars[after..].iter().position(|&c| c == ')')?;
    let url = match angled {
        Some(a) => chars[start + 1..a].iter().collect(),
        None => {
            let target: String = chars[start..end].iter().collect();
            target.split_whitespace().next().unwrap_or("").trim_matches(['<', '>']).to_owned()
        }
    };
    let label: String = chars[open + 1..close].iter().collect();
    Some((label, url, end + 1))
}

/// `<scheme:...>` at `i`: the url and where it ends.
fn autolink(chars: &[char], i: usize) -> Option<(String, usize)> {
    let end = i + 1 + chars[i + 1..].iter().position(|&c| c == '>')?;
    let url: String = chars[i + 1..end].iter().collect();
    let scheme = url.split_once(':')?.0;
    let ok = scheme.len() >= 2
        && scheme.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
        && scheme.chars().all(|c| c.is_ascii_alphanumeric() || "+.-".contains(c))
        && !url.contains(char::is_whitespace);
    ok.then_some((url, end + 1))
}

/// A URL written out at `i`: where it ends, short of the punctuation after it
/// and of the markers closing a span around it.
fn bare_url(chars: &[char], i: usize) -> Option<usize> {
    let run = &chars[i..];
    let scheme = crate::link::SCHEMES.iter().find(|s| run.iter().copied().take(s.len()).eq(s.chars()))?;
    let mut len = run.iter().position(|&c| !crate::link::is_url_char(c)).unwrap_or(run.len());
    loop {
        let trimmed = crate::link::trimmed_len(&run[..len]);
        let kept = run[..trimmed].iter().rposition(|c| !matches!(c, '*' | '_' | '~')).map_or(0, |p| p + 1);
        if kept == len {
            break;
        }
        len = kept;
    }
    (len > scheme.len()).then_some(i + len)
}

/// Pair delimiter runs into spans, CommonMark's "process emphasis" over a
/// flat list: the text between a pair takes the span.
fn emphasis(nodes: &mut [Node]) {
    let mut c = 0;
    while c < nodes.len() {
        let Some(closer) = nodes[c].delim.filter(|d| d.close && d.n > 0) else {
            c += 1;
            continue;
        };
        let opener = (0..c).rev().find(|&o| {
            nodes[o].delim.is_some_and(|d| {
                let three = (d.close || closer.open) && (d.len + closer.len) % 3 == 0 && d.len % 3 != 0;
                d.ch == closer.ch && d.open && d.n > 0 && !(matches!(d.ch, '*' | '_') && three)
            })
        });
        let Some(o) = opener else {
            c += 1;
            continue;
        };
        let od = nodes[o].delim.expect("a delimiter");
        let (used, flag) = match closer.ch {
            '~' => (2, look::STRIKE),
            '=' => (2, look::HIGHLIGHT),
            _ if od.n >= 2 && closer.n >= 2 => (2, look::STRONG),
            _ => (1, look::EM),
        };
        for n in &mut nodes[o + 1..c] {
            n.look |= flag;
            // Delimiters inside can no longer pair across this one.
            if let Some(d) = &mut n.delim {
                d.open = false;
                d.close = false;
            }
        }
        if let Some(d) = &mut nodes[o].delim {
            d.n -= used;
        }
        if let Some(d) = &mut nodes[c].delim {
            d.n -= used;
        }
        // The closer may close another opener with what's left.
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::look::*;

    fn runs(line: &str) -> Vec<(String, u16)> {
        parse(line).into_iter().map(|r| (r.text, r.look)).collect()
    }

    fn r(t: &str, s: u16) -> (String, u16) {
        (t.to_owned(), s)
    }

    #[test]
    fn emphasis_and_strong() {
        assert_eq!(runs("a **bold** b"), [r("a ", 0), r("bold", STRONG), r(" b", 0)]);
        assert_eq!(runs("*it* and _it_"), [r("it", EM), r(" and ", 0), r("it", EM)]);
        assert_eq!(runs("***both***"), [r("both", STRONG | EM)]);
        assert_eq!(runs("**bold *and it***"), [r("bold ", STRONG), r("and it", STRONG | EM)]);
        // Not emphasis: spaced stars, intraword underscores, a lone star.
        assert_eq!(runs("2 * 3 * 4"), [r("2 * 3 * 4", 0)]);
        assert_eq!(runs("snake_case_name"), [r("snake_case_name", 0)]);
        assert_eq!(runs("**open"), [r("**open", 0)]);
    }

    #[test]
    fn code_strike_highlight() {
        assert_eq!(runs("use `a*b*c` here"), [r("use ", 0), r("a*b*c", CODE), r(" here", 0)]);
        assert_eq!(runs("`` a`b ``"), [r("a`b", CODE)]);
        assert_eq!(runs("~~flat~~ ==hot=="), [r("flat", STRIKE), r(" ", 0), r("hot", HIGHLIGHT)]);
        // Single tildes and carets: sub- and superscripts, where Unicode has them.
        assert_eq!(
            runs("H~2~O, X^2^, e^iπ^, 2 ~ 3"),
            [r("H", 0), r("2", SUB), r("O, X", 0), r("2", SUP), r(", e^iπ^, 2 ~ 3", 0)]
        );
        assert_eq!(
            runs("a sentence.[^1] :joy: :nope: 10:30"),
            [r("a sentence.", 0), r("1", NOTE), r(" 😂 :nope: 10:30", 0)]
        );
        assert_eq!(runs(r"\*not\* \`x\`"), [r("*not* `x`", 0)]);
    }

    #[test]
    fn links() {
        let p = parse("see [the **guide**](https://example.com \"t\") or <https://x.org>.");
        let u = |s: &str| Some(Link::Url(s.to_owned()));
        let span = |text: &str, look: u16, link| Span { text: text.into(), look, link };
        assert_eq!(p[0], Span::plain("see "));
        assert_eq!(p[1], span("the ", 0, u("https://example.com")));
        assert_eq!(p[2], span("guide", STRONG, u("https://example.com")));
        assert_eq!(p[4], span("https://x.org", 0, u("https://x.org")));
        // Written out: not inside a word, and short of what follows it.
        let bare = |s: &str, url: &str| {
            let p = parse(s);
            assert!(p.iter().any(|r| r.link == u(url) && r.text == url), "{s}: {p:?}");
        };
        bare("see https://x.org/a_b_c.", "https://x.org/a_b_c");
        bare("(https://x.org/a_(b)), then", "https://x.org/a_(b)");
        bare("**https://x.org/**", "https://x.org/");
        bare("mailto:me@x.org", "mailto:me@x.org");
        assert!(parse("xhttps://x.org and https:// and ftp").iter().all(|r| r.link.is_none()));
        assert!(parse("`https://x.org`").iter().all(|r| r.link.is_none()), "not in a code span");
        assert_eq!(parse("[https://x.org](https://y.org)")[0].link, u("https://y.org"));
        assert_eq!(parse("![alt text](tux.png)"), [span("alt text", 0, u("tux.png"))]);
        let tux = |attrs: &str| Some(("Tux".into(), "img/tux.png".into(), attrs.into()));
        assert_eq!(image_only("  ![Tux](img/tux.png \"t\") "), tux(""));
        assert_eq!(image_only("![Tux](img/tux.png){ place=right w=40% }"), tux("place=right w=40%"));
        assert_eq!(image_only("![Tux](img/tux.png) and more"), None);
        assert_eq!(image_only("see ![Tux](tux.png)"), None);
        let named = |src: &str| Some(("Tux".to_owned(), src.to_owned(), String::new()));
        assert_eq!(image_only("![Tux](<my tux (1).png>)"), named("my tux (1).png"));
        assert_eq!(image_only("![Tux](<a.png> \"t\")"), named("a.png"));
        // Inside a link: the image, the link dropped.
        assert_eq!(image_only("[![Tux](img/tux.png)](demo.mp4)"), tux(""));
        assert_eq!(image_only("[![Tux](img/tux.png)](https://x.org){w=40%}"), tux("w=40%"));
        assert_eq!(image_only("[![Tux](img/tux.png) and more](x.org)"), None);
        assert_eq!(image_only("[Tux](img/tux.png)"), None);
        assert_eq!(image_only("[![Tux](img/tux.png)](x.org) and more"), None);
    }

    #[test]
    fn references() {
        let k = |key: &str| Some(Link::Ref(key.to_owned()));
        let span = |text: &str, look: u16, link| Span { text: text.into(), look, link };
        // Brackets shown only while the key is undefined; the text links.
        assert_eq!(
            parse("see [the **guide**][g]."),
            [
                Span::plain("see "),
                span("[", UNRESOLVED, k("g")),
                span("the ", 0, k("g")),
                span("guide", STRONG, k("g")),
                span("][g]", UNRESOLVED, k("g")),
                Span::plain("."),
            ]
        );
        assert_eq!(parse("[g][]")[2], span("][]", UNRESOLVED, k("g")));
        assert_eq!(
            parse("a[i] b")[1..],
            [span("[", UNRESOLVED, k("i")), span("i", 0, k("i")), span("]", UNRESOLVED, k("i")), Span::plain(" b")]
        );
        // Not references: an image, a footnote, a link, a code span.
        assert!(parse("![a] [^x y] [a](b) `[c]`").iter().all(|s| !matches!(s.link, Some(Link::Ref(_)))));
    }
}
