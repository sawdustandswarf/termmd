//! `termmd --ask` and `--form`: a prompt box or a form asked of the
//! terminal this runs in, its answer waited for (docs/FORMS.md).

use termmd_core::toml;
use termmd_forms::{Answer, Control, Event, Form, Meaning, QUERY};
use termmd_linux::tty::RawTty;

use crate::cli::Asking;

/// How long the terminal has to say it draws prompt boxes, in tenths of a
/// second.
const QUERY_WAIT: usize = 10;

/// Exit statuses.
const YES: u8 = 0;
const NO: u8 = 1;
const CANCEL: u8 = 2;
const NO_ANSWER: u8 = 3;
const REFUSED: u8 = 4;

pub fn run(asking: &Asking) -> Result<u8, Box<dyn std::error::Error>> {
    let ask = &asking.ask;
    // The options' texts, to send before the box.
    let mut texts = Vec::new();
    if let Some(path) = &asking.lang_file {
        let read = std::fs::read_to_string(path).map_err(|e| e.to_string());
        match read.and_then(|src| termmd_forms::read_lang_file(&src)) {
            Ok(langs) => texts = langs,
            Err(e) => {
                eprintln!("termmd --ask: {}: {e}", path.display());
                return Ok(REFUSED);
            }
        }
    }
    exchange("--ask", &texts, &ask.request(), &ask.tag, |button, value, _| {
        println!("{}", line(button, value));
    })
}

/// `termmd --form FILE`: the form `FILE` describes, its answer printed: the
/// button's ID, then with OK a line for each control, its name and value.
pub fn run_form(path: &std::path::Path) -> Result<u8, Box<dyn std::error::Error>> {
    let (form, texts) = match std::fs::read_to_string(path).map_err(|e| e.to_string()).and_then(|src| read_form(&src)) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("termmd --form: {}: {e}", path.display());
            return Ok(REFUSED);
        }
    };
    exchange("--form", &texts, &form.requests(), &form.tag, |button, _, values| {
        println!("{button}");
        for (name, v) in values {
            println!("{}", line(name, Some(v)));
        }
    })
}

/// Asks the terminal whether it draws forms, sends `texts` and `request`,
/// and waits for the answer to `tag`: `print` writes it; the exit status.
fn exchange(
    who: &str,
    texts: &[termmd_forms::Language],
    request: &str,
    tag: &str,
    print: impl FnOnce(&str, Option<&str>, &[(String, String)]),
) -> Result<u8, Box<dyn std::error::Error>> {
    let mut tty = match RawTty::open() {
        Ok(t) => t,
        Err(e) => {
            eprintln!("termmd {who}: no terminal to ask in ({e})");
            return Ok(NO_ANSWER);
        }
    };
    let mut buf = Vec::new();
    let mut chunk = [0u8; 1024];
    tty.write_all(QUERY.as_bytes())?;
    let mut waited = 0;
    while !termmd_forms::is_ok(&buf) {
        if waited == QUERY_WAIT {
            drop(tty);
            eprintln!("termmd {who}: this terminal doesn't draw prompt boxes (not termmd, or an older one)");
            return Ok(NO_ANSWER);
        }
        let n = tty.read(&mut chunk)?;
        if n == 0 {
            waited += 1;
        }
        buf.extend_from_slice(&chunk[..n]);
    }
    buf.clear();
    for (lang, pairs) in texts.iter().filter(|(_, p)| !p.is_empty()) {
        let request = termmd_forms::texts_request(lang, pairs.iter().map(|(id, t)| (id.as_str(), t.as_str())));
        tty.write_all(request.as_bytes())?;
    }
    tty.write_all(request.as_bytes())?;
    // As long as it takes: the box has the keys until it's answered. A
    // path box asks for the folders it shows, listed from here.
    let answer = 'wait: loop {
        let n = tty.read(&mut chunk)?;
        buf.extend_from_slice(&chunk[..n]);
        while let Some((ev, end)) = Event::find(&buf, tag) {
            buf.drain(..end);
            match ev {
                Event::Answer(a) => break 'wait a,
                Event::List(dir) => {
                    let listed = termmd_forms::list_dir(&dir);
                    let entries = listed.as_deref().map_err(String::as_str);
                    tty.write_all(termmd_forms::entries_requests(tag, &dir, entries).as_bytes())?;
                }
            }
        }
    };
    drop(tty);
    Ok(match answer {
        Answer::Pressed { button, value, values } => {
            print(&button, value.as_deref(), &values);
            match termmd_forms::meaning(&button) {
                Some(Meaning::Yes | Meaning::Ok) => YES,
                Some(Meaning::No) => NO,
                _ => CANCEL,
            }
        }
        Answer::Refused { code } => {
            eprintln!("termmd {who}: the terminal turned it down ({code})");
            REFUSED
        }
    })
}

