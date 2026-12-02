//! The scenes requests build: spaces, their objects, definitions, tracks,
//! camera and clock (docs/SCENE.md).

use std::collections::BTreeMap;

use crate::request::{CameraChange, Look, Orient, Placement, Target, Track, Value, Verb};
use crate::{Code, Error, MAX_DEF_BYTES, MAX_DEFS, MAX_DEPTH, MAX_OBJECTS, MAX_SPACES, MAX_TRACKS, base64_decode};

/// The parts a terminal has built in (primlib's primitives).
pub trait Library: std::fmt::Debug {
    /// Its name and version, as `?` answers it (`primlib-0.1`).
    fn version(&self) -> String;
    /// A built-in part's parameter names; `None` for a key it hasn't.
    fn params(&self, key: &str) -> Option<Vec<String>>;
}

/// The `def` that makes an empty object for others to name as `parent`.
pub const GROUP: &str = "group";

/// A part placed in a space.
#[derive(Debug, Clone, PartialEq)]
pub struct Object {
    pub def: String,
    pub at: [f64; 3],
    pub orient: Orient,
    pub parent: Option<String>,
    pub values: BTreeMap<String, Value>,
    pub colour: Option<[u8; 4]>,
    pub hide: bool,
    pub pick: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    pub eye: [f64; 3],
    pub look: [f64; 3],
    pub up: [f64; 3],
    /// Degrees; 0 for orthographic, showing `size` high.
    pub fov: f64,
    pub size: f64,
    /// Frame every object (until the camera is set).
    pub fit: bool,
    /// The viewer may turn it.
    pub free: bool,
    /// Tell the program when the viewer moves it.
    pub report: bool,
}

impl Default for Camera {
    fn default() -> Self {
        Camera {
            eye: [1.0, -1.5, 1.0],
            look: [0.0; 3],
            up: [0.0, 0.0, 1.0],
            fov: 40.0,
            size: 100.0,
            fit: true,
            free: true,
            report: false,
        }
    }
}

/// A track and whether it plays.
#[derive(Debug, Clone, PartialEq)]
pub struct Playing {
    pub track: Track,
    pub playing: bool,
}

/// A space: one scene and the pane it is drawn in.
#[derive(Debug, Clone, PartialEq)]
pub struct Space {
    /// Its pane's `place::Spec` keys, as `open` gave them.
    pub place: Vec<String>,
    /// Clicks on objects are sent to the program.
    pub pick_events: bool,
    pub objects: BTreeMap<String, Object>,
    /// Definitions' documents (`.prim`, read by what draws).
    pub defs: BTreeMap<String, Vec<u8>>,
    /// A definition being received: its name and base64 so far.
    pub incoming: Option<(String, String)>,
    pub tracks: BTreeMap<String, Playing>,
    pub camera: Camera,
    /// The clock tracks play from, and how fast it runs.
    pub time: f64,
    pub speed: f64,
    /// Counts changes, for what draws it.
    pub revision: u64,
}

impl Space {
    fn new(place: Vec<String>, pick_events: bool) -> Self {
        Space {
            place,
            pick_events,
            objects: BTreeMap::new(),
            defs: BTreeMap::new(),
            incoming: None,
            tracks: BTreeMap::new(),
            camera: Camera::default(),
            time: 0.0,
            speed: 1.0,
            revision: 0,
        }
    }

    fn def_bytes(&self) -> usize {
        self.defs.values().map(Vec::len).sum::<usize>() + self.incoming.as_ref().map_or(0, |i| i.1.len() / 4 * 3)
    }

    /// Whether any track plays.
    pub fn playing(&self) -> bool {
        self.tracks.values().any(|t| t.playing)
    }

    /// `id` and every object placed in it, at any depth.
    fn family(&self, id: &str) -> Vec<String> {
        let mut out = vec![id.to_owned()];
        let mut i = 0;
        while i < out.len() {
            let parent = out[i].clone();
            out.extend(
                self.objects.iter().filter(|(_, o)| o.parent.as_deref() == Some(&parent)).map(|(k, _)| k.clone()),
            );
            i += 1;
        }
        out
    }

