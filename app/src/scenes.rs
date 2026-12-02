//! Drawing 3D scenes (docs/SCENE.md). Built with the `scenes` feature,
//! termmd draws them itself, on its scene thread (`scene_thread`), unless a
//! helper is named (`[scenes] helper`, `$TERMMD_SCENE_HELPER`). Otherwise,
//! and when one is named: a helper program for each space,
//! which adopts the space's pane over the surface socket and is sent the
//! space's requests on its stdin, one a line, as the terminal carried them
//! out. The first helper is view4d (`view4d --scene-helper`); the library
//! of parts the terminal checks requests against comes from it too
//! (`--scene-library`), read once in the background at start.
//!
//! The helper is `[scenes] helper` in `termmd.toml`, else
//! `$TERMMD_SCENE_HELPER`, else `view4d` on the `PATH`.
//! Without one, scenes are kept but not drawn: a space's pane shows a framed
//! placeholder saying why (`placeholder`).
//!
//! What a helper writes on its stdout goes to the program's input: replies
//! (`pick`, `camera`) a line each, as `termmd_scene::reply` makes them, and
//! only those, checked byte by byte.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::io::{self, Read, Write};
use std::os::fd::{AsFd, BorrowedFd};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use termmd_core::image::Image;
use termmd_core::render::FrameImage;
use termmd_core::term::{SceneEvent, Terminal};
use termmd_linux::surfaces::new_token;
use termmd_linux::sys::{self, Epoll};
use termmd_scene::Library;

use crate::log;
use crate::render::Renderer;
use crate::surfaces::Embedded;

/// How soon to try again to send a helper what its pipe didn't take.
const RETRY: Duration = Duration::from_millis(5);

/// A helper's stdin can hold this much unsent before it is given up as
/// stuck (and stopped).
const MAX_QUEUED: usize = 64 << 20;

/// The longest reply line passed on.
const MAX_REPLY: usize = 1024;

/// One space's helper.
struct Helper {
    child: Child,
    stdin: Option<ChildStdin>,
    /// Lines not yet taken by its pipe.
    queued: Vec<u8>,
    /// Its replies, and its token in the epoll.
    stdout: Option<ChildStdout>,
    token: u64,
    /// A reply line not yet ended.
    line: Vec<u8>,
}

/// Whether `line` is a reply to pass on: `ESC ] 7701 ; 3d ; pick|camera ;
/// ... ESC \`, the rest names, numbers and the fixed words, as
/// `termmd_scene::reply` writes them.
fn passed_on(line: &[u8]) -> bool {
    let Some(body) = line.strip_prefix(b"\x1b]7701;3d;").and_then(|b| b.strip_suffix(b"\x1b\\")) else {
        return false;
    };
    let plain = body.iter().all(|&b| b.is_ascii_alphanumeric() || b"_-./;=,".contains(&b));
    line.len() <= MAX_REPLY && plain && (body.starts_with(b"pick;") || body.starts_with(b"camera;"))
}

