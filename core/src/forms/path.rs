//! A file or folder chosen (`kind=path`, FORMS.md "Choosing a file or
//! folder"): the folder shown, its entries as the program listed them, the
//! filter typed, and the row marked. termmd never reads a folder itself: it
//! asks the program (`form ; list`) and the program answers (`form ;
//! entries`), so a program on a server shows the server's files.

use crate::input::{Key, Mods};

/// The most entries a folder shows.
pub const MAX_ENTRIES: usize = 20_000;
/// The longest a name may be, in bytes.
const MAX_NAME: usize = 1024;
/// How many rows the list shows.
pub const ROWS: usize = 12;

/// What may be chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    File,
    Dir,
    /// A file or a folder.
    Any,
}

impl Pick {
    pub fn parse(s: &str) -> Option<Pick> {
        Some(match s {
            "file" => Pick::File,
            "dir" => Pick::Dir,
            "any" => Pick::Any,
            _ => return None,
        })
    }
}

/// One of a folder's entries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// As the program named it: what a path is made from.
    pub name: String,
    pub dir: bool,
}

impl Entry {
    /// Its name to show: control characters gone.
    pub fn shown(&self) -> String {
        self.name.chars().filter(|c| !c.is_control()).collect()
    }
}

/// A row of the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row {
    /// The folder shown, to choose it (`dir` and `any`).
    This,
    /// Its parent.
    Up,
    /// An entry, by its place in `entries`.
    Entry(usize),
}

/// The texts the list shows, looked up when the box is made.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BrowseTexts {
    pub this: String,
    pub up: String,
    pub loading: String,
    pub empty: String,
    pub filter: String,
    /// `{n}` is how many.
    pub hidden: String,
}

/// What a key did to the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Did {
    Same,
    Changed,
    /// This path was chosen.
    Chose(String),
}

/// The list's state.
#[derive(Debug, Clone, PartialEq)]
pub struct Browse {
    pub pick: Pick,
    /// The folder shown, as the program writes paths (`/`-separated).
    pub dir: String,
    /// What `~` goes to, if the program said.
    pub home: Option<String>,
    /// Its entries, folders first; `None` until the program lists them.
    pub entries: Option<Vec<Entry>>,
    /// What the program said was wrong with the folder.
    pub error: Option<String>,
    pub filter: String,
    /// The row marked, in [`Browse::rows`].
    pub marked: usize,
    /// The first row shown.
    pub top: usize,
    /// Names starting with `.` shown.
    pub hidden: bool,
    /// A folder to ask the program for: the terminal takes it and asks.
    pub want: Option<String>,
    /// The entry to mark once the folder comes (the one gone up from).
    came_from: Option<String>,
    pub texts: BrowseTexts,
}

impl Browse {
    pub fn new(pick: Pick, dir: &str, home: Option<String>, texts: BrowseTexts) -> Browse {
        let dir = tidy(dir);
        Browse {
            pick,
            want: Some(dir.clone()),
            dir,
            home: home.map(|h| tidy(&h)),
            entries: None,
            error: None,
            filter: String::new(),
            marked: 0,
            top: 0,
            hidden: false,
            came_from: None,
            texts,
        }
    }

    /// The rows, in order: this folder, up, then the entries that pass.
    pub fn rows(&self) -> Vec<Row> {
        let mut rows = Vec::new();
        if self.pick != Pick::File && self.filter.is_empty() {
            rows.push(Row::This);
        }
        if self.dir != "/" && self.filter.is_empty() {
            rows.push(Row::Up);
        }
        let want = self.filter.to_lowercase();
        let dot = self.hidden || self.filter.starts_with('.');
        for (i, e) in self.entries.iter().flatten().enumerate() {
            if (!dot && e.name.starts_with('.')) || !e.name.to_lowercase().contains(&want) {
                continue;
            }
            rows.push(Row::Entry(i));
        }
        rows
    }

    /// How many entries are hidden for starting with `.`.
    pub fn hidden_count(&self) -> usize {
        if self.hidden || self.filter.starts_with('.') {
            return 0;
        }
        self.entries.iter().flatten().filter(|e| e.name.starts_with('.')).count()
    }

    pub fn entry(&self, r: Row) -> Option<&Entry> {
        match r {
            Row::Entry(i) => self.entries.as_ref()?.get(i),
            _ => None,
        }
    }

    /// The path `r` stands for.
    pub fn path_of(&self, r: Row) -> String {
        match r {
            Row::This => self.dir.clone(),
            Row::Up => parent(&self.dir),
            Row::Entry(_) => join(&self.dir, &self.entry(r).map_or(String::new(), |e| e.name.clone())),
        }
    }

