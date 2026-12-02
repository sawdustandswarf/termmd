//! A file or folder chosen without termmd's box: for a terminal that has no
//! forms (or turned `kind=path` down), the program draws this itself, as
//! lines of text, and gives it the keys. It works as termmd's box does
//! (FORMS.md "Choosing a file or folder"): the folder, a filter, a list with
//! folders first, This folder and Up a folder. It reads folders itself, with
//! [`list_dir`]. Raw mode, reading keys and drawing the lines are the
//! program's.
//!
//! ```no_run
//! use termmd_forms::picker::{Picker, PickKey, Picked};
//! use termmd_forms::Pick;
//! let mut p = Picker::new(Pick::File, "/home/me", Some("/home/me"));
//! loop {
//!     for (i, line) in p.lines("Pin a file", "Pin a file to Bike", 80).iter().enumerate() {
//!         // draw `line` at row i of the screen
//!     }
//!     let key = PickKey::Enter; // the key read, as a PickKey
//!     match p.key(key) {
//!         Picked::Chose(path) => break,
//!         Picked::Cancelled => break,
//!         Picked::Going => {}
//!     }
//! }
//! ```

use crate::{Pick, list_dir};

/// How many rows the list shows.
pub const ROWS: usize = 12;

/// The keys a picker knows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PickKey {
    Up,
    Down,
    PageUp,
    PageDown,
    Home,
    End,
    /// Opens a folder, chooses a file (or This folder).
    Enter,
    /// Chooses the row marked, or (picking folders) the folder shown
    /// (`Tab`: most terminals send `Ctrl+Enter` as `Enter`).
    Choose,
    /// Opens the folder marked.
    Right,
    /// Up a folder.
    Left,
    Backspace,
    /// Clears the filter, or with none cancels.
    Escape,
    /// Shows or hides names starting with `.` (typing `.` first shows them too).
    ToggleHidden,
    /// Text typed or pasted.
    Text(String),
}

/// What a key did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Picked {
    Going,
    Chose(String),
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Row {
    This,
    Up,
    Entry(usize),
}

/// The picker's state.
#[derive(Debug, Clone)]
pub struct Picker {
    pub pick: Pick,
    /// The folder shown, a path from `/`.
    pub dir: String,
    pub home: Option<String>,
    /// Its entries, folders first, or what was wrong reading it.
    pub entries: Result<Vec<(String, bool)>, String>,
    pub filter: String,
    marked: usize,
    top: usize,
    pub hidden: bool,
}

impl Picker {
    /// Starts in `dir` (a path from `/`), reading it.
    pub fn new(pick: Pick, dir: &str, home: Option<&str>) -> Picker {
        let mut p = Picker {
            pick,
            dir: String::new(),
            home: home.map(tidy),
            entries: Ok(Vec::new()),
            filter: String::new(),
            marked: 0,
            top: 0,
            hidden: false,
        };
        p.go(dir);
        p
    }

