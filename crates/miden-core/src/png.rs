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
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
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

const LEN_BASE: [u16; 29] = [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];
const LEN_EXTRA: [u32; 29] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
const DIST_BASE: [u16; 30] = [1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577];
const DIST_EXTRA: [u32; 30] = [0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13];
const CL_ORDER: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];

fn inflate_huff(bits: &mut Bits, lit: &Huff, dist: &Huff, out: &mut Vec<u8>, limit: usize) -> Option<()> {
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
            palette = data[start..end].chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect();
        } else if kind == b"tRNS" {
            trns = data[start..end].to_vec();
            if ctype_of(header) == Some(0) && trns.len() >= 2 {
                trns_gray = Some(u16::from_be_bytes([trns[0], trns[1]]));
            }
            if ctype_of(header) == Some(2) && trns.len() >= 6 {
                trns_rgb = Some((u16::from_be_bytes([trns[0], trns[1]]), u16::from_be_bytes([trns[2], trns[3]]), u16::from_be_bytes([trns[4], trns[5]])));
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
        let prev: &[u8] = if y > 0 { &before[(y - 1) * stride..y * stride] } else { &[] };
        let row = &mut now[..stride];
        for x in 0..stride {
            let a = if x >= bpp { row[x - bpp] as i32 } else { 0 };
            let b = if y > 0 { prev[x] as i32 } else { 0 };
            let c = if y > 0 && x >= bpp { prev[x - bpp] as i32 } else { 0 };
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
                    rgba[q + 3] = if trns_rgb == Some((p[0] as u16, p[1] as u16, p[2] as u16)) { 0 } else { 255 };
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

/// Pixel size of an opaque-ish sample used for bilinear reads.
fn sample(img: &Image, x: i32, y: i32) -> (f32, f32, f32, f32) {
    let (x, y) = (x.clamp(0, img.w as i32 - 1), y.clamp(0, img.h as i32 - 1));
    let q = ((y as u32 * img.w + x as u32) * 4) as usize;
    let a = img.rgba[q + 3] as f32 / 255.0;
    // Premultiplied, so transparent neighbours never bleed dark edges in.
    (img.rgba[q] as f32 * a, img.rgba[q + 1] as f32 * a, img.rgba[q + 2] as f32 * a, a)
}

/// Rescale the visible content of `src_png` to a `target_px` square (longer
/// side) and center it on a clean transparent canvas. Used so every picked
/// cursor is exactly the same size as Miden's own cursor.
///
/// The solid shape (alpha >= 128) drives the scale when a very faint halo or
/// stray semi-transparent pixels (over 85% of visible pixels below alpha 48)
/// make the full alpha box much larger than the shape itself. Without that
/// guard a custom cursor with a faint halo shrinks to a speck next to Miden
/// Aura. The full shape, glow included, is kept on the canvas and centred on
/// the solid core. A normal soft glow keeps its full visible size.
pub fn normalize_cursor(src_png: &[u8], target_px: u32) -> Option<Vec<u8>> {
    let img = decode(src_png)?;
    let (fx0, fy0, fx1, fy1) = alpha_bbox(&img, ALPHA_CUT)?;
    let full_side = (fx1 - fx0).max(fy1 - fy0) as f32;
    let anchor = match alpha_bbox(&img, 128) {
        Some(s) => {
            let solid_side = (s.2 - s.0).max(s.3 - s.1) as f32;
            // Only a very faint halo (nearly all pixels under alpha 48) is
            // ignored. A regular soft glow keeps its full visible size.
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
            let faint = full_count > 0 && (full_count - soft_count) * 100 > full_count * 85;
            if faint && solid_side * 100.0 < full_side * 62.0 { s } else { (fx0, fy0, fx1, fy1) }
        }
        None => (fx0, fy0, fx1, fy1),
    };
    let fw = (fx1 - fx0) as f32;
    let fh = (fy1 - fy0) as f32;
    let aw = (anchor.2 - anchor.0) as f32;
    let ah = (anchor.3 - anchor.1) as f32;
    let target = target_px.clamp(8, 96);
    let k = target as f32 / aw.max(ah);
    let dw = ((fw * k).round() as u32).max(1);
    let dh = ((fh * k).round() as u32).max(1);
    let canvas = (target + 4).max(32).max(dw + 4).max(dh + 4).min(192);
    let acx = (anchor.0 + anchor.2) as f32 / 2.0;
    let acy = (anchor.1 + anchor.3) as f32 / 2.0;
    let ox = (canvas as f32 / 2.0 - (acx - fx0 as f32) * k).round() as i32;
    let oy = (canvas as f32 / 2.0 - (acy - fy0 as f32) * k).round() as i32;
    let mut out = Image { w: canvas, h: canvas, rgba: vec![0u8; (canvas * canvas * 4) as usize] };
    for dy in 0..dh {
        let ty = oy + dy as i32;
        if ty < 0 || ty >= canvas as i32 {
            continue;
        }
        // Destination pixel center mapped into the cropped source rect.
        let sy = fy0 as f32 + (dy as f32 + 0.5) * fh / dh as f32 - 0.5;
        let iy = sy.floor() as i32;
        let fy = sy - iy as f32;
        for dx in 0..dw {
            let tx = ox + dx as i32;
            if tx < 0 || tx >= canvas as i32 {
                continue;
            }
            let sx = fx0 as f32 + (dx as f32 + 0.5) * fw / dw as f32 - 0.5;
            let ix = sx.floor() as i32;
            let fx = sx - ix as f32;
            let p00 = sample(&img, ix, iy);
            let p10 = sample(&img, ix + 1, iy);
            let p01 = sample(&img, ix, iy + 1);
            let p11 = sample(&img, ix + 1, iy + 1);
            let mix = |a: f32, b: f32, c: f32, d: f32| (a * (1.0 - fx) + b * fx) * (1.0 - fy) + (c * (1.0 - fx) + d * fx) * fy;
            let pr = mix(p00.0, p10.0, p01.0, p11.0);
            let pg = mix(p00.1, p10.1, p01.1, p11.1);
            let pb = mix(p00.2, p10.2, p01.2, p11.2);
            let pa = mix(p00.3, p10.3, p01.3, p11.3);
            let q = ((ty as u32 * canvas + tx as u32) * 4) as usize;
            if pa > 0.002 {
                out.rgba[q] = ((pr / pa).clamp(0.0, 255.0)).round() as u8;
                out.rgba[q + 1] = ((pg / pa).clamp(0.0, 255.0)).round() as u8;
                out.rgba[q + 2] = ((pb / pa).clamp(0.0, 255.0)).round() as u8;
                out.rgba[q + 3] = (pa * 255.0).clamp(0.0, 255.0).round() as u8;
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
        assert_eq!((norm.w, norm.h), (32, 32), "default size uses a 32 px canvas");
        let (x0, y0, x1, y1) = alpha_bbox(&norm, 8).unwrap();
        assert_eq!(x1 - x0, 28, "visible width matches the target");
        assert_eq!(y1 - y0, 19, "aspect ratio is kept (28 * 20 / 30)");
        assert!(x0 >= 1 && x1 <= 31 && y0 >= 4 && y1 <= 28);
        assert!((x0 as i32 - (32 - (x1 - x0) as i32) / 2).abs() <= 1, "centered horizontally");

        // A larger target grows the canvas so nothing is clipped.
        let big = decode(&normalize_cursor(&src, 48).unwrap()).unwrap();
        let (bx0, _, bx1, _) = alpha_bbox(&big, 8).unwrap();
        assert_eq!((big.w, big.h), (52, 52));
        assert_eq!(bx1 - bx0, 48);

        // Tiny cursor content upscales to the same visible size.
        let tiny = encode(&solid(16, 16, (4, 4, 10, 10), [10, 10, 10, 255]));
        let up = decode(&normalize_cursor(&tiny, 28).unwrap()).unwrap();
        let (ux0, uy0, ux1, uy1) = alpha_bbox(&up, 8).unwrap();
        assert!((ux1 - ux0).max(uy1 - uy0) == 28 && (ux1 - ux0) == (uy1 - uy0));
        assert_eq!(alpha_bbox(&up, 8).is_some(), true);
        let _ = uy0;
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
        assert_eq!((sx1 - sx0).max(sy1 - sy0), 24, "solid shape matches the target size");
        let (fx0, fy0, fx1, fy1) = alpha_bbox(&out, 4).unwrap();
        assert!((fx1 - fx0).max(fy1 - fy0) > 60, "the faint halo is kept around the core");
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
        assert_eq!(img.rgba, vec![255, 255, 255, 255, 0, 0, 0, 255, 255, 255, 255, 255, 0, 0, 0, 255]);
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
        assert!((8..=32).contains(&aura_px), "unexpected cursor size {aura_px}");
        for (name, png) in crate::assets::CURSOR_VARIANTS {
            assert!(decode(png).is_some(), "{name} must decode");
            let out = normalize_cursor(png, aura_px).unwrap_or_else(|| panic!("{name} normalizes"));
            assert!(crate::payload::is_png(&out), "{name} output is a valid PNG");
            let got = visible_px(&out).unwrap();
            assert!((got as i32 - aura_px as i32).abs() <= 1, "{name}: {got} px vs {aura_px} px");
            let _ = &got;
            assert_eq!(decode(&out).unwrap().w, 32, "{name} fits the 32 px canvas");
        }
    }
}
