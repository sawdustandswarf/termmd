//! PNG decoding (non-interlaced, every colour type and bit depth) to
//! straight RGBA8: what colour emoji fonts embed. Animated PNGs (APNG) play
//! frame by frame through a [`Player`]. Chunk CRCs are not
//! checked; malformed data is an error, never a panic. Encoding: RGB8, for
//! screenshots and golden images.

use super::Image;
use super::inflate::{self, zlib};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    NotPng,
    Truncated,
    Invalid,
    /// Interlaced, or larger than [`MAX_PIXELS`].
    Unsupported,
    Inflate(inflate::Error),
}

/// Images larger than this are refused (16 megapixels).
pub const MAX_PIXELS: u64 = 1 << 24;

const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];

fn be32(b: &[u8], at: usize) -> Result<u32, Error> {
    let s = b.get(at..at + 4).ok_or(Error::Truncated)?;
    Ok(u32::from_be_bytes([s[0], s[1], s[2], s[3]]))
}

/// Bytes enough for [`dimensions`].
pub const HEADER: usize = 24;

/// Width and height from a PNG's first [`HEADER`] bytes, if it is one
/// small enough to decode.
pub fn dimensions(data: &[u8]) -> Option<(u32, u32)> {
    if data.get(..8) != Some(&SIGNATURE[..]) || data.get(12..16) != Some(b"IHDR") {
        return None;
    }
    let (w, h) = (be32(data, 16).ok()?, be32(data, 20).ok()?);
    (w > 0 && h > 0 && w as u64 * h as u64 <= MAX_PIXELS).then_some((w, h))
}

pub fn decode(data: &[u8]) -> Result<Image, Error> {
    let png = parse(data)?;
    let rgba = png.format.pixels(&png.idat, png.format.width, png.format.height)?;
    Ok(Image { width: png.format.width, height: png.format.height, rgba })
}

/// An animated PNG's frames, played one at a time onto a canvas: the
/// frames kept compressed, each decoded as it's due, so a long animation
/// costs its file's size and one image, not every frame's pixels.
#[derive(Debug, Clone)]
pub struct Player {
    format: Format,
    frames: Vec<Frame>,
    /// How many times it plays (0: for ever), and has.
    plays: u32,
    played: u32,
    canvas: Image,
    /// The frame to draw next.
    next: usize,
    /// The frame drawn last: its region and how it goes before the next,
    /// with what was under it if that is put back.
    last: Option<(Region, u8, Option<Vec<u8>>)>,
    delay: std::time::Duration,
}

/// A frame's rectangle on the canvas: x, y, width, height.
type Region = (u32, u32, u32, u32);

/// One frame of an animated PNG (`fcTL` and its data).
#[derive(Debug, Clone)]
struct Frame {
    region: Region,
    delay: std::time::Duration,
    /// 0: left; 1: cleared to transparent; 2: put back as it was.
    dispose: u8,
    /// 0: replaces what's under it; 1: drawn over it.
    blend: u8,
    /// Its zlib data (`IDAT` or `fdAT` bodies, joined).
    data: Vec<u8>,
}

