use frame_trap::dsp::engine::WaveformGhost;
use frame_trap::editor::{
    configure_theme, draw_frame_trap_ui, EditorUiState, WINDOW_HEIGHT, WINDOW_WIDTH,
};
use frame_trap::state::SharedCurves;
use frame_trap::FrameTrapParams;
use nih_plug::prelude::*;
use nih_plug_egui::egui::{self, epaint::Primitive, Color32, RawInput, Rect, Vec2};
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::sync::Arc;

struct DummyGuiContext;
impl GuiContext for DummyGuiContext {
    fn plugin_api(&self) -> PluginApi {
        PluginApi::Standalone
    }
    fn request_resize(&self) -> bool {
        false
    }
    unsafe fn raw_begin_set_parameter(&self, _: ParamPtr) {}
    unsafe fn raw_set_parameter_normalized(&self, _: ParamPtr, _: f32) {}
    unsafe fn raw_end_set_parameter(&self, _: ParamPtr) {}
    fn get_state(&self) -> PluginState {
        unimplemented!()
    }
    fn set_state(&self, _: PluginState) {}
}

struct Texture {
    w: usize,
    h: usize,
    rgba: Vec<[u8; 4]>,
}

impl Texture {
    fn sample(&self, u: f32, v: f32) -> [f32; 4] {
        let fx = (u * self.w as f32 - 0.5).clamp(0.0, (self.w - 1) as f32);
        let fy = (v * self.h as f32 - 0.5).clamp(0.0, (self.h - 1) as f32);
        let x0 = fx.floor() as usize;
        let y0 = fy.floor() as usize;
        let x1 = (x0 + 1).min(self.w - 1);
        let y1 = (y0 + 1).min(self.h - 1);
        let tx = fx - x0 as f32;
        let ty = fy - y0 as f32;
        let p00 = self.rgba[y0 * self.w + x0];
        let p10 = self.rgba[y0 * self.w + x1];
        let p01 = self.rgba[y1 * self.w + x0];
        let p11 = self.rgba[y1 * self.w + x1];
        let mut out = [0.0f32; 4];
        for c in 0..4 {
            let top = p00[c] as f32 * (1.0 - tx) + p10[c] as f32 * tx;
            let bot = p01[c] as f32 * (1.0 - tx) + p11[c] as f32 * tx;
            out[c] = (top * (1.0 - ty) + bot * ty) / 255.0;
        }
        out
    }
}

