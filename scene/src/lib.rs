//! `termmd-scene`: termmd's in-band 3D scenes, with nothing but std
//! (termmd's docs/SCENE.md). A program describes a scene in its output as
//! `OSC 7701 ; 3d` requests; termmd reads them ([`parse`]), builds the
//! scenes ([`Scenes`]) and draws them. Answers go back on the program's
//! input ([`reply`]). Whatever draws a scene (termmd, or its helper)
//! reads the same [`Space`].

mod request;
mod scenes;
mod track;

pub mod reply;

pub use request::{
    Axis, CameraChange, Ease, Look, Loop, Orient, Placement, Request, Target, Track, Turn, Value, Verb, name, number,
    parse, value, vector,
};
pub use scenes::{Camera, GROUP, Library, Object, Outcome, Playing, Scenes, Space};

/// The protocol's version: 0 while it is a draft.
pub const VERSION: u32 = 0;

/// Limits on what in-band output may make (docs/SCENE.md, "Limits").
pub const MAX_SPACES: usize = 16;
pub const MAX_OBJECTS: usize = 4096;
pub const MAX_DEFS: usize = 256;
pub const MAX_DEF_BYTES: usize = 16 << 20;
pub const MAX_TRACKS: usize = 64;
pub const MAX_DEPTH: usize = 32;
/// A definition's chunk, in base64 characters.
pub const MAX_CHUNK: usize = 4096;
pub const MAX_NAME: usize = 64;
/// A text value's characters.
pub const MAX_TEXT: usize = 256;

/// Keys that are never a part's values: a part's parameters must avoid them.
pub const RESERVED: [&str; 13] =
    ["space", "id", "def", "at", "turns", "normal", "spin", "parent", "colour", "hide", "pick", "tag", "m"];

/// Why a request was refused, as `error ; code=` names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Code {
    UnknownVerb,
    UnknownSpace,
    UnknownId,
    UnknownDef,
    UnknownValue,
    BadValue,
    BadPlacement,
    Cycle,
    BadDefinition,
    Limit,
    Unsupported,
}

impl Code {
    pub fn as_str(self) -> &'static str {
        match self {
            Code::UnknownVerb => "unknown-verb",
            Code::UnknownSpace => "unknown-space",
            Code::UnknownId => "unknown-id",
            Code::UnknownDef => "unknown-def",
            Code::UnknownValue => "unknown-value",
            Code::BadValue => "bad-value",
            Code::BadPlacement => "bad-placement",
            Code::Cycle => "cycle",
            Code::BadDefinition => "bad-definition",
            Code::Limit => "limit",
            Code::Unsupported => "unsupported",
        }
    }
}

/// A refused request: its code, the object or name it was about, and a
/// message for the log (never sent back: it may quote the request).
#[derive(Debug, Clone, PartialEq)]
pub struct Error {
    pub code: Code,
    pub id: Option<String>,
    pub message: String,
}

impl Error {
    pub fn new(code: Code, message: String) -> Self {
        Error { code, id: None, message }
    }

    /// About `id` (a name, so safe to send back).
    pub fn at(code: Code, id: &str, message: String) -> Self {
        Error { code, id: name(id), message }
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{}: {}", self.code.as_str(), self.message)
    }
}

impl std::error::Error for Error {}

/// Standard base64 (padding optional).
pub(crate) fn base64_decode(input: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(input.len() / 4 * 3);
    let (mut acc, mut bits) = (0u32, 0u32);
    for &b in input {
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            _ => return None,
        };
        acc = (acc << 6 | v as u32) & 0xffff;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests;
