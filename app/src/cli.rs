//! Command-line options, compatible with what `xdg-terminal-exec` passes
//! (`X-TerminalArg*` in `dist/termmd.desktop`) and with foot's spellings.

use std::ffi::OsString;
use std::path::PathBuf;

pub const USAGE: &str = "\
Usage: termmd [options] [-e] [command [args...]]
       termmd --md [--place KEYS] [--doc NAME] [FILE...]
       termmd --show FILE...
       termmd --ask KIND TEXT [--title T] [--value V] [--min N] [--max N]
                                     [--options ID,ID] [--lang-file FILE]
       termmd --ask get_path TEXT [--pick file|dir|any] [--dir DIR]
       termmd --form FILE

Options:
  -e, --                       run the rest of the line instead of the shell
      --app-id=ID              Wayland app id (default termmd)
      --title=TITLE            initial window title
  -D, --working-directory=DIR  start in DIR
      --hold                   keep the window open after the command exits
      --config=FILE            read FILE instead of termmd.toml
      --md [--place KEYS] [--doc NAME] [FILE...]
                               print Markdown files (or stdin) for termmd
                               to lay out (headings, lists, tables, images), then
                               exit; KEYS draw them as a block ('right w=40% wrap=left'),
                               NAME adds them to that session document
      --show FILE...           inside termmd: show files tied to the files
                               themselves, following changes to them; other
                               kinds as Markdown made for them (a PNG as its
                               image, CSV as a table, code in a block)
                               (Ctrl+Shift+E edits Markdown; ZZ writes and stops)
      --ask KIND TEXT          inside termmd: ask in a prompt box and wait for
                               the answer. KIND: yesno, okcancel, message, info,
                               error, or a value: get_bool, get_enum, get_f32,
                               get_f64, get_string, get_text (many lines:
                               --lines N shown; Ctrl+Enter is OK), get_path (a
                               file, --pick dir a folder, any either, from
                               --dir, default here). Prints the button's ID (YNC_YES), and
                               a get's value after a space, %XX-encoded
                               (spaces too): GETSTRING_OK Sky%20blue. An enum's
                               --options are IDs, their texts in --lang-file
                               (ID = \"text\" lines; [de] and so on for other
                               languages). Exits 0 for Yes or OK, 1 for No,
                               2 for Cancel, 3 if the terminal doesn't answer,
                               4 if it turned the box down (or FILE is bad)
      --form FILE              inside termmd: show the form FILE describes (a
                               TOML file: docs/FORMS.md) and wait for it. Prints
                               the button's ID, then with OK a line for each
                               control: its name and value, encoded as --ask's.
                               Exits as --ask does
      --embed[=KEYS]           inside termmd: run the command in a region of
                               this terminal, placed as images are (KEYS like
                               'fixed=10,10 w=80 h=25'; default 80x24 cells;
                               focus=no: the shell keeps the keyboard focus)
  -h, --help                   show this help
  -v, --version                show the version";

/// Shown at the top of a new window and by `--version`.
pub const BANNER: &str =
    concat!("termmd v", env!("CARGO_PKG_VERSION"), "\nCopyright © 2026\nRichard Binet\nsawdust and swarf");

/// `--md`: what to print and how to place it.
#[derive(Debug, Default, PartialEq)]
pub struct Markdown {
    /// Placement keys for `OSC 7701 ; md`.
    pub place: Option<String>,
    /// The session document to add to.
    pub doc: Option<String>,
    pub files: Vec<PathBuf>,
}

/// `--place right w=40%`: the first word may be the side alone.
fn place_keys(v: &str) -> String {
    match v.split_whitespace().next() {
        Some(first) if !first.contains('=') => format!("place={v}"),
        _ => v.to_owned(),
    }
}

#[derive(Debug, Default, PartialEq)]
pub struct Options {
    pub command: Option<Vec<OsString>>,
    pub app_id: Option<String>,
    pub title: Option<String>,
    pub working_directory: Option<PathBuf>,
    pub hold: bool,
    pub config: Option<PathBuf>,
    /// `--embed`: placement keys for running inside the outer termmd.
    pub embed: Option<String>,
}

#[derive(Debug, PartialEq)]
pub enum Action {
    Run(Options),
    Help,
    Version,
    /// Print these files (stdin when empty) as a Markdown region.
    Markdown(Markdown),
    /// Show these files as linked documents.
    Show(Vec<PathBuf>),
    /// Ask in a prompt box (docs/FORMS.md).
    Ask(Asking),
    /// Show a form a file describes.
    Form(PathBuf),
}

/// `--ask`: the box, and a file of texts for its options' IDs.
#[derive(Debug, PartialEq)]
pub struct Asking {
    pub ask: termmd_forms::Ask,
    pub lang_file: Option<PathBuf>,
}