impl Helper {
    /// Send what is queued, as far as the pipe takes it; false once the
    /// helper is gone.
    fn flush(&mut self) -> bool {
        let Some(stdin) = &mut self.stdin else { return false };
        while !self.queued.is_empty() {
            match stdin.write(&self.queued) {
                Ok(0) => return false,
                Ok(n) => {
                    self.queued.drain(..n);
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => return true,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(_) => return false,
            }
        }
        true
    }
}

/// The parts a helper builds, as it listed them.
#[derive(Debug)]
struct Listed {
    version: String,
    parts: HashMap<String, Vec<String>>,
}

impl Library for Listed {
    fn version(&self) -> String {
        self.version.clone()
    }
    fn params(&self, key: &str) -> Option<Vec<String>> {
        self.parts.get(key).cloned()
    }
}

/// `lib NAME` then `part KEY P,P,...` lines.
fn listed(text: &str) -> Option<Listed> {
    let mut version = None;
    let mut parts = HashMap::new();
    for line in text.lines() {
        match line.split_once(' ') {
            Some(("lib", v)) => version = Some(v.trim().to_owned()),
            Some(("part", rest)) => {
                let (key, params) = rest.split_once(' ').unwrap_or((rest, ""));
                let params = params.split(',').filter(|p| !p.is_empty()).map(str::to_owned).collect();
                parts.insert(key.to_owned(), params);
            }
            _ => {}
        }
    }
    Some(Listed { version: version?, parts })
}

pub struct Scenes {
    /// The helper program; none found.
    program: Option<std::ffi::OsString>,
    helpers: HashMap<String, Helper>,
    /// Listing the library, until it has.
    listing: Option<Child>,
    /// When to try again to flush a helper's pipe.
    retry: Option<Instant>,
    /// Helpers told to stop, until they have.
    ending: Vec<Child>,
    /// Readable when a helper has written.
    epoll: Option<Epoll>,
    next_token: u64,
    /// Why a space has no helper drawing it, once its helper failed or ended.
    why: HashMap<String, &'static str>,
    /// Each pane's placeholder, drawn: what it was drawn from, and the image.
    placeholders: HashMap<u32, (u64, Arc<Image>)>,
    /// Drawing them in termmd itself, on the scene thread.
    #[cfg(feature = "scenes")]
    inproc: Option<Inproc>,
}

/// The epoll token of the scene thread's wakes.
#[cfg(feature = "scenes")]
const WAKE: u64 = u64::MAX;

/// The scene thread, and what the loop keeps of it.
#[cfg(feature = "scenes")]
#[derive(Debug)]
struct Inproc {
    thread: crate::scene_thread::SceneThread,
    /// Readable when the thread has sent.
    woken: std::fs::File,
    /// Each space's pane.
    panes: HashMap<String, u32>,
    /// Each pane's last picture, under a key of its own.
    pictures: HashMap<u32, (u64, Arc<Image>)>,
    /// Each pane's size as last told to the thread.
    sizes: HashMap<u32, (u32, u32)>,
    /// The library has been given to the terminal.
    listed: bool,
    next_key: u64,
}

#[cfg(feature = "scenes")]
impl Inproc {
    /// The thread started, its wakes readable in `epoll`.
    fn start(epoll: &Epoll) -> io::Result<Inproc> {
        let (read, write) = sys::pipe()?;
        sys::set_nonblocking(read.as_fd())?;
        sys::set_nonblocking(write.as_fd())?;
        epoll.add(read.as_fd(), WAKE, true, false)?;
        let write = std::fs::File::from(write);
        let thread = crate::scene_thread::SceneThread::start(move || {
            let _ = (&write).write(&[1]);
        })?;
        Ok(Inproc {
            thread,
            woken: std::fs::File::from(read),
            panes: HashMap::new(),
            pictures: HashMap::new(),
            sizes: HashMap::new(),
            listed: false,
            next_key: 0,
        })
    }

    fn surface_space(&self, id: u32) -> Option<&str> {
        self.panes.iter().find(|(_, s)| **s == id).map(|(space, _)| space.as_str())
    }
}

/// A space's pane with no helper found.
const NO_HELPER: &str = "Not drawn: no helper (install view4d, or set [scenes] helper)";

impl std::fmt::Debug for Scenes {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.debug_struct("Scenes").field("program", &self.program).field("helpers", &self.helpers.len()).finish()
    }
}