    /// What OK chooses: the marked row if it can be chosen, else (picking
    /// folders) the folder shown.
    pub fn choice(&self) -> Option<String> {
        let rows = self.rows();
        let marked = rows.get(self.marked).copied();
        let fits = |r: Row| match (r, self.pick) {
            (Row::Up, _) => false,
            (Row::This, p) => p != Pick::File,
            (Row::Entry(_), Pick::Any) => true,
            (Row::Entry(_), p) => self.entry(r).is_some_and(|e| e.dir == (p == Pick::Dir)),
        };
        match marked {
            Some(r) if fits(r) => Some(self.path_of(r)),
            _ if self.pick != Pick::File && self.entries.is_some() => Some(self.dir.clone()),
            _ => None,
        }
    }

    /// Goes to folder `dir`, asking the program for it.
    pub fn go(&mut self, dir: &str) {
        let dir = tidy(dir);
        self.came_from = None;
        if parent(&self.dir) == dir && self.dir != dir {
            self.came_from = self.dir.rsplit('/').next().map(str::to_owned);
        }
        self.dir = dir.clone();
        self.entries = None;
        self.error = None;
        self.filter.clear();
        self.marked = 0;
        self.top = 0;
        self.want = Some(dir);
    }

    /// The program's listing of `dir` (or part of it: `more` adds to what
    /// came before), or what was wrong. Whether it was for the folder shown.
    pub fn listed(&mut self, dir: &str, mut entries: Vec<Entry>, more: bool, error: Option<String>) -> bool {
        if tidy(dir) != self.dir {
            return false;
        }
        entries.retain(|e| !e.name.is_empty() && e.name.len() <= MAX_NAME && !e.name.contains('/'));
        let mut all = if more { self.entries.take().unwrap_or_default() } else { Vec::new() };
        all.extend(entries);
        all.truncate(MAX_ENTRIES);
        all.sort_by(|a, b| b.dir.cmp(&a.dir).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
        all.dedup_by(|a, b| a.name == b.name);
        self.entries = Some(all);
        self.error = error.or(self.error.take().filter(|_| more));
        if let Some(name) = self.came_from.take() {
            let rows = self.rows();
            if let Some(at) = rows.iter().position(|&r| self.entry(r).is_some_and(|e| e.name == name)) {
                self.mark(at);
                return true;
            }
        }
        if !more {
            self.mark_first_entry();
        }
        true
    }

    /// Marks the first entry (past this folder and up), or the first row.
    fn mark_first_entry(&mut self) {
        let at = self.rows().iter().position(|r| matches!(r, Row::Entry(_))).unwrap_or(0);
        self.mark(at);
    }

    /// Marks row `at` (kept within the rows), the list scrolled to show it.
    pub fn mark(&mut self, at: usize) {
        let n = self.rows().len();
        self.marked = at.min(n.saturating_sub(1));
        if self.marked < self.top {
            self.top = self.marked;
        } else if self.marked >= self.top + ROWS {
            self.top = self.marked + 1 - ROWS;
        }
    }

    /// Enter on row `r`: a folder opened (or chosen, for `This`), a file chosen.
    pub fn activate(&mut self, r: Row) -> Did {
        match r {
            Row::This => Did::Chose(self.dir.clone()),
            Row::Up => {
                self.go(&parent(&self.dir));
                Did::Changed
            }
            Row::Entry(_) => match self.entry(r).map(|e| e.dir) {
                Some(true) => {
                    self.go(&self.path_of(r));
                    Did::Changed
                }
                Some(false) if self.pick != Pick::Dir => Did::Chose(self.path_of(r)),
                _ => Did::Same,
            },
        }
    }

    /// A key, while the list has the keyboard.
    pub fn key(&mut self, key: Key, mods: Mods, text: Option<&str>) -> Did {
        let rows = self.rows();
        let marked = rows.get(self.marked).copied();
        match key {
            Key::Up => self.mark(self.marked.saturating_sub(1)),
            Key::Down => self.mark(self.marked + 1),
            Key::PageUp => self.mark(self.marked.saturating_sub(ROWS - 1)),
            Key::PageDown => self.mark(self.marked + ROWS - 1),
            Key::Home if self.filter.is_empty() || mods.ctrl => self.mark(0),
            Key::End if self.filter.is_empty() || mods.ctrl => self.mark(usize::MAX),
            Key::Enter if mods.ctrl => return self.choice().map_or(Did::Same, Did::Chose),
            Key::Enter => return marked.map_or(Did::Same, |r| self.activate(r)),
            Key::Right if marked.and_then(|r| self.entry(r)).is_some_and(|e| e.dir) => {
                return marked.map_or(Did::Same, |r| self.activate(r));
            }
            Key::Left if self.dir != "/" => self.go(&parent(&self.dir)),
            Key::Backspace if !self.filter.is_empty() => {
                self.filter.pop();
                self.mark_first_entry();
            }
            Key::Backspace if self.dir != "/" => self.go(&parent(&self.dir)),
            Key::Escape if !self.filter.is_empty() => {
                self.filter.clear();
                self.mark_first_entry();
            }
            Key::Char('h') if mods.ctrl => {
                self.hidden = !self.hidden;
                self.mark_first_entry();
            }
            Key::Char('u') if mods.ctrl && !self.filter.is_empty() => {
                self.filter.clear();
                self.mark_first_entry();
            }
            _ if !mods.ctrl && !mods.alt && !mods.super_ => {
                let Some(t) = text.filter(|t| !t.is_empty() && !t.chars().any(char::is_control)) else {
                    return Did::Same;
                };
                return self.typed(t);
            }
            _ => return Did::Same,
        }
        Did::Changed
    }

    /// Text typed or pasted: a path (`/…`, `~/…`) goes there, `/` after a
    /// folder's name opens it, anything else filters the list.
    pub fn typed(&mut self, t: &str) -> Did {
        let t: String = t.chars().filter(|c| !c.is_control()).collect();
        let home = self.home.clone();
        // At the filter's start, or pasted whole (more than a key types).
        let fresh = self.filter.is_empty() || t.chars().count() > 1;
        let full = match (t.as_str(), &home) {
            ("~" | "~/", Some(h)) if fresh => Some(format!("{h}/")),
            (s, Some(h)) if fresh && s.starts_with("~/") => Some(join(h, &s[2..])),
            (s, _) if fresh && s.starts_with('/') && s.len() > 1 => Some(s.to_owned()),
            ("/", _) if self.filter.is_empty() => Some("/".into()),
            _ => None,
        };
        if let Some(path) = full {
            // A folder (ending `/`) is gone to; else its folder, filtered by the rest.
            if path.ends_with('/') {
                self.go(&path);
            } else {
                let (dir, name) = path.rsplit_once('/').unwrap_or(("/", &path));
                self.go(if dir.is_empty() { "/" } else { dir });
                self.filter = name.to_owned();
            }
            return Did::Changed;
        }
        // `/` after part of a name: the folder marked opened.
        if t == "/" {
            let marked = self.rows().get(self.marked).copied();
            return match marked {
                Some(r) if self.entry(r).is_some_and(|e| e.dir) => self.activate(r),
                _ => Did::Same,
            };
        }
        if self.filter.len() + t.len() > MAX_NAME {
            return Did::Same;
        }
        self.filter.push_str(&t);
        self.mark_first_entry();
        Did::Changed
    }
}

/// `dir` and `name` joined by one `/`.
pub fn join(dir: &str, name: &str) -> String {
    if dir.ends_with('/') { format!("{dir}{name}") } else { format!("{dir}/{name}") }
}

/// The folder above `dir` (`/` above itself).
pub fn parent(dir: &str) -> String {
    let d = dir.trim_end_matches('/');
    match d.rsplit_once('/') {
        Some(("", _)) | None => "/".into(),
        Some((p, _)) => p.to_owned(),
    }
}

/// `dir` without a `/` at its end (but `/` itself), `//` as `/`.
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