/// A form file: `title`, `text`, a `[[control]]` for each control (`name`,
/// `type`, `label` text or `label-id`, `value`, `min`, `max`, `options`),
/// and `[texts]` for the options' IDs in English, `[texts.de]` and so on
/// for other languages (docs/FORMS.md).
fn read_form(src: &str) -> Result<(Form, Vec<termmd_forms::Language>), String> {
    let table = toml::parse(src).map_err(|e| e.to_string())?;
    let mut form = Form::new(&format!("form{}", std::process::id()));
    let mut langs: Vec<termmd_forms::Language> = Vec::new();
    let string = |e: &toml::Entry| {
        e.value.as_str().map(str::to_owned).ok_or(format!("line {}: `{}` should be text", e.line, e.key))
    };
    for e in table.iter() {
        match e.key.as_str() {
            "title" => form.title = Some(string(e)?),
            "text" => form.text = Some(string(e)?),
            "control" => {
                let Some(list) = e.value.as_array() else { return Err(format!("line {}: use [[control]]", e.line)) };
                for c in list {
                    form.controls.push(read_control(c.as_table().ok_or("a control should be a table")?)?);
                }
            }
            "texts" => {
                let t = e.value.as_table().ok_or(format!("line {}: [texts] should be a table", e.line))?;
                let mut en = Vec::new();
                for t in t.iter() {
                    match &t.value {
                        toml::Value::Table(other) => {
                            let pairs =
                                other.iter().map(|x| Ok((x.key.clone(), string(x)?))).collect::<Result<_, String>>()?;
                            langs.push((t.key.clone(), pairs));
                        }
                        _ => en.push((t.key.clone(), string(t)?)),
                    }
                }
                langs.insert(0, ("en".into(), en));
            }
            other => return Err(format!("line {}: unknown key `{other}`", e.line)),
        }
    }
    if form.controls.is_empty() {
        return Err("no [[control]]".into());
    }
    Ok((form, langs))
}

fn read_control(t: &toml::Table) -> Result<Control, String> {
    let mut c = Control::default();
    for e in t.iter() {
        let bad = |what: &str| format!("line {}: `{}` should be {what}", e.line, e.key);
        let text = || e.value.as_str().map(str::to_owned).ok_or_else(|| bad("text"));
        match e.key.as_str() {
            "name" => c.name = text()?,
            "type" => c.ty = text()?,
            "label" => c.label_text = Some(text()?),
            "label-id" => c.label = Some(text()?),
            "value" => {
                c.value = Some(match &e.value {
                    toml::Value::String(s) => s.clone(),
                    toml::Value::Integer(i) => i.to_string(),
                    toml::Value::Float(f) => f.to_string(),
                    toml::Value::Boolean(b) => if *b { "1" } else { "0" }.into(),
                    _ => return Err(bad("a value")),
                })
            }
            "min" => c.min = Some(e.value.as_float().ok_or_else(|| bad("a number"))?),
            "max" => c.max = Some(e.value.as_float().ok_or_else(|| bad("a number"))?),
            "lines" => {
                let n = e.value.as_integer().filter(|n| (1..=20).contains(n)).ok_or_else(|| bad("1 to 20"))?;
                c.lines = Some(n as usize);
            }
            "options" => {
                let list = e.value.as_array().ok_or_else(|| bad("a list of IDs"))?;
                c.options = list
                    .iter()
                    .map(|o| o.as_str().map(str::to_owned).ok_or_else(|| bad("a list of IDs")))
                    .collect::<Result<_, _>>()?;
            }
            other => return Err(format!("line {}: unknown key `{other}` in a control", e.line)),
        }
    }
    if !termmd_forms::valid_id(&c.name) {
        return Err(format!("a control's name {:?} isn't a name (letters, digits, - and _)", c.name));
    }
    if !["bool", "enum", "f32", "f64", "string", "text"].contains(&c.ty.as_str()) {
        return Err(format!("{}: type {:?}: bool, enum, f32, f64, string or text", c.name, c.ty));
    }
    Ok(c)
}