    fn go(&mut self, dir: &str) {
        let dir = tidy(dir);
        let came_from = (parent(&self.dir) == dir && self.dir != dir)
            .then(|| self.dir.rsplit('/').next().map(str::to_owned))
            .flatten();
        self.entries = list_dir(&dir).map(|mut e| {
            e.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase())));
            e
        });
        self.dir = dir;
        self.filter.clear();
        self.top = 0;
        self.marked = 0;
        let rows = self.rows();
        let at = came_from
            .and_then(|name| rows.iter().position(|&r| self.entry(r).is_some_and(|e| e.0 == name)))
            .or_else(|| rows.iter().position(|r| matches!(r, Row::Entry(_))))
            .unwrap_or(0);
        self.mark(at);
    }

    fn rows(&self) -> Vec<Row> {
        let mut rows = Vec::new();
        if self.filter.is_empty() {
            if self.pick != Pick::File {
                rows.push(Row::This);
            }
            if self.dir != "/" {
                rows.push(Row::Up);
            }
        }
        let want = self.filter.to_lowercase();
        let dot = self.hidden || self.filter.starts_with('.');
        if let Ok(entries) = &self.entries {
            for (i, (name, _)) in entries.iter().enumerate() {
                if (dot || !name.starts_with('.')) && name.to_lowercase().contains(&want) {
                    rows.push(Row::Entry(i));
                }
            }
        }
        rows
    }

    fn entry(&self, r: Row) -> Option<&(String, bool)> {
        match r {
            Row::Entry(i) => self.entries.as_ref().ok()?.get(i),
            _ => None,
        }
    }

    fn hidden_count(&self) -> usize {
        if self.hidden || self.filter.starts_with('.') {
            return 0;
        }
        self.entries.as_ref().map_or(0, |e| e.iter().filter(|(n, _)| n.starts_with('.')).count())
    }

    fn mark(&mut self, at: usize) {
        let n = self.rows().len();
        self.marked = at.min(n.saturating_sub(1));
        if self.marked < self.top {
            self.top = self.marked;
        } else if self.marked >= self.top + ROWS {
            self.top = self.marked + 1 - ROWS;
        }
    }

    fn mark_first_entry(&mut self) {
        let at = self.rows().iter().position(|r| matches!(r, Row::Entry(_))).unwrap_or(0);
        self.mark(at);
    }

    /// What Choose would choose.
    pub fn choice(&self) -> Option<String> {
        let marked = self.rows().get(self.marked).copied();
        let fits = |r: Row| match (r, self.pick) {
            (Row::Up, _) => false,
            (Row::This, p) => p != Pick::File,
            (Row::Entry(_), Pick::Any) => true,
            (Row::Entry(_), p) => self.entry(r).is_some_and(|e| e.1 == (p == Pick::Dir)),
        };
        match marked {
            Some(Row::This) if fits(Row::This) => Some(self.dir.clone()),
            Some(r @ Row::Entry(_)) if fits(r) => self.entry(r).map(|e| join(&self.dir, &e.0)),
            _ if self.pick != Pick::File && self.entries.is_ok() => Some(self.dir.clone()),
            _ => None,
        }
    }

    fn activate(&mut self, r: Row) -> Picked {
        match r {
            Row::This => Picked::Chose(self.dir.clone()),
            Row::Up => {
                self.go(&parent(&self.dir));
                Picked::Going
            }
            Row::Entry(_) => match self.entry(r).cloned() {
                Some((name, true)) => {
                    self.go(&join(&self.dir, &name));
                    Picked::Going
                }
                Some((name, false)) if self.pick != Pick::Dir => Picked::Chose(join(&self.dir, &name)),
                _ => Picked::Going,
            },
        }
    }

    pub fn key(&mut self, key: PickKey) -> Picked {
        let marked = self.rows().get(self.marked).copied();
        match key {
            PickKey::Up => self.mark(self.marked.saturating_sub(1)),
            PickKey::Down => self.mark(self.marked + 1),
            PickKey::PageUp => self.mark(self.marked.saturating_sub(ROWS - 1)),
            PickKey::PageDown => self.mark(self.marked + ROWS - 1),
            PickKey::Home => self.mark(0),
            PickKey::End => self.mark(usize::MAX),
            PickKey::Enter => return marked.map_or(Picked::Going, |r| self.activate(r)),
            PickKey::Choose => return self.choice().map_or(Picked::Going, Picked::Chose),
            PickKey::Right => {
                if let Some(r) = marked.filter(|&r| self.entry(r).is_some_and(|e| e.1)) {
                    return self.activate(r);
                }
            }
            PickKey::Left => self.go(&parent(&self.dir)),
            PickKey::Backspace if !self.filter.is_empty() => {
                self.filter.pop();
                self.mark_first_entry();
            }
            PickKey::Backspace => self.go(&parent(&self.dir)),
            PickKey::Escape if !self.filter.is_empty() => {
                self.filter.clear();
                self.mark_first_entry();
            }
            PickKey::Escape => return Picked::Cancelled,
            PickKey::ToggleHidden => {
                self.hidden = !self.hidden;
                self.mark_first_entry();
            }
            PickKey::Text(t) => return self.typed(&t),
        }
        Picked::Going
    }

    /// Text typed or pasted: a path goes there, `/` opens the folder marked,
    /// anything else filters.
    fn typed(&mut self, t: &str) -> Picked {
        let t: String = t.chars().filter(|c| !c.is_control()).collect();
        let fresh = self.filter.is_empty() || t.chars().count() > 1;
        let path = match (t.as_str(), &self.home) {
            ("~" | "~/", Some(h)) if fresh => Some(format!("{h}/")),
            (s, Some(h)) if fresh && s.starts_with("~/") => Some(join(h, &s[2..])),
            (s, _) if fresh && s.starts_with('/') && s.len() > 1 => Some(s.to_owned()),
            ("/", _) if self.filter.is_empty() => Some("/".into()),
            _ => None,
        };
        if let Some(path) = path {
            if path.ends_with('/') {
                self.go(&path);
            } else {
                let (dir, name) = path.rsplit_once('/').unwrap_or(("/", &path));
                self.go(if dir.is_empty() { "/" } else { dir });
                self.filter = name.to_owned();
                self.mark_first_entry();
            }
            return Picked::Going;
        }
        if t == "/" {
            if let Some(r) = self.rows().get(self.marked).copied().filter(|&r| self.entry(r).is_some_and(|e| e.1)) {
                return self.activate(r);
            }
            return Picked::Going;
        }
        self.filter.push_str(&t);
        self.mark_first_entry();
        Picked::Going
    }

    /// The picker drawn as a box `width` columns wide (at least 30), each
    /// line exactly that wide, with SGR for the marked row and dim text.
    pub fn lines(&self, title: &str, text: &str, width: usize) -> Vec<String> {
        let w = width.max(30);
        let inner = w - 4;
        let row = |s: &str| format!("│ {} │", pad(s, inner));
        let mut out = Vec::new();
        let t = cut(&format!(" {title} "), inner);
        out.push(format!("╭─\x1b[1m{t}\x1b[22m{}╮", "─".repeat(w - 3 - t.chars().count())));
        if !text.is_empty() {
            out.push(row(&cut(text, inner)));
        }
        let shown = match &self.home {
            Some(h) if self.dir == *h => "~".to_owned(),
            Some(h) if self.dir.starts_with(&format!("{h}/")) => format!("~{}", &self.dir[h.len()..]),
            _ => self.dir.clone(),
        };
        out.push(row(&format!("\x1b[1m{}\x1b[22m", cut_left(&shown, inner))));
        let filter = if self.filter.is_empty() {
            format!("\x1b[2m{}\x1b[22m", cut("type to filter · / opens a folder · ~ home", inner - 2))
        } else {
            format!("{}▏", cut_left(&self.filter, inner - 4))
        };
        out.push(row(&format!("› {filter}")));
        out.push(format!("├{}┤", "─".repeat(w - 2)));
        let rows = self.rows();
        let note = match &self.entries {
            Err(e) => Some(format!("\x1b[31m{}\x1b[39m", cut(e, inner))),
            Ok(_) if !rows.iter().any(|r| matches!(r, Row::Entry(_))) => Some("\x1b[2mNothing here\x1b[22m".into()),
            _ => None,
        };
        let mut lines = 0;
        for (n, &r) in rows.iter().enumerate().skip(self.top).take(ROWS) {
            let label = match r {
                Row::This => "· This folder".to_owned(),
                Row::Up => "↑ Up a folder".to_owned(),
                _ => match self.entry(r) {
                    Some((name, true)) => format!("▸ {}/", clean(name)),
                    Some((name, false)) => format!("  {}", clean(name)),
                    None => String::new(),
                },
            };
            let body = pad(&cut(&label, inner), inner);
            out.push(if n == self.marked {
                format!("│ \x1b[7m{body}\x1b[27m │")
            } else {
                format!("│ {body} │")
            });
            lines += 1;
        }
        if let Some(n) = note
            && lines < ROWS
        {
            out.push(row(&format!("  {n}")));
            lines += 1;
        }
        for _ in lines..ROWS {
            out.push(row(""));
        }
        out.push(format!("├{}┤", "─".repeat(w - 2)));
        let hidden = self.hidden_count();
        let hint = if hidden > 0 { format!("{hidden} hidden: type . · ") } else { String::new() };
        let keys = format!("{hint}Enter open/choose · Tab choose · ← up · Esc cancel");
        out.push(row(&format!("\x1b[2m{}\x1b[22m", cut(&keys, inner))));
        out.push(format!("╰{}╯", "─".repeat(w - 2)));
        out
    }
}

