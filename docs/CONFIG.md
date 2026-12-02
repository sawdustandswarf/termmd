# termmd — Configuration

termmd's settings: which files are read, in what order, and every key.
[`dist/termmd.toml`](../dist/termmd.toml) has every key at its default, ready to
copy from (a test keeps it equal to the defaults). Key bindings are in
[KEYS.md](KEYS.md), Markdown styling in [MARKDOWN.md](MARKDOWN.md) and
[`dist/markdown.toml`](../dist/markdown.toml). Code: `core::config` (the keys),
`app/src/config.rs` (the files).

## Files

Read in this order, each over the last, key by key:

1. On Omarchy, the current theme's `termmd.toml`
   (`~/.local/state/omarchy/current/theme/`, from
   [`dist/omarchy/termmd.toml.tpl`](../dist/omarchy/termmd.toml.tpl)). Only its
   `[colors]` apply; anything else is reported and ignored.
2. The settings file: `--config FILE` (`-c`), else `$TERMMD_CONFIG`, else
   `$XDG_CONFIG_HOME/termmd/termmd.toml` (`~/.config/termmd/termmd.toml`), else the
   first `termmd/termmd.toml` in `$XDG_CONFIG_DIRS` (`/etc/xdg`). Its
   `general.import` files are applied before it, in order (nested up to 5 deep).

Markdown styling is separate, so themes can ship their own: the theme's
`termmd-markdown.toml`, then `markdown.toml` beside the settings file.

Prompt boxes' texts: termmd's own, built in
([`dist/lang/en.toml`](../dist/lang/en.toml)), then `lang/<language>.toml` beside the
settings file, for the language (`forms.language`), the language without its
region, and English ([FORMS.md](FORMS.md#language)).

With `live_config_reload` on (the default), a change to any of these files, or the
settings file being created, reloads them all. A theme's files are always watched,
and SIGUSR1 or SIGUSR2 reloads too. Fonts are kept by an
[embedded terminal](GLOSSARY.md#embedded-terminal) as it started.

A problem never stops loading: a bad value keeps the one before it, and the problem
goes to the log (`~/.local/state/termmd/termmd.log`) with its file and line. So do
unknown sections and keys.

## Keys

| Key | Default | What |
|---|---|---|
| `general.import` | `[]` | Files applied before this one: `~/` is the home folder, a relative path starts at this file's folder. A missing one is skipped, but watched. A single string is one file |
| `general.live_config_reload` | `true` | Reload when a settings or styling file changes |
| `font.mono` (or `family`) | `"JetBrainsMono Nerd Font"` | The terminal's font, by family name. Not empty |
| `font.size` | `9` | Points, 1–200. `Ctrl+Plus`, `Ctrl+-` and `Ctrl+0` change it while running |
| `font.ligatures` | `true` | The font's `calt` and `liga` |
| `font.prop` | `""` | A proportional font for Markdown and rich lines (`font=prop`); empty: `mono` |
| `window.padding.x`, `.y` | `14`, `14` | Logical pixels between the window's edge and the text, 0–1000; `padding = N` sets both |
| `scrolling.history` | `10000` | Lines of scrollback, 0–1000000 |
| `scrolling.multiplier` | `3` | Lines a wheel notch scrolls, 1–100 |
| `cursor.shape` | `"block"` | `block`, `underline` or `beam` (`bar`); what `CSI 0 q` and a reset return to |
| `cursor.blinking` | `false` | |
| `cursor.blink_interval` | `600` | Milliseconds, 50–10000 |
| `colors.*` | the theme's | `foreground`, `background`, `cursor`, `cursor_text`, `selection_foreground`, `selection_background`, `color0`–`color15`, each `"#rrggbb"`, over the theme's |
| `env.NAME` | none | Extra environment for the shell: `TERM = "xterm-256color"` |
| `markdown.image-max-size` | `32` | MiB a Markdown image's file may be, 1–320 |
| `markdown.image-paths` | `"beside"` | Which images Markdown may read: `"beside"` (the Markdown's folder and below) or `"anywhere"` |
| `editing.scroll-to-edit` | `true` | Scrolling back into a file shown with `f` starts editing it ([KEYS.md](KEYS.md)); off, only `e` and `Ctrl+Shift+E` do |
| `forms.language` | `""` | The language [prompt boxes](FORMS.md#language)' texts are in: `"de"`, `"pt-BR"`. Empty: from the locale (`$LC_ALL`, `$LC_MESSAGES`, `$LANG`; `de_DE.UTF-8` is `de-DE`). Texts it lacks come from the language without its region, then English |
| `status.enabled` | `true` | The status line, a row under the terminal saying which [mode](MODES.md) you're in; the terminal is a row shorter for it |
| `scenes.enabled` | `true` | Draw [3D scenes](SCENE.md) programs describe; off, they're ignored (no pane) |
| `scenes.helper` | `""` | A program to draw them ([SCENE_DRAWING.md](SCENE_DRAWING.md)). Empty: `$TERMMD_SCENE_HELPER` if set, else termmd's own scene thread; built without it, `view4d` on the `PATH`. Read at start |
| `keyboard.bindings` | `[]` | Key bindings over the defaults: [KEYS.md](KEYS.md) |
