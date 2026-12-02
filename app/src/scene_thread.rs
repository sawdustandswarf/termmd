//! 3D scenes drawn in termmd itself (docs/PLAN.md 16.7; docs/SERVER_APPS.md
//! D9–D11): one thread, the scene thread, holds every space as a view4d
//! viewer, applies its requests, and draws a space's pane when it changed or
//! moves, at most once a frame's time. What it draws comes back to the event
//! loop as pictures, and the program's replies (picks, the camera) as bytes,
//! each with a wake of the loop; the loop never waits for it.
//!
//! The thread draws on the GPU if one opens (a Vulkan device of its own per
//! space, as the helper had), otherwise on the CPU, and the picture is read
//! back either way, so the window shows it as an image.

use std::collections::HashMap;
use std::io::Write;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use termmd_core::image::Image;
use termmd_surface::Decoder;
use view4d_scene::{Frame, View};
use view4d_viewer::render::Drawer;
use view4d_viewer::space::SpaceScene;
use view4d_viewer::viewer::{Step, Viewer};

/// The least time between two pictures of a space.
const FRAME: Duration = Duration::from_millis(16);

/// The drawing time all spaces together may take each `FRAME`
/// (docs/SCENE.md's limits): over it, spaces that keep moving wait longer
/// between pictures, those slowest to draw the longest.
const BUDGET: Duration = Duration::from_millis(4);

/// What the loop sends the scene thread, by space.
#[derive(Debug)]
pub enum ToScene {
    /// A space opened: a viewer for it.
    Open(String),
    /// One of its requests, as termmd carried it out.
    Request(String, String),
    /// The size its pane is shown at, in pixels.
    Size(String, u32, u32),
    /// Input for it, encoded as for a program (keys, the mouse).
    Input(String, Vec<u8>),
    /// It closed.
    Close(String),
}

/// What the scene thread sends back.
#[derive(Debug)]
pub enum FromScene {
    /// A space's picture, straight RGBA.
    Picture(String, Arc<Image>),
    /// Replies for the program, whole lines.
    Reply(Vec<u8>),
    /// `q` or Escape in a space's pane: the keyboard goes back to the
    /// shell. The space stays, its program's to close.
    Leave(String),
}

/// The scene thread, and the channels to it and from it.
#[derive(Debug)]
pub struct SceneThread {
    tx: Option<Sender<ToScene>>,
    rx: Receiver<FromScene>,
    handle: Option<JoinHandle<()>>,
}

impl SceneThread {
    /// Starts the thread; `wake` wakes the loop whenever it has sent.
    pub fn start(wake: impl Fn() + Send + 'static) -> std::io::Result<SceneThread> {
        let (tx, from_loop) = channel();
        let (to_loop, rx) = channel();
        let handle = std::thread::Builder::new().name("scenes".into()).spawn(move || run(from_loop, to_loop, wake))?;
        Ok(SceneThread { tx: Some(tx), rx, handle: Some(handle) })
    }

    pub fn send(&self, m: ToScene) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(m);
        }
    }

    /// What it has sent since the last call.
    pub fn take(&self) -> Vec<FromScene> {
        self.rx.try_iter().collect()
    }
}