impl Player {
    /// How many frames it has.
    pub fn len(&self) -> usize {
        self.frames.len()
    }

    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }

    /// The canvas as the last frame left it.
    pub fn canvas(&self) -> &Image {
        &self.canvas
    }

    /// How long the frame drawn last shows.
    pub fn delay(&self) -> std::time::Duration {
        self.delay
    }

    /// The next frame drawn onto the canvas. False when it has played as
    /// often as it asks, or a frame won't decode: it stays as it is.
    pub fn advance(&mut self) -> bool {
        if self.next == self.frames.len() {
            self.played += 1;
            if self.plays > 0 && self.played >= self.plays {
                return false;
            }
            self.next = 0;
        }
        let stride = self.canvas.width as usize * 4;
        if self.next == 0 {
            // Each play starts on a transparent canvas.
            self.canvas.rgba.fill(0);
            self.last = None;
        }
        let rows = |(x, y, fw, fh): Region| {
            (y as usize..(y + fh) as usize)
                .map(move |r| r * stride + x as usize * 4..r * stride + (x + fw) as usize * 4)
        };
        if let Some((region, dispose, under)) = self.last.take() {
            match (dispose, under) {
                (2, Some(under)) => {
                    for (row, saved) in rows(region).zip(under.chunks_exact(region.2 as usize * 4)) {
                        self.canvas.rgba[row].copy_from_slice(saved);
                    }
                }
                (1, _) => rows(region).for_each(|row| self.canvas.rgba[row].fill(0)),
                _ => {}
            }
        }
        let frame = &self.frames[self.next];
        let (_, _, fw, fh) = frame.region;
        let Ok(pixels) = self.format.pixels(&frame.data, fw, fh) else { return false };
        // The first frame put back is cleared instead (nothing was under it).
        let dispose = if frame.dispose == 2 && self.next == 0 { 1 } else { frame.dispose };
        let under = (dispose == 2).then(|| rows(frame.region).flat_map(|row| self.canvas.rgba[row].to_vec()).collect());
        for (row, src) in rows(frame.region).zip(pixels.chunks_exact(fw as usize * 4)) {
            let dst = &mut self.canvas.rgba[row];
            if frame.blend == 0 {
                dst.copy_from_slice(src);
                continue;
            }
            for (d, s) in dst.as_chunks_mut::<4>().0.iter_mut().zip(src.as_chunks::<4>().0) {
                *d = over(*s, *d);
            }
        }
        self.last = Some((frame.region, dispose, under));
        self.delay = frame.delay;
        self.next += 1;
        true
    }
}

/// Straight-alpha `src` drawn over `dst`.
fn over(src: [u8; 4], dst: [u8; 4]) -> [u8; 4] {
    let (sa, da) = (src[3] as u32, dst[3] as u32);
    if sa == 255 || da == 0 {
        return src;
    }
    if sa == 0 {
        return dst;
    }
    // Alpha out, in 255ths squared: sa·255 + da·(255 − sa).
    let oa = sa * 255 + da * (255 - sa);
    let c = |k: usize| ((src[k] as u32 * sa * 255 + dst[k] as u32 * da * (255 - sa) + oa / 2) / oa) as u8;
    [c(0), c(1), c(2), ((oa + 127) / 255) as u8]
}

/// An animated PNG's player, its first frame drawn; none for a still
/// PNG (or one whose animation is malformed: it shows its still image).
pub fn animation(data: &[u8]) -> Result<Option<Player>, Error> {
    let png = parse(data)?;
    let Some((plays, frames)) = png.animation.filter(|(_, f)| f.len() > 1) else { return Ok(None) };
    let (w, h) = (png.format.width, png.format.height);
    let canvas = Image { width: w, height: h, rgba: vec![0; w as usize * h as usize * 4] };
    let mut player =
        Player { format: png.format, frames, plays, played: 0, canvas, next: 0, last: None, delay: Default::default() };
    Ok(player.advance().then_some(player))
}

/// What turns a PNG's data into pixels: its header and palette.
#[derive(Debug, Clone)]
struct Format {
    width: u32,
    height: u32,
    depth: u8,
    kind: u8,
    palette: Vec<[u8; 4]>,
    /// Transparency: a palette's alphas, or the one transparent grey/RGB.
    trns: Option<Vec<u8>>,
}

/// A PNG's chunks read: its format, its image's data, and its animation's
/// plays and frames if it has a well-formed one.
struct Parsed {
    format: Format,
    idat: Vec<u8>,
    animation: Option<(u32, Vec<Frame>)>,
}

