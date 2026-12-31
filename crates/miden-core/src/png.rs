//! Tiny PNG reader/writer with no external crates. It exists for one job:
//! scan the visible bounds of a cursor PNG and rescale it so every cursor has
//! the same on-screen size as Miden's own cursor. Decoding covers every
//! non-interlaced 8-bit PNG (gray, RGB, palette, gray+alpha, RGBA) with all
//! five row filters; encoding writes a clean RGBA PNG.

/// Decoded image: straight (not premultiplied) 8-bit RGBA pixels, row by row.
#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

const SIG: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

fn be32(b: &[u8]) -> u32 {
    u32::from_be_bytes([b[0], b[1], b[2], b[3]])
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in bytes {
        crc ^= byte as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

fn adler32(bytes: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in bytes {
        a = (a + byte as u32) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

// ---------- DEFLATE / zlib ----------

struct Bits<'a> {
    d: &'a [u8],
    pos: usize,
}

impl<'a> Bits<'a> {
    fn get(&mut self, n: u32) -> Option<u32> {
        let mut v = 0u32;
        for i in 0..n {
            let byte = *self.d.get(self.pos / 8)?;
            let bit = (byte >> (self.pos % 8)) & 1;
            v |= (bit as u32) << i;
            self.pos += 1;
        }
        Some(v)
    }

    fn align(&mut self) {
        self.pos = (self.pos + 7) & !7;
    }

    fn byte(&mut self) -> Option<u8> {
        let b = *self.d.get(self.pos / 8)?;
        self.pos += 8;
        Some(b)
    }
}

struct Huff {
    counts: [u16; 16],
    symbols: Vec<u16>,
}

impl Huff {
    fn new(lengths: &[u8]) -> Option<Huff> {
        let mut counts = [0u16; 16];
        for &len in lengths {
            if len as usize >= 16 {
                return None;
            }
            counts[len as usize] += 1;
        }
        counts[0] = 0;
        let mut offsets = [0usize; 16];
        let mut total = 0usize;
        for len in 1..16 {
            offsets[len] = total;
            total += counts[len] as usize;
        }
        let mut symbols = vec![0u16; total];
        for (sym, &len) in lengths.iter().enumerate() {
            if len != 0 {
                symbols[offsets[len as usize]] = sym as u16;
                offsets[len as usize] += 1;
            }
        }
        Some(Huff { counts, symbols })
    }

    fn decode(&self, bits: &mut Bits) -> Option<u16> {
        let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
        for len in 1..=15 {
            code |= bits.get(1)? as i32;
            let count = self.counts[len] as i32;
            if code - count < first {
                return self.symbols.get((index + (code - first)) as usize).copied();
            }
            index += count;
            first = (first + count) << 1;
            code <<= 1;
        }
        None
    }
}

fn fixed_tables() -> Option<(Huff, Huff)> {
    let mut lit = vec![0u8; 288];
    for (i, len) in lit.iter_mut().enumerate() {
        *len = if i < 144 {
            8
        } else if i < 256 {
            9
        } else if i < 280 {
            7
        } else {
            8
        };
    }
    let dist = vec![5u8; 32];
    Some((Huff::new(&lit)?, Huff::new(&dist)?))
}

const LEN_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const LEN_EXTRA: [u32; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DIST_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DIST_EXTRA: [u32; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];
const CL_ORDER: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];

fn inflate_huff(
    bits: &mut Bits,
    lit: &Huff,
    dist: &Huff,
    out: &mut Vec<u8>,
    limit: usize,
) -> Option<()> {
    loop {
        let sym = lit.decode(bits)?;
        if sym < 256 {
            if out.len() >= limit {
                return None;
            }
            out.push(sym as u8);
        } else if sym == 256 {
            return Some(());
        } else {
            let li = (sym as usize).checked_sub(257)?;
            if li >= LEN_BASE.len() {
                return None;
            }
            let len = LEN_BASE[li] as usize + bits.get(LEN_EXTRA[li])? as usize;
            let di = dist.decode(bits)? as usize;
            if di >= DIST_BASE.len() {
                return None;
            }
            let d = DIST_BASE[di] as usize + bits.get(DIST_EXTRA[di])? as usize;
            if d == 0 || d > out.len() || out.len() + len > limit {
                return None;
            }
            for _ in 0..len {
                let b = out[out.len() - d];
                out.push(b);
            }
        }
    }
}

fn inflate(data: &[u8], limit: usize) -> Option<Vec<u8>> {
    let mut bits = Bits { d: data, pos: 0 };
    let mut out: Vec<u8> = Vec::new();
    loop {
        let last = bits.get(1)?;
        let kind = bits.get(2)?;
        match kind {
            0 => {
                bits.align();
                let len = bits.byte()? as usize | ((bits.byte()? as usize) << 8);
                let nlen = bits.byte()? as usize | ((bits.byte()? as usize) << 8);
                if len != (!nlen & 0xFFFF) || out.len() + len > limit {
                    return None;
                }
                for _ in 0..len {
                    out.push(bits.byte()?);
                }
            }
            1 => {
                let (lit, dist) = fixed_tables()?;
                inflate_huff(&mut bits, &lit, &dist, &mut out, limit)?;
            }
            2 => {
                let hlit = 257 + bits.get(5)? as usize;
                let hdist = 1 + bits.get(5)? as usize;
                let hclen = 4 + bits.get(4)? as usize;
                if hlit > 286 || hdist > 30 {
                    return None;
                }
                let mut cl = [0u8; 19];
                for &idx in CL_ORDER.iter().take(hclen) {
                    cl[idx] = bits.get(3)? as u8;
                }
                let cl_huff = Huff::new(&cl)?;
                let total = hlit + hdist;
                let mut lengths = vec![0u8; total];
                let mut i = 0usize;
                while i < total {
                    let sym = cl_huff.decode(&mut bits)?;
                    match sym {
                        0..=15 => {
                            lengths[i] = sym as u8;
                            i += 1;
                        }
                        16 => {
                            let prev = *lengths.get(i.checked_sub(1)?)?;
                            let repeat = 3 + bits.get(2)? as usize;
                            for _ in 0..repeat {
                                *lengths.get_mut(i)? = prev;
                                i += 1;
                            }
                        }
                        17 => {
                            let repeat = 3 + bits.get(3)? as usize;
                            i += repeat;
                        }
                        18 => {
                            let repeat = 11 + bits.get(7)? as usize;
                            i += repeat;
                        }
                        _ => return None,
                    }
                    if i > total {
                        return None;
                    }
                }
                let lit = Huff::new(&lengths[..hlit])?;
                let dist = Huff::new(&lengths[hlit..])?;
                inflate_huff(&mut bits, &lit, &dist, &mut out, limit)?;
            }
            _ => return None,
        }
        if last == 1 {
            return Some(out);
        }
    }
}

fn zlib_decode(data: &[u8], limit: usize) -> Option<Vec<u8>> {
    if data.len() < 6 {
        return None;
    }
    let cmf = data[0];
    let flg = data[1];
    if cmf & 0x0F != 8 || ((cmf as u16) * 256 + flg as u16) % 31 != 0 || flg & 0x20 != 0 {
        return None;
    }
    let out = inflate(&data[2..], limit)?;
    // The Adler-32 trailer is always the last four bytes of the zlib stream.
    if adler32(&out) != be32(&data[data.len() - 4..]) {
        return None;
    }
    Some(out)
}

/// Decode a zlib stream (RFC 1950) with a size limit. Returns None when the
/// header, the checksum or the compressed data is not clean.
pub fn zlib_decompress(data: &[u8], limit: usize) -> Option<Vec<u8>> {
    zlib_decode(data, limit)
}

// ---------- PNG decode ----------

fn ctype_of(header: Option<(u32, u32, u8, u8)>) -> Option<u8> {
    header.map(|h| h.2)
}

fn channels(kind: u8) -> Option<usize> {
    match kind {
        0 => Some(1),
        2 => Some(3),
        3 => Some(1),
        4 => Some(2),
        6 => Some(4),
        _ => None,
    }
}

fn paeth(a: i32, b: i32, c: i32) -> i32 {
    let p = a + b - c;
    let pa = (p - a).abs();
    let pb = (p - b).abs();
    let pc = (p - c).abs();
    if pa <= pb && pa <= pc {
        a
    } else if pb <= pc {
        b
    } else {
        c
    }
}

/// Decode a complete PNG into RGBA pixels. Returns None for anything that is
/// not a clean, non-interlaced, 8-bit PNG.
pub fn decode(data: &[u8]) -> Option<Image> {
    if data.len() < 8 + 12 + 13 + 12 || !data.starts_with(&SIG) {
        return None;
    }
    let mut i = 8usize;
    let mut header: Option<(u32, u32, u8, u8)> = None;
    let mut palette: Vec<[u8; 3]> = Vec::new();
    let mut trns: Vec<u8> = Vec::new();
    let mut trns_gray: Option<u16> = None;
    let mut trns_rgb: Option<(u16, u16, u16)> = None;
    let mut idat: Vec<u8> = Vec::new();
    let mut seen_iend = false;
    while i + 12 <= data.len() {
        let len = be32(&data[i..]) as usize;
        let kind = &data[i + 4..i + 8];
        let start = i + 8;
        let end = start.checked_add(len)?;
        if end + 4 > data.len() {
            return None;
        }
        let crc = be32(&data[end..]);
        if crc32(&data[i + 4..end]) != crc {
            return None;
        }
        if header.is_none() {
            if kind != b"IHDR" || len != 13 {
                return None;
            }
            let w = be32(&data[start..]);
            let h = be32(&data[start + 4..]);
            let depth = data[start + 8];
            let ctype = data[start + 9];
            let interlace = data[start + 12];
            if w == 0 || h == 0 || w > 4096 || h > 4096 || interlace != 0 {
                return None;
            }
            if !(depth == 8 || (ctype == 0 && matches!(depth, 1 | 2 | 4))) {
                return None;
            }
            channels(ctype)?;
            header = Some((w, h, ctype, depth));
        } else if kind == b"PLTE" {
            if len % 3 != 0 || len > 768 {
                return None;
            }
            palette = data[start..end]
                .chunks_exact(3)
                .map(|c| [c[0], c[1], c[2]])
                .collect();
        } else if kind == b"tRNS" {
            trns = data[start..end].to_vec();
            if ctype_of(header) == Some(0) && trns.len() >= 2 {
                trns_gray = Some(u16::from_be_bytes([trns[0], trns[1]]));
            }
            if ctype_of(header) == Some(2) && trns.len() >= 6 {
                trns_rgb = Some((
                    u16::from_be_bytes([trns[0], trns[1]]),
                    u16::from_be_bytes([trns[2], trns[3]]),
                    u16::from_be_bytes([trns[4], trns[5]]),
                ));
            }
        } else if kind == b"IDAT" {
            idat.extend_from_slice(&data[start..end]);
        } else if kind == b"IEND" {
            if len != 0 {
                return None;
            }
            seen_iend = true;
            break;
        }
        i = end + 4;
    }
    let (w, h, ctype, depth) = header?;
    if !seen_iend || idat.is_empty() {
        return None;
    }
    if ctype == 3 && palette.is_empty() {
        return None;
    }
    let ch = channels(ctype)?;
    let bits_per_pixel = ch * depth as usize;
    let stride = (w as usize * bits_per_pixel + 7) / 8;
    // Row filters work on whole bytes; sub-byte pixels use a one-byte step.
    let bpp = bits_per_pixel.div_ceil(8).max(1);
    let raw = zlib_decode(&idat, (stride + 1) * h as usize)?;
    if raw.len() != (stride + 1) * h as usize {
        return None;
    }
    // Unfilter in place into `pixels`.
    let mut pixels = vec![0u8; stride * h as usize];
    for y in 0..h as usize {
        let f = raw[y * (stride + 1)];
        let src = &raw[y * (stride + 1) + 1..y * (stride + 1) + 1 + stride];
        let (before, now) = pixels.split_at_mut(y * stride);
        let prev: &[u8] = if y > 0 {
            &before[(y - 1) * stride..y * stride]
        } else {
            &[]
        };
        let row = &mut now[..stride];
        for x in 0..stride {
            let a = if x >= bpp { row[x - bpp] as i32 } else { 0 };
            let b = if y > 0 { prev[x] as i32 } else { 0 };
            let c = if y > 0 && x >= bpp {
                prev[x - bpp] as i32
            } else {
                0
            };
            let v = match f {
                0 => 0,
                1 => a,
                2 => b,
                3 => (a + b) >> 1,
                4 => paeth(a, b, c),
                _ => return None,
            };
            row[x] = src[x].wrapping_add(v as u8);
        }
    }
    // Expand to RGBA.
    let mut rgba = vec![0u8; w as usize * h as usize * 4];
    for y in 0..h as usize {
        if ctype == 0 && depth < 8 {
            // 1/2/4-bit greyscale: unpack samples and scale to 0..255.
            let mask = (1u16 << depth) - 1;
            for x in 0..w as usize {
                let bit = x * depth as usize;
                let byte = pixels[y * stride + bit / 8];
                let shift = 8 - depth as usize - (bit % 8);
                let sample = (byte as u16 >> shift) & mask;
                let g = (sample * 255 / mask) as u8;
                let q = (y * w as usize + x) * 4;
                rgba[q] = g;
                rgba[q + 1] = g;
                rgba[q + 2] = g;
                rgba[q + 3] = if trns_gray == Some(sample) { 0 } else { 255 };
            }
            continue;
        }
        for x in 0..w as usize {
            let p = &pixels[y * stride + x * ch..y * stride + x * ch + ch];
            let q = (y * w as usize + x) * 4;
            match ctype {
                0 => {
                    let g = p[0];
                    rgba[q] = g;
                    rgba[q + 1] = g;
                    rgba[q + 2] = g;
                    rgba[q + 3] = if trns_gray == Some(g as u16) { 0 } else { 255 };
                }
                2 => {
                    rgba[q] = p[0];
                    rgba[q + 1] = p[1];
                    rgba[q + 2] = p[2];
                    rgba[q + 3] = if trns_rgb == Some((p[0] as u16, p[1] as u16, p[2] as u16)) {
                        0
                    } else {
                        255
                    };
                }
                3 => {
                    let idx = p[0] as usize;
                    let c = *palette.get(idx)?;
                    rgba[q] = c[0];
                    rgba[q + 1] = c[1];
                    rgba[q + 2] = c[2];
                    rgba[q + 3] = trns.get(idx).copied().unwrap_or(255);
                }
                4 => {
                    let g = p[0];
                    rgba[q] = g;
                    rgba[q + 1] = g;
                    rgba[q + 2] = g;
                    rgba[q + 3] = p[1];
                }
                6 => {
                    rgba[q..q + 4].copy_from_slice(p);
                }
                _ => return None,
            }
        }
    }
    Some(Image { w, h, rgba })
}

// ---------- PNG encode ----------

fn push_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let crc = crc32(&out[start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

/// Encode RGBA pixels as a PNG. The zlib stream uses stored blocks: no
/// compressor code, and a cursor PNG stays small (well under 100 KB).
pub fn encode(img: &Image) -> Vec<u8> {
    let w = img.w;
    let h = img.h;
    let stride = w as usize * 4;
    let mut raw = Vec::with_capacity((stride + 1) * h as usize);
    for y in 0..h as usize {
        raw.push(0); // filter: none
        raw.extend_from_slice(&img.rgba[y * stride..y * stride + stride]);
    }
    let mut z = vec![0x78u8, 0x01];
    let mut pos = 0usize;
    loop {
        let len = (raw.len() - pos).min(65535);
        let last = pos + len == raw.len();
        z.push(if last { 1 } else { 0 });
        z.extend_from_slice(&(len as u16).to_le_bytes());
        z.extend_from_slice(&(!(len as u16)).to_le_bytes());
        z.extend_from_slice(&raw[pos..pos + len]);
        pos += len;
        if last {
            break;
        }
    }
    z.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut out = Vec::with_capacity(z.len() + 64);
    out.extend_from_slice(&SIG);
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    push_chunk(&mut out, b"IHDR", &ihdr);
    push_chunk(&mut out, b"IDAT", &z);
    push_chunk(&mut out, b"IEND", &[]);
    out
}

// ---------- Cursor scanning and size matching ----------

/// Bounding box of pixels with alpha >= `threshold`, as (x0, y0, x1, y1) with
/// exclusive right/bottom edges.
pub fn alpha_bbox(img: &Image, threshold: u8) -> Option<(u32, u32, u32, u32)> {
    let (mut x0, mut y0, mut x1, mut y1) = (img.w, img.h, 0u32, 0u32);
    for y in 0..img.h {
        for x in 0..img.w {
            if img.rgba[((y * img.w + x) * 4 + 3) as usize] >= threshold {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x + 1);
                y1 = y1.max(y + 1);
            }
        }
    }
    if x1 > x0 && y1 > y0 {
        Some((x0, y0, x1, y1))
    } else {
        None
    }
}

/// Size in pixels of the visible content: the longer side of its alpha box.
pub fn visible_size(img: &Image) -> Option<u32> {
    let (x0, y0, x1, y1) = alpha_bbox(img, ALPHA_CUT)?;
    Some((x1 - x0).max(y1 - y0))
}

/// Minimum alpha that counts as visible content when a cursor is scanned.
const ALPHA_CUT: u8 = 4;

/// Longer side of the visible content of a PNG, or None when unreadable.
pub fn visible_px(png: &[u8]) -> Option<u32> {
    visible_size(&decode(png)?)
}

/// Visible content box of a PNG as canvas fractions (x0, y0, x1, y1). Used
/// when a cursor is drawn larger or smaller than its canvas: the visible
/// shape, not the transparent padding around it, must fill the box.
pub fn content_fit(png: &[u8]) -> Option<[f32; 4]> {
    let img = decode(png)?;
    let (x0, y0, x1, y1) = alpha_bbox(&img, ALPHA_CUT)?;
    let (w, h) = (img.w as f32, img.h as f32);
    Some([x0 as f32 / w, y0 as f32 / h, x1 as f32 / w, y1 as f32 / h])
}

/// Pixel size of an opaque-ish sample used for bilinear reads.
fn sample(img: &Image, x: i32, y: i32) -> (f32, f32, f32, f32) {
    let (x, y) = (x.clamp(0, img.w as i32 - 1), y.clamp(0, img.h as i32 - 1));
    let q = ((y as u32 * img.w + x as u32) * 4) as usize;
    let a = img.rgba[q + 3] as f32 / 255.0;
    // Premultiplied, so transparent neighbours never bleed dark edges in.
    (
        img.rgba[q] as f32 * a,
        img.rgba[q + 1] as f32 * a,
        img.rgba[q + 2] as f32 * a,
        a,
    )
}

/// Aim point of a cursor in source edge coordinates. A pointer-shaped cursor
/// (one narrow, solid tip that widens into a wide base or head, like Roblox's
/// own hand, a classic stem arrow or an up arrow) aims with its tip. Every
/// other cursor (rings, dots, faces, crosshairs, stars, diamonds) aims with
/// the centre of its solid shape.
fn cursor_anchor(img: &Image, solid: (u32, u32, u32, u32)) -> (f32, f32) {
    let (x0, y0, x1, y1) = solid;
    let sw = (x1 - x0) as usize;
    let sh = (y1 - y0) as usize;
    if sw >= 4 && sh >= 6 {
        // Solid pixels of one row: (first solid x, last solid x, count).
        let row = |dy: usize| -> (usize, usize, usize) {
            let y = y0 + dy as u32;
            let (mut first, mut last, mut count) = (usize::MAX, 0usize, 0usize);
            for x in x0..x1 {
                if img.rgba[((y * img.w + x) * 4 + 3) as usize] >= 128 {
                    let xi = x as usize;
                    if xi < first {
                        first = xi;
                    }
                    last = xi;
                    count += 1;
                }
            }
            (first, last, count)
        };
        let width_at = |t: f32| row(((t * (sh - 1) as f32).round() as usize).min(sh - 1)).2;
        let (first, last, top_n) = row(0);
        let tip_x = (first + last + 1) as f32 / 2.0;
        let top_run = last + 1 - first == top_n;
        let near_top = width_at(0.1);
        let low = width_at(0.2);
        let tail = width_at(0.92);
        let mut base = 0usize;
        for dy in (sh * 2 / 5)..sh {
            let w = row(dy).2;
            if w > base {
                base = w;
            }
        }
        // A pointer needs: a single narrow run on the top row, visible growth
        // just below it (a crosshair's thin vertical line does not grow), a
        // wide base that covers most of the shape and is clearly wider than
        // the top (a face or glow is already wide near the top), and a body
        // that stays wider than the top near the bottom (a star or diamond
        // tapers back to a point, so it stays centred).
        if top_run
            && top_n * 4 <= sw
            && low * 2 >= top_n * 3
            && base * 10 >= low * 15
            && base * 2 >= sw
            && tail * 2 >= near_top * 3
        {
            return (tip_x, y0 as f32);
        }
    }
    ((x0 + x1) as f32 / 2.0, (y0 + y1) as f32 / 2.0)
}

/// Rescale the visible content of `src_png` to a `target_px` square (longer
/// side) on a clean transparent canvas. Roblox's cursor hotspot is the canvas
/// centre, so the cursor's aim point (the pointer tip, or the centre of the
/// solid shape) is placed exactly on that centre with sub-pixel precision, so
/// clicks land where the cursor points.
///
/// The solid shape (alpha >= 128) drives the scale when a very faint halo or
/// stray semi-transparent pixels (over 85% of visible pixels below alpha 48)
/// make the full alpha box much larger than the shape itself. Without that
/// guard a custom cursor with a faint halo shrinks to a speck next to Miden
/// Aura. The full shape, glow included, is kept on the canvas around the aim
/// point. A normal soft glow keeps its full visible size.
///
/// Downscaled cursors are area-averaged over the exact source footprint so
/// fine detail stays clean and the edges never drift, and the canvas is
/// always even so its centre falls on a pixel boundary.
pub fn normalize_cursor(src_png: &[u8], target_px: u32) -> Option<Vec<u8>> {
    let img = decode(src_png)?;
    let (fx0, fy0, fx1, fy1) = alpha_bbox(&img, ALPHA_CUT)?;
    let full_side = (fx1 - fx0).max(fy1 - fy0) as f32;
    let solid = alpha_bbox(&img, 128);
    // Size from the solid shape only when a very faint halo (nearly all pixels
    // under alpha 48) is much wider than it. A regular soft glow keeps its
    // full visible size.
    let mut from_solid = false;
    if let Some(s) = solid {
        let solid_side = (s.2 - s.0).max(s.3 - s.1) as f32;
        let mut full_count = 0u64;
        let mut soft_count = 0u64;
        for y in fy0..fy1 {
            for x in fx0..fx1 {
                let a = img.rgba[((y * img.w + x) * 4 + 3) as usize];
                if a >= ALPHA_CUT {
                    full_count += 1;
                    if a >= 48 {
                        soft_count += 1;
                    }
                }
            }
        }
        from_solid = full_count > 0
            && (full_count - soft_count) * 100 > full_count * 85
            && solid_side * 100.0 < full_side * 62.0;
    }
    let anchor = match solid {
        Some(s) => cursor_anchor(&img, s),
        None => ((fx0 + fx1) as f32 / 2.0, (fy0 + fy1) as f32 / 2.0),
    };
    let target = target_px.clamp(8, 96);
    let side = match (solid, from_solid) {
        (Some(s), true) => (s.2 - s.0).max(s.3 - s.1) as f32,
        _ => full_side,
    };
    let k = target as f32 / side;
    let fw = (fx1 - fx0) as f32;
    let fh = (fy1 - fy0) as f32;
    let dw = ((fw * k).round() as u32).max(1);
    let dh = ((fh * k).round() as u32).max(1);
    // The canvas must hold the whole shape around its aim point, whichever
    // corner of the shape that point sits in (a pointer tip reaches farthest).
    let extent = [
        (anchor.0 - fx0 as f32) * dw as f32 / fw,
        (fx1 as f32 - anchor.0) * dw as f32 / fw,
        (anchor.1 - fy0 as f32) * dh as f32 / fh,
        (fy1 as f32 - anchor.1) * dh as f32 / fh,
    ]
    .into_iter()
    .fold(0.0f32, |m, v| m.max(v));
    let mut canvas = (2.0 * (extent + 2.0))
        .ceil()
        .max((target + 4) as f32)
        .max(32.0)
        .min(192.0) as u32;
    canvas = (canvas + 1) & !1;
    // Destination rectangle of the visible content: the aim point sits exactly
    // on the canvas centre, which is Roblox's cursor hotspot.
    let center = canvas as f32 / 2.0;
    let ox = center - (anchor.0 - fx0 as f32) * dw as f32 / fw;
    let oy = center - (anchor.1 - fy0 as f32) * dh as f32 / fh;
    let mut out = Image {
        w: canvas,
        h: canvas,
        rgba: vec![0u8; (canvas * canvas * 4) as usize],
    };
    if dw <= (fx1 - fx0) && dh <= (fy1 - fy0) {
        // Area average: each source pixel under a destination pixel counts by
        // how much of it is covered, so small cursors keep their exact shape
        // and anti-aliased edges stay inside the target size.
        let sx_span = fw / dw as f32;
        let sy_span = fh / dh as f32;
        let area = sx_span * sy_span;
        let tx0 = (ox.floor() as i32).max(0);
        let tx1 = ((ox + dw as f32).ceil() as i32).min(canvas as i32);
        let ty0 = (oy.floor() as i32).max(0);
        let ty1 = ((oy + dh as f32).ceil() as i32).min(canvas as i32);
        for ty in ty0..ty1 {
            let top = fy0 as f32 + (ty as f32 - oy) * sy_span;
            let bottom = top + sy_span;
            let jy0 = top.floor().max(fy0 as f32) as i32;
            let jy1 = bottom.ceil().min(fy1 as f32) as i32;
            for tx in tx0..tx1 {
                let left = fx0 as f32 + (tx as f32 - ox) * sx_span;
                let right = left + sx_span;
                let jx0 = left.floor().max(fx0 as f32) as i32;
                let jx1 = right.ceil().min(fx1 as f32) as i32;
                let (mut pr, mut pg, mut pb, mut pa) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
                for sy in jy0..jy1 {
                    let wy = (bottom.min((sy + 1) as f32) - top.max(sy as f32)).max(0.0);
                    if wy <= 0.0 {
                        continue;
                    }
                    for sx in jx0..jx1 {
                        let wx = (right.min((sx + 1) as f32) - left.max(sx as f32)).max(0.0);
                        if wx <= 0.0 {
                            continue;
                        }
                        let (r, g, b, a) = sample(&img, sx, sy);
                        let w = wx * wy;
                        pr += r * w;
                        pg += g * w;
                        pb += b * w;
                        pa += a * w;
                    }
                }
                let a = pa / area;
                if a > 0.002 {
                    let q = ((ty as u32 * canvas + tx as u32) * 4) as usize;
                    out.rgba[q] = ((pr / pa).clamp(0.0, 255.0)).round() as u8;
                    out.rgba[q + 1] = ((pg / pa).clamp(0.0, 255.0)).round() as u8;
                    out.rgba[q + 2] = ((pb / pa).clamp(0.0, 255.0)).round() as u8;
                    out.rgba[q + 3] = (a.clamp(0.0, 1.0) * 255.0).round() as u8;
                }
            }
        }
    } else {
        // Upscaling: bilinear inside the shape's own box with fractional edge
        // coverage. Every destination pixel that touches the scaled box is
        // written (no dropped partial edge column) and reads never step
        // outside the visible box, so edges never blend with transparent
        // pixels outside the shape.
        let (dwf, dhf) = (dw as f32, dh as f32);
        let tx0 = (ox.floor() as i32).max(0);
        let tx1 = ((ox + dwf).ceil() as i32).min(canvas as i32);
        let ty0 = (oy.floor() as i32).max(0);
        let ty1 = ((oy + dhf).ceil() as i32).min(canvas as i32);
        let mix = |a: f32, b: f32, c: f32, d: f32, fx: f32, fy: f32| {
            (a * (1.0 - fx) + b * fx) * (1.0 - fy) + (c * (1.0 - fx) + d * fx) * fy
        };
        for ty in ty0..ty1 {
            let top = (ty as f32).max(oy);
            let bottom = ((ty + 1) as f32).min(oy + dhf);
            let cov_y = bottom - top;
            if cov_y <= 0.0 {
                continue;
            }
            let sy = (fy0 as f32 - 0.5 + ((top + bottom) * 0.5 - oy) * fh / dhf)
                .clamp(fy0 as f32, fy1 as f32 - 1.0);
            let iy = sy.floor() as i32;
            let fy = sy - iy as f32;
            for tx in tx0..tx1 {
                let left = (tx as f32).max(ox);
                let right = ((tx + 1) as f32).min(ox + dwf);
                let cov_x = right - left;
                if cov_x <= 0.0 {
                    continue;
                }
                let sx = (fx0 as f32 - 0.5 + ((left + right) * 0.5 - ox) * fw / dwf)
                    .clamp(fx0 as f32, fx1 as f32 - 1.0);
                let ix = sx.floor() as i32;
                let fx = sx - ix as f32;
                let p00 = sample(&img, ix, iy);
                let p10 = sample(&img, ix + 1, iy);
                let p01 = sample(&img, ix, iy + 1);
                let p11 = sample(&img, ix + 1, iy + 1);
                let pr = mix(p00.0, p10.0, p01.0, p11.0, fx, fy);
                let pg = mix(p00.1, p10.1, p01.1, p11.1, fx, fy);
                let pb = mix(p00.2, p10.2, p01.2, p11.2, fx, fy);
                let pa = mix(p00.3, p10.3, p01.3, p11.3, fx, fy) * cov_x * cov_y;
                let q = ((ty as u32 * canvas + tx as u32) * 4) as usize;
                if pa > 0.002 {
                    out.rgba[q] = ((pr / pa).clamp(0.0, 255.0)).round() as u8;
                    out.rgba[q + 1] = ((pg / pa).clamp(0.0, 255.0)).round() as u8;
                    out.rgba[q + 2] = ((pb / pa).clamp(0.0, 255.0)).round() as u8;
                    out.rgba[q + 3] = (pa * 255.0).clamp(0.0, 255.0).round() as u8;
                }
            }
        }
    }
    Some(encode(&out))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(w: u32, h: u32, rect: (u32, u32, u32, u32), color: [u8; 4]) -> Image {
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for y in rect.1..rect.3 {
            for x in rect.0..rect.2 {
                let q = ((y * w + x) * 4) as usize;
                rgba[q..q + 4].copy_from_slice(&color);
            }
        }
        Image { w, h, rgba }
    }

    #[test]
    fn encode_decode_round_trip_keeps_every_pixel() {
        let img = solid(9, 7, (2, 1, 7, 6), [30, 200, 90, 140]);
        let png = encode(&img);
        assert!(png.starts_with(&SIG));
        let back = decode(&png).expect("decodes");
        assert_eq!(back, img);
        assert_eq!(alpha_bbox(&back, 8), Some((2, 1, 7, 6)));
        assert_eq!(visible_size(&back), Some(5));
    }

    #[test]
    fn normalize_matches_the_requested_size_and_centers_it() {
        let img = solid(60, 40, (10, 5, 40, 25), [255, 80, 80, 255]); // 30 x 20 content
        let src = encode(&img);
        let out = normalize_cursor(&src, 28).unwrap();
        let norm = decode(&out).unwrap();
        assert_eq!(
            (norm.w, norm.h),
            (32, 32),
            "default size uses a 32 px canvas"
        );
        let (x0, y0, x1, y1) = alpha_bbox(&norm, 8).unwrap();
        assert_eq!(x1 - x0, 28, "visible width matches the target");
        assert!(
            (19..=20).contains(&(y1 - y0)),
            "aspect ratio is kept with soft edges (28 * 20 / 30 = 19): {}",
            y1 - y0
        );
        assert!(x0 >= 1 && x1 <= 31 && y0 >= 4 && y1 <= 28);
        assert_eq!(
            (x0 + x1) as f32 / 2.0,
            16.0,
            "centered horizontally on the hotspot"
        );
        assert_eq!(
            (y0 + y1) as f32 / 2.0,
            16.0,
            "centered vertically on the hotspot"
        );

        // A larger target grows the canvas so nothing is clipped.
        let big = decode(&normalize_cursor(&src, 48).unwrap()).unwrap();
        let (bx0, by0, bx1, by1) = alpha_bbox(&big, 8).unwrap();
        assert_eq!((big.w, big.h), (52, 52));
        assert_eq!(bx1 - bx0, 48);
        assert_eq!(by1 - by0, 32);
        assert_eq!((bx0 + bx1) as f32 / 2.0, 26.0);
        assert_eq!((by0 + by1) as f32 / 2.0, 26.0);

        // Tiny cursor content upscales to the same visible size.
        let tiny = encode(&solid(16, 16, (4, 4, 10, 10), [10, 10, 10, 255]));
        let up = decode(&normalize_cursor(&tiny, 28).unwrap()).unwrap();
        let (ux0, uy0, ux1, uy1) = alpha_bbox(&up, 8).unwrap();
        assert_eq!(
            (ux1 - ux0, uy1 - uy0),
            (28, 28),
            "upscaled content is 28 px and square"
        );
        assert_eq!(
            ((ux0 + ux1) as f32 / 2.0, (uy0 + uy1) as f32 / 2.0),
            (16.0, 16.0),
            "upscaled content stays centred"
        );
    }

    #[test]
    fn content_fit_reports_the_visible_fraction_of_the_canvas() {
        let img = solid(60, 40, (10, 5, 40, 25), [255, 255, 255, 255]);
        let fit = content_fit(&encode(&img)).expect("visible box");
        assert!((fit[0] - 10.0 / 60.0).abs() < 1e-6);
        assert!((fit[1] - 5.0 / 40.0).abs() < 1e-6);
        assert!((fit[2] - 40.0 / 60.0).abs() < 1e-6);
        assert!((fit[3] - 25.0 / 40.0).abs() < 1e-6);
        assert!(
            content_fit(&encode(&solid(8, 8, (0, 0, 8, 8), [0, 0, 0, 0]))).is_none(),
            "an empty canvas has no visible box"
        );
        assert!(content_fit(b"junk").is_none());
    }

    #[test]
    fn normalize_aims_pointers_with_the_tip_on_the_hotspot() {
        // A pointer: one narrow tip near the top-left that widens into a wide
        // base. Its tip must land on the canvas centre (Roblox's hotspot).
        let mut img = solid(64, 64, (0, 0, 64, 64), [0, 0, 0, 0]);
        for y in 10..44u32 {
            let half = (y - 10) / 2;
            for x in (16 - half)..(17 + half) {
                let q = ((y * 64 + x) * 4) as usize;
                img.rgba[q..q + 4].copy_from_slice(&[255, 255, 255, 255]);
            }
        }
        let out = decode(&normalize_cursor(&encode(&img), 28).unwrap()).unwrap();
        assert_eq!(
            out.w % 2,
            0,
            "even canvas puts the hotspot on a pixel boundary"
        );
        let center = out.w as f32 / 2.0;
        let (sx0, sy0, sx1, _) = alpha_bbox(&out, 128).expect("solid pointer");
        let top: Vec<u32> = (sx0..sx1)
            .filter(|&x| out.rgba[((sy0 * out.w + x) * 4 + 3) as usize] >= 128)
            .collect();
        let tip_x = (top.iter().min().unwrap() + top.iter().max().unwrap() + 1) as f32 / 2.0;
        assert!(
            (tip_x - center).abs() <= 1.0,
            "pointer tip x {tip_x} sits on the hotspot {center}"
        );
        assert!(
            (sy0 as f32 - center).abs() <= 1.0,
            "pointer tip y {sy0} sits on the hotspot {center}"
        );
        // The whole pointer fits on the canvas below the hotspot.
        let (_, _, _, sy1) = alpha_bbox(&out, 8).unwrap();
        assert!(
            sy1 as f32 > center + 12.0 && sy1 <= out.h,
            "pointer body stays visible below the tip"
        );

        // Symmetric art (rings, dots, faces) stays centred on the hotspot.
        let ring = encode(&solid(64, 64, (12, 12, 52, 52), [120, 220, 255, 255]));
        let fitted = decode(&normalize_cursor(&ring, 28).unwrap()).unwrap();
        let c = fitted.w as f32 / 2.0;
        let (x0, y0, x1, y1) = alpha_bbox(&fitted, 8).unwrap();
        assert_eq!(
            (x0 + x1) as f32 / 2.0,
            c,
            "symmetric cursor stays centred horizontally"
        );
        assert_eq!(
            (y0 + y1) as f32 / 2.0,
            c,
            "symmetric cursor stays centred vertically"
        );

        // A classic stem arrow (tip on the shape's left edge, wide head, thin
        // stem below) also aims with its tip, not with its centre.
        let mut arrow = solid(64, 64, (0, 0, 64, 64), [0, 0, 0, 0]);
        for y in 8..40u32 {
            let right = if y < 28 { 8 + (y - 8) * 3 / 4 } else { 12 };
            for x in 8..=right {
                let q = ((y * 64 + x) * 4) as usize;
                arrow.rgba[q..q + 4].copy_from_slice(&[255, 255, 255, 255]);
            }
        }
        let arrow_out = decode(&normalize_cursor(&encode(&arrow), 28).unwrap()).unwrap();
        let ac = arrow_out.w as f32 / 2.0;
        let (ax0, ay0, ax1, _) = alpha_bbox(&arrow_out, 48).expect("solid arrow tip");
        let atop: Vec<u32> = (ax0..ax1)
            .filter(|&x| arrow_out.rgba[((ay0 * arrow_out.w + x) * 4 + 3) as usize] >= 48)
            .collect();
        let atip = (atop.iter().min().unwrap() + atop.iter().max().unwrap() + 1) as f32 / 2.0;
        assert!(
            (atip - ac).abs() <= 1.0,
            "stem arrow tip x {atip} sits on the hotspot {ac}"
        );
        assert!(
            (ay0 as f32 - ac).abs() <= 1.0,
            "stem arrow tip y {ay0} sits on the hotspot {ac}"
        );

        // A crosshair has a narrow top row too, but it stays thin at the
        // bottom: it must aim with its centre, where the lines cross.
        let mut cross = solid(64, 64, (0, 0, 64, 64), [0, 0, 0, 0]);
        for y in 6..58u32 {
            for x in 30..34u32 {
                let q = ((y * 64 + x) * 4) as usize;
                cross.rgba[q..q + 4].copy_from_slice(&[255, 255, 255, 255]);
            }
        }
        for y in 28..32u32 {
            for x in 14..50u32 {
                let q = ((y * 64 + x) * 4) as usize;
                cross.rgba[q..q + 4].copy_from_slice(&[255, 255, 255, 255]);
            }
        }
        let cross_out = decode(&normalize_cursor(&encode(&cross), 28).unwrap()).unwrap();
        let cc = cross_out.w as f32 / 2.0;
        let (cx0, cy0, cx1, cy1) = alpha_bbox(&cross_out, 128).expect("solid crosshair");
        assert_eq!(
            (cx0 + cx1) as f32 / 2.0,
            cc,
            "crosshair stays centred horizontally"
        );
        assert_eq!(
            (cy0 + cy1) as f32 / 2.0,
            cc,
            "crosshair stays centred vertically"
        );
    }

    #[test]
    fn normalize_ignores_a_faint_halo_when_sizing_the_solid_shape() {
        // A 20 px solid arrow inside a 100 px faint glow: old code shrank the
        // arrow to 20% of the target. The solid shape must now match the target.
        let mut img = solid(120, 120, (0, 0, 120, 120), [255, 255, 255, 12]);
        let (core, _) = (solid(120, 120, (50, 50, 70, 70), [255, 255, 255, 255]), 0);
        for y in 50..70 {
            for x in 50..70 {
                let q = ((y * 120 + x) * 4) as usize;
                img.rgba[q..q + 4].copy_from_slice(&core.rgba[q..q + 4]);
            }
        }
        let src = encode(&img);
        let out = decode(&normalize_cursor(&src, 24).unwrap()).unwrap();
        let (sx0, sy0, sx1, sy1) = alpha_bbox(&out, 128).expect("solid core stays visible");
        assert_eq!(
            (sx1 - sx0).max(sy1 - sy0),
            24,
            "solid shape matches the target size"
        );
        let (fx0, fy0, fx1, fy1) = alpha_bbox(&out, 4).unwrap();
        assert!(
            (fx1 - fx0).max(fy1 - fy0) > 60,
            "the faint halo is kept around the core"
        );
        assert!(out.w as u32 >= (fx1 - fx0).max(fy1 - fy0));
    }

    #[test]
    fn decodes_sub_byte_greyscale_png() {
        // 4 x 1, 1-bit greyscale: samples 1, 0, 1, 0 -> white, black, white, black.
        let raw = vec![0u8, 0b1010_0000];
        let mut z = vec![0x78, 0x01, 0x01, 0x02, 0x00, 0xFD, 0xFF, 0x00, 0xA0];
        z.extend_from_slice(&adler32(&raw).to_be_bytes());
        let mut png = SIG.to_vec();
        let mut ihdr = Vec::new();
        ihdr.extend_from_slice(&4u32.to_be_bytes());
        ihdr.extend_from_slice(&1u32.to_be_bytes());
        ihdr.extend_from_slice(&[1, 0, 0, 0, 0]);
        push_chunk(&mut png, b"IHDR", &ihdr);
        push_chunk(&mut png, b"IDAT", &z);
        push_chunk(&mut png, b"IEND", &[]);
        let img = decode(&png).expect("1-bit greyscale decodes");
        assert_eq!((img.w, img.h), (4, 1));
        assert_eq!(
            img.rgba,
            vec![255, 255, 255, 255, 0, 0, 0, 255, 255, 255, 255, 255, 0, 0, 0, 255]
        );
    }

    #[test]
    fn rejects_broken_and_hostile_pngs() {
        let img = solid(4, 4, (1, 1, 3, 3), [1, 2, 3, 255]);
        let mut png = encode(&img);
        assert!(decode(&png).is_some());
        assert!(decode(b"not a png").is_none());
        let cut = png.len() / 2;
        assert!(decode(&png[..cut]).is_none());
        // Flip a byte inside IDAT: CRC mismatch must reject it.
        let n = png.len();
        png[n - 20] ^= 0xFF;
        assert!(decode(&png).is_none());
        assert!(normalize_cursor(b"junk", 24).is_none());
    }

    #[test]
    fn bundled_cursor_gallery_decodes_and_normalizes() {
        // Every bundled cursor PNG must decode with this reader, and every
        // variant must normalize to the same visible size as Miden Aura.
        let aura = crate::assets::CURSORS[9].1;
        let aura_px = visible_px(aura).expect("Miden Aura decodes");
        assert!(
            (8..=32).contains(&aura_px),
            "unexpected cursor size {aura_px}"
        );
        for (name, png) in crate::assets::CURSOR_VARIANTS {
            assert!(decode(png).is_some(), "{name} must decode");
            let out = normalize_cursor(png, aura_px).unwrap_or_else(|| panic!("{name} normalizes"));
            assert!(crate::payload::is_png(&out), "{name} output is a valid PNG");
            let got = visible_px(&out).unwrap();
            assert!(
                (got as i32 - aura_px as i32).abs() <= 1,
                "{name}: {got} px vs {aura_px} px"
            );
            assert_eq!(decode(&out).unwrap().w, 32, "{name} fits the 32 px canvas");
        }
    }
}
