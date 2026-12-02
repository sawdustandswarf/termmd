//! `OSC 7701 ; form`: prompt boxes, popups over the terminal that have the
//! keys until answered, answered on the program's input and then gone
//! (FORMS.md).

use std::sync::Arc;

use super::Terminal;
use crate::forms::{self, Code, Draft, Hit, Outcome, Prompt, Refused};
use crate::image::Image;
use crate::input::{Key, Mods};

/// How many forms may be being described at once.
const MAX_DRAFTS: usize = 4;

/// The prompt box or form up, if one is: a popup over the terminal, gone
/// once answered. At most one at a time. And forms being described.
#[derive(Debug, Default)]
pub(super) struct Forms {
    pub(super) popup: Option<Popup>,
    drafts: Vec<Draft>,
}

#[derive(Debug)]
pub(super) struct Popup {
    pub(super) prompt: Prompt,
    /// Its pixels, drawn again as it changes.
    image: Arc<Image>,
    /// Names its pixels for renderers (the graphics store's keys), with
    /// `version` counting redraws.
    key: u64,
    version: u32,
    pub(super) shape: forms::Shape,
}

impl Terminal {
    /// `OSC 7701 ; form ; ...` (what follows `form;`).
    pub(super) fn form_osc(&mut self, body: &str) {
        let (verb, fields) = body.split_once(';').unwrap_or((body, ""));
        match verb {
            "?" => self.respond("\x1b]7701;form;ok;v=0\x1b\\"),
            "ask" => {
                if let Err(r) = self.form_ask(fields) {
                    if let Some(reply) = r.reply() {
                        self.respond(&reply);
                    }
                    self.ignored(|| format!("OSC 7701 form ask: {}", r.why));
                }
            }
            "text" => self.form_text(fields),
            "entries" => self.form_entries(fields),
            "open" | "add" | "show" => {
                if let Err(r) = self.form_build(verb, fields) {
                    if let Some(reply) = r.reply() {
                        self.respond(&reply);
                    }
                    self.ignored(|| format!("OSC 7701 form {verb}: {}", r.why));
                }
            }
            _ => self.ignored(|| format!("OSC 7701 form: unknown verb {verb}")),
        }
    }

    /// `form ; open`, `add` and `show`: a form described a control at a
    /// time, then put up.
    fn form_build(&mut self, verb: &str, fields: &str) -> Result<(), Refused> {
        let tag = forms::tag_of(fields).map(str::to_owned);
        let refuse = |code, why: &str| Refused { tag: tag.clone(), code, why: why.into() };
        if verb == "open" {
            let draft = Draft::open(fields)?;
            self.forms.drafts.retain(|d| d.tag != draft.tag);
            if self.forms.drafts.len() >= MAX_DRAFTS {
                self.forms.drafts.remove(0);
            }
            self.forms.drafts.push(draft);
            return Ok(());
        }
        let Some(at) = self.forms.drafts.iter().position(|d| Some(&d.tag) == tag.as_ref()) else {
            return Err(refuse(Code::BadValue, "no form open with that tag"));
        };
        if verb == "add" {
            let texts = &self.form_texts;
            return self.forms.drafts[at].add(fields, texts);
        }
        let draft = self.forms.drafts.remove(at);
        let prompt = draft.show(&self.form_texts)?;
        self.form_up(prompt)
    }

    fn form_ask(&mut self, fields: &str) -> Result<(), Refused> {
        let prompt = Prompt::parse(fields, &self.form_texts)?;
        self.form_up(prompt)
    }

    /// `prompt` put up, if nothing else is.
    fn form_up(&mut self, prompt: Prompt) -> Result<(), Refused> {
        let refuse = |code, why: &str| Refused { tag: Some(prompt.tag.clone()), code, why: why.into() };
        if self.forms.popup.is_some() {
            return Err(refuse(Code::Busy, "another box is waiting for its answer"));
        }
        let Some(font) = self.svg_font.clone() else {
            return Err(refuse(Code::Unsupported, "no font to draw it with"));
        };
        let (image, shape) = forms::draw(&prompt, &font, self.cell_px(), self.popup_width(), &self.form_look());
        let key = self.graphics.reserve_key();
        self.forms.popup = Some(Popup { prompt, image: Arc::new(image), key, version: 0, shape });
        self.mark_all_rows_dirty();
        self.form_ask_list();
        Ok(())
    }

    /// A `path` box's folder asked for, if it wants one: `form ; list` on
    /// the program's input, answered with `form ; entries`.
    fn form_ask_list(&mut self) {
        let Some(p) = self.forms.popup.as_mut() else { return };
        if let Some(dir) = p.prompt.take_wanted() {
            let tag = p.prompt.tag.clone();
            self.respond(&format!("\x1b]7701;form;list;tag={tag};dir={}\x1b\\", forms::encode(&dir)));
        }
    }

