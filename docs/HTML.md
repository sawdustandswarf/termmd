# termmd — HTML

How termmd reads HTML: which part of it, how it arrives, and how it behaves.
It is read into the same content as Markdown, blocks and spans ([PLAN.md](PLAN.md)
M17), so [MARKDOWN.md](MARKDOWN.md) covers everything after that: layout, documents. Terms link to the
[glossary](GLOSSARY.md).

Code: `core/src/content/html/mod.rs` (the reader), `core/src/content/html/write.rs`
(the writer), `core/src/md/convert.rs` (what a file is), `core/src/term/rich.rs`
(`OSC 7701 ; html` regions, linked `.html` files).

## What it is

Proposed 2026-11-23 (statement S9 in
[SERVER_APPS.md](SERVER_APPS.md)), decided 2026-11-25: a small part of HTML beside
Markdown, covering **only what termmd's Markdown already renders** (no forms: they
are the [Forms Library](FORMS.md); no CSS, no scripts), and **behaving as Markdown
does**. `content::html::Reader` reads HTML a line at a time straight into blocks
and spans, the same ones Markdown gives, each block with the source lines it came
from. It never goes through Markdown: what it shows is what the same Markdown would.

## What it reads

| Markdown in termmd | HTML |
|---|---|
| Headings 1–6, `{#id}` | `<h1>`–`<h6>`, `id=` |
| Paragraph, hard break | `<p>`, `<br>` |
| Rule | `<hr>` |
| Quote | `<blockquote>` |
| GitHub alert | `<blockquote>` whose first paragraph's first line is `[!NOTE]` (`TIP`, `IMPORTANT`, `WARNING`, `CAUTION`) alone |
| Fenced code | `<pre>`, its `<code class="language-x">` naming the language |
| Bullets, numbered items, `[ ]` / `[x]` | `<ul>`, `<ol start=>`, `<li value=>`, `<input type=checkbox [checked]>` starting an item |
| Table with alignments | `<table>`, `<tr>`, `<th>`, `<td>`, `align=` on the first row; the first row is the header |
| Image with its place keys | `<img src= alt=>` and the keys as attributes; `src` a PNG or SVG file, or a `data:` URL |
| Image (an SVG) | an inline `<svg>…</svg>`, its source as it is, made a `data:image/svg+xml` image |
| Link | `<a href=>` |
| Strong, emphasis, code, strike, highlight | `<strong>`/`<b>`, `<em>`/`<i>`, `<code>`, `<del>`/`<s>`, `<mark>` |
| Subscript, superscript | `<sub>`, `<sup>` |
| Term and definition | `<dl>`, `<dt>`, `<dd>` |
| Footnotes, emoji shortcodes | none: Markdown only |

## How it arrives

As Markdown does: a `.html`, `.htm` or `.xhtml` file opened like a
`.md` (`f page.html`, a link to one; `convert::kind` gives `Html`), and in-band in a
region, `OSC 7701 ; html [; keys]`, with the same keys as `; md` and ended the
same ways (`md-end` among them). A linked `.html` document keeps the file's own
HTML, byte for byte, and reads it again when the file changes. It is edited as a
`.md` is ([KEYS.md](KEYS.md)): the active block's source view is its HTML, tags
dimmed, and what's typed goes into that; after each change the page is read
again and the blocks that read the same are kept. `:saveas` writes it as
Markdown (below). `termmd --md page.html` sends it as an HTML
region; piped, `f page.html > page.md` writes the Markdown for it
(`content::md::write`).

## Written back

`content::html::write` writes blocks as HTML of this part, so blocks read from
HTML read back the same: tested on every test page and on 82 pages of
`/usr/share/doc`. The blank lines between blocks are the reader's to put back.
`content::md::write` writes the same blocks as Markdown; HTML read, written as
Markdown and read again gives the same blocks, but for a paragraph with a `|`,
which termmd's Markdown reads as a table's line. Markdown written as HTML loses
what HTML here has no element for: a footnote becomes a paragraph, its
reference a superscript; a reference link a link, if its key is defined.

`:saveas name` in an edit session writes the document, as it is now, to `name`
(beside its file unless the path says otherwise) in the format its extension
names: `.md` or `.markdown`, `.html`, `.htm` or `.xhtml`. With no name, the same
name in the other format: `page.html` gives `page.md`. A file that exists isn't
written over, and the document goes on being its own file's. Images keep their
paths, so one written to another folder can lose them.

## Decisions

The questions, each answered by what Markdown does:

- **Q38** A tag outside the table shows as its source (as Markdown shows a line it
  doesn't read as text), and so does a `<script>` or `<style>`, to its end tag.
  Read as their content, since they have no look of their own: `<html>`,
  `<body>`, `<div>`, `<section>`, `<article>`, `<main>`, `<header>`, `<footer>`,
  `<nav>`, `<aside>`, `<figure>`, `<figcaption>`, `<address>`, `<hgroup>` (each
  breaks a paragraph), and `<span>`, `<thead>`, `<tbody>`, `<tfoot>`, `<caption>`
  (a caption's text follows its table). `<head>` and what's in it, comments,
  `<!DOCTYPE>` and `<?xml?>` aren't content: not shown. Attributes outside the
  table are dropped.
- **Q39** Both, as above.
- **Q40** Flattened the same way: a nested list is an indent; a block inside a
  quote or list item ends the item, and a quote's blocks are its paragraphs;
  inside `<pre>` and `<code>`, tags are dropped (a fence shows text only); a
  table inside a table gives its text to the cell.
- **Q41** Markdown's image keys as attributes: `<img src= alt= w= h= place=>`, and
  `at`, `fixed`, `max-w`, `max-h`, `wrap`, `gap`, `min-text`, `z`, `opacity`,
  `transparency`. An image is a line of its own, as in Markdown: one in a
  paragraph ends it; one in a table cell shows its `alt`.
- **Q42** HTML can't write `<` or `&` without entities, so it reads `&lt;`
  `&gt;` `&amp;` `&quot;` `&apos;` `&nbsp;` and numeric ones (`&#60;`, `&#x3c;`);
  any other (`&mdash;`) shows as written. Markdown reads none.
- **Q43** No: Markdown doesn't read HTML, so an HTML block inside a `.md` stays
  text.

An inline `<svg>` is read to its own `</svg>` (nested ones counted) and shown
as an image, as Markdown shows `![](data:image/svg+xml;base64,…)`. The page's
`<style>` sheets (`<head>`'s too, which isn't shown) go inside it, so its rules and custom
properties (`var(--fg)`) apply as they would in a browser, and so do its
`prefers-color-scheme` rules, for the terminal's background (see `MARKDOWN.md`). In a region,
a line over 64 KiB is shown plain, so an inline SVG there is limited to about
48 KiB; a `.html` file has no such limit.

## Text

Text is text: `*`, `#`, `1. ` at a line's start, a `|` and a URL show as written,
nothing in it read as Markdown. Spaces collapse, and a space just inside an
element moves out of it. An element still open at a `<br>` or at its block's end
goes on to there.