    /// Checks `id` placed in `parent`: no cycle, not too deep.
    fn check_parent(&self, id: &str, parent: &str) -> Result<(), Error> {
        let mut at = Some(parent.to_owned());
        let mut depth = 0;
        while let Some(p) = at {
            if p == id {
                return Err(Error::at(Code::Cycle, id, format!("{parent} is placed in {id}")));
            }
            let o = self.objects.get(&p).ok_or_else(|| Error::at(Code::UnknownId, &p, format!("no object {p}")))?;
            depth += 1;
            if depth >= MAX_DEPTH {
                return Err(Error::at(Code::Limit, id, format!("parents are at most {MAX_DEPTH} deep")));
            }
            at = o.parent.clone();
        }
        Ok(())
    }

    /// The value a track's target has now, if it has one.
    pub fn current(&self, target: &Target) -> Option<f64> {
        let o = target.object().and_then(|id| self.objects.get(id));
        let c = &self.camera;
        match target {
            Target::Value { name, .. } => match o?.values.get(name)? {
                Value::Number(v) => Some(*v),
                Value::Text(_) => None,
            },
            Target::At { axis, .. } => Some(o?.at[*axis]),
            Target::Normal { axis, .. } => match &o?.orient {
                Orient::Normal { normal, .. } => Some(normal[*axis]),
                Orient::Turns(_) => None,
            },
            Target::Spin { .. } => match &o?.orient {
                Orient::Normal { spin, .. } => Some(*spin),
                Orient::Turns(_) => None,
            },
            Target::Turn { n, .. } => match &o?.orient {
                Orient::Turns(t) => t.get(*n).map(|t| t.angle),
                Orient::Normal { .. } => None,
            },
            Target::CameraEye(a) => Some(c.eye[*a]),
            Target::CameraLook(a) => Some(c.look[*a]),
            Target::CameraUp(a) => Some(c.up[*a]),
            Target::CameraFov => Some(c.fov),
            Target::CameraSize => Some(c.size),
        }
    }

    /// Sets a track's target to `v`.
    fn drive(&mut self, target: &Target, v: f64) {
        let o = target.object().and_then(|id| self.objects.get_mut(id));
        let c = &mut self.camera;
        match (target, o) {
            (Target::Value { name, .. }, Some(o)) => {
                o.values.insert(name.clone(), Value::Number(v));
            }
            (Target::At { axis, .. }, Some(o)) => o.at[*axis] = v,
            (Target::Normal { axis, .. }, Some(o)) => {
                if let Orient::Normal { normal, .. } = &mut o.orient {
                    normal[*axis] = v;
                }
            }
            (Target::Spin { .. }, Some(o)) => {
                if let Orient::Normal { spin, .. } = &mut o.orient {
                    *spin = v;
                }
            }
            (Target::Turn { n, .. }, Some(o)) => {
                if let Orient::Turns(t) = &mut o.orient
                    && let Some(t) = t.get_mut(*n)
                {
                    t.angle = v;
                }
            }
            (Target::CameraEye(a), _) => c.eye[*a] = v,
            (Target::CameraLook(a), _) => c.look[*a] = v,
            (Target::CameraUp(a), _) => c.up[*a] = v,
            (Target::CameraFov, _) => c.fov = v,
            (Target::CameraSize, _) => c.size = v,
            _ => {}
        }
    }

    /// Drives every playing track's target from the clock.
    fn play(&mut self) {
        let t = self.time;
        let driven: Vec<(Target, f64)> =
            self.tracks.values().filter(|p| p.playing).map(|p| (p.track.target.clone(), p.track.sample(t))).collect();
        for (target, v) in driven {
            self.drive(&target, v);
        }
    }
}