fn parse(data: &[u8]) -> Result<Parsed, Error> {
    if data.get(..8) != Some(&SIGNATURE[..]) {
        return Err(Error::NotPng);
    }
    let mut f = Format { width: 0, height: 0, depth: 0, kind: 0, palette: Vec::new(), trns: None };
    let mut idat = Vec::new();
    // Animation: its plays, frames so far, and whether it is well formed.
    let mut plays = None;
    let mut frames: Vec<Frame> = Vec::new();
    let mut sound = true;
    let mut at = 8;
    loop {
        let len = be32(data, at)? as usize;
        let tag = data.get(at + 4..at + 8).ok_or(Error::Truncated)?;
        let body = data.get(at + 8..at + 8 + len).ok_or(Error::Truncated)?;
        match tag {
            b"IHDR" => {
                if len < 13 {
                    return Err(Error::Invalid);
                }
                (f.width, f.height, f.depth, f.kind) = (be32(body, 0)?, be32(body, 4)?, body[8], body[9]);
                if body[12] != 0 {
                    return Err(Error::Unsupported);
                }
                let ok = match f.kind {
                    0 => matches!(f.depth, 1 | 2 | 4 | 8 | 16),
                    3 => matches!(f.depth, 1 | 2 | 4 | 8),
                    2 | 4 | 6 => matches!(f.depth, 8 | 16),
                    _ => false,
                };
                if !ok || f.width == 0 || f.height == 0 {
                    return Err(Error::Invalid);
                }
                if f.width as u64 * f.height as u64 > MAX_PIXELS {
                    return Err(Error::Unsupported);
                }
            }
            b"PLTE" => f.palette = body.as_chunks::<3>().0.iter().map(|c| [c[0], c[1], c[2], 255]).collect(),
            b"tRNS" => f.trns = Some(body.to_vec()),
            b"acTL" if len >= 8 => plays = Some(be32(body, 4)?),
            b"fcTL" if len >= 26 => {
                let (w, h, x, y) = (be32(body, 4)?, be32(body, 8)?, be32(body, 12)?, be32(body, 16)?);
                let (num, den) = (u16::from_be_bytes([body[20], body[21]]), u16::from_be_bytes([body[22], body[23]]));
                let den = if den == 0 { 100 } else { den as u64 };
                let delay = std::time::Duration::from_micros(num as u64 * 1_000_000 / den);
                // As browsers do: next to no delay is a tenth of a second.
                let delay = if delay < std::time::Duration::from_millis(10) {
                    std::time::Duration::from_millis(100)
                } else {
                    delay
                };
                let fits =
                    w > 0 && h > 0 && x as u64 + w as u64 <= f.width as u64 && y as u64 + h as u64 <= f.height as u64;
                sound &= fits && body[24] <= 2 && body[25] <= 1;
                let (dispose, blend) = (body[24], body[25]);
                frames.push(Frame { region: (x, y, w, h), delay, dispose, blend, data: Vec::new() });
            }
            b"IDAT" => {
                idat.extend_from_slice(body);
                // After a frame's control: the image is the first frame too.
                if frames.len() == 1 {
                    frames[0].data.extend_from_slice(body);
                }
            }
            b"fdAT" if len >= 4 => match frames.last_mut() {
                Some(frame) => frame.data.extend_from_slice(&body[4..]),
                None => sound = false,
            },
            b"IEND" => break,
            _ => {}
        }
        at += 12 + len;
    }
    if f.width == 0 {
        return Err(Error::Invalid);
    }
    if f.kind == 3 {
        for (p, &a) in f.palette.iter_mut().zip(f.trns.iter().flatten()) {
            p[3] = a;
        }
    }
    let animation = plays.filter(|_| sound && frames.iter().all(|fr| !fr.data.is_empty())).map(|p| (p, frames));
    Ok(Parsed { format: f, idat, animation })
}

