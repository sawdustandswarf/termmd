//! A prompt box drawn with view2dplus: a frame, its title and text, a field
//! for `get`, and buttons along the bottom, in the theme's colours.

use view2dplus_vector::{Align, Canvas, Color, Font, Path, Pt, Rect, Stroke};

use super::path::{ROWS, Row};
use super::{Button, Focus, Kind, Prompt, Type};
use crate::image::Image;
use crate::term::Rgb;

/// The colours a box is drawn in, from the theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Look {
    pub fg: Rgb,
    pub bg: Rgb,
    /// The focus, and a box's border.
    pub accent: Rgb,
    /// An `info` box's border.
    pub info: Rgb,
    /// An `error` box's border.
    pub error: Rgb,
}

impl Look {
    pub fn from_palette(p: &crate::term::Palette) -> Look {
        Look { fg: p.foreground, bg: p.background, accent: p.indexed[4], info: p.indexed[6], error: p.indexed[1] }
    }
}

/// Where things are on a drawn box, in its pixels: what a click finds.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Shape {
    /// The box's size; an open list may hang below it, in a taller image.
    pub width: u32,
    pub height: u32,
    pub buttons: Vec<(Button, Rect)>,
    /// Each control's field.
    pub fields: Vec<Rect>,
    /// An open list: its control, and each option's place.
    pub options: Option<(usize, Vec<Rect>)>,
    /// A `path` box's rows shown: each one's row number and place.
    pub rows: Vec<(usize, Rect)>,
}

/// What a click is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    Button(usize),
    /// A control's field.
    Field(usize),
    /// Option `n` of control `i`'s open list.
    Option(usize, usize),
    /// Row `n` of a `path` box's list.
    Row(usize),
}

impl Shape {
    /// What's at (`x`, `y`) in the box's pixels.
    pub fn hit(&self, x: f32, y: f32) -> Option<Hit> {
        let inside = |r: &Rect| x >= r.x && x < r.right() && y >= r.y && y < r.y + r.h;
        if let Some((i, opts)) = &self.options
            && let Some(n) = opts.iter().position(inside)
        {
            return Some(Hit::Option(*i, n));
        }
        if let Some(i) = self.buttons.iter().position(|(_, r)| inside(r)) {
            return Some(Hit::Button(i));
        }
        if let Some((n, _)) = self.rows.iter().find(|(_, r)| inside(r)) {
            return Some(Hit::Row(*n));
        }
        self.fields.iter().position(inside).map(Hit::Field)
    }
}

/// How tall a line of text is in a box, in cell heights.
const LINE: f32 = 1.0;
/// How tall a button or field is, in cell heights.
const CONTROL: f32 = 1.6;
/// How tall an option in an open list is, in cell heights.
const OPTION: f32 = 1.3;

/// `p` drawn for cells `cell` (width, height in pixels), at most `max_width`
/// pixels wide, as straight RGBA, and where its parts are. Its size is whole
/// cells.
/// How far a one-line field's text is moved left so its cursor, `to_cursor`
/// from the text's start, stays inside `room`, with `margin` to spare: none
/// while it fits.
fn scroll(to_cursor: f32, room: f32, margin: f32) -> f32 {
    (to_cursor + margin - room).max(0.0)
}