/// What a request did, for the terminal.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// A space was made (or its pane moved): place its pane by its keys.
    Opened(String),
    Closed(String),
    Changed(String),
    /// Nothing visible changed (a definition's chunk still incomplete).
    Nothing,
    /// A query's answer, the body after `3d;`.
    Answer(String),
}

/// Every space in a terminal.
#[derive(Debug, Default)]
pub struct Scenes {
    pub spaces: BTreeMap<String, Space>,
    library: Option<Box<dyn Library>>,
}

impl Scenes {
    pub fn new(library: Option<Box<dyn Library>>) -> Self {
        Scenes { spaces: BTreeMap::new(), library }
    }

    pub fn set_library(&mut self, library: Option<Box<dyn Library>>) {
        self.library = library;
    }

    /// Removes every space (a terminal reset).
    pub fn clear(&mut self) {
        self.spaces.clear();
    }

    fn space(&mut self, name: &str) -> Result<&mut Space, Error> {
        self.spaces.get_mut(name).ok_or_else(|| Error::new(Code::UnknownSpace, format!("no space {name}")))
    }

    /// Carries out a request; on an error nothing changes.
    pub fn apply(&mut self, verb: &Verb) -> Result<Outcome, Error> {
        let outcome = self.apply_inner(verb)?;
        if let Outcome::Changed(s) | Outcome::Opened(s) = &outcome
            && let Some(space) = self.spaces.get_mut(s)
        {
            space.revision += 1;
        }
        Ok(outcome)
    }

