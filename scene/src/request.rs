//! Reading one request: the body of `OSC 7701 ; 3d ; ...` after `3d;`
//! (docs/SCENE.md, "Sequences").

use crate::{Code, Error, MAX_CHUNK, MAX_NAME, MAX_TEXT, RESERVED};

/// A request and the tag that asks for its answer.
#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub tag: Option<String>,
    pub verb: Verb,
    /// Keys this verb doesn't take, ignored (to report).
    pub ignored: Vec<String>,
}

/// What a request asks for.
#[derive(Debug, Clone, PartialEq)]
pub enum Verb {
    /// `?`: the version and library, or one part's parameters.
    Query {
        def: Option<String>,
    },
    /// `open`: make the space (or keep it) and place its pane by `place`
    /// (`place::Spec` keys, read by termmd).
    Open {
        space: String,
        place: Vec<String>,
        pick_events: bool,
    },
    Close {
        space: String,
    },
    Clear {
        space: String,
    },
    Put {
        space: String,
        id: String,
        def: String,
        placement: Placement,
        values: Vec<(String, Value)>,
        look: Look,
    },
    Move {
        space: String,
        id: String,
        placement: Placement,
    },
    Set {
        space: String,
        id: String,
        values: Vec<(String, Value)>,
        look: Look,
    },
    Remove {
        space: String,
        id: String,
    },
    /// One chunk of a definition's base64; `more` while others follow.
    Def {
        space: String,
        name: String,
        more: bool,
        chunk: String,
    },
    Camera {
        space: String,
        camera: CameraChange,
    },
    Track {
        space: String,
        track: Track,
    },
    Play {
        space: String,
        track: Option<String>,
        from: Option<f64>,
        speed: Option<f64>,
    },
    Pause {
        space: String,
        track: Option<String>,
    },
    Seek {
        space: String,
        t: f64,
    },
}

impl Verb {
    /// The space it acts on.
    pub fn space(&self) -> Option<&str> {
        match self {
            Verb::Query { .. } => None,
            Verb::Open { space, .. }
            | Verb::Close { space }
            | Verb::Clear { space }
            | Verb::Put { space, .. }
            | Verb::Move { space, .. }
            | Verb::Set { space, .. }
            | Verb::Remove { space, .. }
            | Verb::Def { space, .. }
            | Verb::Camera { space, .. }
            | Verb::Track { space, .. }
            | Verb::Play { space, .. }
            | Verb::Pause { space, .. }
            | Verb::Seek { space, .. } => Some(space),
        }
    }
}

/// A part's value: a number, or a text value (without its `'`).
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Number(f64),
    Text(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    X,
    Y,
    Z,
}

/// A turn about a fixed axis, degrees anticlockwise seen from its + end.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Turn {
    pub axis: Axis,
    pub angle: f64,
}

/// How a part is turned about its own origin.
#[derive(Debug, Clone, PartialEq)]
pub enum Orient {
    /// Turns applied in order (`turns=x90,z-45`).
    Turns(Vec<Turn>),
    /// The part's +z to `normal` by the shortest turn, then `spin` about it.
    Normal { normal: [f64; 3], spin: f64 },
}

impl Default for Orient {
    fn default() -> Self {
        Orient::Turns(vec![])
    }
}

/// A placement's keys, each given or not. `turns`, and `normal` or
/// `spin`, are never both given.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Placement {
    pub at: Option<[f64; 3]>,
    pub turns: Option<Vec<Turn>>,
    pub normal: Option<[f64; 3]>,
    pub spin: Option<f64>,
    pub parent: Option<String>,
}

impl Placement {
    /// The turn it gives a part that had `had`: a normal or a spin alone
    /// keeps the other from `had` (or +z and 0).
    pub fn orient(&self, had: &Orient) -> Orient {
        if let Some(t) = &self.turns {
            return Orient::Turns(t.clone());
        }
        let (n0, s0) = match had {
            Orient::Normal { normal, spin } => (*normal, *spin),
            Orient::Turns(_) => ([0.0, 0.0, 1.0], 0.0),
        };
        match (self.normal, self.spin) {
            (None, None) => had.clone(),
            (n, s) => Orient::Normal { normal: n.unwrap_or(n0), spin: s.unwrap_or(s0) },
        }
    }
}

