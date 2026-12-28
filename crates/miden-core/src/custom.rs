//! Miden-styled Roblox assets generated at optimize time: the emote wheel
//! textures (dark glass, mint and violet, Miden mark in the centre) and the
//! spawn ForceField bubble textures. Nothing is embedded except the existing
//! 256 px Miden mark; everything else is drawn and compressed here, so the
//! textures cost bytes on disk and almost nothing in Miden.exe.

use crate::assets;
use crate::png::{self, Image};

/// Text hidden in the PNG `Software` text chunk of every generated emote
/// texture. `verify` checks it instead of re-rendering the art.
pub const EMOTE_MARKER: &str = "MidenEmoteV1";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EmoteKind {
    CircleBackground,
    SegmentedCircle,
    SelectedGradient,
    SelectedLine,
    EditorWheel,
    EditorHighlight,
}

#[derive(Clone, Copy, Debug)]
pub struct EmoteSpec {
    pub rel: &'static str,
    pub kind: EmoteKind,
    pub w: u32,
    pub h: u32,
}

pub const EMOTE_SPECS: &[EmoteSpec] = &[
    // Large (desktop wheel)
    EmoteSpec { rel: "Large/CircleBackground.png", kind: EmoteKind::CircleBackground, w: 400, h: 400 },
    EmoteSpec { rel: "Large/CircleBackground@2x.png", kind: EmoteKind::CircleBackground, w: 800, h: 800 },
    EmoteSpec { rel: "Large/CircleBackground@3x.png", kind: EmoteKind::CircleBackground, w: 1200, h: 1200 },
    EmoteSpec { rel: "Large/SegmentedCircle.png", kind: EmoteKind::SegmentedCircle, w: 400, h: 400 },
    EmoteSpec { rel: "Large/SegmentedCircle@2x.png", kind: EmoteKind::SegmentedCircle, w: 800, h: 800 },
    EmoteSpec { rel: "Large/SegmentedCircle@3x.png", kind: EmoteKind::SegmentedCircle, w: 1200, h: 1200 },
    EmoteSpec { rel: "Large/SelectedGradient.png", kind: EmoteKind::SelectedGradient, w: 183, h: 141 },
    EmoteSpec { rel: "Large/SelectedGradient@2x.png", kind: EmoteKind::SelectedGradient, w: 365, h: 281 },
    EmoteSpec { rel: "Large/SelectedGradient@3x.png", kind: EmoteKind::SelectedGradient, w: 548, h: 422 },
    EmoteSpec { rel: "Large/SelectedLine.png", kind: EmoteKind::SelectedLine, w: 11, h: 67 },
    EmoteSpec { rel: "Large/SelectedLine@2x.png", kind: EmoteKind::SelectedLine, w: 22, h: 134 },
    EmoteSpec { rel: "Large/SelectedLine@3x.png", kind: EmoteKind::SelectedLine, w: 33, h: 201 },
    // Small (compact wheel)
    EmoteSpec { rel: "Small/CircleBackground.png", kind: EmoteKind::CircleBackground, w: 300, h: 300 },
    EmoteSpec { rel: "Small/CircleBackground@2x.png", kind: EmoteKind::CircleBackground, w: 600, h: 600 },
    EmoteSpec { rel: "Small/CircleBackground@3x.png", kind: EmoteKind::CircleBackground, w: 900, h: 900 },
    EmoteSpec { rel: "Small/SegmentedCircle.png", kind: EmoteKind::SegmentedCircle, w: 300, h: 300 },
    EmoteSpec { rel: "Small/SegmentedCircle@2x.png", kind: EmoteKind::SegmentedCircle, w: 600, h: 600 },
    EmoteSpec { rel: "Small/SegmentedCircle@3x.png", kind: EmoteKind::SegmentedCircle, w: 900, h: 900 },
    EmoteSpec { rel: "Small/SelectedGradient.png", kind: EmoteKind::SelectedGradient, w: 138, h: 106 },
    EmoteSpec { rel: "Small/SelectedGradient@2x.png", kind: EmoteKind::SelectedGradient, w: 275, h: 212 },
    EmoteSpec { rel: "Small/SelectedGradient@3x.png", kind: EmoteKind::SelectedGradient, w: 412, h: 318 },
    EmoteSpec { rel: "Small/SelectedLine.png", kind: EmoteKind::SelectedLine, w: 8, h: 50 },
    EmoteSpec { rel: "Small/SelectedLine@2x.png", kind: EmoteKind::SelectedLine, w: 16, h: 100 },
    EmoteSpec { rel: "Small/SelectedLine@3x.png", kind: EmoteKind::SelectedLine, w: 24, h: 150 },
    // Editor wheel in the Avatar editor
    EmoteSpec { rel: "Editor/Large/Wheel.png", kind: EmoteKind::EditorWheel, w: 151, h: 150 },
    EmoteSpec { rel: "Editor/Large/Wheel@2x.png", kind: EmoteKind::EditorWheel, w: 301, h: 300 },
    EmoteSpec { rel: "Editor/Large/Wheel@3x.png", kind: EmoteKind::EditorWheel, w: 451, h: 450 },
    EmoteSpec { rel: "Editor/Large/OrangeHighlight.png", kind: EmoteKind::EditorHighlight, w: 43, h: 58 },
    EmoteSpec { rel: "Editor/Large/OrangeHighlight@2x.png", kind: EmoteKind::EditorHighlight, w: 85, h: 115 },
    EmoteSpec { rel: "Editor/Large/OrangeHighlight@3x.png", kind: EmoteKind::EditorHighlight, w: 127, h: 171 },
    EmoteSpec { rel: "Editor/Small/Wheel.png", kind: EmoteKind::EditorWheel, w: 116, h: 116 },
    EmoteSpec { rel: "Editor/Small/Wheel@2x.png", kind: EmoteKind::EditorWheel, w: 231, h: 230 },
    EmoteSpec { rel: "Editor/Small/Wheel@3x.png", kind: EmoteKind::EditorWheel, w: 346, h: 346 },
    EmoteSpec { rel: "Editor/Small/OrangeHighlight.png", kind: EmoteKind::EditorHighlight, w: 33, h: 45 },
    EmoteSpec { rel: "Editor/Small/OrangeHighlight@2x.png", kind: EmoteKind::EditorHighlight, w: 65, h: 88 },
    EmoteSpec { rel: "Editor/Small/OrangeHighlight@3x.png", kind: EmoteKind::EditorHighlight, w: 98, h: 131 },
];

