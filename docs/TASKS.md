# Deferred design tasks

## T1 — Cross-desktop colour-role standard

Define semantic colour roles as an extension of the XDG approach, with desktop
environments as providers underneath. termmd consumes roles only.

Research inputs:

- **COSMIC** — `cosmic-theme` models semantic containers (background, primary,
  secondary) and components (accent, success, warning, destructive), each with
  derived states (base, hover, pressed, focus, on-colour), over a named palette and a
  neutral ramp. Stored via `cosmic-config` as per-key RON under
  `~/.config/cosmic/com.system76.CosmicTheme.{Dark,Light}/v1/`, with builder seeds
  stored separately. Derives a full theme from a few seeds (accent, background,
  neutral tint) and exports CSS for GTK. The seed→derivation model is the most
  reusable idea.
- **xdg-desktop-portal** `org.freedesktop.portal.Settings`, namespace
  `org.freedesktop.appearance`: `color-scheme`, `accent-color`, `contrast`. The only
  cross-desktop standard; deliberately minimal. Needs a D-Bus client (own).
- **KDE** — `kdeglobals` `[Colors:View|Window|Button|Selection|Tooltip|...]` groups.
- **GNOME** — portal accent/scheme, libadwaita named colours.
- **Omarchy** — `colors.toml` already provides semantic roles plus ANSI 0–15.

Open questions:

- How ANSI 0–15 relate to UI roles (most DEs define none; need derivation rules).
- Precedence and user override file location.
- Light/dark pairs and contrast variants.

Deliverable: a short spec (roles, derivation, provider mappings, precedence), then a
proposed portal-style extension namespace.

## T2 — 3D content protocol

How programs put 3D content in a terminal. Mostly decided:

- Local programs that render themselves hand over dma-bufs as
  [embedded apps](GLOSSARY.md#embedded-app) (2026-11-13; PLAN.md M15, view4d the
  first).
- Output that may come over ssh describes a scene, never pixels or shaders, and
  termmd draws it (2026-11-23/25; [SERVER_APPS.md](SERVER_APPS.md) D1–D11, the
  protocol [SCENE.md](SCENE.md), PLAN.md M16).

Still open:

- Part definitions (`def`): wait on primlib's `.prim` format (SCENE.md,
  "Definitions").
- Who draws a scene by default, the scene thread or a helper process:
  [SCENE_DRAWING.md](SCENE_DRAWING.md).

## T3 — Meaning of "md"

**Closed.** termmd renders Markdown (M7): rich lines rather than blocks in the grid,
Markdown arriving in-band (`OSC 7701 ; md`) so it works over ssh and degrades to
plain text elsewhere (DESIGN.md, "Rich lines"). Documents of parsed blocks laid out
by measured width (M8, M9), blocks placed beside console text (M11) and documents
that span commands (M12) are all built.