impl Drop for SceneThread {
    /// Its channel closed, it ends; waited for, so no device outlives it.
    fn drop(&mut self) {
        self.tx = None;
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

/// A space on the scene thread.
struct Pane {
    lines: Sender<String>,
    viewer: Viewer,
    size: (u32, u32),
    frame: Frame,
    decoder: Decoder,
    /// Changed since the last picture.
    dirty: bool,
    /// When the last picture was drawn.
    drawn: Option<Instant>,
    /// The least time until the next: `FRAME`, or longer over the budget.
    gap: Duration,
}

/// Replies a viewer writes: sent to the loop at each flush.
struct Replies<W: Fn() + Send> {
    tx: Sender<FromScene>,
    wake: Arc<W>,
    buf: Vec<u8>,
}

impl<W: Fn() + Send> Write for Replies<W> {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.buf.extend_from_slice(b);
        Ok(b.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        if !self.buf.is_empty() {
            let _ = self.tx.send(FromScene::Reply(std::mem::take(&mut self.buf)));
            (self.wake)();
        }
        Ok(())
    }
}

fn run(rx: Receiver<ToScene>, tx: Sender<FromScene>, wake: impl Fn() + Send + 'static) {
    let wake = Arc::new(wake);
    let mut panes: HashMap<String, Pane> = HashMap::new();
    loop {
        // Asleep until a message, or the next picture something moving needs.
        let now = Instant::now();
        let due = panes
            .values()
            .filter(|p| (p.dirty || p.viewer.animates()) && p.size != (0, 0))
            .map(|p| p.drawn.map_or(now, |d| d + p.gap))
            .min();
        let first = match due {
            Some(at) => rx.recv_timeout(at.saturating_duration_since(now)),
            None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        let mut messages = Vec::new();
        match first {
            Ok(m) => messages.push(m),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        messages.extend(rx.try_iter());
        for m in messages {
            match m {
                ToScene::Open(space) => {
                    panes.entry(space).or_insert_with(|| open(&tx, &wake));
                }
                ToScene::Request(space, body) => {
                    if let Some(p) = panes.get_mut(&space) {
                        let _ = p.lines.send(body);
                        p.dirty |= p.viewer.poll();
                    }
                }
                ToScene::Size(space, w, h) => {
                    if let Some(p) = panes.get_mut(&space).filter(|p| p.size != (w, h) && w > 0 && h > 0) {
                        p.size = (w, h);
                        p.frame = Frame::new(w, h);
                        p.dirty = true;
                    }
                }
                ToScene::Input(space, bytes) => {
                    if let Some(p) = panes.get_mut(&space) {
                        for input in p.decoder.feed(&bytes) {
                            match p.viewer.input(&input, p.size) {
                                Step::Redraw => p.dirty = true,
                                Step::Quit => {
                                    let _ = tx.send(FromScene::Leave(space.clone()));
                                    wake();
                                }
                                Step::Same => {}
                            }
                        }
                    }
                }
                ToScene::Close(space) => {
                    panes.remove(&space);
                }
            }
        }
        let now = Instant::now();
        let moving = panes.values().filter(|p| p.viewer.animates()).count().max(1) as u32;
        for (space, p) in &mut panes {
            let moving_now = p.viewer.animates();
            let due = p.drawn.is_none_or(|d| now >= d + p.gap);
            if !(p.dirty || moving_now) || p.size == (0, 0) || !due {
                continue;
            }
            p.viewer.tick();
            let started = Instant::now();
            if let Err(e) = p.viewer.draw(&mut p.frame) {
                crate::log::warn(&format!("scene {space}: {e}"));
            }
            p.gap = gap(started.elapsed(), moving);
            p.dirty = false;
            p.drawn = Some(now);
            let _ = tx.send(FromScene::Picture(space.clone(), Arc::new(rgba(&p.frame))));
            wake();
        }
    }
}

/// A viewer for a new space: on the GPU if one opens.
fn open<W: Fn() + Send + 'static>(tx: &Sender<FromScene>, wake: &Arc<W>) -> Pane {
    let gpu = match Drawer::gpu_or_cpu() {
        (d @ Drawer::Gpu(_), _) => Some(d),
        (_, why) => {
            if let Some(why) = why {
                crate::log::warn(&format!("scenes: {why}"));
            }
            None
        }
    };
    let booleans = gpu.as_ref().is_some_and(Drawer::takes_csg);
    let (lines, from) = channel();
    let out = Replies { tx: tx.clone(), wake: wake.clone(), buf: Vec::new() };
    let scene = SpaceScene::new(from, booleans, Box::new(out));
    let mut viewer = Viewer::new(Box::new(scene), View::Isometric);
    if let Some(d) = gpu {
        viewer.use_drawer(d);
    }
    Pane {
        lines,
        viewer,
        size: (0, 0),
        frame: Frame::new(1, 1),
        decoder: Decoder::new(),
        dirty: true,
        drawn: None,
        gap: FRAME,
    }
}

/// The time to wait after a picture that took `took` to draw, with
/// `moving` spaces sharing the budget.
fn gap(took: Duration, moving: u32) -> Duration {
    FRAME.max(took * moving * FRAME.as_millis() as u32 / BUDGET.as_millis() as u32)
}

/// A frame's BGRA as straight RGBA.
fn rgba(f: &Frame) -> Image {
    let mut rgba = f.pixels.clone();
    for p in rgba.as_chunks_mut::<4>().0 {
        p.swap(0, 2);
    }
    Image { width: f.width, height: f.height, rgba }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Pictures from the thread, waited for.
    fn pictures(t: &SceneThread, n: usize) -> Vec<(String, Arc<Image>)> {
        let until = Instant::now() + Duration::from_secs(20);
        let mut out = Vec::new();
        while out.len() < n && Instant::now() < until {
            for m in t.take() {
                if let FromScene::Picture(s, i) = m {
                    out.push((s, i));
                }
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        out
    }

    #[test]
    fn over_the_budget_pictures_come_less_often() {
        assert_eq!(gap(Duration::from_millis(1), 1), FRAME);
        assert_eq!(gap(Duration::from_millis(8), 1), FRAME * 2);
        assert_eq!(gap(Duration::from_millis(4), 3), FRAME * 3);
    }

    #[test]
    fn a_space_is_drawn_at_its_size() {
        let woken = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let w = woken.clone();
        let t = SceneThread::start(move || _ = w.fetch_add(1, std::sync::atomic::Ordering::Relaxed)).unwrap();
        t.send(ToScene::Open("demo".into()));
        t.send(ToScene::Request("demo".into(), "open;space=demo;w=10;h=4".into()));
        t.send(ToScene::Request("demo".into(), "put;space=demo;id=b;def=box;length=60;width=40;height=20".into()));
        // Nothing until its size is known.
        std::thread::sleep(Duration::from_millis(50));
        assert!(t.take().is_empty());
        t.send(ToScene::Size("demo".into(), 120, 80));
        let got = pictures(&t, 1);
        assert_eq!(got.len(), 1, "a picture");
        let (space, image) = &got[0];
        assert_eq!((space.as_str(), image.width, image.height), ("demo", 120, 80));
        assert!(woken.load(std::sync::atomic::Ordering::Relaxed) > 0);
        // The box is in it: pixels unlike the corner's background.
        let px = |x: u32, y: u32| &image.rgba[((y * 120 + x) * 4) as usize..][..3];
        let differ = (0..80).flat_map(|y| (0..120).map(move |x| (x, y))).filter(|&(x, y)| px(x, y) != px(0, 0)).count();
        assert!(differ > 500, "{differ}");
        // Nothing more while nothing changes; a change draws again.
        std::thread::sleep(Duration::from_millis(80));
        assert!(t.take().is_empty());
        t.send(ToScene::Request("demo".into(), "move;space=demo;id=b;at=10,0,0".into()));
        assert_eq!(pictures(&t, 1).len(), 1);
        t.send(ToScene::Close("demo".into()));
    }
}