impl Scenes {
    /// Finds the helper (`configured`, if not empty) and starts listing its
    /// library.
    pub fn new(configured: &str) -> Scenes {
        let configured = (!configured.is_empty()).then(|| std::ffi::OsString::from(expand_home(configured)));
        let named = configured.or_else(|| std::env::var_os("TERMMD_SCENE_HELPER"));
        let epoll = Epoll::new().map_err(|e| log::warn(&format!("scenes: {e}"))).ok();
        // Drawn here unless a helper is named.
        #[cfg(feature = "scenes")]
        let inproc = match (&named, &epoll) {
            (None, Some(e)) => Inproc::start(e).map_err(|e| log::warn(&format!("scenes: no scene thread: {e}"))).ok(),
            _ => None,
        };
        #[cfg(feature = "scenes")]
        let named = named.filter(|_| inproc.is_none());
        #[cfg(feature = "scenes")]
        let in_here = inproc.is_some();
        #[cfg(not(feature = "scenes"))]
        let in_here = false;
        let program = named.or_else(|| on_path("view4d")).filter(|_| !in_here);
        let listing = program.as_ref().and_then(|p| {
            Command::new(p)
                .arg("--scene-library")
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|e| log::warn(&format!("scenes: {}: {e}", p.to_string_lossy())))
                .ok()
        });
        Scenes {
            program,
            helpers: HashMap::new(),
            listing,
            retry: None,
            ending: vec![],
            epoll,
            next_token: 0,
            why: HashMap::new(),
            placeholders: HashMap::new(),
            #[cfg(feature = "scenes")]
            inproc,
        }
    }

    /// Whether termmd draws them itself.
    fn in_here(&self) -> bool {
        #[cfg(feature = "scenes")]
        return self.inproc.is_some();
        #[cfg(not(feature = "scenes"))]
        false
    }

    /// The input modes of a space's pane termmd draws: those view4d asks for.
    pub fn modes(&self, id: u32) -> Option<termmd_core::term::Modes> {
        #[cfg(feature = "scenes")]
        if self.inproc.as_ref().is_some_and(|i| i.surface_space(id).is_some()) {
            return Some(termmd_linux::surfaces::modes_from(&termmd_surface::InputModes::app()));
        }
        let _ = id;
        None
    }

    /// Input for a space's pane termmd draws; false if `id` isn't one.
    pub fn input(&mut self, id: u32, bytes: &[u8]) -> bool {
        #[cfg(feature = "scenes")]
        if let Some(i) = &self.inproc
            && let Some(space) = i.surface_space(id)
        {
            i.thread.send(crate::scene_thread::ToScene::Input(space.to_owned(), bytes.to_vec()));
            return true;
        }
        let _ = (id, bytes);
        false
    }

    /// Why nothing draws `space`.
    fn why(&self, space: &str) -> &'static str {
        if let Some(why) = self.why.get(space) {
            why
        } else if self.in_here() {
            "Not drawn yet"
        } else if self.program.is_none() {
            NO_HELPER
        } else if self.helpers.contains_key(space) {
            "Starting its helper"
        } else {
            "Not drawn"
        }
    }

    /// Give surface `id`'s image in a frame, which no helper has drawn, what
    /// termmd drew of it, or its placeholder, if it is a space's pane: a
    /// frame, the space's name, and `note` or why nothing draws it. False if
    /// it isn't a pane.
    pub fn placeholder(&mut self, term: &Terminal, id: u32, i: &mut FrameImage, note: Option<&str>) -> bool {
        let Some(space) = term.scene_of_surface(id) else { return false };
        #[cfg(feature = "scenes")]
        if let Some(inproc) = &mut self.inproc {
            let size = (i.width.max(1), i.height.max(1));
            if inproc.sizes.get(&id) != Some(&size) {
                inproc.sizes.insert(id, size);
                inproc.thread.send(crate::scene_thread::ToScene::Size(space.to_owned(), size.0, size.1));
            }
            if let Some((key, image)) = inproc.pictures.get(&id) {
                i.src = (0, 0, image.width, image.height);
                i.image = image.clone();
                i.key = *key;
                return true;
            }
        }
        let why = note.unwrap_or_else(|| self.why(space));
        let (w, h) = (i.width.max(1), i.height.max(1));
        let p = term.palette();
        let mut hasher = std::hash::DefaultHasher::new();
        (space, why, w, h, p.foreground, p.background).hash(&mut hasher);
        let drawn = hasher.finish() >> 2;
        let image = match self.placeholders.get(&id) {
            Some((d, image)) if *d == drawn => image.clone(),
            _ => {
                let image = Arc::new(term.scene_placeholder(space, why, w, h));
                self.placeholders.insert(id, (drawn, image.clone()));
                image
            }
        };
        i.image = image;
        i.src = (0, 0, w, h);
        (i.width, i.height) = (w, h);
        // Image keys count up from 1, surfaces' content has the top bit.
        i.key = drawn | 1 << 62;
        true
    }

    /// Readable when a helper has written a reply.
    pub fn fd(&self) -> Option<BorrowedFd<'_>> {
        self.epoll.as_ref().map(Epoll::fd)
    }

    /// The replies helpers (or the scene thread) wrote since the last call,
    /// for the program's input; whether a pane has a new picture; and the
    /// panes whose viewer gave the keyboard back (`q`, Escape).
    pub fn dispatch(&mut self) -> (Vec<u8>, bool, Vec<u32>) {
        let mut ready = vec![];
        if let Some(e) = &self.epoll {
            let _ = e.wait(&mut ready, Some(Duration::ZERO));
        }
        let mut out = vec![];
        #[cfg_attr(not(feature = "scenes"), allow(unused_mut))]
        let mut redraw = false;
        #[cfg_attr(not(feature = "scenes"), allow(unused_mut))]
        let mut left = vec![];
        #[cfg(feature = "scenes")]
        if let Some(i) = &mut self.inproc {
            let mut buf = [0u8; 256];
            while matches!((&i.woken).read(&mut buf), Ok(n) if n > 0) {}
            for m in i.thread.take() {
                match m {
                    crate::scene_thread::FromScene::Picture(space, image) => {
                        if let Some(&id) = i.panes.get(&space) {
                            i.next_key += 1;
                            // Image keys count up from 1; surfaces' content has the top bit.
                            i.pictures.insert(id, (i.next_key | 3 << 61, image));
                            redraw = true;
                        }
                    }
                    crate::scene_thread::FromScene::Leave(space) => left.extend(i.panes.get(&space)),
                    crate::scene_thread::FromScene::Reply(bytes) => {
                        for line in bytes.split(|&b| b == b'\n').filter(|l| passed_on(l)) {
                            out.extend_from_slice(line);
                        }
                    }
                }
            }
        }
        for (token, _) in ready {
            let Some(h) = self.helpers.values_mut().find(|h| h.token == token) else { continue };
            let Some(stdout) = &mut h.stdout else { continue };
            let mut buf = [0u8; 4096];
            loop {
                match stdout.read(&mut buf) {
                    // Gone: closing it takes it out of the epoll.
                    Ok(0) => {
                        h.stdout = None;
                        break;
                    }
                    Ok(n) => {
                        for &b in &buf[..n] {
                            if b == b'\n' {
                                if passed_on(&h.line) {
                                    out.extend_from_slice(&h.line);
                                }
                                h.line.clear();
                            } else if h.line.len() <= MAX_REPLY {
                                h.line.push(b);
                            }
                        }
                    }
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                    Err(_) => break,
                }
            }
        }
        (out, redraw, left)
    }

    /// When the loop must wake: to send a helper more.
    pub fn deadline(&self) -> Option<Instant> {
        self.retry
    }

    /// Housekeeping: the library once listed, pipes flushed, helpers that
    /// ended reaped.
    pub fn tick(&mut self, term: &mut Terminal) {
        #[cfg(feature = "scenes")]
        if let Some(i) = self.inproc.as_mut().filter(|i| !i.listed) {
            i.listed = true;
            match listed(&view4d_viewer::space::listing()) {
                Some(l) => term.scenes_mut().set_library(Some(Box::new(l))),
                None => log::warn("scenes: view4d listed no library"),
            }
        }
        // Read once it has ended (a listing is a few KB: it fits the pipe).
        if let Some(mut c) = self.listing.take_if(|c| !matches!(c.try_wait(), Ok(None))) {
            let _ = c.wait();
            let mut text = String::new();
            let _ = c.stdout.take().map(|mut o| o.read_to_string(&mut text));
            match listed(&text) {
                Some(l) => term.scenes_mut().set_library(Some(Box::new(l))),
                None => log::warn("scenes: the helper listed no library"),
            }
        }
        self.flush();
        let why = &mut self.why;
        self.helpers.retain(|space, h| {
            let running = matches!(h.child.try_wait(), Ok(None));
            if !running {
                why.insert(space.clone(), "Not drawn: its helper ended");
            }
            running
        });
        self.ending.retain_mut(|c| matches!(c.try_wait(), Ok(None)));
    }

    fn flush(&mut self) {
        let mut stuck = vec![];
        for (space, h) in &mut self.helpers {
            if !h.flush() || h.queued.len() > MAX_QUEUED {
                stuck.push(space.clone());
            }
        }
        for space in stuck {
            self.stop(&space);
        }
        self.retry = self.helpers.values().any(|h| !h.queued.is_empty()).then(|| Instant::now() + RETRY);
    }

    /// A scene event from the terminal.
    pub fn event(&mut self, e: SceneEvent, term: &mut Terminal, embedded: Option<&mut Embedded>, r: &mut Renderer) {
        #[cfg(feature = "scenes")]
        let Some(e) = self.event_here(e) else { return };
        self.event_helper(e, term, embedded, r);
    }

    /// A scene event, for the scene thread if termmd draws them itself;
    /// given back if not.
    #[cfg(feature = "scenes")]
    fn event_here(&mut self, e: SceneEvent) -> Option<SceneEvent> {
        {
            let Some(i) = &mut self.inproc else { return Some(e) };
            use crate::scene_thread::ToScene;
            let close = |i: &mut Inproc, space: &str| {
                if let Some(id) = i.panes.remove(space) {
                    i.pictures.remove(&id);
                    i.sizes.remove(&id);
                }
                i.thread.send(ToScene::Close(space.to_owned()));
            };
            match e {
                SceneEvent::Opened { space, surface, new } => {
                    if new || !i.panes.contains_key(&space) {
                        close(i, &space);
                        i.panes.insert(space.clone(), surface);
                        i.thread.send(ToScene::Open(space));
                    }
                }
                SceneEvent::Request { space, body } => i.thread.send(ToScene::Request(space, body)),
                SceneEvent::Closed { space, surface } => {
                    close(i, &space);
                    self.placeholders.remove(&surface);
                }
                SceneEvent::Reset { .. } => {
                    let spaces: Vec<String> = i.panes.keys().cloned().collect();
                    spaces.iter().for_each(|s| close(i, s));
                    self.placeholders.clear();
                }
            }
            None
        }
    }

    /// A scene event, for the helpers.
    fn event_helper(&mut self, e: SceneEvent, term: &mut Terminal, embedded: Option<&mut Embedded>, r: &mut Renderer) {
        match e {
            SceneEvent::Opened { space, surface, new } => {
                if new || !self.helpers.contains_key(&space) {
                    self.stop(&space);
                    self.why.remove(&space);
                    if let Some(embedded) = embedded {
                        self.start(&space, surface, embedded);
                    }
                }
            }
            SceneEvent::Request { space, body } => {
                if let Some(h) = self.helpers.get_mut(&space) {
                    h.queued.extend_from_slice(body.as_bytes());
                    h.queued.push(b'\n');
                }
                self.flush();
            }
            SceneEvent::Closed { space, surface } => {
                self.stop(&space);
                self.why.remove(&space);
                self.placeholders.remove(&surface);
                if let Some(embedded) = embedded {
                    embedded.withdraw(surface, term, r);
                }
            }
            SceneEvent::Reset { surfaces } => {
                let spaces: Vec<String> = self.helpers.keys().cloned().collect();
                spaces.iter().for_each(|s| self.stop(s));
                self.why.clear();
                self.placeholders.clear();
                if let Some(embedded) = embedded {
                    surfaces.into_iter().for_each(|s| embedded.withdraw(s, term, r));
                }
            }
        }
    }

    /// Starts `space`'s helper, offering it `surface`.
    fn start(&mut self, space: &str, surface: u32, embedded: &mut Embedded) {
        let Some(program) = &self.program else { return };
        let token = match new_token() {
            Ok(t) => t,
            Err(e) => {
                self.why.insert(space.to_owned(), "Not drawn: its helper couldn't start");
                return log::warn(&format!("scenes: no token: {e}"));
            }
        };
        embedded.offer(surface, token.clone());
        let spawned = Command::new(program)
            .args(["--scene-helper", "--surface", &surface.to_string(), "--token", &token])
            .env(termmd_linux::surfaces::ENV, embedded.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn();
        let mut child = match spawned {
            Ok(c) => c,
            Err(e) => {
                log::warn(&format!("scenes: {}: {e}", program.to_string_lossy()));
                self.why.insert(space.to_owned(), "Not drawn: its helper couldn't start");
                return;
            }
        };
        let stdin = child.stdin.take();
        let mut stdout = child.stdout.take();
        let token = self.next_token;
        self.next_token += 1;
        let set_up = |stdin: &Option<ChildStdin>, stdout: &Option<ChildStdout>| -> io::Result<()> {
            if let Some(s) = stdin {
                sys::set_nonblocking(s.as_fd())?;
            }
            if let (Some(s), Some(e)) = (stdout, &self.epoll) {
                sys::set_nonblocking(s.as_fd())?;
                e.add(s.as_fd(), token, true, false)?;
            }
            Ok(())
        };
        if let Err(e) = set_up(&stdin, &stdout) {
            log::warn(&format!("scenes: {e}"));
            stdout = None;
        }
        self.helpers.insert(space.to_owned(), Helper { child, stdin, queued: vec![], stdout, token, line: vec![] });
    }

    /// Stops `space`'s helper: its stdin closed, it ends.
    fn stop(&mut self, space: &str) {
        if let Some(mut h) = self.helpers.remove(space) {
            h.stdin = None;
            // Reaped now if it went at once; else by a later tick.
            if matches!(h.child.try_wait(), Ok(None)) {
                self.ending.push(h.child);
            }
        }
    }
}

