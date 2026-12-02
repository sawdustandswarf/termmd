# termmd — Server apps

**Proposed.** How termmd works with programs that draw in it, whether they run on
this machine or on a remote server: a CSG CAD server, the 3D and 2D demos, forms,
animation. Started 2026-11-22 as a collection of what is wanted (statements,
**S**) and what has to be decided (questions, **Q**). Some questions are now
answered by decisions (**D**). Conflicts between statements are left in for now.
It continues [TASKS.md](TASKS.md) T2, the 3D content protocol. The protocol itself is
drafted in [SCENE.md](SCENE.md) (2026-11-25), in the style of
[SURFACE.md](SURFACE.md); its part definitions wait on primlib's `.prim` format.

Related documents: [FORMS.md](FORMS.md) (the Forms Library), and
[HTML.md](HTML.md) (HTML).

## Decisions

- **D1** (2026-11-23) What a remote program sends is a **description**, not pixels:
  parts, values, placements, controls and timelines. Pixels across a network are
  about 1.9 MB a frame at 800 × 600 (115 MB/s at 60 frames a second); a value
  changed is about 100 bytes.
- **D2** (2026-11-23) **termmd is the target:** it draws the description itself,
  with view4d's renderer and primlib (S10). It gets there in steps (below), the
  first of them a local helper.
- **D3** (2026-11-23) **In-band, as an extended terminal.** Requests travel in the
  program's own output, as escape sequences, the way terminals have always been
  extended (colours, mouse reports, kitty graphics, OSC 8 links, termmd's own
  `OSC 7701 ; md`). So it works the same locally and over ssh, with nothing to set
  up. Replies and events come back as input, the way a terminal answers a cursor
  position query or reports a click. Large content goes in chunks, as kitty
  graphics sends it (`m=1`). In-band output can come from anything (`cat`, ssh), so
  the description stays restricted: shapes, values and placements, never code or
  shaders; termmd limits each space's memory and GPU time. The
  [surface socket](SURFACE.md) stays, for local apps that render themselves (S7).
- **D4** (2026-11-23) **One escape sequence per request**, named objects in named
  spaces:

  ```
  ESC ] 7701 ; 3d ; put ; space=cad1 ; id=Box1 ; def=hinge ; at=10,0,5 ; normal=0,0.707,0.707 ; spin=0 ; length=60 ESC \
  ESC ] 7701 ; 3d ; move ; space=cad1 ; id=Box1 ; at=20,0,5 ESC \
  ESC ] 7701 ; 3d ; set ; space=cad1 ; id=Box1 ; length=80 ESC \
  ESC ] 7701 ; 3d ; remove ; space=cad1 ; id=Box1 ESC \
  ```

  Requests: `put`, `move`, `set`, `remove`, `clear`, `camera`, and timelines (D6).
  Replies on input, `ESC ] 7701 ; reply ; ...`: OK, an error, a click. Forms (S8)
  and 2D (S12) follow the same pattern with their own word in place of `3d`. The
  example's placement (`at`, `normal`, `spin`) is a first guess (Q3).
- **D5** (2026-11-23) **The part library is built into termmd** (primlib's
  primitives). A part termmd doesn't know is made as a recipe or an assembly of the
  ones it does: a server can send a recipe, since it names only built-in
  primitives. (Sending definitions once and caching them by a fingerprint was
  considered and left for later.)
- **D6** (2026-11-23) **termmd keeps the clock.** Timelines are sent once and played
  by termmd, so an animation costs no traffic while it plays, and stays smooth over
  a slow connection.
- **D7** (2026-11-23) **The CSG minimum is OpenSCAD's cheat sheet** (S6), without
  its harder parts for now: `hull`, `minkowski`, `offset` and twisted or scaled
  extrusion.
- **D8** (2026-11-25) **[SCENE.md](SCENE.md)'s draft is the approach for now:**
  placement as `at` with `turns` or `normal`/`spin`, requests silent unless tagged,
  the camera the viewer's, and its limits. It stays version 0 until definitions
  (waiting on `.prim`) are settled.
- D9–D11 are **under review** (2026-11-25): the scene thread is built, but whether it
  or the helper should draw scenes is unresolved; see [SCENE_DRAWING.md](SCENE_DRAWING.md).
- **D9** (2026-11-25) **The one-thread rule bends for scenes** (L7, Q49): the
  event loop stays one thread and never waits; one more thread, the scene thread,
  builds and draws every space, and sends pictures and replies back on a channel,
  waking the loop through a pipe in its `epoll`, as images loading do. view4d's own
  background building runs from there.
- **D10** (2026-11-25) **Scenes are termmd's own GPU work** (Q50): termmd turns a
  scene's description into drawing itself, so it isn't an app's code on termmd's
  GPU; it keeps within SCENE.md's budget, 4 ms a frame for all spaces together.
  SURFACE.md says so.
