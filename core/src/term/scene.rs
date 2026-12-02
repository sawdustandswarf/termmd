//! 3D scenes: `OSC 7701 ; 3d ; ...` (docs/SCENE.md). The scenes are kept
//! by `termmd-scene`; this takes the requests, answers them on the
//! program's input, places each space's pane (a surface the terminal makes)
//! and passes the requests on to the host, for what draws them.

use termmd_scene::{Code, Error, Outcome, Verb, reply};

use super::{Event, SceneEvent, Terminal};
use crate::place::Spec;

/// A pane's size without `w` or `h`, in cells.
const PANE: (u32, u32) = (60, 20);

impl Terminal {
    /// `OSC 7701 ; 3d ; body`.
    pub(super) fn scene_osc(&mut self, body: &str) {
        if !self.scenes_on {
            return self.ignored(|| "OSC 7701 3d: scenes are off".into());
        }
        let request = match termmd_scene::parse(body) {
            Ok(r) => r,
            Err(e) => {
                // The tag can still be read for the answer.
                let tag = body.split([';', ' ']).find_map(|f| f.strip_prefix("tag=")).and_then(termmd_scene::name);
                return self.scene_refused(tag.as_deref(), &e);
            }
        };
        if !request.ignored.is_empty() {
            let keys = request.ignored.join(", ");
            self.ignored(|| format!("OSC 7701 3d: keys ignored: {keys}"));
        }
        let tag = request.tag.as_deref();
        // A pane's keys are termmd's to read: check them first.
        let mut spec = Spec::default();
        if let Verb::Open { place, .. } = &request.verb
            && let Err(e) = spec.apply(place.iter().map(String::as_str))
        {
            return self.scene_refused(tag, &Error::new(Code::BadValue, e));
        }
        let outcome = match self.scenes.apply(&request.verb) {
            Ok(o) => o,
            Err(e) => return self.scene_refused(tag, &e),
        };
        match outcome {
            Outcome::Answer(body) => self.respond(&reply::answer(&body, tag)),
            Outcome::Opened(space) => {
                let (surface, new) = self.scene_pane(&space, &spec);
                self.events.push(Event::Scene(SceneEvent::Opened { space: space.clone(), surface, new }));
                self.scene_request(space, body);
            }
            Outcome::Closed(space) => {
                self.scene_request(space.clone(), body);
                if let Some(surface) = self.scene_panes.remove(&space) {
                    self.graphics.remove_surface(surface);
                    self.events.push(Event::Scene(SceneEvent::Closed { space, surface }));
                }
            }
            Outcome::Changed(space) => self.scene_request(space, body),
            Outcome::Nothing => {
                if let Some(space) = request.verb.space() {
                    self.scene_request(space.to_owned(), body);
                }
            }
        }
        if tag.is_some() && !matches!(request.verb, Verb::Query { .. }) {
            self.respond(&reply::ok(tag));
        }
    }

    fn scene_request(&mut self, space: String, body: &str) {
        self.events.push(Event::Scene(SceneEvent::Request { space, body: body.to_owned() }));
    }

    /// Places `space`'s pane by `spec` at the cursor, making its surface
    /// if it has none (or lost it): the surface, and whether it is new.
    fn scene_pane(&mut self, space: &str, spec: &Spec) -> (u32, bool) {
        let cell = self.cell_px();
        let natural = (PANE.0 * cell.0, PANE.1 * cell.1);
        let had = self.scene_panes.get(space).copied().filter(|&id| self.graphics.has_surface(id));
        let id = had.unwrap_or_else(|| self.graphics.add_surface(natural.0, natural.1));
        let (key, w, h) = self.graphics.surface_key(id).expect("made above");
        self.graphics.remove_placements(|p| p.key == key, false);
        // Without `w` and `h`, the pane's own size; the spec's keys win.
        let mut sized = Spec::default();
        let _ = sized.apply([format!("w={}", PANE.0).as_str(), format!("h={}", PANE.1).as_str()]);
        let spec = if spec.w == Spec::default().w && spec.h == Spec::default().h {
            let mut s = *spec;
            s.w = sized.w;
            s.h = sized.h;
            s
        } else {
            *spec
        };
        self.place_by_spec(key, (w, h), &spec);
        self.scene_panes.insert(space.to_owned(), id);
        (id, had.is_none())
    }

    /// The space whose pane surface `id` is.
    pub fn scene_of_surface(&self, id: u32) -> Option<&str> {
        self.scene_panes.iter().find(|(_, s)| **s == id).map(|(space, _)| space.as_str())
    }

    /// What a space's pane shows while nothing draws it (docs/PLAN.md 16.6):
    /// a frame, the space's name and `why`, `w` × `h` pixels, in the
    /// terminal's colours.
    pub fn scene_placeholder(&self, space: &str, why: &str, w: u32, h: u32) -> crate::image::Image {
        let hex = |c: super::Rgb| format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b);
        let p = self.palette();
        let (fg, bg) = (hex(p.foreground), hex(p.background));
        // A line's text, about half as wide as high a character, fits the pane.
        let longest = why.chars().count().max(space.chars().count() + 4) as f32;
        let size = (self.cell_px().1 as f32 * 0.7).min(w as f32 * 0.9 / (longest * 0.55)).max(6.0);
        let esc = |t: &str| t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
        let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
        let svg = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\">\
             <rect x=\"1.5\" y=\"1.5\" width=\"{rw}\" height=\"{rh}\" rx=\"6\" fill=\"{bg}\" stroke=\"{fg}\" \
             stroke-opacity=\"0.5\" stroke-width=\"1.5\" stroke-dasharray=\"6 4\"/>\
             <text x=\"{cx}\" y=\"{y1}\" font-size=\"{size}\" fill=\"{fg}\" text-anchor=\"middle\">3D: {name}</text>\
             <text x=\"{cx}\" y=\"{y2}\" font-size=\"{size}\" fill=\"{fg}\" fill-opacity=\"0.6\" \
             text-anchor=\"middle\">{why}</text></svg>",
            rw = w.saturating_sub(3),
            rh = h.saturating_sub(3),
            y1 = cy - size * 0.4,
            y2 = cy + size * 1.2,
            name = esc(space),
            why = esc(why),
        );
        match view2dplus_svg::Svg::parse(&svg) {
            Ok(svg) => super::rich::svg_image(&svg, self.svg_font.as_deref(), w.max(1), h.max(1)),
            Err(_) => crate::image::Image { width: 1, height: 1, rgba: vec![0; 4] },
        }
    }

    /// A refused request: logged, and answered if it was tagged.
    fn scene_refused(&mut self, tag: Option<&str>, e: &Error) {
        if tag.is_some() {
            self.respond(&reply::error(tag, e));
        }
        self.ignored(|| format!("OSC 7701 3d: {e}"));
    }
}
