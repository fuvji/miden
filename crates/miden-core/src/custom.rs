//! Miden-styled Roblox assets generated at optimize time: the emote wheel
//! textures (very translucent dark glass, mint and violet hairline art, Miden
//! mark in the centre), the spawn ForceField bubble textures and the restyled
//! gameplay UI (frosted translucent Miden palette, sharp shapes kept). Nothing
//! is embedded except the existing 256 px Miden mark; everything else is drawn,
//! re-coloured and compressed here, so the textures cost bytes on disk and
//! almost nothing in Miden.exe.

use crate::assets;
use crate::png::{self, Image};

/// Text hidden in the PNG `Software` text chunk of every generated emote
/// texture. `verify` checks it instead of re-rendering the art.
pub const EMOTE_MARKER: &str = "MidenEmoteV3";
/// Text hidden in the PNG `Software` text chunk of every restyled UI texture.
pub const UI_MARKER: &str = "MidenUI1";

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

/// True when a PNG was written by this module's emote renderer.
pub fn has_emote_marker(bytes: &[u8]) -> bool {
    let needle = EMOTE_MARKER.as_bytes();
    bytes.windows(needle.len()).any(|w| w == needle)
}

/// True when a PNG was restyled by this module's UI pass.
pub fn has_ui_marker(bytes: &[u8]) -> bool {
    let needle = UI_MARKER.as_bytes();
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

/// Very translucent dark glass disc with a hairline inset rim, shared by the
/// background circle and the editor wheel.
fn draw_disc(layer: &mut Layer, dx: f32, dy: f32, s: f32, radius: f32) {
    let dist = (dx * dx + dy * dy).sqrt();
    let cov = clamp01(radius - dist + 0.5);
    if cov <= 0.0 {
        return;
    }
    // A light glass veil: 20-30% alpha keeps the game fully visible behind it.
    layer.over([0.055, 0.070, 0.105], 0.25 * cov);
    let inner = clamp01(1.0 - dist / radius);
    layer.over([0.22, 0.32, 0.40], 0.045 * inner * inner * cov);
    let ang = dy.atan2(dx);
    let rim_col = gradient(clamp01(0.5 + 0.5 * (ang - 0.6).sin()));
    // Thin inset mint-to-violet rim, 1.2 px or less on screen at every scale.
    let rim_w = (s * 0.0045).max(1.2);
    let rim_r = radius - (s * 0.012).max(2.5);
    let rim_cov = clamp01(rim_w * 0.5 + 0.5 - (dist - rim_r).abs());
    layer.over(mix3(rim_col, [1.0, 1.0, 1.0], 0.16), rim_cov * 0.82 * cov);
    let rim_glow = (-((dist - rim_r) / (s * 0.012)).powi(2)).exp();
    layer.over(rim_col, rim_glow * 0.10 * cov);
}

/// Hairline spokes between the eight emotes: crisp core, faint glow.
fn draw_spokes(layer: &mut Layer, dx: f32, dy: f32, s: f32, radius: f32, inner: f32) {
    let dist = (dx * dx + dy * dy).sqrt();
    if dist < inner - 1.0 || dist > radius + 1.0 {
        return;
    }
    let fade_start = s * 0.24;
    let fade_end = radius * 0.985;
    let fade = if dist <= fade_start {
        1.0
    } else {
        clamp01((fade_end - dist) / (fade_end - fade_start))
    };
    if fade <= 0.0 {
        return;
    }
    let core_w = (s * 0.0018).max(1.0);
    let glow_w = (s * 0.0055).max(2.0);
    let col = gradient(clamp01((dist - inner) / (radius - inner)) * 0.8 + 0.1);
    for (ux, uy) in SPOKES {
        let perp = (dx * uy - dy * ux).abs();
        if perp > glow_w * 2.2 {
            continue;
        }
        let core = clamp01(core_w * 0.5 + 0.5 - perp);
        let glow = (-(perp / glow_w).powi(2)).exp();
        layer.glow(col, glow * 0.10 * fade);
        layer.over(mix3(col, [1.0, 1.0, 1.0], 0.22), core * 0.55 * fade);
    }
}

/// Translucent centre medallion with a hairline ring and the Miden mark.
fn draw_center(layer: &mut Layer, dx: f32, dy: f32, s: f32, hole_r: f32) {
    let dist = (dx * dx + dy * dy).sqrt();
    let cov = clamp01(hole_r - dist + 0.5);
    if cov <= 0.0 {
        return;
    }
    layer.over([0.040, 0.052, 0.080], 0.44 * cov);
    let inner = clamp01(1.0 - dist / hole_r);
    layer.over([0.16, 0.22, 0.28], 0.05 * inner * inner * cov);
    let ang = dy.atan2(dx);
    let ring_col = gradient(clamp01(0.5 + 0.5 * (ang + 0.4).sin()));
    let ring_w = (s * 0.0032).max(1.0);
    let ring_cov = clamp01(ring_w * 0.5 + 0.5 - (dist - (hole_r - ring_w * 0.6)).abs());
    layer.over(ring_col, ring_cov * 0.62 * cov);
    // Miden mark: compact inside the medallion so the rim stays the star.
    let logo = logo_image();
    let l = s * 0.27;
    let u = (dx + l * 0.5) / l;
    let v = (dy + l * 0.5) / l;
    let a = logo_alpha(logo, u, v);
    if a > 0.0 {
        layer.over([0.957, 0.985, 0.965], a * 0.94 * cov);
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
            let a = (0.64 * (1.0 - radial * 0.55).clamp(0.35, 1.0)) * cov;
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
            layer.glow(col, glow * 0.16 * fade);
            layer.over(mix3(col, [1.0, 1.0, 1.0], 0.34), core * 0.88 * fade);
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
            // Selected states stay clearly visible but translucent: at most
            // 70% alpha for the fills and highlights, 92% for the thin line.
            let cap = if kind == EmoteKind::SelectedLine { 235.0 } else { 178.0 };
            out.rgba[i + 3] = (a as f32).min(cap) as u8;
        }
    }
    let img = Image { w: img.w, h: img.h, rgba: out.rgba };
    Some(encode_png_palette(&img, EMOTE_MARKER).unwrap_or_else(|| encode_png(&img, EMOTE_MARKER)))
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
    // Indexed palette output keeps every wheel texture tiny with no visible loss.
    encode_png_palette(&img, EMOTE_MARKER).unwrap_or_else(|| encode_png(&img, EMOTE_MARKER))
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
    let sky = [0.50, 0.76, 1.0];
    let violet = [0.761, 0.651, 1.0];
    let frost = [0.94, 0.99, 0.97];
    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 + 0.5 - c;
            let dy = y as f32 + 0.5 - c;
            let dist = (dx * dx + dy * dy).sqrt() / (s * 0.5);
            if dist >= 1.0 {
                continue;
            }
            let ang = dy.atan2(dx);
            // Iridescent mint -> teal -> sky -> violet that drifts around the bubble.
            let phase = 0.5 + 0.5 * (ang + dist * 1.8).sin();
            let iris = if phase < 0.34 {
                mix3(mint, teal, phase / 0.34)
            } else if phase < 0.68 {
                mix3(teal, sky, (phase - 0.34) / 0.34)
            } else {
                mix3(sky, violet, (phase - 0.68) / 0.32)
            };
            // Clean bubble envelope with a crisp rim at 86% radius.
            let rim_r = 0.86;
            let rim = (-((dist - rim_r) / 0.022).powi(2)).exp();
            let rim_halo = (-((dist - rim_r) / 0.085).powi(2)).exp();
            let outer = smooth(1.0, 0.955, dist);
            let mut layer = Layer::new();
            if which == 0 {
                // forcefield_glow_main: faint glass veil, crisp iridescent rim
                // and two clean lens highlights.
                let veil = 0.045 + 0.035 * smooth(0.90, 0.10, dist);
                let center = (-(dist / 0.16).powi(2)).exp() * 0.07;
                layer.over(mix3(teal, iris, 0.45), (veil + center) * outer);
                layer.over(mix3(iris, frost, 0.28), (rim * 0.72 + rim_halo * 0.10) * outer);
                let lens1 = (-((ang + 2.15) / 0.28).powi(2)).exp() * (-((dist - 0.66) / 0.085).powi(2)).exp();
                let lens2 = (-((ang + 1.75) / 0.11).powi(2)).exp() * (-((dist - 0.78) / 0.050).powi(2)).exp();
                layer.over(frost, (lens1 * 0.55 + lens2 * 0.50).min(0.75) * outer);
            } else {
                // forcefield_vortex_main: faint base, a smooth three-arm silk
                // swirl with a quiet counter-swirl and an iris rim.
                let silk = 0.5 + 0.5 * (3.0 * ang + 15.0 * dist + 1.1 * (2.0 * ang - 8.0 * dist).sin()).sin();
                let counter = 0.5 + 0.5 * (-2.0 * ang + 10.0 * dist + 0.7 * (3.0 * ang + 6.0 * dist).sin()).sin();
                let arms = 0.72 * silk.powf(1.9) + 0.28 * counter.powf(2.2);
                let envelope = smooth(0.05, 0.72, dist) * (1.0 - 0.55 * smooth(0.86, 0.97, dist));
                let veil = 0.040 + 0.030 * (1.0 - dist);
                let swirl_col = mix3(mix3(mint, teal, counter), iris, 0.55);
                layer.over(mix3(teal, violet, 0.5 + 0.5 * ang.sin()), (veil + counter.powf(3.0) * 0.08) * outer);
                layer.over(swirl_col, arms * 0.42 * envelope * outer);
                layer.over(mix3(iris, frost, 0.20), (rim * 0.48 + rim_halo * 0.10) * outer);
            }
            // Stay a translucent bubble at every point (at most 90% alpha).
            if layer.a > 0.90 {
                let k = 0.90 / layer.a;
                layer.r *= k;
                layer.g *= k;
                layer.b *= k;
                layer.a = 0.90;
            }
            layer.write(&mut rgba, ((y * size + x) * 4) as usize);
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

/// Compress one image as a tight indexed PNG when it fits a palette, else as RGBA.
pub fn encode_small_png(img: &Image, marker: &str) -> Vec<u8> {
    encode_png_palette(img, marker).unwrap_or_else(|| encode_png(img, marker))
}

// ---------- Miden UI style (every PNG under content/textures/ui) ----------

/// Nine-stop cool neutral ramp from deep glass to Miden frost white.
const UI_NEUTRAL_RAMP: [[f32; 3]; 9] = [
    [0.031, 0.043, 0.063],
    [0.063, 0.086, 0.118],
    [0.118, 0.149, 0.188],
    [0.204, 0.251, 0.290],
    [0.337, 0.392, 0.424],
    [0.494, 0.557, 0.580],
    [0.659, 0.729, 0.737],
    [0.831, 0.902, 0.894],
    [0.949, 0.988, 0.969],
];

/// Miden accent hues in degrees, in rising order, and their colours.
const UI_ACCENT_HUES: [f32; 6] = [38.0, 148.0, 172.0, 208.0, 258.0, 342.0];
const UI_ACCENT_COLS: [[f32; 3]; 6] = [
    [0.98, 0.78, 0.42], // amber
    [0.353, 0.851, 0.541], // mint
    [0.561, 0.890, 0.816], // teal
    [0.50, 0.76, 1.0],   // sky
    [0.761, 0.651, 1.0], // violet
    [0.96, 0.50, 0.62],  // rose
];

fn rgb_hsv(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let mx = r.max(g).max(b);
    let mn = r.min(g).min(b);
    let d = mx - mn;
    let s = if mx > 0.0 { d / mx } else { 0.0 };
    let mut h = 0.0f32;
    if d > 0.0 {
        h = if mx == r {
            60.0 * ((g - b) / d).rem_euclid(6.0)
        } else if mx == g {
            60.0 * (((b - r) / d) + 2.0)
        } else {
            60.0 * (((r - g) / d) + 4.0)
        };
    }
    (h.rem_euclid(360.0), s, mx)
}

/// Map one RGBA pixel into the Miden UI look: cool frosted glass for neutral
/// pixels, mint/teal/sky/violet/amber/rose accents for colour, and a cap below
/// full opacity so panels stay translucent while shapes and edges stay sharp.
fn ui_style_pixel(r: f32, g: f32, b: f32, a: u8) -> [u8; 4] {
    if a == 0 {
        return [0, 0, 0, 0];
    }
    let (h, s, v) = rgb_hsv(r, g, b);
    // Near-neutral pixels (low actual colour span, even if they are dark blue-grey)
    // take the frosted glass ramp; only clearly coloured pixels get accents.
    let col = if s * v < 0.14 || v < 0.055 {
        // Neutral: follow the cool deep-glass to frost-white ramp.
        let lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        let pos = lum.clamp(0.0, 1.0) * (UI_NEUTRAL_RAMP.len() - 1) as f32;
        let i = (pos.floor() as usize).min(UI_NEUTRAL_RAMP.len() - 2);
        let t = pos - i as f32;
        mix3(UI_NEUTRAL_RAMP[i], UI_NEUTRAL_RAMP[i + 1], t)
    } else {
        // Colour: map the hue onto the Miden accent ring, keep source shading.
        let mut base = UI_ACCENT_COLS[0];
        for k in 0..6 {
            let h0 = UI_ACCENT_HUES[k];
            let h1 = if k == 5 { UI_ACCENT_HUES[0] + 360.0 } else { UI_ACCENT_HUES[k + 1] };
            let hh = if h < h0 && k == 5 { h + 360.0 } else { h };
            if hh >= h0 && hh <= h1 {
                let c0 = UI_ACCENT_COLS[k];
                let c1 = UI_ACCENT_COLS[(k + 1) % 6];
                base = mix3(c0, c1, (hh - h0) / (h1 - h0));
                break;
            }
        }
        let lit = 0.36 + 0.70 * v;
        let mut c = [base[0] * lit, base[1] * lit, base[2] * lit];
        let frost = [0.92, 0.98, 0.96];
        c = mix3(c, frost, ((v - 0.78) / 0.22).clamp(0.0, 1.0) * 0.50);
        let shadow = [0.045, 0.060, 0.085];
        c = mix3(c, shadow, (1.0 - v * 2.4).clamp(0.0, 1.0) * 0.45);
        [c[0].clamp(0.0, 1.0), c[1].clamp(0.0, 1.0), c[2].clamp(0.0, 1.0)]
    };
    let lum_out = 0.2126 * col[0] + 0.7152 * col[1] + 0.0722 * col[2];
    // Dark glass panels sit near 75% alpha, bright glyphs near 88%:
    // translucent everywhere, still crisp and readable.
    let cap = 0.74 + 0.14 * lum_out;
    let alpha = ((a as f32 / 255.0) * cap * 255.0 + 0.5) as u8;
    [
        (col[0] * 255.0 + 0.5) as u8,
        (col[1] * 255.0 + 0.5) as u8,
        (col[2] * 255.0 + 0.5) as u8,
        alpha,
    ]
}

fn be32(b: &[u8]) -> u32 {
    u32::from_be_bytes([b[0], b[1], b[2], b[3]])
}

/// Palette PNGs (most large Roblox UI art) only need their colour table
/// translated: every pixel index, row filter and compressed IDAT stream stays
/// untouched, so the restyled texture keeps Roblox's exact pixel data and
/// stays as small as the original.
fn style_ui_palette_png(original: &[u8]) -> Option<Vec<u8>> {
    const SIG: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    if original.len() < 33 || original[..8] != SIG {
        return None;
    }
    let mut pos = 8usize;
    let mut ihdr: Option<&[u8]> = None;
    let mut plte: Option<&[u8]> = None;
    let mut trns: Option<&[u8]> = None;
    let mut idat: Vec<&[u8]> = Vec::new();
    let mut iend: Option<&[u8]> = None;
    while pos + 12 <= original.len() {
        let len = be32(&original[pos..]) as usize;
        if pos + 12 + len > original.len() {
            return None;
        }
        let kind = &original[pos + 4..pos + 8];
        let data = &original[pos + 8..pos + 8 + len];
        match kind {
            b"IHDR" => {
                if len != 13 || !matches!(data[8], 1 | 2 | 4 | 8) || data[9] != 3 || data[10] != 0 || data[11] != 0 || data[12] != 0 {
                    return None;
                }
                ihdr = Some(data);
            }
            b"PLTE" => plte = Some(data),
            b"tRNS" => trns = Some(data),
            b"IDAT" => idat.push(&original[pos..pos + 12 + len]),
            b"IEND" => {
                iend = Some(&original[pos..pos + 12]);
                break;
            }
            _ => {}
        }
        pos += 12 + len;
    }
    let ihdr = ihdr?;
    let plte = plte?;
    let entries = plte.len() / 3;
    if entries == 0 || entries > 256 || plte.len() % 3 != 0 || idat.is_empty() || iend.is_none() {
        return None;
    }
    let mut new_plte = Vec::with_capacity(entries * 3);
    let mut new_trns = Vec::with_capacity(entries);
    for i in 0..entries {
        let a = trns.and_then(|t| t.get(i)).copied().unwrap_or(255);
        let p = ui_style_pixel(plte[i * 3] as f32 / 255.0, plte[i * 3 + 1] as f32 / 255.0, plte[i * 3 + 2] as f32 / 255.0, a);
        new_plte.extend_from_slice(&p[..3]);
        new_trns.push(p[3]);
    }
    let mut out = Vec::with_capacity(original.len() + 32);
    out.extend_from_slice(&SIG);
    push_chunk(&mut out, b"IHDR", ihdr);
    push_chunk(&mut out, b"PLTE", &new_plte);
    push_chunk(&mut out, b"tRNS", &new_trns);
    let mut text = b"Software\0".to_vec();
    text.extend_from_slice(UI_MARKER.as_bytes());
    push_chunk(&mut out, b"tEXt", &text);
    for chunk in idat {
        out.extend_from_slice(chunk);
    }
    out.extend_from_slice(iend?);
    Some(out)
}

/// Restyle one UI texture PNG, keeping its exact size, silhouette and alpha
/// edges. Returns a compact indexed PNG carrying [`UI_MARKER`].
pub fn style_ui_png(original: &[u8]) -> Option<Vec<u8>> {
    if let Some(out) = style_ui_palette_png(original) {
        return Some(out);
    }
    let img = png::decode(original)?;
    if img.w == 0 || img.h == 0 {
        return None;
    }
    let mut rgba = vec![0u8; img.rgba.len()];
    for (src, dst) in img.rgba.chunks_exact(4).zip(rgba.chunks_exact_mut(4)) {
        let out = ui_style_pixel(src[0] as f32 / 255.0, src[1] as f32 / 255.0, src[2] as f32 / 255.0, src[3]);
        dst.copy_from_slice(&out);
    }
    let styled = Image { w: img.w, h: img.h, rgba };
    Some(encode_small_png(&styled, UI_MARKER))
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
    fn wheel_background_is_very_translucent_with_mark_in_centre() {
        let img = render_emote(EmoteKind::CircleBackground, 400, 400, None);
        let decoded = png::decode(&img).unwrap();
        assert_eq!((decoded.w, decoded.h), (400, 400));
        let a = |x: u32, y: u32| decoded.rgba[((y * 400 + x) * 4 + 3) as usize];
        assert_eq!(a(0, 0), 0, "corners are transparent outside the circle");
        let disc = a(200, 70);
        assert!((40..=110).contains(&disc), "disc fill stays very translucent: {disc}");
        let medallion = a(200, 115);
        assert!((115..=190).contains(&medallion), "medallion is translucent glass: {medallion}");
        assert!(a(394, 200) > 140, "hairline rim is crisp: {}", a(394, 200));
        // The mark is bright near the centre; the medallion background is dark.
        // It stays compact: the bright mark fits inside the centre medal.
        let i = ((200 * 400 + 200) * 4) as usize;
        let bright = decoded.rgba.chunks_exact(4).filter(|p| p[3] > 220 && p[0] > 180).count();
        assert!(bright > 100, "the Miden mark is drawn in the centre (centre pixel {:?})", &decoded.rgba[i..i + 4]);
        // Only the mark is bright inside the dark medallion (radius under 82).
        // A 0.27 scale keeps every mark pixel inside 57 px of the centre; the
        // old 0.40 logo reached 80 px.
        let mut max_extent = 0.0f32;
        for y in 0..400u32 {
            for x in 0..400u32 {
                let dx = x as f32 + 0.5 - 200.0;
                let dy = y as f32 + 0.5 - 200.0;
                if (dx * dx + dy * dy).sqrt() >= 82.0 {
                    continue;
                }
                let p = &decoded.rgba[((y * 400 + x) * 4) as usize..((y * 400 + x) * 4 + 4) as usize];
                if p[3] > 210 && p[0] > 180 {
                    max_extent = max_extent.max(dx.abs()).max(dy.abs());
                }
            }
        }
        assert!(max_extent > 20.0, "the Miden mark is visible in the centre: {max_extent}");
        assert!(max_extent <= 400.0 * 0.27 * 0.5 + 3.0, "the Miden mark stays compact: {max_extent}");
    }

    #[test]
    fn selected_and_highlight_textures_are_translucent() {
        let grad = png::decode(&render_emote(EmoteKind::SelectedGradient, 183, 141, None)).unwrap();
        let max_a = grad.rgba.chunks_exact(4).map(|p| p[3]).max().unwrap();
        assert!(max_a <= 178 && max_a >= 100, "selected gradient alpha {max_a}");
        let line = png::decode(&render_emote(EmoteKind::SelectedLine, 22, 134, None)).unwrap();
        let max_line = line.rgba.chunks_exact(4).map(|p| p[3]).max().unwrap();
        assert!(max_line <= 235 && max_line >= 120, "selected line alpha {max_line}");
        // Recoloured originals keep their alpha shape but are capped at 70%.
        let orig = Image { w: 8, h: 8, rgba: [255, 140, 40, 255].repeat(64) };
        let bytes = render_emote(EmoteKind::EditorHighlight, 8, 8, Some(&encode_png(&orig, "orig")));
        let back = png::decode(&bytes).unwrap();
        let max_hl = back.rgba.chunks_exact(4).map(|p| p[3]).max().unwrap();
        assert!(max_hl <= 178 && max_hl >= 150, "highlight alpha {max_hl}");
    }

    #[test]
    fn ui_style_is_translucent_miden_palette_and_keeps_shape() {
        let src = Image {
            w: 4,
            h: 1,
            rgba: vec![255, 255, 255, 255, 18, 22, 30, 255, 230, 60, 60, 255, 0, 0, 0, 0],
        };
        let bytes = style_ui_png(&encode_png(&src, "plain")).expect("styled PNG");
        assert!(has_ui_marker(&bytes));
        assert!(!has_emote_marker(&bytes));
        let back = png::decode(&bytes).unwrap();
        assert_eq!((back.w, back.h), (4, 1));
        let white = &back.rgba[0..4];
        let dark = &back.rgba[4..8];
        let red = &back.rgba[8..12];
        assert!(white[3] >= 200 && white[3] <= 235, "bright glyph is frosted, not opaque: {white:?}");
        assert!(white[0] > 180 && white[1] > 200, "bright glyph is Miden frost white: {white:?}");
        assert!(dark[3] >= 170 && dark[3] <= 200, "dark panel is translucent glass: {dark:?}");
        assert!(dark[0] < 40 && dark[1] < 50, "dark panel keeps its depth: {dark:?}");
        assert!(red[0] > red[2] && red[3] >= 190 && red[3] <= 230, "red maps to a Miden rose accent: {red:?}");
        assert_eq!(&back.rgba[12..16], &[0, 0, 0, 0], "transparent stays transparent");
    }

    #[test]
    fn palette_ui_pngs_keep_their_stream_and_restyle_the_palette_only() {
        let src = Image { w: 4, h: 1, rgba: vec![255, 255, 255, 255, 18, 22, 30, 255, 230, 60, 60, 255, 0, 0, 0, 0] };
        let original = encode_png_palette(&src, "Roblox").expect("palette PNG");
        let styled = style_ui_png(&original).expect("styled palette PNG");
        assert!(has_ui_marker(&styled));
        // Only the palette/tRNS/marker chunks change: the compressed pixel data
        // is copied byte for byte, so the file stays as small as Roblox's.
        let idat = |png_bytes: &[u8]| {
            let mut pos = 8usize;
            let mut out = Vec::new();
            while pos + 12 <= png_bytes.len() {
                let len = be32(&png_bytes[pos..]) as usize;
                if &png_bytes[pos + 4..pos + 8] == b"IDAT" {
                    out.extend_from_slice(&png_bytes[pos..pos + 12 + len]);
                }
                pos += 12 + len;
            }
            out
        };
        assert_eq!(idat(&original), idat(&styled), "palette index stream is untouched");
        assert!(styled.len() <= original.len() + 40, "palette styling adds only the marker: {} -> {}", original.len(), styled.len());
        let before = png::decode(&original).unwrap();
        let after = png::decode(&styled).unwrap();
        assert_eq!((after.w, after.h), (4, 1));
        assert_eq!(after.rgba.len(), before.rgba.len());
        assert_eq!(after.rgba[15], 0, "transparent entries stay transparent");
    }

    #[test]
    fn forcefield_dds_is_valid_dxt5_header() {
        for which in [0, 1] {
            let rgba = forcefield_pixels(which, 256);
            let max_a = rgba.chunks_exact(4).map(|p| p[3]).max().unwrap();
            assert!(max_a < 240, "bubble {which} alpha must stay translucent: {max_a}");
            assert!(max_a > 100, "bubble {which} has a visible rim: {max_a}");
        }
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
