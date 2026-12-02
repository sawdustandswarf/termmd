//! What termmd sends back on the program's input (docs/SCENE.md, "Replies
//! and events"). Each is a whole sequence, built only from names, numbers
//! and fixed words, so nothing a request carries comes back as other
//! characters.

use crate::{Error, name};

const START: &str = "\x1b]7701;3d;";
const END: &str = "\x1b\\";

fn tag(tag: Option<&str>) -> String {
    tag.and_then(name).map(|t| format!(";tag={t}")).unwrap_or_default()
}

fn v3(v: [f64; 3]) -> String {
    format!("{},{},{}", num(v[0]), num(v[1]), num(v[2]))
}

/// A number as short as it reads back exactly.
fn num(v: f64) -> String {
    if v == 0.0 { "0".to_owned() } else { v.to_string() }
}

/// `ok`, for a tagged request carried out.
pub fn ok(t: Option<&str>) -> String {
    format!("{START}ok{}{END}", tag(t))
}

/// An answer's body (from [`Outcome::Answer`](crate::Outcome::Answer)),
/// with the request's tag.
pub fn answer(body: &str, t: Option<&str>) -> String {
    format!("{START}{body}{}{END}", tag(t))
}

/// `error`, for a tagged request refused: its code, and the object it was
/// about.
pub fn error(t: Option<&str>, e: &Error) -> String {
    let id = e.id.as_deref().and_then(name).map(|i| format!(";id={i}")).unwrap_or_default();
    format!("{START}error{};code={}{id}{END}", tag(t), e.code.as_str())
}

/// A click on an object: the space, the object, the placed part within it
/// that was hit (empty for the object itself), the point, the button.
pub fn pick(space: &str, id: &str, part: &str, at: [f64; 3], button: u8) -> Option<String> {
    let part = if part.is_empty() { String::new() } else { format!(";part={}", name(part)?) };
    Some(format!("{START}pick;space={};id={}{part};at={};button={button}{END}", name(space)?, name(id)?, v3(at)))
}

/// The camera, moved by the viewer.
pub fn camera(space: &str, c: &crate::Camera) -> Option<String> {
    Some(format!(
        "{START}camera;space={};eye={};look={};up={};fov={}{END}",
        name(space)?,
        v3(c.eye),
        v3(c.look),
        v3(c.up),
        num(c.fov)
    ))
}