    /// `form ; entries ; tag=T ; dir=D [; more=1] [; error=TEXT] ; d=NAME ;
    /// f=NAME ...`: a folder's entries, for the `path` box waiting (FORMS.md
    /// "Choosing a file or folder"). Folders are `d`, anything else `f`.
    fn form_entries(&mut self, fields: &str) {
        let (mut tag, mut dir, mut more, mut error) = (None, None, false, None);
        let mut entries = Vec::new();
        for part in fields.split(';').filter(|p| !p.is_empty()) {
            match part.split_once('=') {
                Some(("tag", v)) => tag = Some(v),
                Some(("dir", v)) => dir = Some(forms::decode(v)),
                Some(("more", v)) => more = v == "1",
                Some(("error", v)) => {
                    error = Some(forms::decode(v).chars().filter(|c| !c.is_control()).take(200).collect())
                }
                Some(("d", v)) => entries.push(forms::path::Entry { name: forms::decode(v), dir: true }),
                Some(("f", v)) => entries.push(forms::path::Entry { name: forms::decode(v), dir: false }),
                _ => {}
            }
            if entries.len() > forms::path::MAX_ENTRIES {
                break;
            }
        }
        let (Some(tag), Some(dir)) = (tag, dir) else {
            return self.ignored(|| "OSC 7701 form entries: no tag or dir".into());
        };
        let Some(p) = self.forms.popup.as_mut().filter(|p| p.prompt.tag == tag) else {
            return self.ignored(|| "OSC 7701 form entries: no path box with that tag".into());
        };
        let Some(b) = p.prompt.browse.as_mut() else { return };
        if b.listed(&dir, entries, more, error) {
            self.form_redraw();
        }
    }

    /// The widest a popup may be: the window's width.
    fn popup_width(&self) -> u32 {
        self.cols() as u32 * self.cell_px().0
    }

    fn form_look(&self) -> forms::Look {
        forms::Look::from_palette(&self.palette)
    }

    /// `form ; text ; lang=L ; ID=TEXT ; ...`: a program's texts, for its
    /// boxes' options (FORMS.md "Language"). No answer; what's wrong is logged.
    fn form_text(&mut self, fields: &str) {
        let mut lang = forms::lang::FALLBACK.to_owned();
        for part in fields.split(';').filter(|p| !p.is_empty()) {
            let Some((id, raw)) = part.split_once('=') else {
                self.ignored(|| format!("OSC 7701 form text: {part}: not ID=text"));
                continue;
            };
            if id == "lang" {
                lang = raw.to_owned();
                continue;
            }
            if let Err(why) = self.form_texts.send(&lang, id, &forms::decode(raw)) {
                self.ignored(|| format!("OSC 7701 form text: {why}"));
            }
        }
    }

    /// The texts for boxes from the language files: programs' are kept.
    pub fn set_form_texts(&mut self, mut texts: forms::Texts) {
        texts.keep_sent(std::mem::take(&mut self.form_texts));
        self.form_texts = texts;
    }

    /// Whether a prompt box is waiting for its answer, and so has the keyboard.
    pub fn form_waiting(&self) -> bool {
        self.forms.popup.is_some()
    }

    /// The box up, to draw over the terminal: its key as renderers know
    /// its pixels (with its version, as `Graphics::frame_key` gives), its
    /// pixels, and the box's height in them (an open list may hang below).
    pub fn form_popup(&self) -> Option<(u64, Arc<Image>, u32)> {
        let p = self.forms.popup.as_ref()?;
        Some((p.key | (p.version as u64 & 0x0fff_ffff) << 32, p.image.clone(), p.shape.height))
    }

    /// A key for the box waiting for its answer: whether it took it.
    pub fn form_key(&mut self, key: Key, mods: Mods, text: Option<&str>) -> bool {
        let Some(p) = self.forms.popup.as_mut() else { return false };
        let outcome = p.prompt.key(key, mods, text);
        self.form_changed(outcome);
        outcome != Outcome::Same
    }

    /// Text pasted into the box waiting for its answer: whether it took it.
    pub fn form_paste(&mut self, text: &str) -> bool {
        let Some(p) = self.forms.popup.as_mut() else { return false };
        let outcome = p.prompt.paste(text);
        self.form_changed(outcome);
        true
    }

    /// A click at (`x`, `y`) pixels into the image with `key` (without its
    /// version): a button pressed, or the field given the keyboard. Whether
    /// it was the popup's.
    pub fn form_click(&mut self, key: u64, x: f32, y: f32) -> bool {
        let Some(p) = self.forms.popup.as_mut().filter(|p| p.key == key) else { return false };
        let outcome = match p.shape.hit(x, y) {
            Some(Hit::Button(n)) => {
                p.prompt.focus = forms::Focus::Button(n);
                let button = p.prompt.buttons()[n];
                match p.prompt.press(button) {
                    Outcome::Same => Outcome::Changed,
                    o => o,
                }
            }
            Some(Hit::Field(i)) => p.prompt.click_field(i),
            Some(Hit::Option(i, n)) => p.prompt.click_option(i, n),
            Some(Hit::Row(n)) => p.prompt.click_row(n),
            // Elsewhere: an open list closed.
            None => p.prompt.click_field(usize::MAX),
        };
        self.form_changed(outcome);
        true
    }

    /// The popup drawn again if it changed; once answered, its answer sent
    /// and the popup gone.
    fn form_changed(&mut self, outcome: Outcome) {
        match outcome {
            Outcome::Same => {}
            Outcome::Changed => {
                self.form_redraw();
                self.form_ask_list();
            }
            Outcome::Answered => {
                if let Some(reply) = self.forms.popup.take().and_then(|p| p.prompt.reply()) {
                    self.respond(&reply);
                }
                self.mark_all_rows_dirty();
            }
        }
    }

    /// The popup drawn again: changed, in the theme's new colours, or for a
    /// window of a new size.
    pub(super) fn form_redraw(&mut self) {
        let Some(font) = self.svg_font.clone() else { return };
        let (cell, width, look) = (self.cell_px(), self.popup_width(), self.form_look());
        let Some(p) = self.forms.popup.as_mut() else { return };
        let (image, shape) = forms::draw(&p.prompt, &font, cell, width, &look);
        p.image = Arc::new(image);
        p.shape = shape;
        p.version = p.version.wrapping_add(1);
        self.mark_all_rows_dirty();
    }
}