impl Format {
    /// `w` × `h` pixels from zlib data in this format, straight RGBA.
    fn pixels(&self, zdata: &[u8], width: u32, height: u32) -> Result<Vec<u8>, Error> {
        let (depth, kind) = (self.depth, self.kind);
        let channels = match kind {
            0 | 3 => 1,
            4 => 2,
            2 => 3,
            _ => 4,
        };
        let bits_pp = channels * depth as usize;
        let stride = (width as usize * bits_pp).div_ceil(8);
        let bpp = bits_pp.div_ceil(8);
        let raw = zlib(zdata, (stride + 1) * height as usize).map_err(Error::Inflate)?;
        if raw.len() < (stride + 1) * height as usize {
            return Err(Error::Truncated);
        }
        let pixels = unfilter(&raw, stride, bpp, height as usize)?;

        // Samples scaled to 8 bits: 16-bit keeps its high byte, low depths scale up.
        let sample = |row: &[u8], i: usize| -> u16 {
            match depth {
                8 => row[i] as u16,
                16 => u16::from_be_bytes([row[2 * i], row[2 * i + 1]]),
                d => {
                    let per = 8 / d as usize;
                    let shift = 8 - d as usize * (i % per + 1);
                    ((row[i / per] >> shift) & ((1 << d) - 1)) as u16
                }
            }
        };
        let to8 = |v: u16| -> u8 {
            match depth {
                16 => (v >> 8) as u8,
                8 => v as u8,
                d => (v * 255 / ((1 << d) - 1)) as u8,
            }
        };
        let trns = &self.trns;
        let key =
            |k: usize| trns.as_ref().and_then(|t| t.get(2 * k..2 * k + 2)).map(|b| u16::from_be_bytes([b[0], b[1]]));
        let mut rgba = Vec::with_capacity(width as usize * height as usize * 4);
        for row in pixels.chunks_exact(stride) {
            for x in 0..width as usize {
                let px = match kind {
                    0 => {
                        let g = sample(row, x);
                        let a = if key(0) == Some(g) { 0 } else { 255 };
                        let g = to8(g);
                        [g, g, g, a]
                    }
                    3 => *self.palette.get(sample(row, x) as usize).ok_or(Error::Invalid)?,
                    4 => {
                        let g = to8(sample(row, 2 * x));
                        [g, g, g, to8(sample(row, 2 * x + 1))]
                    }
                    2 => {
                        let c = [sample(row, 3 * x), sample(row, 3 * x + 1), sample(row, 3 * x + 2)];
                        let a = if (0..3).all(|k| key(k) == Some(c[k])) { 0 } else { 255 };
                        [to8(c[0]), to8(c[1]), to8(c[2]), a]
                    }
                    _ => [0, 1, 2, 3].map(|k| to8(sample(row, 4 * x + k))),
                };
                rgba.extend_from_slice(&px);
            }
        }
        Ok(rgba)
    }
}

/// Undo the per-row filters, giving `height` rows of `stride` bytes.
fn unfilter(raw: &[u8], stride: usize, bpp: usize, height: usize) -> Result<Vec<u8>, Error> {
    let mut out = vec![0u8; stride * height];
    for y in 0..height {
        let filter = raw[y * (stride + 1)];
        let src = &raw[y * (stride + 1) + 1..(y + 1) * (stride + 1)];
        let (done, rest) = out.split_at_mut(y * stride);
        let prev = if y > 0 { &done[(y - 1) * stride..] } else { &[][..] };
        let cur = &mut rest[..stride];
        for x in 0..stride {
            let a = if x >= bpp { cur[x - bpp] } else { 0 };
            let b = prev.get(x).copied().unwrap_or(0);
            let c = if x >= bpp { prev.get(x - bpp).copied().unwrap_or(0) } else { 0 };
            cur[x] = src[x].wrapping_add(match filter {
                0 => 0,
                1 => a,
                2 => b,
                3 => ((a as u16 + b as u16) / 2) as u8,
                4 => paeth(a, b, c),
                _ => return Err(Error::Invalid),
            });
        }
    }
    Ok(out)
}

fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let p = a as i16 + b as i16 - c as i16;
    let (pa, pb, pc) = ((p - a as i16).abs(), (p - b as i16).abs(), (p - c as i16).abs());
    if pa <= pb && pa <= pc {
        a
    } else if pb <= pc {
        b
    } else {
        c
    }
}

fn crc32(parts: &[&[u8]]) -> u32 {
    let mut c = !0u32;
    for &b in parts.iter().flat_map(|p| p.iter()) {
        c ^= b as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
        }
    }
    !c
}