/// `--ask`'s arguments: the kind (a GetX names its type), the text, then options.
fn ask(args: Vec<String>) -> Result<Asking, String> {
    use termmd_forms::{Ask, Kind};
    let usage = || format!("--ask KIND TEXT [options]\n\n{USAGE}");
    let mut args = args.into_iter();
    let word = args.next().ok_or_else(usage)?;
    let (kind, ty) = match word.strip_prefix("get_") {
        Some("path") => (Kind::Path, None),
        Some(ty) if ["bool", "enum", "f32", "f64", "string", "text"].contains(&ty) => (Kind::Get, Some(ty.to_owned())),
        Some(_) => {
            return Err(format!(
                "--ask: unknown {word:?} (get_bool, get_enum, get_f32, get_f64, get_string, get_text, get_path)"
            ));
        }
        None if word == "get" => {
            return Err("--ask: get_bool, get_enum, get_f32, get_f64, get_string or get_text".into());
        }
        None => (Kind::parse(&word).ok_or_else(usage)?, None),
    };
    let mut a = Ask { tag: format!("ask{}", std::process::id()), kind: Some(kind), ty, ..Ask::default() };
    let mut lang_file = None;
    a.text = args.next().ok_or_else(usage)?;
    while let Some(flag) = args.next() {
        let (name, inline) = match flag.split_once('=') {
            Some((n, v)) => (n.to_owned(), Some(v.to_owned())),
            None => (flag.clone(), None),
        };
        let Some(value) = inline.or_else(|| args.next()) else { return Err(format!("{name} needs a value")) };
        let number = |v: &str| v.parse::<f64>().map_err(|_| format!("{name}: {v:?} isn't a number"));
        match name.as_str() {
            "--title" => a.title = Some(value),
            "--value" => a.value = Some(value),
            "--min" => a.min = Some(number(&value)?),
            "--max" => a.max = Some(number(&value)?),
            "--options" => {
                a.options = value.split(',').map(str::to_owned).collect();
                if let Some(bad) = a.options.iter().find(|o| !termmd_forms::valid_id(o)) {
                    return Err(format!("--options: {bad:?} isn't an ID (letters, digits, - and _)"));
                }
            }
            "--lang-file" => lang_file = Some(PathBuf::from(value)),
            "--pick" => a.pick = Some(termmd_forms::Pick::parse(&value).ok_or("--pick: file, dir or any")?),
            "--dir" => a.dir = Some(value),
            "--lines" => {
                a.lines = Some(value.parse().ok().filter(|n| (1..=20).contains(n)).ok_or("--lines: 1 to 20")?);
            }
            _ => return Err(format!("--ask: unknown option {name:?}")),
        }
    }
    if kind == Kind::Path {
        // From / , as the protocol wants: --dir made whole, here by default.
        let here = std::env::current_dir().map_err(|e| format!("--ask get_path: {e}"))?;
        let dir = a.dir.take().map_or(here.clone(), |d| here.join(d));
        a.dir = Some(dir.to_str().ok_or("--dir: not UTF-8")?.to_owned());
        a.pick.get_or_insert(termmd_forms::Pick::File);
        a.home = std::env::var("HOME").ok().filter(|h| h.starts_with('/'));
    } else if a.pick.is_some() || a.dir.is_some() {
        return Err("--pick and --dir are for get_path".into());
    }
    if a.ty.as_deref() == Some("enum") && a.options.is_empty() {
        return Err("--ask get_enum needs --options".into());
    }
    Ok(Asking { ask: a, lang_file })
}