/// An object's look, each given or not.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Look {
    /// RGBA.
    pub colour: Option<[u8; 4]>,
    pub hide: Option<bool>,
    pub pick: Option<bool>,
}

/// A camera request's keys, each given or not.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CameraChange {
    pub eye: Option<[f64; 3]>,
    pub look: Option<[f64; 3]>,
    pub up: Option<[f64; 3]>,
    pub fov: Option<f64>,
    pub size: Option<f64>,
    pub fit: bool,
    pub free: Option<bool>,
    pub report: Option<bool>,
}

/// What a track drives.
#[derive(Debug, Clone, PartialEq)]
pub enum Target {
    /// An object's value, by name.
    Value {
        id: String,
        name: String,
    },
    /// One of an object's `at`, `normal` (0, 1, 2 for x, y, z).
    At {
        id: String,
        axis: usize,
    },
    Normal {
        id: String,
        axis: usize,
    },
    Spin {
        id: String,
    },
    /// Turn `n` (from 0) of an object's `turns`.
    Turn {
        id: String,
        n: usize,
    },
    /// The camera's `eye`, `look` or `up`, one axis.
    CameraEye(usize),
    CameraLook(usize),
    CameraUp(usize),
    CameraFov,
    CameraSize,
}

impl Target {
    /// The object it drives, if not the camera.
    pub fn object(&self) -> Option<&str> {
        match self {
            Target::Value { id, .. }
            | Target::At { id, .. }
            | Target::Normal { id, .. }
            | Target::Spin { id }
            | Target::Turn { id, .. } => Some(id),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Ease {
    #[default]
    Linear,
    /// Ease in and out.
    Smooth,
    /// Holds each key's value until the next.
    Step,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Loop {
    #[default]
    Once,
    Repeat,
    /// Forwards, then back.
    Bounce,
}

/// A track as sent.
#[derive(Debug, Clone, PartialEq)]
pub struct Track {
    pub id: String,
    pub target: Target,
    /// (time in seconds, value), times in order.
    pub keys: Vec<(f64, f64)>,
    pub ease: Ease,
    pub looping: Loop,
}

/// Fields of a request: `key=value`, split on `;` or spaces; a bare key
/// means `=1`. The last of a key given twice wins.
struct Fields<'a> {
    fields: Vec<(&'a str, &'a str)>,
    used: Vec<bool>,
}

impl<'a> Fields<'a> {
    fn new(tokens: &[&'a str]) -> Self {
        let fields: Vec<_> = tokens.iter().map(|t| t.split_once('=').unwrap_or((t, "1"))).collect();
        let used = vec![false; fields.len()];
        Fields { fields, used }
    }

    /// The value of `key`, marking every field of that key used.
    fn get(&mut self, key: &str) -> Option<&'a str> {
        let mut found = None;
        for (i, (k, v)) in self.fields.iter().enumerate() {
            if *k == key {
                self.used[i] = true;
                found = Some(*v);
            }
        }
        found
    }

    fn need(&mut self, key: &str) -> Result<&'a str, Error> {
        self.get(key).ok_or_else(|| Error::new(Code::BadValue, format!("{key} is needed")))
    }

    fn name(&mut self, key: &str) -> Result<String, Error> {
        let v = self.need(key)?;
        name(v).ok_or_else(|| bad(key, v))
    }

    fn opt_name(&mut self, key: &str) -> Result<Option<String>, Error> {
        self.get(key).map(|v| name(v).ok_or_else(|| bad(key, v))).transpose()
    }

    fn number(&mut self, key: &str) -> Result<Option<f64>, Error> {
        self.get(key).map(|v| number(v).ok_or_else(|| bad(key, v))).transpose()
    }

    fn vector(&mut self, key: &str) -> Result<Option<[f64; 3]>, Error> {
        self.get(key).map(|v| vector(v).ok_or_else(|| bad(key, v))).transpose()
    }

    fn flag(&mut self, key: &str) -> Result<Option<bool>, Error> {
        self.get(key)
            .map(|v| match v {
                "1" => Ok(true),
                "0" => Ok(false),
                _ => Err(bad(key, v)),
            })
            .transpose()
    }

    /// Fields not yet asked for, in order.
    fn rest(&mut self) -> Vec<(&'a str, &'a str)> {
        let mut out: Vec<(&str, &str)> = vec![];
        for (i, &(k, v)) in self.fields.iter().enumerate() {
            if !self.used[i] {
                self.used[i] = true;
                // The last of a key given twice wins.
                match out.iter_mut().find(|(o, _)| *o == k) {
                    Some(o) => o.1 = v,
                    None => out.push((k, v)),
                }
            }
        }
        out
    }
}

fn bad(key: &str, v: &str) -> Error {
    Error::new(Code::BadValue, format!("bad {key}: {}", clip(v)))
}

/// At most 40 characters of `s`, for messages.
fn clip(s: &str) -> String {
    let mut c: String = s.chars().take(40).collect();
    if c.len() < s.len() {
        c.push('…');
    }
    c
}

/// A name: 1–64 of `A–Z a–z 0–9 _ - . /`.
pub fn name(s: &str) -> Option<String> {
    let ok = !s.is_empty()
        && s.len() <= MAX_NAME
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b'/'));
    ok.then(|| s.to_owned())
}