pub fn draw(p: &Prompt, font: &Font, cell: (u32, u32), max_width: u32, look: &Look) -> (Image, Shape) {
    let (cw, ch) = (cell.0.max(1) as f32, cell.1.max(1) as f32);
    let size = (ch / 1.3).max(6.0);
    let pad = cw * 1.5;
    let gap = ch * 0.5;
    let answered = p.answer.is_some();
    let buttons = p.buttons();
    let label = |i: usize| p.labels.get(i).map_or("", |l| l.text.as_str());
    let label_w = |i: usize| font.width(label(i), size) + 2.0 * cw;
    let buttons_w: f32 =
        (0..buttons.len()).map(|i| label_w(i).max(cw * 8.0)).sum::<f32>() + cw * (buttons.len() as f32 - 1.0);
    // As wide as its text needs, within the window.
    let most = (max_width as f32).max(cw * 20.0);
    let natural = p.text.lines().map(|l| font.width(l, size)).fold(0.0f32, f32::max);
    let title_w = p.title.as_ref().map_or(0.0, |t| font.width(t, size));
    // Labels in a column of their own, the controls beside them.
    let labels_w = p.controls.iter().filter_map(|c| c.label.as_ref()).map(|l| font.width(l, size)).fold(0.0, f32::max);
    let label_col = if labels_w > 0.0 { labels_w + cw * 2.0 } else { 0.0 };
    // A field fits its longest option, with room for the arrow.
    let options_w = p.controls.iter().flat_map(|c| &c.field.texts).map(|t| font.width(t, size)).fold(0.0, f32::max);
    // A text of many lines, wider.
    let text_w = if p.controls.iter().any(|c| c.field.ty == Type::Text) { cw * 48.0 } else { cw * 24.0 };
    // And what's in a field: the box grows to show it all, if the window
    // has room (past that, a one-line field scrolls and a text wraps).
    let typed_w = p
        .controls
        .iter()
        .filter(|c| c.field.types())
        .flat_map(|c| c.field.text.lines())
        .map(|l| font.width(l, size) + cw * 2.5)
        .fold(0.0, f32::max);
    let field_min = if p.controls.is_empty() { 0.0 } else { label_col + text_w.max(options_w + cw * 4.0).max(typed_w) };
    // A path box: wide enough for long names.
    let field_min = if p.browse.is_some() { field_min.max(cw * 64.0) } else { field_min };
    let inner = natural.max(title_w).max(buttons_w).max(field_min).max(cw * 24.0).min(most - 2.0 * pad);
    let width = cells_up(inner + 2.0 * pad, cw);
    let inner = width - 2.0 * pad;
    let lines = wrap(&p.text, font, size, inner);

    // Down the box: title, text, a row for each control, buttons.
    let mut y = gap;
    let title_y = p.title.as_ref().map(|_| {
        let at = y;
        y += ch * LINE + gap * 0.5;
        at
    });
    let text_y = y;
    y += lines.len() as f32 * ch * LINE;
    let mut fields = Vec::new();
    for c in &p.controls {
        y += gap;
        let fh = ch * (CONTROL + LINE * (c.field.lines.max(1) - 1) as f32);
        fields.push(Rect::new(pad + label_col, y, inner - label_col, fh));
        y += fh;
        // A number's line for what's wrong with it, kept so the box's size
        // doesn't change as it's typed.
        if matches!(c.field.ty, Type::F32 | Type::F64) {
            y += ch * LINE;
        }
    }
    // A path box: the folder, the filter, the list, a line under it.
    let mut browse_at = None;
    if p.browse.is_some() {
        y += gap;
        let path_y = y;
        y += ch * LINE + gap * 0.5;
        let filter = Rect::new(pad, y, inner, ch * CONTROL);
        fields.push(filter);
        y += ch * CONTROL + gap * 0.5;
        let list = Rect::new(pad, y, inner, ch * OPTION * ROWS as f32 + ch * 0.4);
        y += list.h;
        let hint_y = y;
        y += ch * LINE;
        browse_at = Some((path_y, list, hint_y));
    }
    y += gap;
    let buttons_y = y;
    y += ch * CONTROL + gap;
    let height = cells_up(y, ch);
    // What rounding up to whole cells adds, half above and half below.
    let shift = (height - y) / 2.0;
    let (title_y, text_y, buttons_y) = (title_y.map(|t| t + shift), text_y + shift, buttons_y + shift);
    for r in &mut fields {
        r.y += shift;
    }
    let browse_at = browse_at.map(|(py, mut list, hy)| {
        list.y += shift;
        (py + shift, list, hy + shift)
    });
    // An open list hangs below its field, perhaps below the box.
    let open = p.controls.iter().enumerate().find_map(|(i, c)| Some((i, c.field.open?)));
    let options: Option<(usize, Vec<Rect>)> = open.map(|(i, _)| {
        let r = fields[i];
        let n = p.controls[i].field.texts.len();
        (i, (0..n).map(|k| Rect::new(r.x, r.y + r.h + k as f32 * ch * OPTION, r.w, ch * OPTION)).collect())
    });
    let list_bottom = options.as_ref().and_then(|(_, o)| o.last()).map_or(0.0, |r| r.y + r.h + gap);
    let image_h = height.max(cells_up(list_bottom, ch));
    let (w, h) = (width as u32, image_h as u32);

    let c = |rgb: Rgb, a: f32| Color::rgba(rgb.r as f32 / 255.0, rgb.g as f32 / 255.0, rgb.b as f32 / 255.0, a);
    let fg = c(look.fg, if answered { 0.55 } else { 1.0 });
    let border = match p.kind {
        Kind::Error => look.error,
        Kind::Info => look.info,
        _ => mix(look.fg, look.bg, 2, 3),
    };
    let accent = c(look.accent, if answered { 0.5 } else { 1.0 });
    let mut canvas = Canvas::new(w, h);
    let frame = Rect::new(1.0, 1.0, width - 2.0, height - 2.0);
    // Opaque: a popup hides what it covers.
    canvas.fill(Path::new().rounded_rect(frame, ch * 0.35), c(mix(look.bg, look.fg, 1, 12), 1.0));
    canvas.stroke(Path::new().rounded_rect(frame, ch * 0.35), &Stroke::new(1.5), c(border, 1.0));
    // Text sits on a line's middle.
    let baseline = |top: f32, height: f32| top + height / 2.0 + font.cap_height(size) / 2.0;
    if let (Some(t), Some(ty)) = (&p.title, title_y) {
        let title_c = c(if p.kind == Kind::Error { look.error } else { look.fg }, if answered { 0.55 } else { 1.0 });
        canvas.text(font, t, size, Pt::new(pad, baseline(ty, ch)), Align::Left, title_c);
        let rule = ty + ch * LINE + gap * 0.25;
        canvas.line(Pt::new(pad, rule), Pt::new(width - pad, rule), 1.0, c(border, 0.6));
    }
    for (i, line) in lines.iter().enumerate() {
        canvas.text(font, line, size, Pt::new(pad, baseline(text_y + i as f32 * ch, ch)), Align::Left, fg);
    }

    let focused = |f: Focus| !answered && p.focus == f;
    for (i, (ctl, &r)) in p.controls.iter().zip(&fields).enumerate() {
        let f = &ctl.field;
        let on = focused(Focus::Field(i));
        let valid = f.value().is_some();
        let edge = if !valid {
            c(look.error, 1.0)
        } else if on {
            accent
        } else {
            c(border, 1.0)
        };
        // On the field's first line: a text of many lines is taller.
        let mid = baseline(r.y, ch * CONTROL);
        if let Some(l) = &ctl.label {
            canvas.text(font, l, size, Pt::new(pad, mid), Align::Left, fg);
        }
        if let Some(problem) = f.problem().filter(|_| !answered) {
            let at = Pt::new(r.x + cw * 0.25, baseline(r.y + r.h, ch * LINE));
            canvas.text(font, problem, size * 0.9, at, Align::Left, c(look.error, 1.0));
        }
        match &f.ty {
            Type::Text => {
                canvas.fill(Path::new().rounded_rect(r, ch * 0.2), c(look.bg, 1.0));
                canvas.stroke(Path::new().rounded_rect(r, ch * 0.2), &Stroke::new(if on { 2.0 } else { 1.0 }), edge);
                let x = r.x + cw * 0.75;
                let spans = wrap_spans(&f.text, font, size, r.w - cw * 1.5);
                // The cursor's line, and the lines shown: down to it.
                let at = spans.iter().rposition(|&(s, e)| s <= f.cursor && f.cursor <= e).unwrap_or(0);
                let first = (at + 1).saturating_sub(f.lines.max(1));
                let top = r.y + ch * (CONTROL - LINE) / 2.0;
                canvas.clip(Some(Rect::new(r.x + 1.0, r.y + 1.0, r.w - 2.0, r.h - 2.0)));
                for (k, &(s, e)) in spans.iter().enumerate().skip(first).take(f.lines.max(1)) {
                    let row = top + (k - first) as f32 * ch * LINE;
                    canvas.text(font, &f.text[s..e], size, Pt::new(x, baseline(row, ch * LINE)), Align::Left, fg);
                    if on && k == at {
                        let cx = x + font.width(&f.text[s..f.cursor], size);
                        canvas.line(Pt::new(cx, row + ch * 0.1), Pt::new(cx, row + ch * 0.9), 1.5, accent);
                    }
                }
                canvas.clip(None);
            }
            Type::Bool => {
                let s = ch * 0.8;
                let b = Rect::new(r.x, r.y + (r.h - s) / 2.0, s, s);
                canvas.stroke(Path::new().rounded_rect(b, s * 0.2), &Stroke::new(if on { 2.0 } else { 1.5 }), edge);
                if f.on {
                    let mut tick = Path::new();
                    tick.move_to(b.x + s * 0.22, b.y + s * 0.52)
                        .line_to(b.x + s * 0.42, b.y + s * 0.74)
                        .line_to(b.x + s * 0.8, b.y + s * 0.28);
                    canvas.stroke(&tick, &Stroke::new(2.0), accent);
                }
                let state = f.texts.get(usize::from(f.on)).map_or("", String::as_str);
                canvas.text(font, state, size, Pt::new(b.x + s + cw, mid), Align::Left, fg);
            }
            _ => {
                canvas.fill(Path::new().rounded_rect(r, ch * 0.2), c(look.bg, 1.0));
                canvas.stroke(Path::new().rounded_rect(r, ch * 0.2), &Stroke::new(if on { 2.0 } else { 1.0 }), edge);
                let x = r.x + cw * 0.75;
                let text = match &f.ty {
                    Type::Enum(_) => f.texts.get(f.choice).cloned().unwrap_or_default(),
                    _ => f.text.clone(),
                };
                // Scrolled left as far as it takes to keep the cursor in the box.
                let shift =
                    if f.types() { scroll(font.width(&f.text[..f.cursor], size), r.w - cw * 1.5, cw) } else { 0.0 };
                canvas.clip(Some(Rect::new(r.x + 1.0, r.y, r.w - 2.0, r.h)));
                canvas.text(font, &text, size, Pt::new(x - shift, mid), Align::Left, fg);
                if on && f.types() {
                    let at = x - shift + font.width(&f.text[..f.cursor], size);
                    let (top, bottom) = (r.y + r.h * 0.2, r.y + r.h * 0.8);
                    canvas.line(Pt::new(at, top), Pt::new(at, bottom), 1.5, accent);
                }
                canvas.clip(None);
                if matches!(f.ty, Type::Enum(_)) {
                    // A drop-down list: its arrow.
                    let (ax, s, my) = (r.right() - cw * 1.5, ch * 0.2, r.y + r.h / 2.0);
                    let mut down = Path::new();
                    down.move_to(ax - s, my - s * 0.5).line_to(ax + s, my - s * 0.5).line_to(ax, my + s * 0.6).close();
                    canvas.fill(&down, fg);
                }
            }
        }
    }

    let mut rows_at = Vec::new();
    if let (Some(b), Some((path_y, list, hint_y))) = (&p.browse, browse_at) {
        let on = focused(Focus::Field(0));
        let dim = c(look.fg, if answered { 0.35 } else { 0.6 });
        // The folder shown, `~` for home, cut from the left to fit.
        let mut dir = match &b.home {
            Some(h) if b.dir == *h => "~".to_owned(),
            Some(h) if b.dir.starts_with(&format!("{h}/")) => format!("~{}", &b.dir[h.len()..]),
            _ => b.dir.clone(),
        };
        while font.width(&dir, size) > inner && dir.chars().count() > 2 {
            let rest: String = dir.chars().skip(2).collect();
            dir = format!("…{rest}");
        }
        canvas.text(font, &dir, size, Pt::new(pad, baseline(path_y, ch)), Align::Left, fg);
        // The filter.
        let r = fields[0];
        canvas.fill(Path::new().rounded_rect(r, ch * 0.2), c(look.bg, 1.0));
        canvas.stroke(
            Path::new().rounded_rect(r, ch * 0.2),
            &Stroke::new(if on { 2.0 } else { 1.0 }),
            if on { accent } else { c(border, 1.0) },
        );
        let (x, mid) = (r.x + cw * 0.75, baseline(r.y, r.h));
        canvas.clip(Some(Rect::new(r.x + 1.0, r.y, r.w - 2.0, r.h)));
        if b.filter.is_empty() {
            canvas.text(font, &b.texts.filter, size, Pt::new(x, mid), Align::Left, dim);
        } else {
            canvas.text(font, &b.filter, size, Pt::new(x, mid), Align::Left, fg);
        }
        if on {
            let at = x + font.width(&b.filter, size);
            canvas.line(Pt::new(at, r.y + r.h * 0.2), Pt::new(at, r.y + r.h * 0.8), 1.5, accent);
        }
        canvas.clip(None);
        // The list.
        canvas.fill(Path::new().rounded_rect(list, ch * 0.2), c(look.bg, 1.0));
        canvas.stroke(Path::new().rounded_rect(list, ch * 0.2), &Stroke::new(1.0), c(border, 1.0));
        let rows = b.rows();
        let note = match (&b.entries, &b.error) {
            (_, Some(e)) => Some((e.as_str(), c(look.error, 1.0))),
            (None, _) => Some((b.texts.loading.as_str(), dim)),
            (Some(_), None) if !rows.iter().any(|r| matches!(r, Row::Entry(_))) => Some((b.texts.empty.as_str(), dim)),
            _ => None,
        };
        let row_h = ch * OPTION;
        let top_y = list.y + ch * 0.2;
        canvas.clip(Some(Rect::new(list.x + 1.0, list.y + 1.0, list.w - 2.0, list.h - 2.0)));
        let mut k = 0;
        for (n, &row) in rows.iter().enumerate().skip(b.top).take(ROWS) {
            let r = Rect::new(list.x + 2.0, top_y + k as f32 * row_h, list.w - 4.0, row_h);
            k += 1;
            let marked = n == b.marked;
            let text_c = if marked {
                let fill = if on { accent } else { c(mix(look.bg, look.fg, 1, 5), 1.0) };
                canvas.fill(Path::new().rounded_rect(Rect::new(r.x, r.y + 1.0, r.w, r.h - 2.0), ch * 0.15), fill);
                if on { c(look.bg, 1.0) } else { fg }
            } else {
                fg
            };
            let (ix, iy, s) = (r.x + cw * 0.8, r.y + r.h / 2.0, ch * 0.32);
            let (name, folder) = match row {
                Row::This => (b.texts.this.clone(), None),
                Row::Up => (b.texts.up.clone(), None),
                _ => b.entry(row).map_or((String::new(), None), |e| (e.shown(), Some(e.dir))),
            };
            match (row, folder) {
                (Row::Up, _) => {
                    let mut up = Path::new();
                    up.move_to(ix - s, iy + s * 0.4).line_to(ix, iy - s * 0.6).line_to(ix + s, iy + s * 0.4);
                    canvas.stroke(&up, &Stroke::new(1.6), text_c);
                }
                (Row::This, _) => {
                    canvas.fill(Path::new().circle(ix, iy, s * 0.4), text_c);
                }
                (_, Some(true)) => {
                    // A folder: its tab, then its body.
                    let mut f = Path::new();
                    f.move_to(ix - s, iy - s * 0.7)
                        .line_to(ix - s * 0.2, iy - s * 0.7)
                        .line_to(ix + s * 0.1, iy - s * 0.4)
                        .line_to(ix + s, iy - s * 0.4)
                        .line_to(ix + s, iy + s * 0.7)
                        .line_to(ix - s, iy + s * 0.7)
                        .close();
                    canvas.fill(&f, if marked && on { text_c } else { accent });
                }
                _ => {
                    let page = Rect::new(ix - s * 0.7, iy - s * 0.85, s * 1.4, s * 1.7);
                    canvas.stroke(Path::new().rounded_rect(page, s * 0.15), &Stroke::new(1.2), text_c);
                }
            }
            let at = Pt::new(r.x + cw * 2.0, baseline(r.y, r.h));
            let name = if folder == Some(true) { format!("{name}/") } else { name };
            canvas.text(font, &name, size, at, Align::Left, text_c);
            rows_at.push((n, r));
        }
        if let Some((t, colour)) = note {
            let y = top_y + k as f32 * row_h;
            canvas.text(font, t, size, Pt::new(list.x + cw * 2.0, baseline(y, row_h)), Align::Left, colour);
        }
        canvas.clip(None);
        let hidden = b.hidden_count();
        if hidden > 0 {
            let t = b.texts.hidden.replace("{n}", &hidden.to_string());
            canvas.text(font, &t, size * 0.9, Pt::new(pad, baseline(hint_y, ch)), Align::Left, dim);
        }
    }

    // Buttons, along the bottom on the right.
    let mut shape = Shape {
        width: w,
        height: height as u32,
        buttons: Vec::new(),
        fields: fields.clone(),
        options: None,
        rows: rows_at,
    };
    let mut x = width - pad - buttons_w;
    for (i, &b) in buttons.iter().enumerate() {
        let bw = label_w(i).max(cw * 8.0);
        let r = Rect::new(x, buttons_y, bw, ch * CONTROL);
        let pressed = p.answer.as_ref().is_some_and(|(a, _)| *a == b);
        let can = p.can_press(b) && !answered;
        let round = Path::new().rounded_rect(r, ch * 0.3).clone();
        let label_c = if focused(Focus::Button(i)) || pressed {
            canvas.fill(&round, if pressed { c(mix(look.bg, look.fg, 1, 3), 1.0) } else { accent });
            c(look.bg, 1.0)
        } else {
            canvas.stroke(&round, &Stroke::new(1.0), c(border, if can || answered { 1.0 } else { 0.5 }));
            c(look.fg, if can { 1.0 } else { 0.45 })
        };
        let label_c = if pressed { c(look.fg, 1.0) } else { label_c };
        let (mid, base) = (r.x + r.w / 2.0, baseline(r.y, r.h));
        canvas.text(font, label(i), size, Pt::new(mid, base), Align::Center, label_c);
        // The letter that presses it, underlined while it can be pressed.
        if let Some((_, at)) = p.labels.get(i).and_then(|l| l.key).filter(|_| !answered) {
            let (before, rest) = label(i).split_at(at);
            let letter = rest.chars().next().map_or("", |c| &rest[..c.len_utf8()]);
            let x0 = mid - font.width(label(i), size) / 2.0 + font.width(before, size);
            let kw = font.width(letter, size);
            let y = base + size * 0.15;
            canvas.line(Pt::new(x0, y), Pt::new(x0 + kw, y), 1.0, label_c);
        }
        shape.buttons.push((b, r));
        x += bw + cw;
    }

    // An open list, over everything below its field.
    if let (Some((i, opts)), Some((_, marked))) = (&options, open) {
        let f = &p.controls[*i].field;
        let (first, last) = (opts[0], opts[opts.len() - 1]);
        let all = Rect::new(first.x, first.y, first.w, last.y + last.h - first.y);
        canvas.fill(Path::new().rounded_rect(all, ch * 0.2), c(look.bg, 1.0));
        canvas.stroke(Path::new().rounded_rect(all, ch * 0.2), &Stroke::new(1.0), accent);
        for (k, r) in opts.iter().enumerate() {
            let text_c = if k == marked {
                canvas.fill(
                    Path::new().rounded_rect(Rect::new(r.x + 2.0, r.y + 1.0, r.w - 4.0, r.h - 2.0), ch * 0.15),
                    accent,
                );
                c(look.bg, 1.0)
            } else {
                fg
            };
            let t = f.texts.get(k).map_or("", String::as_str);
            canvas.text(font, t, size, Pt::new(r.x + cw * 0.75, baseline(r.y, r.h)), Align::Left, text_c);
            if k == f.choice {
                // The one chosen now.
                let (dx, dy) = (r.right() - cw * 1.5, r.y + r.h / 2.0);
                canvas.fill(Path::new().circle(dx, dy, ch * 0.12), text_c);
            }
        }
        shape.options = options.clone();
    }

    (straight(canvas), shape)
}