    fn apply_inner(&mut self, verb: &Verb) -> Result<Outcome, Error> {
        let changed = |s: &str| Ok(Outcome::Changed(s.to_owned()));
        match verb {
            Verb::Query { def: None } => {
                let lib = self.library.as_ref().map_or_else(|| "none".to_owned(), |l| l.version());
                Ok(Outcome::Answer(format!("ok;v={};lib={lib}", crate::VERSION)))
            }
            Verb::Query { def: Some(key) } => {
                let params = self.library.as_ref().and_then(|l| l.params(key));
                let params = params.ok_or_else(|| Error::at(Code::UnknownDef, key, format!("no part {key}")))?;
                Ok(Outcome::Answer(format!("ok;def={key};params={}", params.join(","))))
            }
            Verb::Open { space, place, pick_events } => {
                if let Some(s) = self.spaces.get_mut(space) {
                    s.place.clone_from(place);
                    s.pick_events = *pick_events;
                } else if self.spaces.len() >= MAX_SPACES {
                    return Err(Error::new(Code::Limit, format!("at most {MAX_SPACES} spaces")));
                } else {
                    self.spaces.insert(space.clone(), Space::new(place.clone(), *pick_events));
                }
                Ok(Outcome::Opened(space.clone()))
            }
            Verb::Close { space } => {
                self.spaces.remove(space).ok_or_else(|| Error::new(Code::UnknownSpace, format!("no space {space}")))?;
                Ok(Outcome::Closed(space.clone()))
            }
            Verb::Clear { space } => {
                let s = self.space(space)?;
                s.objects.clear();
                s.tracks.clear();
                s.time = 0.0;
                changed(space)
            }
            Verb::Put { space, id, def, placement, values, look } => {
                self.check_def(space, id, def, values)?;
                let s = self.space(space)?;
                if !s.objects.contains_key(id) && s.objects.len() >= MAX_OBJECTS {
                    return Err(Error::at(Code::Limit, id, format!("at most {MAX_OBJECTS} objects")));
                }
                if let Some(p) = &placement.parent {
                    s.check_parent(id, p)?;
                }
                let o = Object {
                    def: def.clone(),
                    at: placement.at.unwrap_or_default(),
                    orient: placement.orient(&Orient::default()),
                    parent: placement.parent.clone(),
                    values: values.iter().cloned().collect(),
                    colour: look.colour,
                    hide: look.hide.unwrap_or(false),
                    pick: look.pick.unwrap_or(true),
                };
                s.objects.insert(id.clone(), o);
                changed(space)
            }
            Verb::Move { space, id, placement } => {
                let s = self.space(space)?;
                if !s.objects.contains_key(id) {
                    return Err(Error::at(Code::UnknownId, id, format!("no object {id}")));
                }
                if let Some(p) = &placement.parent {
                    s.check_parent(id, p)?;
                }
                let o = s.objects.get_mut(id).expect("checked");
                place(o, placement);
                changed(space)
            }
            Verb::Set { space, id, values, look } => {
                let def = self
                    .spaces
                    .get(space)
                    .ok_or_else(|| Error::new(Code::UnknownSpace, format!("no space {space}")))?
                    .objects
                    .get(id)
                    .ok_or_else(|| Error::at(Code::UnknownId, id, format!("no object {id}")))?
                    .def
                    .clone();
                self.check_def(space, id, &def, values)?;
                let o = self.space(space)?.objects.get_mut(id).expect("checked");
                o.values.extend(values.iter().cloned());
                restyle(o, look);
                changed(space)
            }
            Verb::Remove { space, id } => {
                let s = self.space(space)?;
                if !s.objects.contains_key(id) {
                    return Err(Error::at(Code::UnknownId, id, format!("no object {id}")));
                }
                // Its children go with it, and the tracks that drove them.
                for gone in s.family(id) {
                    s.objects.remove(&gone);
                    s.tracks.retain(|_, p| p.track.target.object() != Some(gone.as_str()));
                }
                changed(space)
            }
            Verb::Def { space, name, more, chunk } => {
                if name == GROUP || self.library.as_ref().is_some_and(|l| l.params(name).is_some()) {
                    return Err(Error::at(Code::BadDefinition, name, format!("{name} is a built-in part")));
                }
                let s = self.space(space)?;
                // A chunk for another name drops an unfinished one.
                let mut text = match s.incoming.take() {
                    Some((n, text)) if n == *name => text,
                    _ => String::new(),
                };
                text.push_str(chunk);
                if !s.defs.contains_key(name) && s.defs.len() >= MAX_DEFS {
                    return Err(Error::at(Code::Limit, name, format!("at most {MAX_DEFS} definitions")));
                }
                let before = s.defs.get(name).map_or(0, Vec::len);
                if s.def_bytes() - before + text.len() / 4 * 3 > MAX_DEF_BYTES {
                    return Err(Error::at(Code::Limit, name, "definitions are at most 16 MiB".into()));
                }
                if *more {
                    s.incoming = Some((name.clone(), text));
                    return Ok(Outcome::Nothing);
                }
                let doc = base64_decode(text.as_bytes())
                    .filter(|d| std::str::from_utf8(d).is_ok())
                    .ok_or_else(|| Error::at(Code::BadDefinition, name, "not base64 of UTF-8 text".into()))?;
                s.defs.insert(name.clone(), doc);
                changed(space)
            }
            Verb::Camera { space, camera } => {
                let s = self.space(space)?;
                aim(&mut s.camera, camera);
                changed(space)
            }
            Verb::Track { space, track } => {
                let s = self.space(space)?;
                if !s.tracks.contains_key(&track.id) && s.tracks.len() >= MAX_TRACKS {
                    return Err(Error::at(Code::Limit, &track.id, format!("at most {MAX_TRACKS} tracks")));
                }
                if let Some(id) = track.target.object()
                    && !s.objects.contains_key(id)
                {
                    return Err(Error::at(Code::UnknownId, id, format!("no object {id}")));
                }
                if s.current(&track.target).is_none() && !matches!(track.target, Target::Value { .. }) {
                    return Err(Error::at(Code::BadPlacement, &track.id, "the object isn't placed that way".into()));
                }
                s.tracks.insert(track.id.clone(), Playing { track: track.clone(), playing: false });
                Ok(Outcome::Nothing)
            }
            Verb::Play { space, track, from, speed } => {
                let s = self.space(space)?;
                set_playing(s, track.as_deref(), true)?;
                if let Some(t) = from {
                    s.time = *t;
                }
                if let Some(v) = speed {
                    s.speed = *v;
                }
                s.play();
                changed(space)
            }
            Verb::Pause { space, track } => {
                let s = self.space(space)?;
                set_playing(s, track.as_deref(), false)?;
                Ok(Outcome::Nothing)
            }
            Verb::Seek { space, t } => {
                let s = self.space(space)?;
                s.time = *t;
                // Every track goes to the time, playing or not.
                let driven: Vec<(Target, f64)> =
                    s.tracks.values().map(|p| (p.track.target.clone(), p.track.sample(*t))).collect();
                for (target, v) in driven {
                    s.drive(&target, v);
                }
                changed(space)
            }
        }
    }

