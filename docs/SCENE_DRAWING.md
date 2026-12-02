# termmd — Who draws a scene

**Unresolved** (raised 2026-11-25). Whether termmd's 3D scenes ([SCENE.md](SCENE.md))
are drawn by a **helper process** for each space, as in
[SERVER_APPS.md](SERVER_APPS.md) build step 3, or by termmd's own **scene thread**,
step 4 (PLAN.md 16.7). Both are built and work. The scene thread is the default
today (the app's `scenes` feature), the helper the fallback. Decisions D9–D11 were
taken for the scene thread and are under review here; nothing is changed until
this is settled.

## How each works

- **Helper** (`app/src/scenes.rs`): termmd starts `view4d --scene-helper` for each
  space, sends it the space's requests on its stdin, a line each, and reads its
  replies (`pick`, `camera`) from its stdout. The helper adopts the space's pane over
  the surface socket and presents dma-bufs termmd samples. Used when termmd is
  built without `scenes`, or when a helper is named (`[scenes] helper`,
  `$TERMMD_SCENE_HELPER`).
- **Scene thread** (`app/src/scene_thread.rs`): one thread in termmd holds every
  space as a view4d viewer (`view4d-viewer`'s `SpaceScene`), draws each pane when it
  changes or moves, and sends pictures and replies back to the event loop on a
  channel, waking it through a pipe. Pictures show as the pane's image.

In both, the program sending the scene is its own process (`demos/scene.sh`, or one
over ssh): it only prints requests and reads replies on its input. Which way termmd
draws is invisible to it.

## Comparison

Claude's current reading, 2026-11-25. "Shared device" is the follow-up not yet built:
the scene thread drawing on termmd's own Vulkan device, so nothing is read back.

| Aspect | Helper process | Scene thread (now) | Scene thread, shared device (not built) | Weighs towards |
|---|---|---|---|---|
| A crash in view4d or primlib | Only that pane: it shows "its helper ended" | The whole terminal and every shell in it (release builds abort on a panic, `panic = "abort"`) | As now | **Helper**, clearly |
| A GPU driver fault | The helper's process | termmd's process | termmd's process and its own rendering | Helper |
| Setting up | view4d built and on the `PATH` (or named) | Nothing: it is in the binary | Nothing | Scene thread |
| Parts library matching termmd | Listed by the helper at start; a mismatch seen today ("the helper listed no library") | Always the one built in | Same | Scene thread |
| Copies of each picture | GPU → CPU read-back → staging → GPU copy into a dma-buf termmd samples | GPU → CPU read-back → RGBA swizzle → uploaded to termmd's GPU | None: drawn where termmd samples it | Even today; shared device later |
| GPU devices | One per space (in each helper) | One per space (in the thread) | One, termmd's | Even today |
| Time to draw (the demo, release) | Not measured | 1.8 ms a frame (view4d's overlay) | Expected less | Unknown |
| Starting a space | A process started; its library listed once at termmd's start | A viewer made on the thread | Same | Scene thread, slightly |
| Processes and threads | One process per space (up to 16), pipes, reaping | One extra thread for all spaces | Same | Scene thread |
| The one-thread rule | Kept as it was | Bent (D9): one thread more | Bent | Helper |
| GPU work on termmd's queue | None but sampling (SURFACE.md as first written) | None yet: its own device | Yes (D10) | Helper, until shared device |
| termmd's binary | 17.1 MB | 26.1 MB | About the same | Helper |
| Building termmd | Needs view2dplus beside it only | Needs view4d and primlib beside it too (unpublished; view4d's split was uncommitted until today) | Same | Helper |
| Updating view4d | Rebuild view4d alone | Rebuild termmd | Rebuild termmd | Helper |
| Replies reaching the program | Checked line by line (a helper can't type into the program) | Checked the same way | Same | Even |
| Working over ssh | Yes: the program only prints | Yes | Yes | Even |
| Debugging | A helper can be run and traced alone | Inside termmd | Inside termmd | Helper |

**Today:** the helper is safer (a crash costs one pane, not the terminal) and keeps
termmd small and its rules intact. The scene thread is easier to use and can't
mismatch its library, but it is no faster yet: both read every picture back and
copy it again. **Later:** the scene thread's real gain only comes with the shared
device, which the helper can never have.

## Options

1. **Helper as the default again**; the scene thread kept, its feature off by
   default, until the shared device is built. termmd shrinks back and builds
   without view4d and primlib. (Claude's suggestion, 2026-11-25.)
2. **Scene thread as the default**, made safer first: panics on the scene thread
   unwound and caught, the space then showing its placeholder. Needs termmd's
   release builds to unwind rather than abort (all of termmd, or the scene crates
   built so). Doesn't help with a GPU driver fault.
3. **Scene thread as the default, as it is**, accepting a crash takes the terminal,
   and moving on to the shared device.
4. **Both, chosen per space or by config**, e.g. heavy definitions (recipes,
   assemblies) to a helper and built-in primitives on the thread.

## What would settle it

- How often view4d or primlib panics on real scenes (the hybrid case, sent
  definitions) — a fuzz or sweep of requests against `SpaceScene`.
- The shared device's cost and gain: drawing on termmd's device without a read-back,
  measured against both paths at the demo's size and the hybrid case's.
- Whether unwinding costs termmd anything measurable (binary size, speed) if option
  2 is wanted.
- Whether view4d and primlib will be published, so termmd can depend on them by git
  rather than by path.

## Status of what was built

- Committed: the scene thread and the `scenes` feature (termmd dc71d88), view4d's
  library (view4d 9d02899).
- Uncommitted when this was written: `q` or Escape in a pane gives the keyboard
  back to the shell; `demos/scene.sh` closes its scene when it ends.