fn clean(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).collect()
}

/// `s` cut to `n` characters, `…` at the end if it was longer.
fn cut(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        return s.to_owned();
    }
    let mut out: String = s.chars().take(n.saturating_sub(1)).collect();
    out.push('…');
    out
}

/// `s` cut to its last `n` characters, `…` at the start.
fn cut_left(s: &str, n: usize) -> String {
    let len = s.chars().count();
    if len <= n {
        return s.to_owned();
    }
    let rest: String = s.chars().skip(len - n.saturating_sub(1)).collect();
    format!("…{rest}")
}

/// `s` padded with spaces to `n` columns; SGR escapes take none.
fn pad(s: &str, n: usize) -> String {
    let mut cols = 0;
    let mut esc = false;
    for c in s.chars() {
        match (esc, c) {
            (_, '\x1b') => esc = true,
            (true, c) if c.is_ascii_alphabetic() => esc = false,
            (true, _) => {}
            _ => cols += 1,
        }
    }
    format!("{s}{}", " ".repeat(n.saturating_sub(cols)))
}

fn join(dir: &str, name: &str) -> String {
    if dir.ends_with('/') { format!("{dir}{name}") } else { format!("{dir}/{name}") }
}

fn parent(dir: &str) -> String {
    let d = dir.trim_end_matches('/');
    match d.rsplit_once('/') {
        Some(("", _)) | None => "/".into(),
        Some((p, _)) => p.to_owned(),
    }
}