- **D11** (2026-11-25) **view4d and primlib are path dependencies** (L8) of termmd's
  app, behind its `scenes` feature, on by default; built without it, a helper
  program draws the scenes, as in step 3.

## Build steps (for D2)

1. This record, then [SCENE.md](SCENE.md), the protocol: drafted 2026-11-25
   apart from part definitions, which wait on primlib's `.prim` format.
2. view4d split into library crates (its scene, renderer and model reading) and the
   app on top of them (L6). Done 2026-11-25: `view4d-viewer` (PLAN.md 16.4).
3. **First working version:** termmd reads the `3d` sequences and passes them to a
   local view4d helper, which draws through the surface socket. It proves the
   protocol without changing termmd's core, and keeps slow geometry work off
   termmd's thread.
4. **The target:** the drawing moves into termmd itself, deciding the one-thread
   rule (L7) and work on termmd's GPU queue (Q50). Built 2026-11-25 (D9–D11):
   termmd's scene thread (PLAN.md 16.7). Whether it stays the default is unresolved
   ([SCENE_DRAWING.md](SCENE_DRAWING.md)).
5. Then the Forms Library, view2dplus (from specan's vector renderer) and HTML, each
   on the same pattern.

**Compile time** (clean release builds, 2026-11-23): termmd 44 s; primlib's
library 13 s; view4d's scene and model libraries, primlib included, 14 s; view4d's
whole app 19 s more. termmd with 3D built in: roughly 15–30 s more on a clean
build. Afterwards only what changed is rebuilt (about 24 s after a change in
primlib). 3D as an optional feature keeps a build without it as it is.

**Run time:** most drawing needs no building: booleans are resolved per pixel, and
a value change costs about 0.1 s (the hybrid case). What needs real meshes can take
seconds (the hybrid case's 3.5 s), so it must run off termmd's main loop.

## Statements: what is wanted

- **S1** A CSG CAD server app.
- **S2** It has its own library of my special parts, and the common solids too.
- **S3** Light on traffic: a low data rate between the server and the client.
- **S4** Every demo built so far is a server app that the terminal connects to:
  view4d's model viewer, the orrery, the primitives tour and the animated
  assemblies.
- **S5** The server app can render everything discussed so far: primitives,
  recipes and assemblies, booleans resolved per pixel, joints and animation,
  selecting parts, edges, the wireframe and text.
- **S6** As an absolute minimum, the CSG app supports the functions on OpenSCAD's
  cheat sheet (D7).
- **S7** The local operator can still run an app in the local session with no
  server, as the audio spectrum analyser (specan) does today.
- **S8** A Forms Library, for GUI-like controls, with its own document
  ([FORMS.md](FORMS.md)).
- **S9** A small part of HTML beside the Markdown support, covering only what
  termmd's Markdown already renders ([HTML.md](HTML.md)).
- **S10** view4d and primlib are libraries for termmd.
- **S11** specan stays supported. It will be developed heavily in the coming
  months.
- **S12** A 2D graphics interface as well: view2dplus.
- **S13** Time, the fourth dimension: things can be animated.
- **S14** Spawned spaces that look after themselves: live surfaces tied to a line
  or a region of the screen (DESIGN.md, items 6 and 7).
- **S15** A local target that is a direct Wayland app: its own window, without
  termmd.

## How it works today

- **The surface socket** ([SURFACE.md](SURFACE.md)): termmd is the server. An app
  connects to a Unix socket, renders into GPU buffers (dma-bufs), hands them over as
  file descriptors, and gets keys and the mouse back. termmd only composites.
- **Local only:** the socket is checked against the window's user (`SO_PEERCRED`),
  and GPU buffers can't cross a network.
- **What reaches termmd is pixels.** The app does all the drawing.
- **view4d takes no requests.** It draws a file and follows it. Values come only
  from its command line (`--set`, `--animate`).
- **Placement in `.prim`** is moves and turns about x, y or z. Nothing takes a
  position and a normal.
- **In-band content works over ssh:** Markdown (`OSC 7701 ; md`) and kitty graphics
  images. In-band 3D is still open (T2).
- **Animation:** `view4d --animate NAME=A:B` sweeps one value back and forth every
  4 s; the orrery computes its scene from a clock it can speed up, pause and step;
  the tour sweeps a size while the eye goes round; an assembly's joints turn by a
  value (the hinged lid). `.prim`'s `motion` field is empty, held for time tracks
  (view4d M6). Moving and turning redraw at once on the GPU; a value that changes a
  part's shape remakes its tree (about 0.1 s for the hybrid case).
- **specan** renders on the CPU with its own 2D vector library (`specan-vector`:
  paths, fills, gradients, text from termmd-font) and shows it through the surface
  socket.
- **termmd's Wayland client** (window, keyboard, pointer, clipboard, GPU buffers,
  XKB) is in `termmd-linux`, which nothing else uses.

## Limitations

- **L1** A remote app can't show a surface: the socket and its buffers are local
  only.
- **L2** Pixels are the only thing an app sends; across a network they are the
  opposite of S3.
- **L3** No request channel to a running viewer: everything goes through a file or
  the command line.
- **L4** S3 and S5 pull against each other: if the server renders, the traffic is
  pixels; if the client renders, it needs the library and the renderer. (D1, D2 and
  S10 answer it.)
- **L5** The `.prim` operations lack, against OpenSCAD's cheat sheet: `polyhedron`;
  2D `circle`, `square` and `polygon` with 2D booleans; `import`, `surface`,
  `projection`; `scale`, `resize`, `multmatrix`; `mirror` and `color` outside
  recipes; `linear_extrude` with twist or scale; `offset`, `hull`, `minkowski`;
  `$fn`; the `# % ! *` modifiers; user modules and functions; `assert` and `echo`.
  `hull`, `minkowski` and `offset` make new geometry, so the GPU can't resolve them
  per pixel: they need meshes (left out for now, D7).
- **L6** The dependencies run the other way: view4d and specan depend on termmd's
  crates, and view4d on primlib. For termmd to use view4d, view4d has to split into
  library crates and an app.
- **L7** termmd's rules say one thread and one event loop; view4d builds in the
  background and in parallel. (D9: the rule bends for the scene thread.)
- **L8** primlib isn't published, so termmd could only depend on it by a local path.
  (D11: it does, behind a feature.)
- **L9** termmd's Wayland client isn't shareable: for S15 it moves into a crate of
  its own, as `termmd-vulkan` did.

## Questions

Answered ones say by which decision. [SCENE.md](SCENE.md) (D8) answers Q3, Q5, Q8, Q18, Q20, Q21, Q23, Q24, Q48, Q62, Q63, Q65 and Q79.

### What is sent

- **Q1** What does a request look like? How does a remote app say "draw a box `Box1`
  at (x, y, z) with normal (a, b, c)"? *(D3, D4.)*
- **Q2** What does a request name: a primitive by its key, a `.prim` file, or the
  `.prim` text? *(D5: a built-in primitive by key, or a recipe sent in full.)*
- **Q3** Is placement a position, a normal and a spin about it, or a full rotation
  (a 3×3 matrix, roll, pitch and yaw)? A normal alone doesn't fix the turn about
  itself.
- **Q4** Which requests are there? *(D4.)*
- **Q5** What comes back: OK or an error per request, what was clicked, the camera?
  *(D4, in part.)*
- **Q6** Does a CAD session edit a document step by step, or send it whole each
  time?

### Who renders

- **Q7** Where are the booleans resolved: by the client from trees and values, from
  meshes the server sends, or as pixels? *(D1, D2: by termmd.)*
- **Q8** Does the client turn the camera by itself, or does each move go to the
  server?
- **Q9** Who draws the overlay and status text, the edges and the wireframe? Edges
  and the wireframe come from meshes today.
- **Q10** On a client with no usable GPU: draw on its CPU, or ask for pixels?
- **Q11** Animation: does the server send values over time, or does the client play
  tracks? *(D6: the client plays them.)*

### The library

- **Q12** Where does the library live? *(D5: built into termmd.)*
- **Q13** How is a part identified across machines? *(D5: its key; fingerprints
  later.)*
- **Q14** May my special parts' definitions leave the server?
- **Q15** Where do fonts come from? Text needs its font file where it is built.

### The connection

- **Q16** Who connects to whom? *(D3: in-band, so nothing connects; the program
  writes to its terminal.)*
- **Q17** What carries it? *(D3: the terminal's own byte stream, so ssh carries it.)*
- **Q18** What is "low data rate" in numbers: bytes per request, a steady rate, the
  time from a value change to the new picture?
- **Q19** Can one server app have several viewers, and one terminal show several
  server apps?
- **Q20** When the connection drops, does the last picture stay, does it reconnect,
  does the server keep its state?
- **Q21** What may untrusted in-band content do, what limits its GPU memory and
  time, and does it ask permission? *(D3, in part.)*

### The demos as server apps

- **Q22** Is view4d the client-side renderer every server app talks to, or is each
  demo a server beside one generic 3D client? *(D2: view4d's libraries draw in
  termmd.)*
- **Q23** The orrery and the tour compute their scenes from the clock: on the
  server, sending placements, or on the client?
- **Q24** Keys and the mouse: to the server, or some handled by the client (camera,
  selecting)?

### The CAD server

- **Q25** Where are documents saved, and where do exports (STL, 3MF, FreeCAD) come
  from?
- **Q26** Undo, and more than one person editing the same document?

### Local and remote

- **Q27** One protocol for both, with the GPU buffer handover kept for local apps
  that render themselves? *(D3: the description for both; the surface socket
  stays.)*

### The Forms Library

Q28–Q33 are in [FORMS.md](FORMS.md).

### HTML

Q34–Q37 are answered by S9 (only what Markdown renders: no forms, no CSS, no
scripts). Q38–Q43 are answered in [HTML.md](HTML.md): HTML
behaves as Markdown does (2026-11-25). Built: `content::html`, `.html` files and `OSC 7701 ; html`.

### Libraries for termmd

- **Q44** Is termmd linked to them, or do they stay separate programs termmd talks
  to? *(D2: linked, in steps, a helper first.)*
- **Q45** Which parts become library and which stay apps: view4d's scene, renderer
  and model reading as library, its command line and file watching as the app? And
  the orrery and the tour?
- **Q46** Which parts of primlib does termmd take? The `.prim` reader, trees and
  meshes surely; the FreeCAD writer, docs and check tools probably stay in
  primlib's own binary.
- **Q47** Is the library data primlib loads, or built in as code? Can a server add
  parts termmd has never seen? *(D5: built in; new parts as recipes.)*
- **Q48** Must termmd's and the server's primlib match? How does a request say which
  version it speaks?
- **Q49** Does termmd's one-thread rule bend for 3D, or does that work stay in a
  separate process? (D9: it bends, for one scene thread.)
- **Q50** Is drawing booleans termmd's own GPU work? SURFACE.md says nothing an app
  sends runs on termmd's GPU queue but sampling its buffer. (D10: yes.)

### specan

- **Q51** What is planned for specan in the coming months?
- **Q52** Does specan ever run remotely? Sound, or a spectrum at a high frame rate,
  is heavy traffic (a spectrum as a 2D description is about 1–2 KB a frame).
- **Q53** Its latency needs, from sound to picture?

### view2dplus

- **Q54** What does it draw: plots and charts, spectra and waterfalls, vector
  drawings, 2D sketches for CAD, diagrams?
- **Q55** What does the "plus" mean?
- **Q56** Is it a library for termmd as view4d is, and does specan draw with it?
  specan's own vector library is the natural start.
- **Q57** Remotely, 2D as a description of shapes, or as pixels? *(D1: a
  description.)*

### Time

- **Q58** Whose clock drives an animation? *(D6: termmd's.)*
- **Q59** Tracks sent once, or values sent as time passes? *(D6: tracks sent
  once.)*
- **Q60** Are views kept in step: specan's sound with a 3D view, two panes of one
  scene?
- **Q61** Play, pause, step, speed and jump to a time: the same in every app? The
  orrery has its own set.
- **Q62** Can a request act at a time ("at t = 2.5 s"), or only now?
- **Q63** What does a moving surface show once it scrolls into the history: a still
  picture, or does it keep running?
- **Q64** Can a session be recorded and played back?
- **Q65** How is frame pacing done for remote content? Locally it is the surface
  socket's `frame`.

### Spawned spaces

- **Q66** What exactly is a spawned space: a surface, a form, a pane running a
  program of its own?
- **Q67** Who spawns one: an app, a server, the user, another space?
- **Q68** How long does it live: beyond its app, its connection, the command whose
  output it sits in? What happens when its line scrolls out of view?
- **Q69** Does it keep working while not visible, and what limits its CPU and GPU?
- **Q70** Can spaces talk to each other: a slider in one driving a 3D view in
  another?
- **Q71** When a remote server's connection drops, does a space keep running,
  freeze or close?

### Animation

- **Q72** What gets animated: values (lengths, angles), objects' placements, parts
  appearing and going, colours, the camera?
- **Q73** How is motion described: keyframes with easing (linear, smooth,
  stepped), formulas over time (`angle = 36 * t`, as the orrery works), paths an
  object follows, or a mechanism where driving one joint moves what is linked to
  it?
- **Q74** Once, looping, or back and forth? Several at once, or in sequence (the lid
  opens, then the latch turns)?
- **Q75** Real time or simulated time? The orrery runs a week a second.
- **Q76** Who controls playback: keys (play, pause, scrub, speed), a form's slider
  as a scrubber, or the server?
- **Q77** Checks during motion: parts colliding, clearances closing as things move?
  rotary_latch's project script checks its gap through the turn today.
- **Q78** Exported as a video, an animated image or frames?
- **Q79** How smooth when a value changes a part's shape (a count, a new piece)?
  Moving and turning are instant; a change of shape takes a rebuild.
- **Q80** Views in step: specan's sound with a 3D animation, two views of one
  assembly? (As Q60.)