/// `v` rounded up to whole `cell`s.
fn cells_up(v: f32, cell: f32) -> f32 {
    (v / cell).ceil().max(1.0) * cell
}

fn mix(a: Rgb, b: Rgb, num: u32, den: u32) -> Rgb {
    let m = |x: u8, y: u8| ((x as u32 * (den - num) + y as u32 * num) / den) as u8;
    Rgb::new(m(a.r, b.r), m(a.g, b.g), m(a.b, b.b))
}

/// Where `text`'s lines are when at most `width` pixels wide, as byte
/// ranges: broken at its line breaks, then after a space, a word too long
/// for a line between its characters. An empty text is one empty line.
fn wrap_spans(text: &str, font: &Font, size: f32, width: f32) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut start = 0;
    for para in text.split('\n') {
        let end = start + para.len();
        let mut from = start;
        while font.width(&text[from..end], size) > width {
            // The longest stretch that fits, ending after a space if one does.
            let mut fit = from;
            let mut space = None;
            for (i, ch) in text[from..end].char_indices() {
                let next = from + i + ch.len_utf8();
                if font.width(&text[from..next], size) > width {
                    break;
                }
                fit = next;
                if ch == ' ' {
                    space = Some(next);
                }
            }
            let cut = space
                .filter(|&s| s > from)
                .unwrap_or(fit.max(from + text[from..].chars().next().map_or(1, char::len_utf8)));
            out.push((from, cut));
            from = cut;
        }
        out.push((from, end));
        start = end + 1;
    }
    out
}