/// Console-only emote wheel folder (TenFoot) is not used by the desktop
/// player and is erased together with the matching editor folder.
pub const EMOTE_JUNK_SUBDIRS: &[&str] = &["TenFoot", "Editor/TenFoot"];

/// Names of the spawn ForceField bubble textures.
pub const FORCEFIELD_FILES: &[&str] = &["forcefield_glow_main.dds", "forcefield_vortex_main.dds"];

/// True when a PNG was written by this module.
pub fn has_emote_marker(bytes: &[u8]) -> bool {
    let needle = EMOTE_MARKER.as_bytes();
    bytes.windows(needle.len()).any(|w| w == needle)
}

fn clamp01(v: f32) -> f32 {
    v.clamp(0.0, 1.0)
}

fn mix3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = clamp01(t);
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = clamp01((x - e0) / (e1 - e0));
    t * t * (3.0 - 2.0 * t)
}

fn gradient(t: f32) -> [f32; 3] {
    let mint = [0.353, 0.851, 0.541];
    let teal = [0.561, 0.890, 0.816];
    let violet = [0.761, 0.651, 1.0];
    let t = clamp01(t);
    if t < 0.5 {
        mix3(mint, teal, t * 2.0)
    } else {
        mix3(teal, violet, (t - 0.5) * 2.0)
    }
}

fn logo_image() -> &'static Image {
    static LOGO: std::sync::OnceLock<Image> = std::sync::OnceLock::new();
    LOGO.get_or_init(|| png::decode(assets::LOGO_PNG).unwrap_or(Image { w: 1, h: 1, rgba: vec![0, 0, 0, 0] }))
}

fn logo_alpha(logo: &Image, u: f32, v: f32) -> f32 {
    if u < 0.0 || v < 0.0 || u >= 1.0 || v >= 1.0 {
        return 0.0;
    }
    let fx = u * (logo.w as f32 - 1.0);
    let fy = v * (logo.h as f32 - 1.0);
    let x0 = fx.floor() as u32;
    let y0 = fy.floor() as u32;
    let x1 = (x0 + 1).min(logo.w - 1);
    let y1 = (y0 + 1).min(logo.h - 1);
    let tx = fx - x0 as f32;
    let ty = fy - y0 as f32;
    let a = |x: u32, y: u32| logo.rgba[((y * logo.w + x) * 4 + 3) as usize] as f32 / 255.0;
    let top = a(x0, y0) * (1.0 - tx) + a(x1, y0) * tx;
    let bot = a(x0, y1) * (1.0 - tx) + a(x1, y1) * tx;
    clamp01(top * (1.0 - ty) + bot * ty)
}

/// Premultiplied RGBA accumulators for one pixel.
struct Layer {
    r: f32,
    g: f32,
    b: f32,
    a: f32,
}

impl Layer {
    fn new() -> Self {
        Self { r: 0.0, g: 0.0, b: 0.0, a: 0.0 }
    }

    /// Source-over a straight colour with alpha `a`.
    fn over(&mut self, c: [f32; 3], a: f32) {
        let a = clamp01(a);
        if a <= 0.0 {
            return;
        }
        let k = 1.0 - a;
        self.r = c[0] * a + self.r * k;
        self.g = c[1] * a + self.g * k;
        self.b = c[2] * a + self.b * k;
        self.a = a + self.a * k;
    }

    /// Additive glow: brightens without hiding what is below.
    fn glow(&mut self, c: [f32; 3], a: f32) {
        let a = clamp01(a);
        if a <= 0.0 {
            return;
        }
        self.r = (self.r + c[0] * a * (1.0 - self.a * 0.6)).min(1.0);
        self.g = (self.g + c[1] * a * (1.0 - self.a * 0.6)).min(1.0);
        self.b = (self.b + c[2] * a * (1.0 - self.a * 0.6)).min(1.0);
        self.a = (self.a + a * (1.0 - self.a)).min(1.0);
    }