/// Parse the arguments after the program name.
pub fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Action, String> {
    let mut o = Options::default();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let Some(s) = arg.to_str() else {
            // Not UTF-8: only a command can be that.
            o.command = Some(std::iter::once(arg).chain(args).collect());
            break;
        };
        if s == "-e" || s == "--" {
            o.command = Some(args.collect()).filter(|c: &Vec<_>| !c.is_empty());
            break;
        }
        if !s.starts_with('-') || s == "-" {
            o.command = Some(std::iter::once(arg).chain(args).collect());
            break;
        }
        // `--name=value`, `--name value`, `-D value`.
        let (name, inline) = match s.split_once('=') {
            Some((n, v)) if n.starts_with("--") => (n, Some(v.to_owned())),
            _ => (s, None),
        };
        let mut value = |what: &str| -> Result<String, String> {
            match inline.clone() {
                Some(v) => Ok(v),
                None => match args.next() {
                    Some(v) => v.into_string().map_err(|_| format!("{name}: {what} must be UTF-8")),
                    None => Err(format!("{name} needs {what}")),
                },
            }
        };
        match name {
            "-h" | "--help" => return Ok(Action::Help),
            "-v" | "--version" => return Ok(Action::Version),
            "--md" if inline.is_none() => {
                let mut rest: Vec<OsString> = args.collect();
                let (mut place, mut doc) = (None, None);
                while let Some(flag) = rest.first().and_then(|a| a.to_str()).map(str::to_owned) {
                    let (key, value) = match flag.split_once('=') {
                        Some((k, v)) if k == "--place" || k == "--doc" => (k.to_owned(), Some(v.to_owned())),
                        _ if flag == "--place" || flag == "--doc" => (flag.clone(), None),
                        _ => break,
                    };
                    let taken = if value.is_some() { 1 } else { 2 };
                    let value = value.or_else(|| rest.get(1).and_then(|a| a.to_str()).map(str::to_owned));
                    let Some(value) = value else { return Err(format!("{key} needs a value")) };
                    if key == "--place" {
                        place = Some(place_keys(&value));
                    } else {
                        doc = Some(value);
                    }
                    rest.drain(..taken);
                }
                let files = rest.into_iter().map(PathBuf::from).collect();
                return Ok(Action::Markdown(Markdown { place, doc, files }));
            }
            "--show" if inline.is_none() => {
                let files: Vec<PathBuf> = args.map(PathBuf::from).collect();
                if files.is_empty() {
                    return Err(format!("--show needs a file\n\n{USAGE}"));
                }
                return Ok(Action::Show(files));
            }
            "--form" => {
                let path = inline.map(OsString::from).or_else(|| args.next()).ok_or("--form needs a FILE")?;
                return Ok(Action::Form(PathBuf::from(path)));
            }
            "--ask" if inline.is_none() => {
                let rest: Result<Vec<String>, _> = args.map(OsString::into_string).collect();
                let rest = rest.map_err(|_| "--ask: arguments must be UTF-8".to_owned())?;
                return ask(rest).map(Action::Ask);
            }
            "--app-id" | "--class" => o.app_id = Some(value("an app id")?).filter(|v| !v.is_empty()),
            "--title" | "-T" => o.title = Some(value("a title")?),
            "--working-directory" | "-D" | "--dir" => o.working_directory = Some(value("a directory")?.into()),
            "--config" | "-c" => o.config = Some(value("a file")?.into()),
            "--hold" if inline.is_none() => o.hold = true,
            "--embed" => o.embed = Some(inline.unwrap_or_default()),
            _ => return Err(format!("unknown option {s:?}\n\n{USAGE}")),
        }
    }
    Ok(Action::Run(o))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(args: &[&str]) -> Result<Options, String> {
        match parse(args.iter().map(OsString::from))? {
            Action::Run(o) => Ok(o),
            other => panic!("{other:?}"),
        }
    }

    fn cmd(args: &[&str]) -> Option<Vec<OsString>> {
        Some(args.iter().map(OsString::from).collect())
    }

    #[test]
    fn xdg_terminal_exec_style() {
        // xdg-terminal-exec --app-id=x --title=t --dir=/tmp --hold -- vim a
        let o = run(&["--app-id=x", "--title=t", "--working-directory=/tmp", "--hold", "-e", "vim", "a"]).unwrap();
        assert_eq!(
            o,
            Options {
                command: cmd(&["vim", "a"]),
                app_id: Some("x".into()),
                title: Some("t".into()),
                working_directory: Some("/tmp".into()),
                hold: true,
                config: None,
                embed: None,
            }
        );
    }

    #[test]
    fn ask() {
        let a = |args: &[&str]| match parse(["--ask"].iter().chain(args).map(OsString::from)) {
            Ok(Action::Ask(a)) => Ok(a.ask),
            Ok(other) => panic!("{other:?}"),
            Err(e) => Err(e),
        };
        let yes = a(&["yesno", "Delete the logs?", "--title", "Logs"]).unwrap();
        assert_eq!(yes.kind, Some(termmd_forms::Kind::YesNoCancel));
        assert_eq!((yes.text.as_str(), yes.title.as_deref()), ("Delete the logs?", Some("Logs")));
        let get = a(&["get_f64", "Speed", "--min=0", "--max", "10", "--value", "2.5"]).unwrap();
        assert_eq!(
            (get.ty.as_deref(), get.min, get.max, get.value.as_deref()),
            (Some("f64"), Some(0.0), Some(10.0), Some("2.5"))
        );
        let e = a(&["get_enum", "Colour", "--options", "COL_RED,COL_GREEN"]).unwrap();
        assert_eq!(
            (e.ty.as_deref(), e.options.as_slice()),
            (Some("enum"), &["COL_RED".to_owned(), "COL_GREEN".into()][..])
        );
        assert!(a(&["get_enum", "Colour", "--options", "dark red"]).is_err(), "options are IDs");
        assert!(a(&["get", "f64", "Speed"]).is_err(), "a GetX names its type");
        let args = ["--ask", "get_enum", "Colour", "--options", "A", "--lang-file", "c.toml"];
        match parse(args.iter().map(OsString::from)) {
            Ok(Action::Ask(a)) => assert_eq!(a.lang_file, Some("c.toml".into())),
            other => panic!("{other:?}"),
        }
        assert!(a(&["get_enum", "Colour"]).is_err(), "options needed");
        assert!(a(&["get_date", "When"]).is_err());
        let p = a(&["get_path", "Pin", "--pick", "dir", "--dir", "/tmp"]).unwrap();
        assert_eq!(
            (p.kind, p.pick, p.dir.as_deref()),
            (Some(termmd_forms::Kind::Path), Some(termmd_forms::Pick::Dir), Some("/tmp"))
        );
        assert!(a(&["get_path", "Pin"]).unwrap().dir.is_some_and(|d| d.starts_with('/')), "here, whole");
        assert!(a(&["get_string", "Name", "--dir", "/tmp"]).is_err());
        let t = a(&["get_text", "Notes", "--lines", "8"]).unwrap();
        assert_eq!((t.ty.as_deref(), t.lines), (Some("text"), Some(8)));
        assert!(a(&["get_text", "Notes", "--lines", "50"]).is_err());
        assert!(a(&["maybe", "x"]).is_err());
        assert!(a(&["okcancel"]).is_err(), "no text");
        assert!(a(&["get_f32", "x", "--min", "low"]).is_err());
    }

    #[test]
    fn form() {
        let p = |args: &[&str]| parse(args.iter().map(OsString::from));
        assert_eq!(p(&["--form", "box.toml"]), Ok(Action::Form("box.toml".into())));
        assert_eq!(p(&["--form=box.toml"]), Ok(Action::Form("box.toml".into())));
        assert!(p(&["--form"]).is_err());
    }

    #[test]
    fn spellings() {
        let o = run(&["--title", "two words", "-D", "/x", "--config=/c.toml", "htop"]).unwrap();
        assert_eq!(o.title.as_deref(), Some("two words"));
        assert_eq!(o.working_directory, Some("/x".into()));
        assert_eq!(o.config, Some("/c.toml".into()));
        assert_eq!(o.command, cmd(&["htop"]));
        // Options after the command belong to it.
        assert_eq!(run(&["ls", "--title=x"]).unwrap().command, cmd(&["ls", "--title=x"]));
        assert_eq!(run(&["--", "-weird"]).unwrap().command, cmd(&["-weird"]));
        assert_eq!(run(&["-e"]).unwrap().command, None);
        assert_eq!(run(&[]).unwrap(), Options::default());
        assert_eq!(run(&["--app-id="]).unwrap().app_id, None);
        let o = run(&["--embed=fixed=10,10 w=80", "nvim"]).unwrap();
        assert_eq!((o.embed.as_deref(), o.command), (Some("fixed=10,10 w=80"), cmd(&["nvim"])));
        assert_eq!(run(&["--embed", "nvim"]).unwrap().embed.as_deref(), Some(""));
        assert_eq!(parse(["-h".into()]), Ok(Action::Help));
        assert_eq!(parse(["--version".into()]), Ok(Action::Version));
        let md = |place: Option<&str>, doc: Option<&str>| {
            let (place, doc) = (place.map(str::to_owned), doc.map(str::to_owned));
            Ok(Action::Markdown(Markdown { place, doc, files: vec!["a.md".into()] }))
        };
        assert_eq!(parse(["--md".into(), "a.md".into()]), md(None, None));
        assert_eq!(parse(["--md".into(), "--doc".into(), "r".into(), "a.md".into()]), md(None, Some("r")));
        assert_eq!(
            parse(["--md".into(), "--place".into(), "right w=40%".into(), "a.md".into()]),
            md(Some("place=right w=40%"), None)
        );
        assert_eq!(parse(["--md".into(), "--place=place=left".into(), "a.md".into()]), md(Some("place=left"), None));
        assert_eq!(parse(["--show".into(), "a.md".into()]), Ok(Action::Show(vec!["a.md".into()])));
        assert!(parse(["--show".into()]).is_err());
    }

    #[test]
    fn errors() {
        assert!(run(&["--bogus"]).unwrap_err().starts_with("unknown option \"--bogus\""));
        assert_eq!(run(&["--title"]).unwrap_err(), "--title needs a title");
        assert!(run(&["--hold=yes"]).is_err());
    }
}