/// A PNG of `width` × `height` RGB8 pixels (row-major `rgb`), each row
/// filtered by whichever filter leaves the smallest residues.
pub fn encode(width: u32, height: u32, rgb: &[u8]) -> Vec<u8> {
    let stride = width as usize * 3;
    assert_eq!(rgb.len(), stride * height as usize, "pixel data size");
    let mut raw = Vec::with_capacity((stride + 1) * height as usize);
    let mut cand = vec![0u8; stride];
    let mut best = vec![0u8; stride];
    for y in 0..height as usize {
        let cur = &rgb[y * stride..][..stride];
        let up = if y > 0 { &rgb[(y - 1) * stride..][..stride] } else { &[][..] };
        let mut best_score = u64::MAX;
        let mut best_filter = 0;
        for filter in 0..5u8 {
            for x in 0..stride {
                let a = if x >= 3 { cur[x - 3] } else { 0 };
                let b = up.get(x).copied().unwrap_or(0);
                let c = if x >= 3 { up.get(x - 3).copied().unwrap_or(0) } else { 0 };
                cand[x] = cur[x].wrapping_sub(match filter {
                    0 => 0,
                    1 => a,
                    2 => b,
                    3 => ((a as u16 + b as u16) / 2) as u8,
                    _ => paeth(a, b, c),
                });
            }
            let score = cand.iter().map(|&v| (v as i8).unsigned_abs() as u64).sum();
            if score < best_score {
                (best_score, best_filter) = (score, filter);
                best.copy_from_slice(&cand);
            }
        }
        raw.push(best_filter);
        raw.extend_from_slice(&best);
    }
    let mut out = SIGNATURE.to_vec();
    let mut chunk = |tag: &[u8; 4], body: &[u8]| {
        out.extend((body.len() as u32).to_be_bytes());
        out.extend(tag);
        out.extend(body);
        out.extend(crc32(&[tag, body]).to_be_bytes());
    };
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend(width.to_be_bytes());
    ihdr.extend(height.to_be_bytes());
    ihdr.extend([8, 2, 0, 0, 0]);
    chunk(b"IHDR", &ihdr);
    chunk(b"IDAT", &super::deflate::zlib(&raw));
    chunk(b"IEND", &[]);
    out
}

/// An animated PNG of RGB8 frames: the canvas size, plays, and each
/// frame's region, dispose and blend ops, and colour.
/// A test frame: region, dispose, blend, colour.
#[cfg(test)]
pub(crate) type TestFrame = (Region, u8, u8, [u8; 3]);