    fn e(name: &str, dir: bool) -> Entry {
        Entry { name: name.into(), dir }
    }

    fn listed(pick: Pick) -> Browse {
        let mut b = Browse::new(pick, "/home/me/", Some("/home/me".into()), BrowseTexts::default());
        assert_eq!(b.want.take().as_deref(), Some("/home/me"), "asks for where it starts");
        assert!(b.listed(
            "/home/me",
            vec![e("notes.md", false), e("Projects", true), e(".config", true), e("a.pdf", false), e("docs", true)],
            false,
            None
        ));
        b
    }

    #[test]
    fn paths_join_and_go_up() {
        assert_eq!((join("/", "a"), join("/a", "b"), join("/a/", "b")), ("/a".into(), "/a/b".into(), "/a/b".into()));
        assert_eq!(
            (parent("/a/b"), parent("/a"), parent("/"), parent("/a/b/")),
            ("/a".into(), "/".into(), "/".into(), "/a".into())
        );
        assert_eq!((tidy("/a//b/"), tidy("/"), tidy("//")), ("/a/b".into(), "/".into(), "/".into()));
    }

    #[test]
    fn folders_first_hidden_hidden_and_the_first_entry_marked() {
        let b = listed(Pick::File);
        let names: Vec<String> = b
            .rows()
            .iter()
            .map(|&r| match r {
                Row::Up => "..".into(),
                Row::This => ".".into(),
                r => b.entry(r).unwrap().name.clone(),
            })
            .collect();
        assert_eq!(names, ["..", "docs", "Projects", "a.pdf", "notes.md"]);
        assert_eq!(b.hidden_count(), 1);
        assert_eq!(b.marked, 1, "docs");
        let mut d = listed(Pick::Dir);
        assert_eq!(d.rows()[0], Row::This, "a folder can be chosen: this one");
        d.key(Key::Char('h'), Mods { ctrl: true, ..Mods::NONE }, None);
        assert!(d.rows().iter().any(|&r| d.entry(r).is_some_and(|e| e.name == ".config")));
    }