/// `text` in lines at most `width` pixels wide: broken at its line breaks,
/// then between words, a word too long for a line between its characters.
fn wrap(text: &str, font: &Font, size: f32, width: f32) -> Vec<String> {
    let mut out = Vec::new();
    for para in text.split('\n') {
        let mut line = String::new();
        for word in para.split(' ') {
            let candidate = if line.is_empty() { word.to_owned() } else { format!("{line} {word}") };
            if font.width(&candidate, size) <= width {
                line = candidate;
                continue;
            }
            if !line.is_empty() {
                out.push(std::mem::take(&mut line));
            }
            for ch in word.chars() {
                line.push(ch);
                if font.width(&line, size) > width && line.chars().count() > 1 {
                    line.pop();
                    out.push(std::mem::replace(&mut line, ch.to_string()));
                }
            }
        }
        out.push(line);
    }
    while out.len() > 1 && out.last().is_some_and(String::is_empty) {
        out.pop();
    }
    out
}

/// A canvas's premultiplied BGRA as straight RGBA.
fn straight(canvas: Canvas) -> Image {
    let (width, height) = (canvas.width, canvas.height);
    let mut rgba = canvas.pixels;
    for p in rgba.as_chunks_mut::<4>().0 {
        let [b, g, r, a] = *p;
        let un = |c: u8| if a == 0 { 0 } else { ((c as u32 * 255 + a as u32 / 2) / a as u32).min(255) as u8 };
        *p = [un(r), un(g), un(b), a];
    }
    Image { width, height, rgba }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forms::Texts;
    use crate::input::{Key, Mods};

    fn font() -> Option<Font> {
        Font::first_of(["/usr/share/fonts/noto/NotoSans-Regular.ttf", "/usr/share/fonts/TTF/DejaVuSans.ttf"])
    }

    fn look() -> Look {
        Look::from_palette(&crate::term::Palette::default())
    }

    #[test]
    fn a_box_is_whole_cells_with_its_buttons_where_a_click_finds_them() {
        let Some(font) = font() else { return };
        let p =
            Prompt::parse("tag=q;kind=yesnocancel;text=Delete the old logs?;title=Logs", &Texts::default()).unwrap();
        let (image, shape) = draw(&p, &font, (10, 20), 800, &look());
        assert_eq!((image.width % 10, image.height % 20), (0, 0));
        assert_eq!((shape.width, shape.height), (image.width, image.height));
        assert!(image.width <= 800);
        let names: Vec<Button> = shape.buttons.iter().map(|b| b.0).collect();
        assert_eq!(names, [Button::Yes, Button::No, Button::Cancel]);
        let (_, no) = shape.buttons[1];
        assert_eq!(shape.hit(no.x + 1.0, no.y + 1.0), Some(Hit::Button(1)));
        assert_eq!(shape.hit(1.0, 1.0), None);
        assert!(shape.buttons.iter().all(|(_, r)| r.right() <= image.width as f32 && r.y + r.h <= image.height as f32));
        // Its corners are see-through, its middle not.
        assert_eq!(image.rgba[3], 0);
        let mid = ((image.height / 2 * image.width + 4) * 4 + 3) as usize;
        assert!(image.rgba[mid] > 200);
    }

    #[test]
    fn long_text_wraps_within_the_window() {
        let Some(font) = font() else { return };
        let text = "word ".repeat(200);
        let p = Prompt::parse(&format!("tag=q;kind=message;text={text}"), &Texts::default()).unwrap();
        let (image, _) = draw(&p, &font, (10, 20), 400, &look());
        assert!(image.width <= 400);
        assert!(image.height > 20 * 10, "many lines");
        let lines = wrap(&text, &font, 13.0, 300.0);
        assert!(lines.len() > 5 && lines.iter().all(|l| font.width(l, 13.0) <= 300.0));
        let long = wrap(&"x".repeat(500), &font, 13.0, 100.0);
        assert!(long.len() > 3, "a word too long for a line is broken");
    }

    #[test]
    fn a_form_has_a_row_for_each_control_and_its_list_hangs_below() {
        let Some(font) = font() else { return };
        let mut p = crate::forms::tests::box_form(&crate::forms::tests::texts());
        let (image, shape) = draw(&p, &font, (10, 20), 800, &look());
        assert_eq!(shape.fields.len(), 4);
        assert!(shape.fields.windows(2).all(|w| w[1].y > w[0].y + w[0].h), "a row each, down the box");
        assert!(shape.fields.iter().all(|r| r.x > 100.0), "beside their labels");
        assert_eq!((shape.height, image.height), (image.height, image.height));
        // The edge's list, open: below the box, in a taller image.
        p.click_field(3);
        let (open, shape) = draw(&p, &font, (10, 20), 800, &look());
        let (i, opts) = shape.options.clone().unwrap();
        assert_eq!((i, opts.len()), (3, 3));
        assert!(open.height > shape.height && open.height % 20 == 0, "the box is as it was; the list below");
        assert_eq!(shape.height, image.height);
        let last = opts[2];
        assert_eq!(shape.hit(last.x + 2.0, last.y + 2.0), Some(Hit::Option(3, 2)));
    }

    #[test]
    fn a_text_of_many_lines_wraps_and_follows_its_cursor() {
        let Some(font) = font() else { return };
        let spans = wrap_spans("one two three\n\nfour", &font, 13.0, 1000.0);
        assert_eq!(spans, [(0, 13), (14, 14), (15, 19)], "its line breaks, an empty line kept");
        let long = "word ".repeat(30);
        let spans = wrap_spans(&long, &font, 13.0, 100.0);
        assert!(spans.len() > 3 && spans.iter().all(|&(s, e)| font.width(&long[s..e], 13.0) <= 100.0));
        assert!(spans.windows(2).all(|w| w[0].1 == w[1].0), "nothing lost between lines");
        assert_eq!(wrap_spans("", &font, 13.0, 100.0), [(0, 0)]);
        assert!(wrap_spans(&"x".repeat(100), &font, 13.0, 50.0).len() > 3, "a word too long is broken");
        // As tall as its lines; the box the same size as it's typed in.
        let mut p = Prompt::parse("tag=n;kind=get;type=text;lines=4;text=Notes", &Texts::default()).unwrap();
        let (before, shape) = draw(&p, &font, (10, 20), 800, &look());
        assert!(shape.fields[0].h > 20.0 * 4.0);
        for _ in 0..10 {
            p.key(Key::Char('a'), Mods::NONE, Some("a"));
            p.key(Key::Enter, Mods::NONE, None);
        }
        let (after, _) = draw(&p, &font, (10, 20), 800, &look());
        assert_eq!((before.width, before.height), (after.width, after.height));
    }

    #[test]
    fn a_path_box_lists_its_rows_where_a_click_finds_them_and_keeps_its_size() {
        let Some(font) = font() else { return };
        let mut p = Prompt::parse("tag=p;kind=path;pick=any;dir=/srv;text=Choose", &Texts::default()).unwrap();
        let (before, shape) = draw(&p, &font, (10, 20), 1200, &look());
        assert!(shape.rows.len() <= 2, "this folder, up; nothing listed yet");
        let entries = (0..40).map(|i| crate::forms::path::Entry { name: format!("file{i}"), dir: i < 5 }).collect();
        p.browse.as_mut().unwrap().listed("/srv", entries, false, None);
        let (after, shape) = draw(&p, &font, (10, 20), 1200, &look());
        assert_eq!((before.width, before.height), (after.width, after.height), "the same size, listed or not");
        assert_eq!(shape.rows.len(), crate::forms::path::ROWS, "as many rows as fit");
        let (n, r) = shape.rows[3];
        assert_eq!(shape.hit(r.x + 3.0, r.y + 3.0), Some(Hit::Row(n)));
        assert_eq!(shape.fields.len(), 1, "the filter");
        assert!(shape.rows.iter().all(|(_, r)| r.y + r.h <= after.height as f32));
    }

    #[test]
    fn a_line_too_long_for_its_field_scrolls_to_its_cursor() {
        assert_eq!(scroll(50.0, 200.0, 8.0), 0.0, "it fits: not moved");
        assert_eq!(scroll(300.0, 200.0, 8.0), 108.0, "the cursor kept a margin inside the right edge");
        let Some(font) = font() else { return };
        let mut p = Prompt::parse("tag=n;kind=get;type=string;text=Link", &Texts::default()).unwrap();
        for c in "https://example.com/a/very/long/path/".repeat(8).chars() {
            let s = c.to_string();
            p.key(Key::Char(c), Mods::NONE, Some(&s));
        }
        // The cursor's end of the text is drawn: typing one more changes the box.
        let (before, shape) = draw(&p, &font, (10, 20), 800, &look());
        p.key(Key::Char('x'), Mods::NONE, Some("x"));
        let (after, _) = draw(&p, &font, (10, 20), 800, &look());
        assert_eq!((before.width, before.height), (after.width, after.height));
        let field = shape.fields[0];
        let (x0, x1) = ((field.x + field.w * 0.5) as u32, (field.x + field.w) as u32 - 2);
        let (y0, y1) = (field.y as u32 + 2, (field.y + field.h) as u32 - 2);
        let differs = (y0..y1).any(|y| {
            (x0..x1).any(|x| {
                let i = ((y * before.width + x) * 4) as usize;
                before.rgba[i..i + 4] != after.rgba[i..i + 4]
            })
        });
        assert!(differs, "the end, where it's typed, is in view");
    }

    #[test]
    fn a_box_grows_to_show_what_its_field_holds() {
        let Some(font) = font() else { return };
        let mut p = Prompt::parse("tag=n;kind=get;type=string;text=Link", &Texts::default()).unwrap();
        let (short, _) = draw(&p, &font, (10, 20), 1600, &look());
        let type_in = |p: &mut Prompt, s: &str| {
            for c in s.chars() {
                let t = c.to_string();
                p.key(Key::Char(c), Mods::NONE, Some(&t));
            }
        };
        type_in(&mut p, "https://example.com/a/longer/path/than/the/field/had/room/for");
        let (grown, shape) = draw(&p, &font, (10, 20), 1600, &look());
        assert!(grown.width > short.width, "wider, to show it");
        let all = font.width(&p.controls[0].field.text, (20.0f32 / 1.3).max(6.0));
        assert!(shape.fields[0].w >= all + 10.0, "all of it in the field");
        assert_eq!(grown.width % 10, 0, "whole cells");
        // No wider than the window.
        type_in(&mut p, &"/more".repeat(100));
        let (capped, _) = draw(&p, &font, (10, 20), 1600, &look());
        assert!(capped.width <= 1600 && capped.width > grown.width);
    }

    #[test]
    fn a_get_box_has_a_field_that_changes_as_typed() {
        let Some(font) = font() else { return };
        let mut p = Prompt::parse("tag=n;kind=get;type=f64;text=Speed", &Texts::default()).unwrap();
        let (before, shape) = draw(&p, &font, (10, 20), 800, &look());
        let field = shape.fields[0];
        assert_eq!(shape.hit(field.x + 2.0, field.y + 2.0), Some(Hit::Field(0)));
        p.key(Key::Char('7'), Mods::NONE, Some("7"));
        let (after, _) = draw(&p, &font, (10, 20), 800, &look());
        assert_eq!((before.width, before.height), (after.width, after.height));
        assert_ne!(before.rgba, after.rgba);
    }
}