fn tidy(dir: &str) -> String {
    let mut s = String::with_capacity(dir.len());
    for c in dir.chars() {
        if !(c == '/' && s.ends_with('/')) {
            s.push(c);
        }
    }
    let t = s.trim_end_matches('/');
    if t.is_empty() { "/".into() } else { t.to_owned() }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder with `docs/plan.md`, `notes.md` and `.hidden` in it.
    fn place() -> String {
        let d = std::env::temp_dir().join(format!(
            "termmd-picker-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("docs")).unwrap();
        std::fs::write(d.join("docs/plan.md"), "").unwrap();
        std::fs::write(d.join("notes.md"), "").unwrap();
        std::fs::write(d.join(".hidden"), "").unwrap();
        d.to_str().unwrap().to_owned()
    }

    fn visible(s: &str) -> String {
        let mut out = String::new();
        let mut esc = false;
        for c in s.chars() {
            match (esc, c) {
                (_, '\x1b') => esc = true,
                (true, c) if c.is_ascii_alphabetic() => esc = false,
                (true, _) => {}
                _ => out.push(c),
            }
        }
        out
    }

    #[test]
    fn a_file_is_found_and_chosen() {
        let d = place();
        let mut p = Picker::new(Pick::File, &d, None);
        assert_eq!(p.rows().len(), 3, "up, docs, notes.md: .hidden hidden");
        assert_eq!(p.key(PickKey::Enter), Picked::Going, "docs, marked first, opened");
        assert!(p.dir.ends_with("/docs"));
        assert_eq!(p.key(PickKey::Enter), Picked::Chose(format!("{d}/docs/plan.md")));
        p.key(PickKey::Backspace);
        assert_eq!(p.dir, d);
        assert_eq!(p.choice(), None, "a folder marked: no file");
        p.key(PickKey::Text("note".into()));
        assert_eq!(p.key(PickKey::Choose), Picked::Chose(format!("{d}/notes.md")));
        p.key(PickKey::Escape);
        assert_eq!(p.key(PickKey::Escape), Picked::Cancelled);
        p.key(PickKey::ToggleHidden);
        assert_eq!(p.rows().len(), 4);
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_folder_is_chosen_and_paths_go_there() {
        let d = place();
        let mut p = Picker::new(Pick::Dir, &format!("{d}/docs"), Some(&d));
        assert_eq!(p.choice(), Some(format!("{d}/docs")), "the file marked: the folder shown");
        p.key(PickKey::Text("~".into()));
        assert_eq!(p.dir, d);
        p.key(PickKey::Home);
        assert_eq!(p.key(PickKey::Enter), Picked::Chose(d.clone()), "This folder");
        p.key(PickKey::Text("/no/such/place/".into()));
        assert!(p.entries.is_err());
        let lines = p.lines("Folder", "Where?", 50);
        assert!(lines.iter().all(|l| visible(l).chars().count() == 50), "{lines:#?}");
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn its_lines_fit() {
        let d = place();
        let p = Picker::new(Pick::Any, &d, None);
        for w in [30, 64, 120] {
            let lines = p.lines("A long title that may not fit at all in a narrow box", "Pin a file", w);
            assert!(lines.iter().all(|l| visible(l).chars().count() == w), "{w}: {lines:#?}");
            assert_eq!(lines.len(), ROWS + 8, "frame, text, folder, filter, rules, rows, keys");
        }
        std::fs::remove_dir_all(d).unwrap();
    }
}