    /// Checks a part's key and values: a group takes none, a built-in part
    /// its parameters; a definition's are checked by what draws it (they
    /// wait on `.prim`).
    fn check_def(&self, space: &str, id: &str, def: &str, values: &[(String, Value)]) -> Result<(), Error> {
        let s = self.spaces.get(space).ok_or_else(|| Error::new(Code::UnknownSpace, format!("no space {space}")))?;
        if def == GROUP {
            return match values.first() {
                Some((k, _)) => Err(Error::at(Code::UnknownValue, id, format!("a group has no value {k}"))),
                None => Ok(()),
            };
        }
        if s.defs.contains_key(def) {
            return Ok(());
        }
        // Without a library (not yet listed, or none), what draws checks.
        let Some(library) = &self.library else { return Ok(()) };
        let params = library.params(def).ok_or_else(|| Error::at(Code::UnknownDef, id, format!("no part {def}")))?;
        match values.iter().find(|(k, _)| !params.contains(k)) {
            Some((k, _)) => Err(Error::at(Code::UnknownValue, id, format!("{def} has no value {k}"))),
            None => Ok(()),
        }
    }

    /// Runs every space's clock on by `dt` seconds, driving its playing
    /// tracks; the spaces that changed.
    pub fn tick(&mut self, dt: f64) -> Vec<String> {
        let mut out = vec![];
        for (name, s) in &mut self.spaces {
            if s.playing() {
                s.time += dt * s.speed;
                s.play();
                s.revision += 1;
                out.push(name.clone());
            }
        }
        out
    }
}

fn set_playing(s: &mut Space, track: Option<&str>, on: bool) -> Result<(), Error> {
    match track {
        Some(t) => {
            let p = s.tracks.get_mut(t).ok_or_else(|| Error::at(Code::UnknownId, t, format!("no track {t}")))?;
            p.playing = on;
        }
        None => s.tracks.values_mut().for_each(|p| p.playing = on),
    }
    Ok(())
}

fn place(o: &mut Object, p: &Placement) {
    if let Some(at) = p.at {
        o.at = at;
    }
    o.orient = p.orient(&o.orient);
    if let Some(parent) = &p.parent {
        o.parent = Some(parent.clone());
    }
}

fn restyle(o: &mut Object, look: &Look) {
    if let Some(c) = look.colour {
        o.colour = Some(c);
    }
    if let Some(h) = look.hide {
        o.hide = h;
    }
    if let Some(p) = look.pick {
        o.pick = p;
    }
}

fn aim(c: &mut Camera, change: &CameraChange) {
    let placed = change.eye.is_some() || change.look.is_some();
    if let Some(v) = change.eye {
        c.eye = v;
    }
    if let Some(v) = change.look {
        c.look = v;
    }
    if let Some(v) = change.up {
        c.up = v;
    }
    if let Some(v) = change.fov {
        c.fov = v;
    }
    if let Some(v) = change.size {
        c.size = v;
    }
    // Placing the camera ends fitting; `fit` starts it again.
    if change.fit {
        c.fit = true;
    } else if placed {
        c.fit = false;
    }
    if let Some(v) = change.free {
        c.free = v;
    }
    if let Some(v) = change.report {
        c.report = v;
    }
}