impl Drop for Scenes {
    fn drop(&mut self) {
        for c in self.helpers.values_mut().map(|h| &mut h.child).chain(&mut self.ending) {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

/// `~/...` from the home directory.
fn expand_home(path: &str) -> String {
    match (path.strip_prefix("~/"), std::env::var("HOME")) {
        (Some(rest), Ok(home)) => format!("{home}/{rest}"),
        _ => path.to_owned(),
    }
}

/// `name` found on the `PATH`.
fn on_path(name: &str) -> Option<std::ffi::OsString> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).map(|d| d.join(name)).find(|p| p.is_file()).map(|p| p.into_os_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Drawn in termmd itself: the terminal's requests in, a picture in the
    /// pane out, and the pane's input taken.
    #[cfg(feature = "scenes")]
    #[test]
    fn a_space_is_drawn_here() {
        let mut term = Terminal::new(40, 10, 0, termmd_core::term::Palette::default());
        let mut scenes = Scenes::new("");
        assert!(scenes.in_here() && scenes.program.is_none());
        scenes.tick(&mut term);
        term.feed(b"\x1b]7701;3d;open;space=demo;w=20;h=4\x1b\\");
        term.feed(b"\x1b]7701;3d;put;space=demo;id=b;def=box;length=60;width=40;height=20;tag=p\x1b\\");
        // view4d's parts listed: its box taken.
        assert_eq!(term.take_responses(), b"\x1b]7701;3d;ok;tag=p\x1b\\");
        for e in term.take_events() {
            if let termmd_core::term::Event::Scene(e) = e {
                assert!(scenes.event_here(e).is_none());
            }
        }
        let g = term.graphics();
        let surface = g.placements().iter().find_map(|p| g.surface(p.key)).expect("the pane's surface");
        let image = |w, h| FrameImage {
            key: 0,
            image: Arc::new(Image { width: 1, height: 1, rgba: vec![] }),
            src: (0, 0, 1, 1),
            x: 0,
            y: 0,
            width: w,
            height: h,
            layer: termmd_core::render::ImageLayer::AboveText,
            surface: Some(surface),
            texture: None,
            alpha: 255,
        };
        // The first frame: a placeholder, and the pane's size to the thread.
        let mut i = image(160, 64);
        assert!(scenes.placeholder(&term, surface, &mut i, None));
        let placeholder = i.key;
        let until = Instant::now() + Duration::from_secs(20);
        while !scenes.dispatch().1 {
            assert!(Instant::now() < until, "no picture");
            std::thread::sleep(Duration::from_millis(5));
        }
        let mut i = image(160, 64);
        assert!(scenes.placeholder(&term, surface, &mut i, None));
        assert_ne!(i.key, placeholder);
        assert_eq!((i.image.width, i.image.height, i.src), (160, 64, (0, 0, 160, 64)));
        assert!(scenes.modes(surface).is_some_and(|m| m.mouse != termmd_core::term::MouseTracking::Off));
        assert!(scenes.input(surface, b"f") && !scenes.input(surface + 1, b"f"));
        // `q` in the pane gives the keyboard back; the space stays.
        assert!(scenes.input(surface, b"q"));
        let until = Instant::now() + Duration::from_secs(5);
        loop {
            let (_, _, left) = scenes.dispatch();
            if left == [surface] {
                break;
            }
            assert!(left.is_empty() && Instant::now() < until, "{left:?}");
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(scenes.modes(surface).is_some(), "still a pane");
    }

    #[test]
    fn a_pane_nothing_draws_shows_why() {
        let mut term = Terminal::new(40, 10, 0, termmd_core::term::Palette::default());
        term.feed(b"\x1b]7701;3d;open;space=demo;w=20;h=4\x1b\\");
        let g = term.graphics();
        let surface = g.placements().iter().find_map(|p| g.surface(p.key)).expect("the pane's surface");
        let mut scenes = Scenes::new("/no/such/helper");
        scenes.program = None;
        let image = || FrameImage {
            key: 0,
            image: Arc::new(Image { width: 1, height: 1, rgba: vec![] }),
            src: (0, 0, 1, 1),
            x: 0,
            y: 0,
            width: 160,
            height: 64,
            layer: termmd_core::render::ImageLayer::AboveText,
            surface: Some(surface),
            texture: None,
            alpha: 255,
        };
        let mut i = image();
        assert!(scenes.placeholder(&term, surface, &mut i, None));
        assert_eq!((i.image.width, i.image.height, i.src), (160, 64, (0, 0, 160, 64)));
        // A frame and words, not only the background.
        let bg = term.palette().background;
        let ink = i.image.rgba.chunks(4).filter(|p| p[3] > 0 && (p[0], p[1], p[2]) != (bg.r, bg.g, bg.b)).count();
        assert!(ink > 100, "{ink}");
        // The same again: the same image, not drawn again.
        let mut again = image();
        assert!(scenes.placeholder(&term, surface, &mut again, None));
        assert!(Arc::ptr_eq(&i.image, &again.image) && i.key == again.key);
        // Another reason, another picture.
        let mut other = image();
        assert!(scenes.placeholder(&term, surface, &mut other, Some("Not drawn: other")));
        assert_ne!(other.key, i.key);
        // Not a scene's pane: left alone.
        assert!(!scenes.placeholder(&term, surface + 1, &mut image(), None));
        assert_eq!(scenes.why("demo"), NO_HELPER);
    }

    #[test]
    fn only_replies_pass() {
        assert!(passed_on(b"\x1b]7701;3d;pick;space=s;id=b;at=5,5,30;button=1\x1b\\"));
        assert!(passed_on(b"\x1b]7701;3d;camera;space=s;eye=1,-1.5,1;look=0,0,0;up=0,0,1;fov=40\x1b\\"));
        // Nothing else a helper writes reaches the program.
        for bad in [
            &b"pick;space=s;id=b"[..],
            b"\x1b]7701;3d;ok;tag=a\x1b\\",
            b"\x1b]7701;3d;pick;id=a b\x1b\\",
            b"\x1b]7701;3d;pick;id=a\rrm -rf\x1b\\",
            b"\x1b]7701;3d;pick;id=a\x1b\\\x1b]52;c;eA==\x1b\\",
            b"\x1b]7701;3d;pick\x1b\\",
        ] {
            assert!(!passed_on(bad), "{}", String::from_utf8_lossy(bad));
        }
    }

    #[test]
    fn a_listed_library() {
        let l = listed("lib primlib-0.1\npart box length,width,height\npart sphere r\npart bare\n").unwrap();
        assert_eq!(l.version(), "primlib-0.1");
        assert_eq!(l.params("box").unwrap(), ["length", "width", "height"]);
        assert_eq!(l.params("bare").unwrap(), Vec::<String>::new());
        assert!(l.params("nope").is_none());
        assert!(listed("part box length\n").is_none());
    }
}
