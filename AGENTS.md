# AGENTS.md

Guidance for AI coding assistants (and people) working in this repository.

## What this is

termmd is a GPU-accelerated Wayland terminal emulator, written from scratch in Rust with no third-party crates. It renders Markdown and images in place, and hosts embedded apps that draw their own panes over a socket (`termmd-surface`). `README.md` is the overview for users.

## Commands

```sh
cargo build                      # the app (default member)
cargo build --workspace          # every crate
cargo test --workspace           # unit tests, incl. golden images in core/golden/
cargo clippy --workspace --all-targets
cargo fmt --all                  # rustfmt.toml sets the style
cargo xtask gen-wayland          # protocols/*.xml -> platform-linux/src/wayland/protocols/
cargo xtask gen-keysyms          # data/xkbcommon-keysyms.h -> platform-linux/src/xkb/keysyms.rs
cargo xtask gen-unicode          # data/unicode/*.txt -> core/src/unicode/tables.rs
cargo xtask gen-shaders          # platform-linux/shaders/* -> SPIR-V (needs glslc)
cargo xtask live [scenario...]   # real windows on a Hyprland desktop, checked by screenshot
```

Generated code is committed. Never edit it by hand: change the input or the generator in `xtask/`, then regenerate.

## Layout

| Crate | Folder | What |
|---|---|---|
| `termmd-core` | `core/` | pure: VT, grid, Unicode, theme model, config, frame building. `#![forbid(unsafe_code)]`, no OS calls |
| `termmd-deflate` | `deflate/` | std only: DEFLATE and zlib |
| `termmd-font` | `font/` | std only: OpenType/TrueType reading and outlines |
| `termmd-forms` | `forms/` | std only: the Forms Library's requests and answers, program side |
| `termmd-surface` | `surface/` | std only: the embedded-app socket protocol, client side |
| `termmd-scene` | `scene/` | std only: in-band 3D scenes (`OSC 7701 ; 3d`): requests, scenes, replies |
| `termmd-vulkan` | `vulkan/` | std only: Vulkan bindings, dma-buf images, sync |
| `termmd-linux` | `platform-linux/` | FFI, epoll, pty, Wayland client, XKB, renderer, font discovery |
| `termmd` | `app/` | the binary: event loop wiring, input mapping, Omarchy integration |
| `xtask` | `xtask/` | code generators and live tests |

`deflate`, `font`, `forms`, `scene`, `surface` and `vulkan` are also used by other programs (view4d, specan), so keep their public APIs deliberate and std-only.

**view2dplus** (https://github.com/sawdustandswarf/view2dplus, our own: 2D vector drawing and SVG) is a **path dependency** of `core` (`../../view2dplus/svg`): clone it beside this repository. It depends on this repository's `font` and `deflate` by git; the `[patch]` in `Cargo.toml` makes those this workspace's own. What SVG it draws is its `docs/SVG.md`.

**view4d** (https://github.com/sawdustandswarf/view4d, our own: 3D) is a **path dependency** of `app`, behind its `scenes` feature (on by default): `view4d-viewer` and `view4d-scene` (`../../view4d/viewer`, `../../view4d/scene`) draw 3D scenes in termmd itself (`app/src/scene_thread.rs`). Through them it needs **primlib** (`../../primlib/prim`). Clone both beside this repository, or build with `--no-default-features`, which leaves 3D to a helper program. view4d depends on this repository's crates by git; the same `[patch]` makes them this workspace's own.

## Docs map

| Read | For |
|---|---|
| `docs/GLOSSARY.md` | the meaning of every term; **use these words** in code and docs |
| `docs/DESIGN.md` | architecture and the reasons behind it; read before a structural change |
| `docs/PLAN.md` | milestones: what's done, in progress and next |
| `docs/TASKS.md` | larger design questions deliberately deferred |
| `TODO.md` | smaller open work, as a checklist |
| `docs/MODES.md` | the modes, getting between them, and the status line |
| `docs/KEYS.md` | every key binding (one table: `core::keybind`) |
| `docs/CONFIG.md` | the settings files and every key (`dist/termmd.toml`, kept equal to the defaults by a test) |
| `docs/MARKDOWN.md` | Markdown rendering, styling, linked documents |
| `docs/HTML.md` | the part of HTML termmd reads, as Markdown |
| `docs/SURFACE.md` | the embedded-app protocol |
| `docs/SCENE.md` | in-band 3D scenes (draft); `docs/SERVER_APPS.md`, the decisions behind them; `docs/SCENE_DRAWING.md`, helper or scene thread (unresolved) |
| `docs/FORMS.md` | the Forms Library: prompt boxes (built), forms (sketched); GUI controls drawn by termmd |
| `docs/OMARCHY.md` | Omarchy integration and the upstream plan |

## Rules

- **No third-party crates.** Only libc (via std), the Vulkan loader (`dlopen`ed), GPU drivers, and our own libraries (view2dplus, view4d, primlib). Write what's needed here.
- **Pure core.** `termmd-core` has no OS calls, no FFI and no `unsafe`. Platform code lives in `platform-*`.
- **Simple framework.** One event-loop thread, one `epoll` reactor, one state struct, one `Event` enum. The loop never waits on other work. Work that would hold it up runs on a thread of its own, which sends its results back on a channel and wakes the loop through a pipe in its `epoll`: images loading, and the scene thread, which builds and draws 3D scenes (docs/SERVER_APPS.md D9). Add other threads only when profiling demands it.
- **Seams, not speculation.** Extract a platform trait only when a second implementation exists.
- **Unsafe:** every `unsafe` block carries a `// SAFETY:` comment (clippy `undocumented_unsafe_blocks`).
- **Keep docs current:** a change to behaviour, keys or protocol updates the matching doc and ticks `docs/PLAN.md`.
- **Commits:** only when asked.