/// What's printed: the button's ID, and a `get`'s value after a space,
/// `%XX`-encoded as the protocol writes values, spaces too, so it's one word
/// (`GETSTRING_OK Sky%20blue`).
fn line(button: &str, value: Option<&str>) -> String {
    match value {
        Some(v) => format!("{button} {}", termmd_forms::encode(v).replace(' ', "%20")),
        None => button.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_answer_is_one_line() {
        assert_eq!(super::line("YNC_NO", None), "YNC_NO");
        assert_eq!(super::line("GETENUM_OK", Some("COL_RED")), "GETENUM_OK COL_RED");
        assert_eq!(super::line("GETSTRING_OK", Some(" 50% off; now")), "GETSTRING_OK %2050%25%20off%3B%20now");
        assert_eq!(super::line("GETSTRING_OK", Some("")), "GETSTRING_OK ");
    }

    #[test]
    fn a_form_file() {
        let src = r#"
title = "Box"
[[control]]
name = "length"
type = "f64"
label = "Length (mm)"
value = 100
min = 0.1
max = 1000
[[control]]
name = "edge"
type = "enum"
label-id = "BOX_EDGE"
options = ["EDGE_NONE", "EDGE_FILLET"]
value = "EDGE_NONE"
[[control]]
name = "hollow"
type = "bool"
value = true
[[control]]
name = "notes"
type = "text"
lines = 6
[texts]
BOX_EDGE = "Edge"
EDGE_NONE = "None"
EDGE_FILLET = "Fillet"
[texts.de]
EDGE_NONE = "Keine"
"#;
        let (form, langs) = super::read_form(src).unwrap();
        assert_eq!(form.title.as_deref(), Some("Box"));
        let names: Vec<_> = form.controls.iter().map(|c| (c.name.as_str(), c.ty.as_str())).collect();
        assert_eq!(names, [("length", "f64"), ("edge", "enum"), ("hollow", "bool"), ("notes", "text")]);
        assert_eq!(form.controls[3].lines, Some(6));
        assert_eq!((form.controls[0].min, form.controls[0].value.as_deref()), (Some(0.1), Some("100")));
        assert_eq!(
            (form.controls[1].label.as_deref(), form.controls[2].value.as_deref()),
            (Some("BOX_EDGE"), Some("1"))
        );
        assert_eq!(langs.iter().map(|(l, p)| (l.as_str(), p.len())).collect::<Vec<_>>(), [("en", 3), ("de", 1)]);
        assert!(super::read_form("title = \"x\"").unwrap_err().contains("no [[control]]"));
        assert!(super::read_form("[[control]]\nname = \"a b\"\ntype = \"bool\"").is_err());
        assert!(super::read_form("[[control]]\nname = \"a\"\ntype = \"date\"").is_err());
        assert!(super::read_form("[[control]]\nname = \"a\"\ntype = \"bool\"\ncolour = 1").is_err());
    }
}