/// A finite decimal number.
pub fn number(s: &str) -> Option<f64> {
    // Rust also reads `inf`, `NaN` and `infinity`: digits only here.
    let ok = !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit() || matches!(b, b'-' | b'+' | b'.' | b'e' | b'E'));
    s.parse::<f64>().ok().filter(|v| ok && v.is_finite())
}

/// Three numbers joined by `,`.
pub fn vector(s: &str) -> Option<[f64; 3]> {
    let mut it = s.split(',').map(number);
    let v = [it.next()??, it.next()??, it.next()??];
    it.next().is_none().then_some(v)
}

/// A part's value: a number, or `'` and 0–256 of `A–Z a–z 0–9 _ - .`.
pub fn value(s: &str) -> Option<Value> {
    if let Some(t) = s.strip_prefix('\'') {
        let ok = t.len() <= MAX_TEXT && t.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'));
        return ok.then(|| Value::Text(t.to_owned()));
    }
    number(s).map(Value::Number)
}

/// `x90,z-45`.
fn turns(s: &str) -> Option<Vec<Turn>> {
    if s.is_empty() || s == "-" {
        return Some(vec![]);
    }
    s.split(',')
        .map(|t| {
            let axis = match t.as_bytes().first()? {
                b'x' => Axis::X,
                b'y' => Axis::Y,
                b'z' => Axis::Z,
                _ => return None,
            };
            Some(Turn { axis, angle: number(&t[1..])? })
        })
        .collect()
}

/// `#rrggbb` or `#rrggbbaa`.
fn colour(s: &str) -> Option<[u8; 4]> {
    let h = s.strip_prefix('#')?;
    if !(h.len() == 6 || h.len() == 8) || !h.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
    Some([byte(0)?, byte(2)?, byte(4)?, if h.len() == 8 { byte(6)? } else { 255 }])
}

fn axis(s: &str) -> Option<usize> {
    match s {
        "x" => Some(0),
        "y" => Some(1),
        "z" => Some(2),
        _ => None,
    }
}

