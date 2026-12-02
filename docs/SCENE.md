# termmd — Scenes: 3D in-band

**Draft, version 0.** How a program, on this machine or across ssh, shows 3D in
termmd by describing it: parts, values, placements and timelines, which termmd
draws itself. It implements [SERVER_APPS.md](SERVER_APPS.md) D1–D7; the questions
it answers are named (**Q**). Its choices are adopted for now (2026-11-25,
SERVER_APPS.md D8) and may still change while it is version 0. Part definitions wait on primlib's `.prim` format ([Definitions](#definitions)):
everything else here is independent of it. The `termmd-scene` crate (`scene/`) reads the
requests and keeps the scenes, std only; termmd and whatever draws a space use it.
Terms are in [GLOSSARY.md](GLOSSARY.md);
local apps that render themselves keep the [surface socket](SURFACE.md).

The program writes requests to its terminal as escape sequences, in its ordinary
output; termmd answers, when asked, on the program's input. Nothing connects, so it
works the same locally and over ssh, with nothing to set up.

## Versions

This document is version **0**: a draft that may change without notice. Version 1
is the first a program may rely on. A program asks which version termmd speaks
with `3d ; ?` ([Queries](#queries)). A new version is made only for changes an old
peer would misread; new verbs, and new keys an old peer ignores, don't need one.

## Sequences

```
ESC ] 7701 ; 3d ; VERB ; key=value ; key=value ... ST
```

- `ST` is `ESC \` or `BEL`. Keys are separated by `;` (or spaces, as in every
  `OSC 7701` sequence); a bare key means `=1`; keys may come in any order; a
  key given twice takes the last.
- **Names** (`space`, `id`, `def`, `track`, `tag`): 1–64 of `A–Z a–z 0–9 _ - . /`.
- **Numbers**: decimal, optional sign, fraction and exponent (`-1.5e3`); lengths in
  millimetres, angles in degrees. **Vectors**: numbers joined by `,` (`at=10,0,5`).
- **Text values** (a part's text parameter, such as an edge key): `'` then 0–256 of
  `A–Z a–z 0–9 _ - .` (`key_x='FFSM`), as `.prim` writes them.
- **Payloads** (a definition's document): base64, in chunks ([Definitions](#definitions)).
- A sequence is at most 1 MiB, termmd's limit for any OSC (`vt::parser::MAX_OSC`).
- An unknown verb or key is ignored, and reported as an ignored sequence is.

## Spaces

A **space** is one 3D scene and the pane it is drawn in. Its objects, definitions
and tracks belong to it.

```
3d ; open  ; space=S ; <place keys>       make S and place its pane at the cursor
3d ; close ; space=S                      remove S, its pane and everything in it
3d ; clear ; space=S                      remove S's objects and tracks; keep its pane and definitions
```

- `open` places the pane by the rules surfaces and Markdown images follow
  (`place::Spec`: `place`, `at`, `fixed`, `w`, `h`, `max-h`, `wrap`, `z`,
  `opacity`; [SURFACE.md](SURFACE.md#placing)), so it stays in order with the text
  around it. Without `w`/`h` it is 60 × 20 cells. `open` on a space that exists
  moves its pane there and keeps its contents.
- Spaces belong to the terminal, not the program: a program that exits leaves its
  space as it was last drawn, as a printed image stays (**Q20**). A terminal reset
  removes every space.
- At most 16 spaces in a terminal.

## Objects

An **object** is a part placed in a space: a primitive or a definition, its values
and its placement.

```
3d ; put    ; space=S ; id=ID ; def=KEY ; <placement> ; <values> ; <look>
3d ; move   ; space=S ; id=ID ; <placement>
3d ; set    ; space=S ; id=ID ; <values> ; <look>
3d ; remove ; space=S ; id=ID
```

- `put` makes object `ID` (or replaces it): `def` is a built-in primitive's key
  (primlib's, [SERVER_APPS.md](SERVER_APPS.md) D5) or a definition sent to this
  space. `def=group` makes an empty object, with no values, that others name as
  their `parent`.
- `remove` takes the object's children with it, and the tracks that drove them.
- `move` changes only the placement. It never rebuilds a shape, so it can be sent
  every frame.
- `set` changes values (which may rebuild the shape, off termmd's main loop:
  [Drawing](#drawing)) and the look.
- Values not given take the part's defaults; on `set`, the values it had.
- A value is a number or a text value (above). Every key that isn't a reserved one
  ([below](#reserved-keys)) is a value for the part's parameter of that name; one
  the part doesn't have is an error.

### Placement (Q3)

The part is turned about its own origin, then moved, as `.prim` places parts:

| Key | Value |
|---|---|
| `at` | `x,y,z`: where the part's origin goes (default `0,0,0`) |
| `turns` | turns applied in order about the fixed axes, each an axis and an angle: `turns=x90,z-45` (as `.prim`'s `turn` lists) |
| `normal` | `a,b,c`: where the part's own +z points (needn't be unit length) |
| `spin` | degrees about `normal`, anticlockwise seen from its tip |
| `parent` | an object's `id`: placed in its frame, and moved with it |

`normal` and `spin` are the other way to write a turn, for placing on a face: the
part's +z goes to `normal` by the shortest turn (about +x for a normal straight
down), then it spins about it. A normal alone doesn't fix the turn about itself, so
`spin` defaults to 0 on that shortest turn. An object takes `turns` or
`normal`/`spin`, not both (an error). A `move` with only `normal` or only `spin`
keeps the other; `turns=-` clears the turns. `parent` makes a tree: a lid placed in a
`group` on the hinge's line turns with it. A parent cycle is an error.

### Look

| Key | Value |
|---|---|
| `colour` | `#rrggbb`, or `#rrggbbaa` for transparency |
| `hide` | `1` hides the object (and its children) without removing it |
| `pick` | `0` makes it ignore clicks ([Events](#events)) |

### Reserved keys

`space id def at turns normal spin parent colour hide pick tag m` are never a
part's values. primlib's parameter names must avoid them (one of its checks).

## Definitions

A part termmd doesn't have built in is sent as a definition: a recipe or an
assembly of the parts it does have, as a `.prim` document (D5).

```
3d ; def ; space=S ; name=NAME ; m=1 ; <base64>       a chunk; more follow
3d ; def ; space=S ; name=NAME ; m=0 ; <base64>       the last chunk
```

- The payload is the document's bytes in base64, the request's last field, cut
  into chunks of up to 4096 base64 characters, as kitty graphics sends images (`m=1` while more follow). The
  last chunk ends it; termmd reads it then and answers an error if it can't.
- A definition names only built-in primitives and definitions already sent to this
  space; it never carries code (D3).
- **Waits on `.prim`:** which document versions are accepted, and how the reader
  refuses what termmd can't draw (a `.prim` operation without a per-pixel form,
  [SERVER_APPS.md](SERVER_APPS.md) L5, D7). Until `.prim` is settled this section
  is a placeholder; built-in primitives work without it.
- Sending one definition again under the same name replaces it, and its objects are
  rebuilt. A chunk for another name drops an unfinished definition. A definition
  can't take a built-in part's name, or `group`.
- Until `.prim` is settled, an object of a definition takes any values: what draws
  it checks them.

## The camera (Q8)

```
3d ; camera ; space=S ; eye=x,y,z ; look=x,y,z ; up=0,0,1 ; fov=40
3d ; camera ; space=S ; fit=1                      frame every object
3d ; camera ; space=S ; free=0|1                   whether the viewer may turn it
```

- The viewer turns, pans and zooms the camera with the mouse in the pane, by
  itself, sending nothing to the program (**Q8**, **Q24**), unless the program set
  `free=0`. `fov=0` is an orthographic view; then `size=H` is the height it shows.
- `report=1` sends the camera to the program when the viewer moves it
  ([Events](#events)), at most 10 times a second.
- Default: `fit=1` from (1, −1.5, 1) with +z up, 40°.

## Timelines (D6)

termmd keeps the clock: a track is sent once and played by termmd, costing nothing
while it plays.

```
3d ; track ; space=S ; id=T ; target=ID.NAME ; keys=t:v,t:v,... ; ease=linear ; loop=once
3d ; play  ; space=S ; [track=T] ; [from=t] ; [speed=1]
3d ; pause ; space=S ; [track=T]
3d ; seek  ; space=S ; t=SECONDS
```

- A track drives one number: an object's value (`Box1.length`, `lid.angle`), one
  of its placement's numbers (`Box1.at.z`, `Box1.spin`, `Box1.turns.2`, the second
  turn's angle) or the camera (`camera.eye.x`).
- `keys`: times in seconds and values, in order (`keys=0:0,1.5:90,3:0`). `ease`:
  `linear`, `smooth` (ease in and out) or `step`. `loop`: `once`, `repeat` or
  `bounce`.
- Tracks start paused; `play` without `track` plays them all, together, from the
  space's clock. Requests act now, never at a time (**Q62**); a time is a track's.
- A track whose value rebuilds a shape plays as fast as the rebuilds come
  ([Drawing](#drawing)); one that moves or turns plays every frame (**Q79**).
- At most 64 tracks in a space.

## Replies and events (Q5)

Requests are silent: termmd answers only when asked, so a program that writes
scene output to a pipe or a file never gets bytes it didn't expect. Answers come
on the program's input, as a terminal answers a cursor position query:

```
ESC ] 7701 ; 3d ; ok    ; tag=TAG ST
ESC ] 7701 ; 3d ; error ; tag=TAG ; code=CODE ; id=ID ST
ESC ] 7701 ; 3d ; pick  ; space=S ; id=ID ; part=NAME ; at=x,y,z ; button=N ST
ESC ] 7701 ; 3d ; camera ; space=S ; eye=x,y,z ; look=x,y,z ; up=x,y,z ; fov=F ST
```

- `tag=TAG` on any request asks for its `ok` or `error`. Without it, an error is
  only reported as an ignored sequence is. (D4 called these `reply`; this follows
  the `OSC 7701 ; ok` that `?` already answers with.)
- `code` is one of `unknown-verb`, `unknown-space`, `unknown-id`, `unknown-def`,
  `unknown-value`, `bad-value`, `bad-placement`, `cycle`, `bad-definition`,
  `limit`, `unsupported`.
- `pick`: a click on an object, if the space was opened with `events=pick`: its
  `id`, the part within it that was hit (`edge_x/S` for a placed part of a
  definition, as `.prim` names them), the point hit in the space's coordinates
  and the button (1 left, 2 middle, 3 right).
- Everything termmd sends back is built from names, numbers and the fixed words
  above: nothing a request carries is echoed in other characters, so output
  `cat`ed from a file can't make the terminal type a command.
- Keys pressed while a space's pane has the focus go to the program as ordinary
  input; the mouse in the pane is the camera's and the picks' (Shift keeps the
  pointer the terminal's, as for surfaces).

## Queries

```
3d ; ?                         ESC ] 7701 ; 3d ; ok ; v=0 ; lib=primlib-0.1 ST
3d ; ? ; def=KEY               ESC ] 7701 ; 3d ; ok ; def=KEY ; params=NAME,NAME,... ST
                               or ESC ] 7701 ; 3d ; error ; code=unknown-def ST
```

- `v`: this protocol's version; `lib`: the built-in library's name and version
  (**Q48**). A program written against another library asks for each part it uses
  with `? ; def=KEY` and checks its parameters, rather than requiring a match.
- A terminal without scenes doesn't answer: a program waits a short time (as for
  any terminal query) and falls back to text.

## Drawing

- termmd draws every space on its own GPU, from the description: primitives and
  their booleans resolved per pixel, as view4d does. A change of placement costs
  nothing but the frame; a change of value rebuilds the object's tree (about 0.1 s
  for the hybrid case), off termmd's main loop. While it rebuilds, the old shape
  stays on screen.
- Frame pacing is termmd's (**Q65**): a program doesn't wait for frames. A program
  that computes its scene itself (the orrery's way, **Q23**) sends `move`s as often
  as it likes; termmd keeps the latest per object each frame.
- A space's pane scrolled into history keeps its scene but stops its clock: it is a
  still until scrolled back into view (**Q63**).
- **Drawn in termmd itself** ([SERVER_APPS.md](SERVER_APPS.md), build step 4, D9;
  which way should be the default is unresolved, [SCENE_DRAWING.md](SCENE_DRAWING.md)):
  its scene thread holds each space as a view4d viewer and draws its pane, pictures
  coming back to the window as images. Built without its `scenes` feature, or with a
  helper named, termmd hands each space to a local helper instead, which draws
  through the surface socket (step 3). The protocol is the same either way. See
  [Drawn in termmd](#drawn-in-termmd) and [The helper](#the-helper).

### Drawn in termmd

How termmd draws a space; programs never see it.

- `open` makes the space's pane: a [surface](GLOSSARY.md#surface) termmd itself
  makes and places at once, so it lands where the output put it.
- The scene thread makes a view4d viewer for the space (`view4d-viewer`'s
  `SpaceScene`), on the GPU if one opens (a device of its own), otherwise on the
  CPU, and passes it the space's requests as termmd carried them out. The parts
  termmd checks requests against are view4d's, listed once at start.
- It draws a space's pane at the size it is shown, when it has changed or while it
  moves, at most once a frame's time (16 ms), and less often over the budget
  (4 ms of drawing a frame for all spaces together): a space slower to draw waits
  longer. Each picture is read back and shown as an image; until the first, the
  pane shows its placeholder.
- Keys and the mouse over a pane, or with its focus, go to its viewer as they
  would to a helper. `q` or Escape there gives the keyboard back to the shell;
  the space stays, its program's to close (a reset removes it too). Its replies (`pick`, `camera`) go to the program, checked as a
  helper's are.
- `close`, or a reset, drops the viewer.

### The helper

How termmd draws a space built without its `scenes` feature, or with a helper
named; programs never see it.

- `open` makes the space's pane: a [surface](GLOSSARY.md#surface) termmd itself
  makes and places at once, so it lands where the output put it.
- termmd starts a helper for the space, `HELPER --scene-helper --surface S --token
  T`, with `TERMMD_SURFACES` set. The helper is `[scenes] helper` in `termmd.toml`,
  else `$TERMMD_SCENE_HELPER`, else (built without `scenes`) `view4d` on the
  `PATH`; without one, spaces are kept but not drawn.
- The helper takes over the pane with the surface socket's `adopt surface=S
  token=T` ([SURFACE.md](SURFACE.md#surfaces)) and draws into it as any embedded
  app does.
- termmd sends it the space's requests on its stdin, one a line (the body after
  `3d;`), as termmd carried them out, from the `open` on; it builds the same
  `Space` from them with `termmd-scene`. A request termmd refused is never sent.
- The helper writes its replies to the program (`pick`, `camera`) on its stdout,
  a line each, whole sequences as `termmd_scene::reply` makes them. termmd passes on
  only those: a line that isn't exactly a `pick` or `camera` reply of names,
  numbers and the fixed words is dropped, so a helper can't type into the program.
- `close`, or a reset, closes its stdin and removes the pane; the helper ends.
- The parts termmd checks requests against come from the helper too: `HELPER
  --scene-library` prints `lib NAME`, then `part KEY P,P,...` for each part, and
  termmd reads it once in the background as it starts. Until it has, any part is
  taken.
- view4d is the first helper (its M10): primlib's primitives built at their
  values, booleans per pixel on the GPU; the camera as asked (`eye`, `look`, `fov`,
  `fit`, `free`), picks found by a ray against each object's meshes, the camera
  reported as the viewer moves it. Not yet: an orthographic view (`fov=0`), `up`
  other than +z, the `part` of a pick within a definition, edges.

## Limits (Q21)

In-band output can come from anything (`cat`, ssh), so a space is limited:

| What | Limit |
|---|---|
| Spaces in a terminal | 16 |
| Objects in a space | 4096 |
| Definitions in a space | 256, 16 MiB of documents together |
| Tracks in a space | 64 |
| Parent depth | 32 |
| GPU time | 4 ms a frame for all spaces together; over it, spaces drop to a lower frame rate, the largest first |

A request over a limit answers `limit` and changes nothing. termmd asks no
permission to draw (a space only draws in its own pane). `[scenes] enabled =
false` in `termmd.toml` turns them off: requests are ignored and no pane opens.
Where a pane is open but nothing draws it, it shows a dashed frame with the
space's name and why: no helper found, the helper couldn't start or ended, it
hasn't drawn yet, or the renderer can't show what it draws.

## Traffic (Q18)

Requests are text: a `put` is about 120 bytes, a `move` about 60, a `set` of one
value about 50. A CAD edit is one `set`; an animation is one `track` and one `play`.
Sending definitions is the only bulk traffic, once per space: the hybrid case's
`.prim` is 385 KB, about 510 KB of base64 in 126 chunks.

## A program, start to finish

`demos/scene.sh` is one: a few parts, two tracks playing, and clicks printed as
they come back.

```sh
printf '\e]7701;3d;?\e\\'                       # (read the answer, or time out)
printf '\e]7701;3d;open;space=demo;w=50;h=16\e\\'
printf '\e]7701;3d;put;space=demo;id=Box1;def=box;length=60;width=40;height=20\e\\'
printf '\e]7701;3d;put;space=demo;id=Hinge;def=hinge;at=0,40,20;normal=0,1,0\e\\'
printf '\e]7701;3d;camera;space=demo;fit\e\\'
printf '\e]7701;3d;track;space=demo;id=open;target=Hinge.spin;keys=0:0,2:110;ease=smooth;loop=bounce\e\\'
printf '\e]7701;3d;play;space=demo\e\\'
```

## Open

- **Definitions** wait on `.prim` (above).
- **Text, edges and the wireframe** (**Q9**): labels in a space, and edge drawing,
  which needs meshes today.
- **No GPU** (**Q10**): the CPU renderer shows a helper's pictures only if they
  come in linear buffers, otherwise the placeholder; drawing scenes on the CPU is
  later.
- **Selection and editing beyond `pick`**: hover, selecting several objects,
  dragging a part.
- **Several views of one space** (**Q19**, **Q60**): a second pane showing the same
  scene.
- **Forms bound to values** (FORMS.md **Q33**): a slider driving `Box1.length`
  without a round trip through the program.