    #[test]
    fn enter_opens_folders_and_chooses_files() {
        let mut b = listed(Pick::File);
        assert_eq!(b.key(Key::Enter, Mods::NONE, None), Did::Changed);
        assert_eq!(
            (b.dir.as_str(), b.want.take().as_deref(), b.entries.is_none()),
            ("/home/me/docs", Some("/home/me/docs"), true)
        );
        assert!(
            !b.listed("/elsewhere", vec![e("x", false)], false, None),
            "a listing for another folder is passed over"
        );
        b.listed("/home/me/docs", vec![e("plan.md", false)], false, None);
        assert_eq!(b.key(Key::Enter, Mods::NONE, None), Did::Chose("/home/me/docs/plan.md".into()));
        // Up again: the folder come from is marked.
        b.key(Key::Backspace, Mods::NONE, None);
        assert_eq!(b.want.take().as_deref(), Some("/home/me"));
        b.listed("/home/me", vec![e("Projects", true), e("docs", true)], false, None);
        assert_eq!(b.rows()[b.marked], Row::Entry(0), "docs, sorted first");
        assert_eq!(b.entry(b.rows()[b.marked]).unwrap().name, "docs");
    }

    #[test]
    fn typing_filters_and_paths_go_there() {
        let mut b = listed(Pick::Any);
        b.typed("pd");
        assert_eq!(b.rows(), [Row::Entry(3)], "a.pdf: no this or up while filtering");
        assert_eq!(b.choice().as_deref(), Some("/home/me/a.pdf"));
        b.key(Key::Escape, Mods::NONE, None);
        assert!(b.filter.is_empty());
        b.typed("Proj");
        b.typed("/");
        assert_eq!(b.dir, "/home/me/Projects", "a folder's name and / opens it");
        b.typed("~");
        assert_eq!(b.dir, "/home/me");
        b.typed("/etc/host");
        assert_eq!((b.dir.as_str(), b.filter.as_str()), ("/etc", "host"));
        b.typed("~/docs/");
        assert_eq!(b.dir, "/home/me/docs");
    }

    #[test]
    fn ok_chooses_what_fits() {
        let mut d = listed(Pick::Dir);
        assert_eq!(d.choice().as_deref(), Some("/home/me/docs"), "the folder marked");
        d.key(Key::End, Mods::NONE, None);
        assert_eq!(d.choice().as_deref(), Some("/home/me"), "a file marked: the folder shown");
        assert_eq!(d.key(Key::Enter, Mods::NONE, None), Did::Same, "a file isn't chosen when picking folders");
        let mut f = listed(Pick::File);
        f.mark(0);
        assert_eq!(f.choice(), None, "up isn't a file");
        f.go("/nowhere");
        assert_eq!(Browse { entries: None, ..f.clone() }.choice(), None);
        assert!(f.listed("/nowhere", Vec::new(), false, Some("No such folder".into())));
        assert_eq!(f.error.as_deref(), Some("No such folder"));
    }

    #[test]
    fn the_list_scrolls_to_the_marked_row() {
        let mut b = Browse::new(Pick::File, "/", None, BrowseTexts::default());
        b.listed("/", (0..50).map(|i| e(&format!("f{i:02}"), false)).collect(), false, None);
        b.key(Key::PageDown, Mods::NONE, None);
        b.key(Key::PageDown, Mods::NONE, None);
        assert!(b.top > 0 && b.marked >= b.top && b.marked < b.top + ROWS);
        b.key(Key::Home, Mods::NONE, None);
        assert_eq!((b.marked, b.top), (0, 0));
        // In parts: the second adds to the first.
        b.listed("/", vec![e("zz", false)], true, None);
        assert_eq!(b.entries.as_ref().unwrap().len(), 51);
    }
}