/// `ID.NAME`, `ID.at.x`, `ID.normal.y`, `ID.spin`, `ID.turns.N` (from 1),
/// or `camera.eye.x`, `camera.fov` and the like.
fn target(s: &str) -> Option<Target> {
    let (head, path) = s.split_once('.')?;
    let parts: Vec<&str> = path.split('.').collect();
    if head == "camera" {
        return match parts[..] {
            ["eye", a] => Some(Target::CameraEye(axis(a)?)),
            ["look", a] => Some(Target::CameraLook(axis(a)?)),
            ["up", a] => Some(Target::CameraUp(axis(a)?)),
            ["fov"] => Some(Target::CameraFov),
            ["size"] => Some(Target::CameraSize),
            _ => None,
        };
    }
    // An object's id may hold dots: the path is what follows the last one
    // that starts a known path.
    let id = |n: usize| {
        let cut = s.len() - parts[parts.len() - n..].iter().map(|p| p.len() + 1).sum::<usize>();
        name(&s[..cut])
    };
    match parts[..] {
        [.., "at", a] => Some(Target::At { id: id(2)?, axis: axis(a)? }),
        [.., "normal", a] => Some(Target::Normal { id: id(2)?, axis: axis(a)? }),
        [.., "turns", n] => {
            let n: usize = n.parse().ok().filter(|&n| n >= 1)?;
            Some(Target::Turn { id: id(2)?, n: n - 1 })
        }
        [.., "spin"] => Some(Target::Spin { id: id(1)? }),
        [.., v] => {
            let v = name(v).filter(|v| !v.contains(['.', '/']))?;
            Some(Target::Value { id: id(1)?, name: v })
        }
        [] => None,
    }
}

/// `t:v,t:v,...`, times in order.
fn keys(s: &str) -> Option<Vec<(f64, f64)>> {
    let keys: Vec<(f64, f64)> = s
        .split(',')
        .map(|k| {
            let (t, v) = k.split_once(':')?;
            Some((number(t).filter(|&t| t >= 0.0)?, number(v)?))
        })
        .collect::<Option<_>>()?;
    let ordered = keys.windows(2).all(|w| w[0].0 <= w[1].0);
    (ordered && !keys.is_empty()).then_some(keys)
}

/// Reads a request's body, the text after `3d;`.
pub fn parse(body: &str) -> Result<Request, Error> {
    let mut tokens = body.split(|c: char| c == ';' || c.is_ascii_whitespace()).filter(|t| !t.is_empty());
    let verb = tokens.next().unwrap_or("");
    let mut tokens: Vec<&str> = tokens.collect();
    // A definition's payload is its last field, taken as it is (base64
    // may end in `=`).
    let payload = if verb == "def" { tokens.pop() } else { None };
    let mut f = Fields::new(&tokens);
    let tag = f.opt_name("tag")?;
    let verb = match verb {
        "?" => Verb::Query { def: f.opt_name("def")? },
        "open" => {
            let space = f.name("space")?;
            let pick_events = match f.get("events") {
                None | Some("none") => false,
                Some("pick") => true,
                Some(v) => return Err(bad("events", v)),
            };
            let place = f.rest().into_iter().map(|(k, v)| format!("{k}={v}")).collect();
            Verb::Open { space, place, pick_events }
        }
        "close" => Verb::Close { space: f.name("space")? },
        "clear" => Verb::Clear { space: f.name("space")? },
        "put" => {
            let space = f.name("space")?;
            let id = f.name("id")?;
            let def = f.name("def")?;
            let placement = placement(&mut f)?;
            let look = look(&mut f)?;
            Verb::Put { space, id, def, placement, values: values(&mut f)?, look }
        }
        "move" => Verb::Move { space: f.name("space")?, id: f.name("id")?, placement: placement(&mut f)? },
        "set" => {
            let space = f.name("space")?;
            let id = f.name("id")?;
            let look = look(&mut f)?;
            Verb::Set { space, id, values: values(&mut f)?, look }
        }
        "remove" => Verb::Remove { space: f.name("space")?, id: f.name("id")? },
        "def" => {
            let space = f.name("space")?;
            let name = f.name("name")?;
            let more = f.flag("m")?.unwrap_or(false);
            let chunk = payload.unwrap_or("");
            if chunk.contains('=') && !chunk.trim_end_matches('=').bytes().all(is_base64) {
                return Err(Error::new(Code::BadDefinition, "the payload isn't base64".into()));
            }
            if chunk.len() > MAX_CHUNK {
                return Err(Error::new(Code::Limit, format!("a chunk is at most {MAX_CHUNK} characters")));
            }
            Verb::Def { space, name, more, chunk: chunk.to_owned() }
        }
        "camera" => {
            let space = f.name("space")?;
            let camera = CameraChange {
                eye: f.vector("eye")?,
                look: f.vector("look")?,
                up: f.vector("up")?,
                fov: f.number("fov")?.map(|v| check(v, (0.0..=170.0).contains(&v), "fov")).transpose()?,
                size: f.number("size")?.map(|v| check(v, v > 0.0, "size")).transpose()?,
                fit: f.flag("fit")?.unwrap_or(false),
                free: f.flag("free")?,
                report: f.flag("report")?,
            };
            if camera.up == Some([0.0; 3]) {
                return Err(bad("up", "0,0,0"));
            }
            Verb::Camera { space, camera }
        }
        "track" => {
            let space = f.name("space")?;
            let id = f.name("id")?;
            let t = f.need("target")?;
            let target = target(t).ok_or_else(|| bad("target", t))?;
            let k = f.need("keys")?;
            let keys = keys(k).ok_or_else(|| bad("keys", k))?;
            let ease = match f.get("ease") {
                None | Some("linear") => Ease::Linear,
                Some("smooth") => Ease::Smooth,
                Some("step") => Ease::Step,
                Some(v) => return Err(bad("ease", v)),
            };
            let looping = match f.get("loop") {
                None | Some("once") => Loop::Once,
                Some("repeat") => Loop::Repeat,
                Some("bounce") => Loop::Bounce,
                Some(v) => return Err(bad("loop", v)),
            };
            Verb::Track { space, track: Track { id, target, keys, ease, looping } }
        }
        "play" => Verb::Play {
            space: f.name("space")?,
            track: f.opt_name("track")?,
            from: f.number("from")?.map(|v| check(v, v >= 0.0, "from")).transpose()?,
            speed: f.number("speed")?.map(|v| check(v, v > 0.0, "speed")).transpose()?,
        },
        "pause" => Verb::Pause { space: f.name("space")?, track: f.opt_name("track")? },
        "seek" => {
            let space = f.name("space")?;
            let t = f.number("t")?.ok_or_else(|| Error::new(Code::BadValue, "t is needed".into()))?;
            Verb::Seek { space, t: check(t, t >= 0.0, "t")? }
        }
        _ => return Err(Error::new(Code::UnknownVerb, format!("unknown verb {}", clip(verb)))),
    };
    let ignored = f.rest().into_iter().map(|(k, _)| k.to_owned()).collect();
    Ok(Request { tag, verb, ignored })
}