fn edge(ax: f32, ay: f32, bx: f32, by: f32, px: f32, py: f32) -> f32 {
    (px - ax) * (by - ay) - (py - ay) * (bx - ax)
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &b in data {
        crc ^= b as u32;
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

fn adler32(data: &[u8]) -> u32 {
    let mut a: u32 = 1;
    let mut b: u32 = 0;
    for &byte in data {
        a = (a + byte as u32) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

fn write_chunk(out: &mut impl Write, tag: &[u8; 4], payload: &[u8]) {
    let len = (payload.len() as u32).to_be_bytes();
    out.write_all(&len).unwrap();
    out.write_all(tag).unwrap();
    out.write_all(payload).unwrap();
    let mut crc_buf = Vec::with_capacity(4 + payload.len());
    crc_buf.extend_from_slice(tag);
    crc_buf.extend_from_slice(payload);
    out.write_all(&crc32(&crc_buf).to_be_bytes()).unwrap();
}

fn save_png(path: &str, w: usize, h: usize, rgb: &[u8]) {
    let mut raw = Vec::with_capacity(h * (1 + w * 3));
    for y in 0..h {
        raw.push(0); // filter type None
        let row = &rgb[y * w * 3..(y + 1) * w * 3];
        raw.extend_from_slice(row);
    }

    // Minimal valid stored-block zlib stream
    let mut zlib = Vec::with_capacity(raw.len() + 64);
    zlib.push(0x78);
    zlib.push(0x01);
    let mut pos = 0;
    while pos < raw.len() {
        let chunk_len = (raw.len() - pos).min(65535);
        let is_last = pos + chunk_len >= raw.len();
        zlib.push(if is_last { 0x01 } else { 0x00 });
        let len_u16 = chunk_len as u16;
        let nlen_u16 = !len_u16;
        zlib.extend_from_slice(&len_u16.to_le_bytes());
        zlib.extend_from_slice(&nlen_u16.to_le_bytes());
        zlib.extend_from_slice(&raw[pos..pos + chunk_len]);
        pos += chunk_len;
    }
    zlib.extend_from_slice(&adler32(&raw).to_be_bytes());

    let f = File::create(path).unwrap();
    let mut out = BufWriter::new(f);
    out.write_all(b"\x89PNG\r\n\x1a\n").unwrap();

    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&(w as u32).to_be_bytes());
    ihdr.extend_from_slice(&(h as u32).to_be_bytes());
    ihdr.push(8); // bit depth
    ihdr.push(2); // RGB
    ihdr.push(0);
    ihdr.push(0);
    ihdr.push(0);
    write_chunk(&mut out, b"IHDR", &ihdr);
    write_chunk(&mut out, b"IDAT", &zlib);
    write_chunk(&mut out, b"IEND", &[]);
    out.flush().unwrap();
}

fn main() {
    let scale: f32 = 2.0; // Crisp 2x HiDPI preview
    let w = (WINDOW_WIDTH as f32 * scale) as usize;
    let h = (WINDOW_HEIGHT as f32 * scale) as usize;

    let ctx = egui::Context::default();
    ctx.set_pixels_per_point(scale);
    configure_theme(&ctx);

    let params = Arc::new(FrameTrapParams::default());
    let curves = Arc::new(SharedCurves::new());
    let ghost = Arc::new(WaveformGhost::new());
    ghost.seed_demo_waveform();

    // Showcase a dynamic Time curve (Slot 28: Half-Rev Mixup) + Boom Bap Duck (Vol Slot 1)
    let gui_ctx: Arc<dyn GuiContext> = Arc::new(DummyGuiContext);
    let setter = ParamSetter::new(gui_ctx.as_ref());
    let mut ui_state = EditorUiState::default();

    // Set showcase slot 28 (Half-Rev Mixup) directly in the showcase copy of slot 1?
    // Even better: set time_slot via unsafe raw? No, default slot 1 is Half-Frame (1/2x)
    // and vol slot 1 is Boom Bap Duck: let's make slot 1 showcase an iconic multi-point curve
    // or keep Half-Frame (1/2x) which is iconic, with Boom Bap Duck overlaid in gold!

    let mut textures: HashMap<egui::TextureId, Texture> = HashMap::new();
    let mut final_shapes = Vec::new();

    for _ in 0..3 {
        let mut raw = RawInput::default();
        raw.screen_rect = Some(Rect::from_min_size(
            egui::Pos2::ZERO,
            Vec2::new(WINDOW_WIDTH as f32, WINDOW_HEIGHT as f32),
        ));
        let out = ctx.run(raw, |c| {
            draw_frame_trap_ui(c, &setter, &params, &curves, &ghost, &mut ui_state);
        });
        for (id, delta) in out.textures_delta.set {
            let [tw, th] = delta.image.size();
            let pixels: Vec<[u8; 4]> = match delta.image {
                egui::ImageData::Color(c) => c.pixels.iter().map(|p| p.to_array()).collect(),
                egui::ImageData::Font(f) => f.srgba_pixels(None).map(|p| p.to_array()).collect(),
            };
            if let Some([ox, oy]) = delta.pos {
                if let Some(tex) = textures.get_mut(&id) {
                    for y in 0..th {
                        for x in 0..tw {
                            let dx = ox + x;
                            let dy = oy + y;
                            if dx < tex.w && dy < tex.h {
                                tex.rgba[dy * tex.w + dx] = pixels[y * tw + x];
                            }
                        }
                    }
                }
            } else {
                textures.insert(
                    id,
                    Texture {
                        w: tw,
                        h: th,
                        rgba: pixels,
                    },
                );
            }
        }
        final_shapes = ctx.tessellate(out.shapes, scale);
    }

    let mut fb = vec![[13.0f32 / 255.0, 13.0 / 255.0, 18.0 / 255.0]; w * h];

    for cp in final_shapes {
        let clip = cp.clip_rect;
        let cx0 = ((clip.min.x * scale).floor() as isize).clamp(0, w as isize) as usize;
        let cy0 = ((clip.min.y * scale).floor() as isize).clamp(0, h as isize) as usize;
        let cx1 = ((clip.max.x * scale).ceil() as isize).clamp(0, w as isize) as usize;
        let cy1 = ((clip.max.y * scale).ceil() as isize).clamp(0, h as isize) as usize;

        if let Primitive::Mesh(mesh) = cp.primitive {
            let tex = textures.get(&mesh.texture_id);
            for tri in mesh.indices.chunks_exact(3) {
                let v0 = mesh.vertices[tri[0] as usize];
                let v1 = mesh.vertices[tri[1] as usize];
                let v2 = mesh.vertices[tri[2] as usize];

                let x0 = v0.pos.x * scale;
                let y0 = v0.pos.y * scale;
                let x1 = v1.pos.x * scale;
                let y1 = v1.pos.y * scale;
                let x2 = v2.pos.x * scale;
                let y2 = v2.pos.y * scale;

                let area = edge(x0, y0, x1, y1, x2, y2);
                if area.abs() < 1e-4 {
                    continue;
                }
                let inv_area = 1.0 / area;

                let min_x = (x0.min(x1).min(x2).floor() as isize).clamp(cx0 as isize, cx1 as isize)
                    as usize;
                let max_x =
                    (x0.max(x1).max(x2).ceil() as isize).clamp(cx0 as isize, cx1 as isize) as usize;
                let min_y = (y0.min(y1).min(y2).floor() as isize).clamp(cy0 as isize, cy1 as isize)
                    as usize;
                let max_y =
                    (y0.max(y1).max(y2).ceil() as isize).clamp(cy0 as isize, cy1 as isize) as usize;

                let c0: Color32 = v0.color;
                let c1: Color32 = v1.color;
                let c2: Color32 = v2.color;

                for py in min_y..max_y {
                    let fy = py as f32 + 0.5;
                    for px in min_x..max_x {
                        let fx = px as f32 + 0.5;
                        let w0 = edge(x1, y1, x2, y2, fx, fy) * inv_area;
                        let w1 = edge(x2, y2, x0, y0, fx, fy) * inv_area;
                        let w2 = 1.0 - w0 - w1;
                        if w0 < -1e-4 || w1 < -1e-4 || w2 < -1e-4 {
                            continue;
                        }

                        let vr =
                            (w0 * c0.r() as f32 + w1 * c1.r() as f32 + w2 * c2.r() as f32) / 255.0;
                        let vg =
                            (w0 * c0.g() as f32 + w1 * c1.g() as f32 + w2 * c2.g() as f32) / 255.0;
                        let vb =
                            (w0 * c0.b() as f32 + w1 * c1.b() as f32 + w2 * c2.b() as f32) / 255.0;
                        let va =
                            (w0 * c0.a() as f32 + w1 * c1.a() as f32 + w2 * c2.a() as f32) / 255.0;

                        let (sr, sg, sb, sa) = if let Some(t) = tex {
                            let u = w0 * v0.uv.x + w1 * v1.uv.x + w2 * v2.uv.x;
                            let v = w0 * v0.uv.y + w1 * v1.uv.y + w2 * v2.uv.y;
                            let tc = t.sample(u, v);
                            (vr * tc[0], vg * tc[1], vb * tc[2], va * tc[3])
                        } else {
                            (vr, vg, vb, va)
                        };

                        let dst = &mut fb[py * w + px];
                        let inv_a = 1.0 - sa;
                        dst[0] = sr + dst[0] * inv_a;
                        dst[1] = sg + dst[1] * inv_a;
                        dst[2] = sb + dst[2] * inv_a;
                    }
                }
            }
        }
    }

    let mut rgb = Vec::with_capacity(w * h * 3);
    for px in &fb {
        rgb.push((px[0].clamp(0.0, 1.0) * 255.0) as u8);
        rgb.push((px[1].clamp(0.0, 1.0) * 255.0) as u8);
        rgb.push((px[2].clamp(0.0, 1.0) * 255.0) as u8);
    }

    save_png("/workspace/frame-trap/ui_preview.png", w, h, &rgb);
    println!(
        "Rendered Frame Trap UI preview ({}x{}) -> /workspace/frame-trap/ui_preview.png",
        w, h
    );
}