    fn write(&self, rgba: &mut [u8], idx: usize) {
        let a = clamp01(self.a);
        if a < 0.004 {
            rgba[idx..idx + 4].copy_from_slice(&[0, 0, 0, 0]);
            return;
        }
        rgba[idx] = ((self.r / a).clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        rgba[idx + 1] = ((self.g / a).clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        rgba[idx + 2] = ((self.b / a).clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        rgba[idx + 3] = (a * 255.0 + 0.5) as u8;
    }
}

const SPOKES: [(f32, f32); 8] = [
    (0.923_879_5, 0.382_683_43),
    (0.382_683_43, 0.923_879_5),
    (-0.382_683_43, 0.923_879_5),
    (-0.923_879_5, 0.382_683_43),
    (-0.923_879_5, -0.382_683_43),
    (-0.382_683_43, -0.923_879_5),
    (0.382_683_43, -0.923_879_5),
    (0.923_879_5, -0.382_683_43),
];

/// Dark glass disc rim shared by the background circle and the editor wheel.
fn draw_disc(layer: &mut Layer, dx: f32, dy: f32, s: f32, radius: f32) {
    let dist = (dx * dx + dy * dy).sqrt();
    let cov = clamp01(radius - dist + 0.5);
    if cov <= 0.0 {
        return;
    }
    // Flat dark glass base: cheap to compress, calm behind the emotes.
    layer.over([0.048, 0.058, 0.088], 0.93 * cov);
    // Rim ring, mint to violet around the circle, with a thin inner glow.
    let rim_w = (s * 0.013).max(2.0);
    let rim_cov = clamp01(rim_w * 0.5 + 0.5 - (dist - (radius - rim_w * 0.5)).abs());
    let ang = dy.atan2(dx);
    let rim_col = mix3([0.353, 0.851, 0.541], [0.761, 0.651, 1.0], 0.5 + 0.5 * (ang - 0.6).sin());
    layer.over(rim_col, rim_cov * 0.85 * cov);
    let rim_glow = (-((dist - (radius - rim_w * 2.2)) / (s * 0.018)).powi(2)).exp();
    layer.over(rim_col, rim_glow * 0.22 * cov);
}

/// Spokes between the eight emotes: bright at the centre, fading outward.
fn draw_spokes(layer: &mut Layer, dx: f32, dy: f32, s: f32, radius: f32, inner: f32) {
    let dist = (dx * dx + dy * dy).sqrt();
    if dist < inner - 1.0 || dist > radius + 1.0 {
        return;
    }
    let fade_start = s * 0.30;
    let fade_end = radius * 0.985;
    let fade = if dist <= fade_start {
        1.0
    } else {
        clamp01((fade_end - dist) / (fade_end - fade_start))
    };
    if fade <= 0.0 {
        return;
    }
    let core_w = (s * 0.0032).max(1.3);
    let glow_w = (s * 0.010).max(3.0);
    let col = gradient(clamp01((dist - inner) / (radius - inner)) * 0.8 + 0.1);
    for (ux, uy) in SPOKES {
        let perp = (dx * uy - dy * ux).abs();
        if perp > glow_w * 2.2 {
            continue;
        }
        let core = clamp01(core_w * 0.5 + 0.5 - perp);
        let glow = (-(perp / glow_w).powi(2)).exp();
        layer.glow(col, glow * 0.24 * fade);
        layer.over(mix3(col, [1.0, 1.0, 1.0], 0.18), core * 0.92 * fade);
    }
}

/// Dark centre medallion with the Miden mark.
fn draw_center(layer: &mut Layer, dx: f32, dy: f32, s: f32, hole_r: f32) {
    let dist = (dx * dx + dy * dy).sqrt();
    let cov = clamp01(hole_r - dist + 0.5);
    if cov <= 0.0 {
        return;
    }
    // Flat dark medallion with a gradient ring and the Miden mark.
    layer.over([0.030, 0.038, 0.058], 0.97 * cov);
    let ang = dy.atan2(dx);
    let ring_col = mix3([0.353, 0.851, 0.541], [0.761, 0.651, 1.0], 0.5 + 0.5 * (ang + 0.4).sin());
    let ring_w = (s * 0.008).max(1.6);
    let ring_cov = clamp01(ring_w * 0.5 + 0.5 - (dist - (hole_r - ring_w * 0.6)).abs());
    layer.over(ring_col, ring_cov * 0.9 * cov);
    // Miden mark.
    let logo = logo_image();
    let l = s * 0.43;
    let u = (dx + l * 0.5) / l;
    let v = (dy + l * 0.5) / l;
    let a = logo_alpha(logo, u, v);
    if a > 0.0 {
        layer.over([0.957, 0.985, 0.965], a * 0.98 * cov);
    }
}

fn render_wheel_like(kind: EmoteKind, w: u32, h: u32) -> Image {
    let mut img = Image { w, h, rgba: vec![0; (w as usize) * (h as usize) * 4] };
    let wf = w as f32;
    let hf = h as f32;
    let s = wf.min(hf);
    let cx = wf * 0.5;
    let cy = hf * 0.5;
    let radius = s * 0.5 - 0.5;
    let hole_r = s * 0.2325;
    for y in 0..h {
        let dy = y as f32 + 0.5 - cy;
        for x in 0..w {
            let dx = x as f32 + 0.5 - cx;
            let mut layer = Layer::new();
            match kind {
                EmoteKind::CircleBackground => {
                    draw_disc(&mut layer, dx, dy, s, radius);
                    draw_center(&mut layer, dx, dy, s, hole_r);
                }
                EmoteKind::SegmentedCircle => {
                    draw_spokes(&mut layer, dx, dy, s, radius, hole_r);
                    draw_center(&mut layer, dx, dy, s, hole_r);
                }
                EmoteKind::EditorWheel => {
                    draw_disc(&mut layer, dx, dy, s, radius);
                    draw_spokes(&mut layer, dx, dy, s, radius, hole_r);
                    draw_center(&mut layer, dx, dy, s, hole_r);
                }
                _ => {}
            }
            layer.write(&mut img.rgba, ((y * w + x) * 4) as usize);
        }
    }
    img
}

fn render_selected_gradient(w: u32, h: u32) -> Image {
    let mut img = Image { w, h, rgba: vec![0; (w as usize) * (h as usize) * 4] };
    let wf = w as f32;
    let hf = h as f32;
    let r = wf.min(hf) * 0.34;
    for y in 0..h {
        let yf = y as f32 + 0.5;
        for x in 0..w {
            let xf = x as f32 + 0.5;
            let qx = (xf - wf * 0.5).abs() - (wf * 0.5 - r);
            let qy = (yf - hf * 0.5).abs() - (hf * 0.5 - r);
            let ox = qx.max(0.0);
            let oy = qy.max(0.0);
            let sd = (ox * ox + oy * oy).sqrt() + qx.max(qy).min(0.0) - r;
            let cov = clamp01(0.5 - sd);
            if cov <= 0.0 {
                continue;
            }
            let nx = xf / wf;
            let col = gradient(nx);
            let radial = ((xf - wf * 0.35).powi(2) / (wf * 0.62).powi(2) + (yf - hf * 0.5).powi(2) / (hf * 0.62).powi(2)).sqrt();
            let a = (0.34 * (1.0 - radial * 0.75).clamp(0.25, 1.0)) * cov;
            let mut layer = Layer::new();
            layer.over(col, a);
            layer.write(&mut img.rgba, ((y * w + x) * 4) as usize);
        }
    }
    img
}

fn render_selected_line(w: u32, h: u32) -> Image {
    let mut img = Image { w, h, rgba: vec![0; (w as usize) * (h as usize) * 4] };
    let wf = w as f32;
    let hf = h as f32;
    let cx = wf * 0.5;
    for y in 0..h {
        let v = (y as f32 + 0.5) / hf;
        let fade = (std::f32::consts::PI * v).sin().max(0.0).powf(0.65);
        let col = gradient(v);
        for x in 0..w {
            let dx = (x as f32 + 0.5 - cx).abs();
            let core_w = (wf * 0.16).max(1.0);
            let core = clamp01(core_w * 0.5 + 0.5 - dx);
            let glow_w = (wf * 0.30).max(1.2);
            let glow = (-(dx / glow_w).powi(2)).exp();
            let mut layer = Layer::new();
            layer.glow(col, glow * 0.40 * fade);
            layer.over(mix3(col, [1.0, 1.0, 1.0], 0.30), core * 0.92 * fade);
            layer.write(&mut img.rgba, ((y * w + x) * 4) as usize);
        }
    }
    img
}

fn recolor_original(kind: EmoteKind, orig: &[u8]) -> Option<Vec<u8>> {
    let img = png::decode(orig)?;
    if img.w == 0 || img.h == 0 {
        return None;
    }
    let mut out = Image { w: img.w, h: img.h, rgba: vec![0; img.rgba.len()] };
    let wf = img.w as f32;
    let hf = img.h as f32;
    for y in 0..img.h {
        for x in 0..img.w {
            let i = ((y * img.w + x) * 4) as usize;
            let a = img.rgba[i + 3];
            if a == 0 {
                continue;
            }
            let t = match kind {
                EmoteKind::SelectedLine => (y as f32 + 0.5) / hf,
                EmoteKind::EditorHighlight => ((x as f32 + 0.5) / wf) * 0.45 + ((y as f32 + 0.5) / hf) * 0.55,
                _ => (x as f32 + 0.5) / wf,
            };
            let col = gradient(t);
            out.rgba[i] = (col[0] * 255.0 + 0.5) as u8;
            out.rgba[i + 1] = (col[1] * 255.0 + 0.5) as u8;
            out.rgba[i + 2] = (col[2] * 255.0 + 0.5) as u8;
            out.rgba[i + 3] = a;
        }
    }
    Some(out.rgba).map(|rgba| encode_png(&Image { w: img.w, h: img.h, rgba }, EMOTE_MARKER))
}

/// Render one emote texture. `original` is Roblox's PNG when it is still on
/// disk: its alpha silhouette is recoloured so the highlight shapes line up
/// with Roblox's slots exactly.
pub fn render_emote(kind: EmoteKind, w: u32, h: u32, original: Option<&[u8]>) -> Vec<u8> {
    if matches!(kind, EmoteKind::SelectedGradient | EmoteKind::SelectedLine | EmoteKind::EditorHighlight) {
        if let Some(orig) = original {
            if let Some(bytes) = recolor_original(kind, orig) {
                return bytes;
            }
        }
    }
    let img = match kind {
        EmoteKind::CircleBackground | EmoteKind::SegmentedCircle | EmoteKind::EditorWheel => render_wheel_like(kind, w, h),
        EmoteKind::SelectedGradient => render_selected_gradient(w, h),
        EmoteKind::SelectedLine => render_selected_line(w, h),
        EmoteKind::EditorHighlight => render_selected_gradient(w, h),
    };
    match kind {
        // The big wheels are flat glass, gradient rings and the mark: an
        // indexed palette keeps them tiny with no visible loss.
        EmoteKind::CircleBackground | EmoteKind::SegmentedCircle | EmoteKind::EditorWheel => {
            encode_png_palette(&img, EMOTE_MARKER).unwrap_or_else(|| encode_png(&img, EMOTE_MARKER))
        }
        _ => encode_png(&img, EMOTE_MARKER),
    }
}

// ---------- PNG writer with a small fixed-Huffman deflate compressor ----------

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

struct BitWriter {
    out: Vec<u8>,
    buf: u64,
    len: u32,
}

impl BitWriter {
    fn new() -> Self {
        Self { out: Vec::new(), buf: 0, len: 0 }
    }

    fn bits(&mut self, value: u32, count: u32) {
        self.buf |= (value as u64) << self.len;
        self.len += count;
        while self.len >= 8 {
            self.out.push((self.buf & 0xFF) as u8);
            self.buf >>= 8;
            self.len -= 8;
        }
    }

    /// Deflate Huffman codes go out most-significant bit first.
    fn huff(&mut self, code: u32, count: u32) {
        let rev = code.reverse_bits() >> (32 - count);
        self.bits(rev, count);
    }

    fn finish(mut self) -> Vec<u8> {
        if self.len > 0 {
            self.out.push((self.buf & 0xFF) as u8);
        }
        self.out
    }
}

fn fixed_lit(bw: &mut BitWriter, sym: u32) {
    if sym <= 143 {
        bw.huff(0b0011_0000 + sym, 8);
    } else if sym <= 255 {
        bw.huff(0b1_1001_0000 + (sym - 144), 9);
    } else if sym <= 279 {
        bw.huff(sym - 256, 7);
    } else {
        bw.huff(0b1100_0000 + (sym - 280), 8);
    }
}

const LEN_BASE: [usize; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258,
];
const LEN_EXTRA: [u32; 29] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
const DIST_BASE: [usize; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DIST_EXTRA: [u32; 30] = [0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13];

fn deflate_fixed(raw: &[u8]) -> Vec<u8> {
    let n = raw.len();
    let mut bw = BitWriter::new();
    bw.bits(1, 1); // BFINAL
    bw.bits(1, 2); // BTYPE = fixed Huffman
    const HASH_SIZE: usize = 1 << 15;
    let mut head = vec![-1i32; HASH_SIZE];
    let mut prev = vec![-1i32; 1 << 15];
    let hash = |i: usize| (((raw[i] as usize) << 10) ^ ((raw[i + 1] as usize) << 5) ^ (raw[i + 2] as usize)) & (HASH_SIZE - 1);
    let insert = |i: usize, head: &mut Vec<i32>, prev: &mut Vec<i32>| {
        if i + 2 < n {
            let h = hash(i);
            prev[i & 0x7FFF] = head[h];
            head[h] = i as i32;
        }
    };
    let mut i = 0usize;
    while i < n {
        let mut best_len = 0usize;
        let mut best_dist = 0usize;
        if i + 2 < n {
            let h = hash(i);
            let mut cur = head[h];
            let mut chain = 0;
            let max_len = 258.min(n - i);
            while cur >= 0 && chain < 24 {
                let c = cur as usize;
                let d = i.saturating_sub(c);
                if d == 0 || d > 0x8000 {
                    break;
                }
                if raw[c] == raw[i] && raw[c + best_len.min(max_len - 1)] == raw[i + best_len.min(max_len - 1)] {
                    let mut l = 0usize;
                    while l < max_len && raw[c + l] == raw[i + l] {
                        l += 1;
                    }
                    if l > best_len {
                        best_len = l;
                        best_dist = d;
                        if l >= 192 {
                            break;
                        }
                    }
                }
                cur = prev[c & 0x7FFF];
                chain += 1;
            }
        }
        if best_len >= 3 {
            let mut idx = 0usize;
            for k in 0..29 {
                if LEN_BASE[k] <= best_len {
                    idx = k;
                }
            }
            fixed_lit(&mut bw, 257 + idx as u32);
            if LEN_EXTRA[idx] > 0 {
                bw.bits((best_len - LEN_BASE[idx]) as u32, LEN_EXTRA[idx]);
            }
            let d = best_dist;
            let mut di = 0usize;
            for k in 0..30 {
                if DIST_BASE[k] <= d {
                    di = k;
                }
            }
            bw.huff(di as u32, 5);
            if DIST_EXTRA[di] > 0 {
                bw.bits((d - DIST_BASE[di]) as u32, DIST_EXTRA[di]);
            }
            for j in i..(i + best_len).min(n) {
                insert(j, &mut head, &mut prev);
            }
            i += best_len;
        } else {
            fixed_lit(&mut bw, raw[i] as u32);
            insert(i, &mut head, &mut prev);
            i += 1;
        }
    }
    fixed_lit(&mut bw, 256);
    bw.finish()
}

fn push_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let crc = crc32(&out[start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

struct QBox {
    items: Vec<(u32, u32)>,
    count: u64,
}

fn qchan(c: u32, ch: usize) -> u8 {
    match ch {
        0 => (c >> 24) as u8,
        1 => (c >> 16) as u8,
        2 => (c >> 8) as u8,
        _ => c as u8,
    }
}

/// Compressed indexed-colour PNG (palette + tRNS alpha), quantised by median
/// cut to at most 256 entries. Wheel art compresses about five times smaller
/// than truecolour RGBA, so the light build stays light.
fn encode_png_palette(img: &Image, marker: &str) -> Option<Vec<u8>> {
    use std::collections::HashMap;
    let mut hist: HashMap<u32, u32> = HashMap::new();
    for p in img.rgba.chunks_exact(4) {
        if p[3] == 0 {
            continue;
        }
        let c = ((p[0] as u32) << 24) | ((p[1] as u32) << 16) | ((p[2] as u32) << 8) | p[3] as u32;
        *hist.entry(c).or_insert(0) += 1;
    }
    let mut boxes: Vec<QBox> = Vec::new();
    if !hist.is_empty() {
        let count: u64 = hist.values().map(|&n| n as u64).sum();
        boxes.push(QBox { items: hist.into_iter().collect(), count });
    }
    while boxes.len() < 255 {
        let mut pick: Option<(usize, usize, u64)> = None;
        for (bi, b) in boxes.iter().enumerate() {
            if b.items.len() < 2 {
                continue;
            }
            let mut mn = [255u8; 4];
            let mut mx = [0u8; 4];
            for &(c, _) in &b.items {
                for ch in 0..4 {
                    let v = qchan(c, ch);
                    mn[ch] = mn[ch].min(v);
                    mx[ch] = mx[ch].max(v);
                }
            }
            let mut range = 0u8;
            let mut rch = 0usize;
            for ch in 0..4 {
                let r = mx[ch].saturating_sub(mn[ch]);
                if r > range {
                    range = r;
                    rch = ch;
                }
            }
            if range == 0 {
                continue;
            }
            let score = range as u64 * b.count;
            if pick.map(|p| score > p.2).unwrap_or(true) {
                pick = Some((bi, rch, score));
            }
        }
        let Some((bi, rch, _)) = pick else { break };
        let mut items = boxes.swap_remove(bi).items;
        items.sort_by_key(|&(c, _)| qchan(c, rch));
        let total: u64 = items.iter().map(|&(_, n)| n as u64).sum();
        let mut acc = 0u64;
        let mut split = items.len() - 1;
        for (i, &(_, n)) in items.iter().enumerate() {
            acc += n as u64;
            if acc * 2 >= total && i + 1 < items.len() {
                split = i + 1;
                break;
            }
        }
        let split = split.clamp(1, items.len() - 1);
        let right = items.split_off(split);
        let left_count: u64 = items.iter().map(|&(_, n)| n as u64).sum();
        let right_count: u64 = right.iter().map(|&(_, n)| n as u64).sum();
        boxes.push(QBox { items, count: left_count });
        boxes.push(QBox { items: right, count: right_count });
    }

    // Index 0 is transparent; each median-cut box becomes one entry.
    let mut palette: Vec<[u8; 3]> = vec![[0, 0, 0]];
    let mut alphas: Vec<u8> = vec![0];
    let mut map: HashMap<u32, u8> = HashMap::new();
    for b in &boxes {
        let mut sum = [0f64; 4];
        for &(c, n) in &b.items {
            let n = n as f64;
            for ch in 0..4 {
                sum[ch] += qchan(c, ch) as f64 * n;
            }
        }
        let cnt = b.count.max(1) as f64;
        let col = [
            (sum[0] / cnt + 0.5) as u8,
            (sum[1] / cnt + 0.5) as u8,
            (sum[2] / cnt + 0.5) as u8,
            (sum[3] / cnt + 0.5).clamp(1.0, 255.0) as u8,
        ];
        if palette.len() >= 256 {
            return None;
        }
        let idx = palette.len() as u8;
        palette.push([col[0], col[1], col[2]]);
        alphas.push(col[3]);
        for &(c, _) in &b.items {
            map.insert(c, idx);
        }
    }

    let w = img.w as usize;
    let h = img.h as usize;
    let mut idx = vec![0u8; w * h];
    for (i, p) in img.rgba.chunks_exact(4).enumerate() {
        if p[3] == 0 {
            continue;
        }
        let c = ((p[0] as u32) << 24) | ((p[1] as u32) << 16) | ((p[2] as u32) << 8) | p[3] as u32;
        idx[i] = *map.get(&c)?;
    }
    let score = |row: &[u8]| -> u64 { row.iter().map(|&b| (b as i8).unsigned_abs() as u64).sum() };
    let mut raw = Vec::with_capacity((w + 1) * h);
    let mut cand = [Vec::with_capacity(w), Vec::with_capacity(w), Vec::with_capacity(w), Vec::with_capacity(w), Vec::with_capacity(w)];
    for y in 0..h {
        let row = &idx[y * w..(y + 1) * w];
        let up = if y > 0 { Some(&idx[(y - 1) * w..y * w]) } else { None };
        for buf in cand.iter_mut() {
            buf.clear();
        }
        for x in 0..w {
            let cur = row[x];
            let left = if x > 0 { row[x - 1] } else { 0 };
            let b = up.map(|u| u[x]).unwrap_or(0);
            let c = if x > 0 { up.map(|u| u[x - 1]).unwrap_or(0) } else { 0 };
            cand[0].push(cur);
            cand[1].push(cur.wrapping_sub(left));
            cand[2].push(cur.wrapping_sub(b));
            cand[3].push(cur.wrapping_sub(((left as u16 + b as u16) / 2) as u8));
            let p = left as i32 + b as i32 - c as i32;
            let (pa, pb, pc) = ((p - left as i32).abs(), (p - b as i32).abs(), (p - c as i32).abs());
            let pred = if pa <= pb && pa <= pc { left } else if pb <= pc { b } else { c };
            cand[4].push(cur.wrapping_sub(pred));
        }
        let mut best = 0usize;
        let mut best_score = u64::MAX;
        for (i, buf) in cand.iter().enumerate() {
            let s = score(buf);
            if s < best_score {
                best_score = s;
                best = i;
            }
        }
        raw.push(best as u8);
        raw.extend_from_slice(&cand[best]);
    }
    let mut z = Vec::with_capacity(raw.len() / 4 + 64);
    z.extend_from_slice(&[0x78, 0x01]);
    z.extend_from_slice(&deflate_fixed(&raw));
    z.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut out = Vec::with_capacity(z.len() + 1024);
    out.extend_from_slice(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&img.w.to_be_bytes());
    ihdr.extend_from_slice(&img.h.to_be_bytes());
    ihdr.extend_from_slice(&[8, 3, 0, 0, 0]);
    push_chunk(&mut out, b"IHDR", &ihdr);
    let plte: Vec<u8> = palette.iter().flat_map(|p| p.iter().copied()).collect();
    push_chunk(&mut out, b"PLTE", &plte);
    push_chunk(&mut out, b"tRNS", &alphas);
    let mut text = b"Software\0".to_vec();
    text.extend_from_slice(marker.as_bytes());
    push_chunk(&mut out, b"tEXt", &text);
    push_chunk(&mut out, b"IDAT", &z);
    push_chunk(&mut out, b"IEND", &[]);
    Some(out)
}

/// Compressed RGBA PNG with the best row filter per row and a `Software`
/// text marker.
pub fn encode_png(img: &Image, marker: &str) -> Vec<u8> {
    let w = img.w as usize;
    let h = img.h as usize;
    let stride = w * 4;
    let mut raw = Vec::with_capacity((stride + 1) * h);
    let score = |row: &[u8]| -> u64 { row.iter().map(|&b| (b as i8).unsigned_abs() as u64).sum() };
    let mut candidates = [Vec::with_capacity(stride), Vec::with_capacity(stride), Vec::with_capacity(stride), Vec::with_capacity(stride), Vec::with_capacity(stride)];
    for y in 0..h {
        let row = &img.rgba[y * stride..y * stride + stride];
        let up = if y > 0 { Some(&img.rgba[(y - 1) * stride..y * stride]) } else { None };
        for buf in candidates.iter_mut() {
            buf.clear();
        }
        for (x, &cur) in row.iter().enumerate() {
            let left = if x >= 4 { row[x - 4] } else { 0 };
            let b = up.map(|u| u[x]).unwrap_or(0);
            let c = if x >= 4 { up.map(|u| u[x - 4]).unwrap_or(0) } else { 0 };
            candidates[0].push(cur);
            candidates[1].push(cur.wrapping_sub(left));
            candidates[2].push(cur.wrapping_sub(b));
            candidates[3].push(cur.wrapping_sub(((left as u16 + b as u16) / 2) as u8));
            let p = left as i32 + b as i32 - c as i32;
            let (pa, pb, pc) = ((p - left as i32).abs(), (p - b as i32).abs(), (p - c as i32).abs());
            let pred = if pa <= pb && pa <= pc { left } else if pb <= pc { b } else { c };
            candidates[4].push(cur.wrapping_sub(pred));
        }
        let mut best = 0usize;
        let mut best_score = u64::MAX;
        for (i, buf) in candidates.iter().enumerate() {
            let s = score(buf);
            if s < best_score {
                best_score = s;
                best = i;
            }
        }
        raw.push(best as u8);
        raw.extend_from_slice(&candidates[best]);
    }
    let mut z = Vec::with_capacity(raw.len() / 4 + 64);
    z.extend_from_slice(&[0x78, 0x01]);
    z.extend_from_slice(&deflate_fixed(&raw));
    z.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut out = Vec::with_capacity(z.len() + 128);
    out.extend_from_slice(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&img.w.to_be_bytes());
    ihdr.extend_from_slice(&img.h.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    push_chunk(&mut out, b"IHDR", &ihdr);
    let mut text = b"Software\0".to_vec();
    text.extend_from_slice(marker.as_bytes());
    push_chunk(&mut out, b"tEXt", &text);
    push_chunk(&mut out, b"IDAT", &z);
    push_chunk(&mut out, b"IEND", &[]);
    out
}

// ---------- Spawn ForceField bubble DDS (DXT5) textures ----------

fn forcefield_pixels(which: usize, size: u32) -> Vec<u8> {
    let mut rgba = vec![0u8; (size as usize) * (size as usize) * 4];
    let s = size as f32;
    let c = s * 0.5;
    let mint = [0.353, 0.851, 0.541];
    let teal = [0.561, 0.890, 0.816];
    let violet = [0.761, 0.651, 1.0];
    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 + 0.5 - c;
            let dy = y as f32 + 0.5 - c;
            let dist = (dx * dx + dy * dy).sqrt() / (s * 0.5);
            if dist >= 1.0 {
                continue;
            }
            let ang = dy.atan2(dx);
            let edge = smooth(1.0, 0.86, dist);
            let (col, a) = if which == 0 {
                // forcefield_glow_main: a soft mint-to-violet aura ring with a
                // faint six-point spark inside.
                let ring = (-((dist - 0.64) / 0.24).powi(2)).exp();
                let core = (-(dist / 0.34).powi(2)).exp();
                let shimmer = 0.86 + 0.14 * (6.0 * ang + 7.0 * dist).sin();
                let alpha = (ring * 0.82 + core * 0.12) * shimmer * edge;
                let t = clamp01(0.5 + 0.5 * (ang - 0.5).sin() * 0.7 + (dist - 0.5) * 0.4);
                let col = if t < 0.5 { mix3(mint, teal, t * 2.0) } else { mix3(teal, violet, (t - 0.5) * 2.0) };
                (col, clamp01(alpha))
            } else {
                // forcefield_vortex_main: swirling bubble streaks that wrap
                // around the field, with a full base so the bubble stays whole.
                let swirl = 0.5 + 0.5 * (6.0 * ang + 10.0 * dist + 1.5 * (4.0 * ang - 7.0 * dist).sin()).sin();
                let bands = (-((dist - 0.62) / 0.36).powi(2)).exp();
                let rays = 0.25 + 0.75 * swirl.powf(1.3);
                let alpha = bands * (0.30 + 0.62 * rays) * edge;
                let t = clamp01(0.55 * dist + 0.45 * (0.5 + 0.5 * (ang * 2.0).sin()));
                let col = mix3(teal, violet, t);
                (col, clamp01(alpha * 0.9))
            };
            let i = ((y * size + x) * 4) as usize;
            rgba[i] = (col[0] * 255.0 + 0.5) as u8;
            rgba[i + 1] = (col[1] * 255.0 + 0.5) as u8;
            rgba[i + 2] = (col[2] * 255.0 + 0.5) as u8;
            rgba[i + 3] = (a * 255.0 + 0.5) as u8;
        }
    }
    rgba
}

fn rgb565(r: f32, g: f32, b: f32) -> u16 {
    let r5 = ((clamp01(r) * 31.0) + 0.5) as u16;
    let g6 = ((clamp01(g) * 63.0) + 0.5) as u16;
    let b5 = ((clamp01(b) * 31.0) + 0.5) as u16;
    (r5 << 11) | (g6 << 5) | b5
}

fn expand565(c: u16) -> [f32; 3] {
    let r = ((c >> 11) & 31) as f32 / 31.0;
    let g = ((c >> 5) & 63) as f32 / 63.0;
    let b = (c & 31) as f32 / 31.0;
    [r, g, b]
}

/// Encode RGBA8 pixels as an uncompressed-header DXT5 (BC3) DDS texture.
pub fn encode_dds_dxt5(rgba: &[u8], w: u32, h: u32) -> Vec<u8> {
    let bw = w.div_ceil(4) as usize;
    let bh = h.div_ceil(4) as usize;
    let mut out = Vec::with_capacity(128 + bw * bh * 16);
    out.extend_from_slice(b"DDS ");
    out.extend_from_slice(&124u32.to_le_bytes());
    out.extend_from_slice(&0x0008_1007u32.to_le_bytes());
    out.extend_from_slice(&h.to_le_bytes());
    out.extend_from_slice(&w.to_le_bytes());
    out.extend_from_slice(&((bw * bh * 16) as u32).to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&1u32.to_le_bytes());
    out.resize(out.len() + 44, 0);
    out.extend_from_slice(&32u32.to_le_bytes());
    out.extend_from_slice(&4u32.to_le_bytes());
    out.extend_from_slice(b"DXT5");
    out.resize(out.len() + 20, 0);
    out.extend_from_slice(&0x1000u32.to_le_bytes());
    out.resize(out.len() + 16, 0);

    for by in 0..bh {
        for bx in 0..bw {
            let mut px = [[0u8; 4]; 16];
            for y in 0..4 {
                for x in 0..4 {
                    let sx = (bx * 4 + x).min(w as usize - 1);
                    let sy = (by * 4 + y).min(h as usize - 1);
                    let i = (sy * w as usize + sx) * 4;
                    px[y * 4 + x].copy_from_slice(&rgba[i..i + 4]);
                }
            }
            // Alpha block.
            let mut a_min = 255u8;
            let mut a_max = 0u8;
            for p in &px {
                a_min = a_min.min(p[3]);
                a_max = a_max.max(p[3]);
            }
            out.push(a_max);
            out.push(a_min);
            let mut a_pal = [0u8; 8];
            if a_max == a_min {
                for v in a_pal.iter_mut() {
                    *v = a_max;
                }
            } else {
                a_pal[0] = a_max;
                a_pal[1] = a_min;
                for i in 1..=6 {
                    a_pal[i + 1] = (((7 - i) as u32 * a_max as u32 + i as u32 * a_min as u32 + 3) / 7) as u8;
                }
            }
            let mut bits: u64 = 0;
            for (i, p) in px.iter().enumerate() {
                let mut best = 0u8;
                let mut best_d = i32::MAX;
                for (j, &val) in a_pal.iter().enumerate() {
                    let d = (val as i32 - p[3] as i32).abs();
                    if d < best_d {
                        best_d = d;
                        best = j as u8;
                    }
                }
                bits |= (best as u64) << (i * 3);
            }
            out.extend_from_slice(&bits.to_le_bytes()[..6]);

            // Colour block: pick the two most distant colours along luminance.
            let mut lo = 0usize;
            let mut hi = 0usize;
            let mut lo_l = f32::MAX;
            let mut hi_l = f32::MIN;
            let mut cols = [[0.0f32; 3]; 16];
            for (i, p) in px.iter().enumerate() {
                let c = [p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0];
                cols[i] = c;
                let l = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
                if l < lo_l {
                    lo_l = l;
                    lo = i;
                }
                if l > hi_l {
                    hi_l = l;
                    hi = i;
                }
            }
            let mut c0 = rgb565(cols[hi][0], cols[hi][1], cols[hi][2]);
            let mut c1 = rgb565(cols[lo][0], cols[lo][1], cols[lo][2]);
            if c0 < c1 {
                std::mem::swap(&mut c0, &mut c1);
            }
            let e0 = expand565(c0);
            let e1 = expand565(c1);
            let pal = [e0, e1, mix3(e0, e1, 1.0 / 3.0), mix3(e0, e1, 2.0 / 3.0)];
            let mut cbits: u32 = 0;
            for (i, c) in cols.iter().enumerate() {
                let mut best = 0u32;
                let mut best_d = f32::MAX;
                for (j, p) in pal.iter().enumerate() {
                    let dr = c[0] - p[0];
                    let dg = c[1] - p[1];
                    let db = c[2] - p[2];
                    let d = dr * dr + dg * dg + db * db;
                    if d < best_d {
                        best_d = d;
                        best = j as u32;
                    }
                }
                cbits |= best << (i * 2);
            }
            out.extend_from_slice(&c0.to_le_bytes());
            out.extend_from_slice(&c1.to_le_bytes());
            out.extend_from_slice(&cbits.to_le_bytes());
        }
    }
    out
}

/// The two ForceField bubble textures, rendered at 256 px and BC3 packed.
/// Rendered once per process: `verify` compares the installed files with the
/// same bytes on every status check.
pub fn forcefield_files() -> Vec<(&'static str, Vec<u8>)> {
    static CACHE: std::sync::OnceLock<Vec<(&'static str, Vec<u8>)>> = std::sync::OnceLock::new();
    CACHE
        .get_or_init(|| {
            let size = 256u32;
            FORCEFIELD_FILES
                .iter()
                .enumerate()
                .map(|(i, name)| {
                    let rgba = forcefield_pixels(i, size);
                    (*name, encode_dds_dxt5(&rgba, size, size))
                })
                .collect()
        })
        .clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn specs_cover_every_emote_wheel_texture() {
        assert_eq!(EMOTE_SPECS.len(), 36);
        assert!(EMOTE_SPECS.iter().all(|s| s.w > 0 && s.h > 0));
        let mut rels: Vec<&str> = EMOTE_SPECS.iter().map(|s| s.rel).collect();
        rels.sort_unstable();
        rels.dedup();
        assert_eq!(rels.len(), EMOTE_SPECS.len(), "no duplicate texture paths");
        assert!(EMOTE_SPECS.iter().all(|s| !s.rel.starts_with("TenFoot") && !s.rel.contains("Editor/TenFoot")));
    }

    #[test]
    fn png_round_trips_and_carries_marker() {
        let img = render_selected_line(22, 134);
        let bytes = encode_png(&img, EMOTE_MARKER);
        assert!(has_emote_marker(&bytes));
        let back = png::decode(&bytes).expect("valid PNG");
        assert_eq!((back.w, back.h), (22, 134));
        assert_eq!(back.rgba.len(), img.rgba.len());
        // Centre of the selected line is bright; corners are transparent.
        assert!(back.rgba[((67 * 22 + 11) * 4 + 3) as usize] > 100);
        assert_eq!(back.rgba[3], 0);
    }

    #[test]
    fn wheel_background_has_mark_in_centre() {
        let img = render_emote(EmoteKind::CircleBackground, 400, 400, None);
        let decoded = png::decode(&img).unwrap();
        assert_eq!((decoded.w, decoded.h), (400, 400));
        let a = |x: u32, y: u32| decoded.rgba[((y * 400 + x) * 4 + 3) as usize];
        assert_eq!(a(0, 0), 0, "corners are transparent outside the circle");
        assert!(a(200, 200) > 200, "centre medallion is opaque");
        // The mark is bright near the centre; the medallion background is dark.
        let i = ((200 * 400 + 200) * 4) as usize;
        let bright = decoded.rgba.chunks_exact(4).filter(|p| p[3] > 180 && p[0] > 180).count();
        assert!(bright > 100, "the Miden mark is drawn in the centre (centre pixel {:?})", &decoded.rgba[i..i + 4]);
    }

    #[test]
    fn forcefield_dds_is_valid_dxt5_header() {
        let rgba = forcefield_pixels(1, 256);
        let max_a = rgba.chunks_exact(4).map(|p| p[3]).max().unwrap();
        let min_a = rgba.chunks_exact(4).map(|p| p[3]).min().unwrap();
        println!("vortex alpha range {min_a}..{max_a}");
        assert!(max_a < 240, "vortex alpha must stay translucent: {max_a}");
        for (name, bytes) in forcefield_files() {
            assert!(name.starts_with("forcefield_"));
            assert_eq!(&bytes[..4], b"DDS ");
            assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), 0x0008_1007);
            assert_eq!(u32::from_le_bytes(bytes[12..16].try_into().unwrap()), 256);
            assert_eq!(u32::from_le_bytes(bytes[16..20].try_into().unwrap()), 256);
            assert_eq!(&bytes[84..88], b"DXT5");
            assert_eq!(bytes.len(), 128 + 64 * 64 * 16);
            assert!(bytes[128..].iter().any(|&b| b != 0));
        }
    }
}
