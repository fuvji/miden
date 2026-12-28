// One-shot generator for assets/face.png ("Green Galaxy Gaze" face decal).
// Run from the repo root: rustc -O tools/facegen.rs -o "$TEMP/facegen.exe" && "$TEMP/facegen.exe"
#[path = "../crates/miden-core/src/png.rs"]
mod png;
use png::Image;
use std::fs;

fn main() {
    let src = png::decode(&fs::read(std::env::temp_dir().join("bundle_thumb.png")).expect("bundle_thumb.png in temp")).expect("decode thumb");
    let (w, h) = (src.w as usize, src.h as usize);
    // 1. Bounding box of the face paint (green clearly leads red and blue).
    let (mut minx, mut miny, mut maxx, mut maxy) = (usize::MAX, usize::MAX, 0usize, 0usize);
    for y in 0..h {
        for x in 0..w {
            let p = &src.rgba[(y * w + x) * 4..][..4];
            let green = p[1] as i32 - p[0].min(p[2]) as i32;
            if green >= 10 && p[3] == 255 {
                minx = minx.min(x);
                maxx = maxx.max(x);
                miny = miny.min(y);
                maxy = maxy.max(y);
            }
        }
    }
    let pad = 2usize;
    let x0 = minx.saturating_sub(pad);
    let y0 = miny.saturating_sub(pad);
    let cw = maxx - minx + 1 + 2 * pad;
    let ch = maxy - miny + 1 + 2 * pad;
    println!("paint bbox x {minx}..{maxx} y {miny}..{maxy} crop {cw}x{ch} at {x0},{y0}");
    // 2. Key the crop: alpha from how far green leads the other channels; dark
    //    pencil lines take the sampled dark-green paint, stars keep bright green.
    let mut key = vec![0f32; cw * ch * 4]; // straight rgba 0..1
    for j in 0..ch {
        for i in 0..cw {
            let p = &src.rgba[((y0 + j) * w + (x0 + i)) * 4..][..4];
            let (r, g, b) = (p[0] as f32, p[1] as f32, p[2] as f32);
            let green = g - r.min(b);
            let o = (j * cw + i) * 4;
            if green <= 3.0 {
                continue;
            }
            if g - r >= 22.0 && g > 90.0 {
                let a = ((g - r - 6.0) / 60.0).clamp(0.0, 1.0);
                key[o] = r / 255.0;
                key[o + 1] = g / 255.0;
                key[o + 2] = b / 255.0;
                key[o + 3] = a;
            } else {
                let a = ((green - 3.0) / 18.0).clamp(0.0, 1.0);
                key[o] = 24.0 / 255.0;
                key[o + 1] = 33.0 / 255.0;
                key[o + 2] = 4.0 / 255.0;
                key[o + 3] = a;
            }
        }
    }
    // 3. Supersampled placement into the 128x128 decal at the classic face
    //    position (content 56 wide, 74 tall, top at y=27, centered on x=64).
    let (dw, dh) = (56.0f32, 74.0f32);
    let sx = dw / cw as f32;
    let sy = dh / ch as f32;
    let ox = (128.0 - dw) / 2.0;
    let oy = 27.0;
    let n = 6usize;
    let mut out = Image { w: 128, h: 128, rgba: vec![0; 128 * 128 * 4] };
    for py in 0..128usize {
        for px in 0..128usize {
            let (mut sa, mut sr, mut sg, mut sb) = (0f32, 0f32, 0f32, 0f32);
            for sj in 0..n {
                for si in 0..n {
                    let fx = (px as f32 + (si as f32 + 0.5) / n as f32 - ox) / sx - 0.5;
                    let fy = (py as f32 + (sj as f32 + 0.5) / n as f32 - oy) / sy - 0.5;
                    if fx < -1.0 || fy < -1.0 || fx > cw as f32 || fy > ch as f32 {
                        continue;
                    }
                    let ix = fx.floor() as i32;
                    let iy = fy.floor() as i32;
                    for dy in 0..2 {
                        for dx in 0..2 {
                            let jx = ix + dx;
                            let jy = iy + dy;
                            if jx < 0 || jy < 0 || jx >= cw as i32 || jy >= ch as i32 {
                                continue;
                            }
                            let wx = (1.0 - (fx - jx as f32).abs()).max(0.0);
                            let wy = (1.0 - (fy - jy as f32).abs()).max(0.0);
                            let wgt = wx * wy;
                            if wgt <= 0.0 {
                                continue;
                            }
                            let o = ((jy as usize) * cw + jx as usize) * 4;
                            let a = key[o + 3] * wgt;
                            sa += a;
                            sr += key[o] * a;
                            sg += key[o + 1] * a;
                            sb += key[o + 2] * a;
                        }
                    }
                }
            }
            let inv = 1.0 / (n * n) as f32;
            let a = sa * inv;
            if a <= 0.004 {
                continue;
            }
            let d = ((py * 128 + px) * 4) as usize;
            out.rgba[d] = ((sr * inv / a).min(1.0) * 255.0).round() as u8;
            out.rgba[d + 1] = ((sg * inv / a).min(1.0) * 255.0).round() as u8;
            out.rgba[d + 2] = ((sb * inv / a).min(1.0) * 255.0).round() as u8;
            out.rgba[d + 3] = (a * 255.0).round() as u8;
        }
    }
    let encoded = png::encode(&out);
    fs::write("assets/face.png", &encoded).expect("write assets/face.png");
    println!("assets/face.png: {} bytes, visible {:?}", encoded.len(), png::visible_size(&out));
    // Preview over a light head-gray background so the result can be eyeballed.
    let mut prev = Image { w: 256, h: 256, rgba: vec![0; 256 * 256 * 4] };
    for y in 0..256usize {
        for x in 0..256usize {
            let s = &out.rgba[((y / 2) * 128 + x / 2) * 4..][..4];
            let a = s[3] as f32 / 255.0;
            let d = (y * 256 + x) * 4;
            for c in 0..3 {
                prev.rgba[d + c] = (s[c] as f32 * a + 205.0 * (1.0 - a)) as u8;
            }
            prev.rgba[d + 3] = 255;
        }
    }
    fs::write(std::env::temp_dir().join("face_preview.png"), png::encode(&prev)).unwrap();
}