fn is_base64(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'+' || b == b'/'
}

fn check(v: f64, ok: bool, key: &str) -> Result<f64, Error> {
    if ok { Ok(v) } else { Err(bad(key, &v.to_string())) }
}

fn placement(f: &mut Fields) -> Result<Placement, Error> {
    let at = f.vector("at")?;
    let turns = f.get("turns").map(|t| self::turns(t).ok_or_else(|| bad("turns", t))).transpose()?;
    let normal = f.vector("normal")?;
    let spin = f.number("spin")?;
    if turns.is_some() && (normal.is_some() || spin.is_some()) {
        return Err(Error::new(Code::BadPlacement, "turns, or normal and spin: not both".into()));
    }
    if normal == Some([0.0; 3]) {
        return Err(Error::new(Code::BadPlacement, "the normal is 0,0,0".into()));
    }
    Ok(Placement { at, turns, normal, spin, parent: f.opt_name("parent")? })
}

fn look(f: &mut Fields) -> Result<Look, Error> {
    let colour = f.get("colour").map(|v| colour(v).ok_or_else(|| bad("colour", v))).transpose()?;
    Ok(Look { colour, hide: f.flag("hide")?, pick: f.flag("pick")? })
}

/// The fields left: each a part's value.
fn values(f: &mut Fields) -> Result<Vec<(String, Value)>, Error> {
    f.rest()
        .into_iter()
        .map(|(k, v)| {
            if RESERVED.contains(&k) {
                return Err(bad(k, v));
            }
            let k = name(k).filter(|k| !k.contains(['.', '/'])).ok_or_else(|| bad("value name", k))?;
            Ok((k.clone(), value(v).ok_or_else(|| bad(&k, v))?))
        })
        .collect()
}