#[cfg(test)]
pub(crate) fn apng(size: (u32, u32), plays: u32, frames: &[TestFrame]) -> Vec<u8> {
    let mut out = SIGNATURE.to_vec();
    let mut chunk = |tag: &[u8; 4], body: &[u8]| {
        out.extend((body.len() as u32).to_be_bytes());
        out.extend(tag);
        out.extend(body);
        out.extend(crc32(&[tag, body]).to_be_bytes());
    };
    let mut ihdr = Vec::new();
    ihdr.extend(size.0.to_be_bytes());
    ihdr.extend(size.1.to_be_bytes());
    ihdr.extend([8, 2, 0, 0, 0]);
    chunk(b"IHDR", &ihdr);
    let mut actl = (frames.len() as u32).to_be_bytes().to_vec();
    actl.extend(plays.to_be_bytes());
    chunk(b"acTL", &actl);
    let mut seq = 0u32;
    for (i, &((x, y, w, h), dispose, blend, rgb)) in frames.iter().enumerate() {
        let mut fctl = seq.to_be_bytes().to_vec();
        seq += 1;
        for v in [w, h, x, y] {
            fctl.extend(v.to_be_bytes());
        }
        fctl.extend([0, 1, 0, 10, dispose, blend]);
        chunk(b"fcTL", &fctl);
        let raw: Vec<u8> = (0..h).flat_map(|_| std::iter::once(0).chain((0..w).flat_map(|_| rgb))).collect();
        let z = super::deflate::zlib(&raw);
        if i == 0 {
            chunk(b"IDAT", &z);
        } else {
            let mut fdat = seq.to_be_bytes().to_vec();
            seq += 1;
            fdat.extend(z);
            chunk(b"fdAT", &fdat);
        }
    }
    chunk(b"IEND", &[]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `PNG_LIST=paths PNG_OUT=dir cargo test png_corpus -- --ignored`:
    /// decode each file to `dir/<line>.rgba` (or `.err`) for comparison
    /// with another decoder.
    #[test]
    #[ignore]
    fn png_corpus() {
        let out = std::env::var("PNG_OUT").unwrap();
        let list = std::fs::read_to_string(std::env::var("PNG_LIST").unwrap()).unwrap();
        for (i, path) in list.lines().enumerate() {
            let data = std::fs::read(path).unwrap();
            match decode(&data) {
                Ok(img) => std::fs::write(format!("{out}/{i}.rgba"), &img.rgba).unwrap(),
                Err(e) => std::fs::write(format!("{out}/{i}.err"), format!("{e:?}")).unwrap(),
            }
        }
    }

    #[test]
    fn encodes() {
        assert_eq!(crc32(&[b"IEND"]), 0xae42_6082);
        let (w, h) = (37u32, 5u32);
        let rgb: Vec<u8> = (0..w * h * 3).map(|i| (i * 7 % 251) as u8).collect();
        let img = decode(&encode(w, h, &rgb)).unwrap();
        let back: Vec<u8> = img.rgba.chunks(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
        assert_eq!((img.width, img.height, back), (w, h, rgb));
    }

    #[test]
    fn animated_pngs_play_frame_by_frame() {
        let (red, green, blue) = ([255, 0, 0], [0, 255, 0], [0, 0, 255]);
        let data =
            apng((2, 2), 2, &[((0, 0, 2, 2), 0, 0, red), ((1, 1, 1, 1), 2, 0, green), ((0, 0, 1, 1), 1, 0, blue)]);
        // Still, it is its first frame.
        assert_eq!(decode(&data).unwrap().rgba[..4], [255, 0, 0, 255]);
        let mut p = animation(&data).unwrap().expect("animated");
        let px = |p: &Player, i: usize| p.canvas().rgba[i * 4..i * 4 + 4].to_vec();
        assert_eq!((p.len(), p.delay()), (3, std::time::Duration::from_millis(100)));
        assert_eq!(px(&p, 3), [255, 0, 0, 255]);
        assert!(p.advance());
        assert_eq!(px(&p, 3), [0, 255, 0, 255], "the second frame, in its corner");
        assert!(p.advance());
        assert_eq!(px(&p, 3), [255, 0, 0, 255], "put back as it was");
        assert_eq!(px(&p, 0), [0, 0, 255, 255]);
        // Again from the start, its last frame cleared; then done.
        assert!(p.advance());
        assert_eq!(px(&p, 0), [255, 0, 0, 255]);
        assert!(p.advance() && p.advance());
        assert!(!p.advance(), "played twice");
        // One frame, or none: a still image.
        assert!(animation(&apng((2, 2), 0, &[((0, 0, 2, 2), 0, 0, red)])).unwrap().is_none());
        assert!(animation(&encode(1, 1, &red)).unwrap().is_none());
        // A frame off the canvas: the still image shows.
        let bad = apng((2, 2), 0, &[((0, 0, 2, 2), 0, 0, red), ((1, 1, 2, 2), 0, 0, green)]);
        assert!(animation(&bad).unwrap().is_none() && decode(&bad).is_ok());
    }

    #[test]
    fn over_blends_straight_alpha() {
        assert_eq!(over([10, 20, 30, 255], [0, 0, 0, 255]), [10, 20, 30, 255]);
        assert_eq!(over([10, 20, 30, 0], [1, 2, 3, 200]), [1, 2, 3, 200]);
        assert_eq!(over([200, 0, 0, 128], [0, 0, 200, 255]), [100, 0, 100, 255]);
    }

    /// The README's tour plays through, every frame decoding.
    #[test]
    fn the_tour_plays() {
        let data = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/media/tour.png")).unwrap();
        let mut p = animation(&data).unwrap().expect("animated");
        assert_eq!(p.len(), 181);
        // All of it in release builds; debug ones decode slowly.
        let n = if cfg!(debug_assertions) { 12 } else { p.len() };
        for i in 1..n {
            assert!(p.advance(), "frame {i}");
        }
        if n == p.len() {
            assert!(p.advance(), "and round again");
        }
    }

    #[test]
    fn rejects() {
        assert_eq!(decode(b"GIF89a"), Err(Error::NotPng));
        assert_eq!(decode(&SIGNATURE), Err(Error::Truncated));
    }
}
