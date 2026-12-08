use ab_glyph::{Font, FontVec, PxScale, ScaleFont};

use crate::win_util::RectI;

#[derive(Clone, Copy, Debug, Default)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba {
    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    pub fn with_alpha(self, alpha_scale: f32) -> Self {
        let a = ((self.a as f32) * alpha_scale.clamp(0.0, 1.0)).round() as u8;
        Self { a, ..self }
    }

    pub fn lerp(self, other: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        let inv = 1.0 - t;
        Self {
            r: (self.r as f32 * inv + other.r as f32 * t).round() as u8,
            g: (self.g as f32 * inv + other.g as f32 * t).round() as u8,
            b: (self.b as f32 * inv + other.b as f32 * t).round() as u8,
            a: (self.a as f32 * inv + other.a as f32 * t).round() as u8,
        }
    }
}

/// Smooth anti-aliased premultiplied BGRA32 software canvas with dirty-rect tracking.
pub struct Canvas<'a> {
    pixels: &'a mut [u32],
    pub width: i32,
    pub height: i32,
    pub dirty: RectI,
}

/// Reusable local coverage mask so semi-transparent shadows, glows, and fading polylines
/// have ZERO overlap darkening at segment joints.
pub struct AlphaMask {
    origin_x: i32,
    origin_y: i32,
    w: i32,
    h: i32,
    buf: Vec<u8>,
}

impl AlphaMask {
    pub fn new() -> Self {
        Self {
            origin_x: 0,
            origin_y: 0,
            w: 0,
            h: 0,
            buf: Vec::new(),
        }
    }

    pub fn begin(&mut self, rect: RectI, canvas_w: i32, canvas_h: i32) -> bool {
        let r = rect.clamp_to(canvas_w, canvas_h);
        if r.is_empty() {
            self.w = 0;
            self.h = 0;
            return false;
        }
        self.origin_x = r.x;
        self.origin_y = r.y;
        self.w = r.w;
        self.h = r.h;
        let len = (r.w as usize) * (r.h as usize);
        if self.buf.len() < len {
            self.buf.resize(len, 0);
        }
        self.buf[..len].fill(0);
        true
    }

    /// Stamps an anti-aliased tapered capsule into the coverage mask using max() blending.
    pub fn stamp_tapered_capsule(
        &mut self,
        x0: f32,
        y0: f32,
        r0: f32,
        x1: f32,
        y1: f32,
        r1: f32,
        softness: f32,
    ) {
        if self.w <= 0 || self.h <= 0 {
            return;
        }
        let max_r = r0.max(r1) + softness.max(1.0) + 1.0;
        let bx0 = ((x0.min(x1) - max_r).floor() as i32).max(self.origin_x);
        let by0 = ((y0.min(y1) - max_r).floor() as i32).max(self.origin_y);
        let bx1 = ((x0.max(x1) + max_r).ceil() as i32).min(self.origin_x + self.w - 1);
        let by1 = ((y0.max(y1) + max_r).ceil() as i32).min(self.origin_y + self.h - 1);
        if bx0 > bx1 || by0 > by1 {
            return;
        }

        let vx = x1 - x0;
        let vy = y1 - y0;
        let len_sq = vx * vx + vy * vy;
        let inv_soft = 1.0 / softness.max(1.0);
        let mw = self.w as usize;

        for py in by0..=by1 {
            let fy = py as f32 + 0.5;
            let dy0 = fy - y0;
            let row = ((py - self.origin_y) as usize) * mw;
            for px in bx0..=bx1 {
                let fx = px as f32 + 0.5;
                let dx0 = fx - x0;
                let t = if len_sq > 1e-4 {
                    ((dx0 * vx + dy0 * vy) / len_sq).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let cx = x0 + vx * t;
                let cy = y0 + vy * t;
                let rad = r0 + (r1 - r0) * t;
                let d = (fx - cx).hypot(fy - cy) - rad;
                if d < softness {
                    let cov = ((softness - d) * inv_soft).clamp(0.0, 1.0);
                    let c8 = (cov * 255.0 + 0.5) as u8;
                    let idx = row + ((px - self.origin_x) as usize);
                    if c8 > self.buf[idx] {
                        self.buf[idx] = c8;
                    }
                }
            }
        }
    }

    pub fn composite_over(&self, canvas: &mut Canvas<'_>, color: Rgba, additive: bool) {
        if self.w <= 0 || self.h <= 0 || color.a == 0 {
            return;
        }
        canvas.mark_dirty(RectI::new(self.origin_x, self.origin_y, self.w, self.h));
        let mw = self.w as usize;
        let cw = canvas.width as usize;
        let ca = color.a as u32;
        for ly in 0..self.h {
            let mrow = (ly as usize) * mw;
            let crow = ((self.origin_y + ly) as usize) * cw + (self.origin_x as usize);
            for lx in 0..self.w {
                let cov = self.buf[mrow + lx as usize] as u32;
                if cov == 0 {
                    continue;
                }
                let a = (cov * ca + 127) / 255;
                if a == 0 {
                    continue;
                }
                let idx = crow + lx as usize;
                if additive {
                    blend_add_premul(&mut canvas.pixels[idx], color.r, color.g, color.b, a as u8);
                } else {
                    blend_over_premul(&mut canvas.pixels[idx], color.r, color.g, color.b, a as u8);
                }
            }
        }
    }
}

#[inline(always)]
fn blend_over_premul(dst: &mut u32, sr: u8, sg: u8, sb: u8, sa: u8) {
    if sa == 0 {
        return;
    }
    if sa == 255 {
        *dst = (255u32 << 24) | ((sr as u32) << 16) | ((sg as u32) << 8) | (sb as u32);
        return;
    }
    let a = sa as u32;
    let inv_a = 255 - a;
    let d = *dst;
    let da = (d >> 24) & 0xFF;
    let dr = (d >> 16) & 0xFF;
    let dg = (d >> 8) & 0xFF;
    let db = d & 0xFF;

    let pr = (sr as u32 * a + 127) / 255;
    let pg = (sg as u32 * a + 127) / 255;
    let pb = (sb as u32 * a + 127) / 255;

    let out_a = (a + (da * inv_a + 127) / 255).min(255);
    let out_r = (pr + (dr * inv_a + 127) / 255).min(255);
    let out_g = (pg + (dg * inv_a + 127) / 255).min(255);
    let out_b = (pb + (db * inv_a + 127) / 255).min(255);
    *dst = (out_a << 24) | (out_r << 16) | (out_g << 8) | out_b;
}

/// Premultiplied soft additive glow blend: adds bright luminous light without overflowing premul invariant.
#[inline(always)]
fn blend_add_premul(dst: &mut u32, sr: u8, sg: u8, sb: u8, sa: u8) {
    if sa == 0 {
        return;
    }
    let a = sa as u32;
    let d = *dst;
    let da = (d >> 24) & 0xFF;
    let dr = (d >> 16) & 0xFF;
    let dg = (d >> 8) & 0xFF;
    let db = d & 0xFF;

    let pr = (sr as u32 * a + 127) / 255;
    let pg = (sg as u32 * a + 127) / 255;
    let pb = (sb as u32 * a + 127) / 255;

    let out_r = (dr + pr).min(255);
    let out_g = (dg + pg).min(255);
    let out_b = (db + pb).min(255);
    let max_rgb = out_r.max(out_g).max(out_b);
    let out_a = (da + (a * (255 - da) + 127) / 255).max(max_rgb).min(255);
    *dst = (out_a << 24) | (out_r << 16) | (out_g << 8) | out_b;
}

impl<'a> Canvas<'a> {
    pub fn new(pixels: &'a mut [u32], width: i32, height: i32) -> Self {
        Self {
            pixels,
            width,
            height,
            dirty: RectI::empty(),
        }
    }

    #[inline]
    pub fn mark_dirty(&mut self, rect: RectI) {
        let clamped = rect.clamp_to(self.width, self.height);
        if !clamped.is_empty() {
            self.dirty = self.dirty.union(clamped);
        }
    }

    #[inline(always)]
    fn blend_pixel(&mut self, x: i32, y: i32, color: Rgba, cov: f32, additive: bool) {
        if x < 0 || y < 0 || x >= self.width || y >= self.height || cov <= 0.001 {
            return;
        }
        let a = ((color.a as f32) * cov.clamp(0.0, 1.0)).round() as u8;
        if a == 0 {
            return;
        }
        let idx = (y as usize) * (self.width as usize) + (x as usize);
        if additive {
            blend_add_premul(&mut self.pixels[idx], color.r, color.g, color.b, a);
        } else {
            blend_over_premul(&mut self.pixels[idx], color.r, color.g, color.b, a);
        }
    }

    /// Analytic signed-distance function for a rounded rectangle centered at (cx, cy).
    #[inline(always)]
    fn sdf_rounded_rect(px: f32, py: f32, cx: f32, cy: f32, hx: f32, hy: f32, rad: f32) -> f32 {
        let r = rad.min(hx).min(hy).max(0.0);
        let qx = (px - cx).abs() - (hx - r);
        let qy = (py - cy).abs() - (hy - r);
        qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
    }

    /// Soft analytic drop shadow under a rounded rectangle (zero blur passes needed!).
    pub fn draw_rounded_shadow(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        spread: f32,
        color: Rgba,
    ) {
        let pad = spread.max(2.0);
        let x0 = ((x - pad).floor() as i32).max(0);
        let y0 = ((y - pad).floor() as i32).max(0);
        let x1 = ((x + w + pad).ceil() as i32).min(self.width - 1);
        let y1 = ((y + h + pad).ceil() as i32).min(self.height - 1);
        if x0 > x1 || y0 > y1 {
            return;
        }
        self.mark_dirty(RectI::new(x0, y0, x1 - x0 + 1, y1 - y0 + 1));

        let cx = x + w * 0.5;
        let cy = y + h * 0.5;
        let hx = w * 0.5;
        let hy = h * 0.5;

        for py in y0..=y1 {
            let fy = py as f32 + 0.5;
            for px in x0..=x1 {
                let fx = px as f32 + 0.5;
                let d = Self::sdf_rounded_rect(fx, fy, cx, cy, hx, hy, radius);
                if d < pad {
                    let t = ((pad - d.max(0.0)) / pad).clamp(0.0, 1.0);
                    let falloff = t * t * (3.0 - 2.0 * t);
                    self.blend_pixel(px, py, color, falloff, false);
                }
            }
        }
    }

    pub fn fill_rounded_rect_vgrad(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        top: Rgba,
        bottom: Rgba,
    ) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let x0 = ((x - 1.5).floor() as i32).max(0);
        let y0 = ((y - 1.5).floor() as i32).max(0);
        let x1 = ((x + w + 1.5).ceil() as i32).min(self.width - 1);
        let y1 = ((y + h + 1.5).ceil() as i32).min(self.height - 1);
        if x0 > x1 || y0 > y1 {
            return;
        }
        self.mark_dirty(RectI::new(x0, y0, x1 - x0 + 1, y1 - y0 + 1));

        let cx = x + w * 0.5;
        let cy = y + h * 0.5;
        let hx = w * 0.5;
        let hy = h * 0.5;
        let inv_h = 1.0 / h.max(1.0);

        for py in y0..=y1 {
            let fy = py as f32 + 0.5;
            let ty = ((fy - y) * inv_h).clamp(0.0, 1.0);
            let col = top.lerp(bottom, ty);
            for px in x0..=x1 {
                let fx = px as f32 + 0.5;
                let d = Self::sdf_rounded_rect(fx, fy, cx, cy, hx, hy, radius);
                if d < 0.75 {
                    let cov = (0.5 - d).clamp(0.0, 1.0);
                    self.blend_pixel(px, py, col, cov, false);
                }
            }
        }
    }

    pub fn fill_rounded_rect(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32, color: Rgba) {
        self.fill_rounded_rect_vgrad(x, y, w, h, radius, color, color);
    }

    pub fn stroke_rounded_rect(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        thickness: f32,
        color: Rgba,
    ) {
        if w <= 0.0 || h <= 0.0 || thickness <= 0.0 {
            return;
        }
        let half_t = thickness * 0.5;
        let pad = half_t + 1.5;
        let x0 = ((x - pad).floor() as i32).max(0);
        let y0 = ((y - pad).floor() as i32).max(0);
        let x1 = ((x + w + pad).ceil() as i32).min(self.width - 1);
        let y1 = ((y + h + pad).ceil() as i32).min(self.height - 1);
        if x0 > x1 || y0 > y1 {
            return;
        }
        self.mark_dirty(RectI::new(x0, y0, x1 - x0 + 1, y1 - y0 + 1));

        let cx = x + w * 0.5;
        let cy = y + h * 0.5;
        let hx = w * 0.5;
        let hy = h * 0.5;

        for py in y0..=y1 {
            let fy = py as f32 + 0.5;
            for px in x0..=x1 {
                let fx = px as f32 + 0.5;
                let d = Self::sdf_rounded_rect(fx, fy, cx, cy, hx, hy, radius).abs() - half_t;
                if d < 0.75 {
                    let cov = (0.5 - d).clamp(0.0, 1.0);
                    self.blend_pixel(px, py, color, cov, false);
                }
            }
        }
    }

    pub fn fill_circle(&mut self, cx: f32, cy: f32, radius: f32, color: Rgba, additive: bool) {
        if radius <= 0.0 || color.a == 0 {
            return;
        }
        let x0 = ((cx - radius - 1.5).floor() as i32).max(0);
        let y0 = ((cy - radius - 1.5).floor() as i32).max(0);
        let x1 = ((cx + radius + 1.5).ceil() as i32).min(self.width - 1);
        let y1 = ((cy + radius + 1.5).ceil() as i32).min(self.height - 1);
        if x0 > x1 || y0 > y1 {
            return;
        }
        self.mark_dirty(RectI::new(x0, y0, x1 - x0 + 1, y1 - y0 + 1));

        for py in y0..=y1 {
            let dy = py as f32 + 0.5 - cy;
            for px in x0..=x1 {
                let dx = px as f32 + 0.5 - cx;
                let d = dx.hypot(dy) - radius;
                if d < 0.75 {
                    let cov = (0.5 - d).clamp(0.0, 1.0);
                    self.blend_pixel(px, py, color, cov, additive);
                }
            }
        }
    }

    pub fn fill_radial_glow(&mut self, cx: f32, cy: f32, radius: f32, color: Rgba, additive: bool) {
        if radius <= 0.5 || color.a == 0 {
            return;
        }
        let x0 = ((cx - radius - 1.0).floor() as i32).max(0);
        let y0 = ((cy - radius - 1.0).floor() as i32).max(0);
        let x1 = ((cx + radius + 1.0).ceil() as i32).min(self.width - 1);
        let y1 = ((cy + radius + 1.0).ceil() as i32).min(self.height - 1);
        if x0 > x1 || y0 > y1 {
            return;
        }
        self.mark_dirty(RectI::new(x0, y0, x1 - x0 + 1, y1 - y0 + 1));

        let inv_r = 1.0 / radius;
        for py in y0..=y1 {
            let dy = py as f32 + 0.5 - cy;
            for px in x0..=x1 {
                let dx = px as f32 + 0.5 - cx;
                let t = (1.0 - dx.hypot(dy) * inv_r).clamp(0.0, 1.0);
                if t > 0.001 {
                    let falloff = t * t * t;
                    self.blend_pixel(px, py, color, falloff, additive);
                }
            }
        }
    }

    pub fn stroke_ring(
        &mut self,
        cx: f32,
        cy: f32,
        radius: f32,
        thickness: f32,
        color: Rgba,
        additive: bool,
    ) {
        if radius <= 0.0 || thickness <= 0.0 || color.a == 0 {
            return;
        }
        let half_t = thickness * 0.5;
        let outer = radius + half_t + 1.5;
        let x0 = ((cx - outer).floor() as i32).max(0);
        let y0 = ((cy - outer).floor() as i32).max(0);
        let x1 = ((cx + outer).ceil() as i32).min(self.width - 1);
        let y1 = ((cy + outer).ceil() as i32).min(self.height - 1);
        if x0 > x1 || y0 > y1 {
            return;
        }
        self.mark_dirty(RectI::new(x0, y0, x1 - x0 + 1, y1 - y0 + 1));

        for py in y0..=y1 {
            let dy = py as f32 + 0.5 - cy;
            for px in x0..=x1 {
                let dx = px as f32 + 0.5 - cx;
                let dist = dx.hypot(dy);
                let d = (dist - radius).abs() - half_t;
                if d < 1.0 {
                    let cov = (0.75 - d).clamp(0.0, 1.0);
                    self.blend_pixel(px, py, color, cov, additive);
                }
            }
        }
    }

    pub fn draw_tapered_capsule(
        &mut self,
        x0: f32,
        y0: f32,
        r0: f32,
        x1: f32,
        y1: f32,
        r1: f32,
        color: Rgba,
        additive: bool,
    ) {
        if color.a == 0 {
            return;
        }
        let max_r = r0.max(r1) + 1.5;
        let bx0 = ((x0.min(x1) - max_r).floor() as i32).max(0);
        let by0 = ((y0.min(y1) - max_r).floor() as i32).max(0);
        let bx1 = ((x0.max(x1) + max_r).ceil() as i32).min(self.width - 1);
        let by1 = ((y0.max(y1) + max_r).ceil() as i32).min(self.height - 1);
        if bx0 > bx1 || by0 > by1 {
            return;
        }
        self.mark_dirty(RectI::new(bx0, by0, bx1 - bx0 + 1, by1 - by0 + 1));

        let vx = x1 - x0;
        let vy = y1 - y0;
        let len_sq = vx * vx + vy * vy;

        for py in by0..=by1 {
            let fy = py as f32 + 0.5;
            let dy0 = fy - y0;
            for px in bx0..=bx1 {
                let fx = px as f32 + 0.5;
                let dx0 = fx - x0;
                let t = if len_sq > 1e-4 {
                    ((dx0 * vx + dy0 * vy) / len_sq).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let qx = x0 + vx * t;
                let qy = y0 + vy * t;
                let rad = r0 + (r1 - r0) * t;
                let d = (fx - qx).hypot(fy - qy) - rad;
                if d < 0.75 {
                    let cov = (0.5 - d).clamp(0.0, 1.0);
                    self.blend_pixel(px, py, color, cov, additive);
                }
            }
        }
    }

    pub fn draw_line(
        &mut self,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        radius: f32,
        color: Rgba,
        additive: bool,
    ) {
        self.draw_tapered_capsule(x0, y0, radius, x1, y1, radius, color, additive);
    }

    /// Crisp 8-ray starburst diamond flash for supersonic whip crack impact.
    pub fn draw_starburst(
        &mut self,
        cx: f32,
        cy: f32,
        radius: f32,
        angle: f32,
        core_color: Rgba,
        glow_color: Rgba,
    ) {
        if radius <= 1.0 {
            return;
        }
        self.fill_radial_glow(cx, cy, radius * 0.9, glow_color, true);
        for i in 0..4 {
            let a = angle + (i as f32) * std::f32::consts::FRAC_PI_4;
            let len = if i % 2 == 0 { radius } else { radius * 0.58 };
            let w = if i % 2 == 0 {
                (radius * 0.085).clamp(1.2, 4.0)
            } else {
                (radius * 0.055).clamp(0.9, 2.5)
            };
            let dx = a.cos() * len;
            let dy = a.sin() * len;
            self.draw_tapered_capsule(cx, cy, w, cx + dx, cy + dy, 0.3, core_color, true);
            self.draw_tapered_capsule(cx, cy, w, cx - dx, cy - dy, 0.3, core_color, true);
        }
        self.fill_circle(cx, cy, (radius * 0.14).clamp(1.5, 6.0), core_color, true);
    }

    pub fn draw_text(
        &mut self,
        font: &FontVec,
        text: &str,
        x: f32,
        baseline_y: f32,
        px_size: f32,
        color: Rgba,
    ) {
        if text.is_empty() || color.a == 0 {
            return;
        }
        let scale = PxScale::from(px_size);
        let scaled = font.as_scaled(scale);
        let mut pen_x = x;
        let mut prev_id = None;
        let mut dirty = RectI::empty();

        for ch in text.chars() {
            let gid = font.glyph_id(ch);
            if let Some(prev) = prev_id {
                pen_x += scaled.kern(prev, gid);
            }
            let glyph = gid.with_scale_and_position(scale, ab_glyph::point(pen_x, baseline_y));
            if let Some(outlined) = font.outline_glyph(glyph) {
                let bounds = outlined.px_bounds();
                let gx0 = bounds.min.x.floor() as i32;
                let gy0 = bounds.min.y.floor() as i32;
                let gw = (bounds.width().ceil() as i32).max(1);
                let gh = (bounds.height().ceil() as i32).max(1);
                dirty = dirty.union(RectI::new(gx0, gy0, gw, gh));
                outlined.draw(|rx, ry, cov| {
                    if cov > 0.01 {
                        let px = gx0 + rx as i32;
                        let py = gy0 + ry as i32;
                        self.blend_pixel(px, py, color, cov, false);
                    }
                });
            }
            pen_x += scaled.h_advance(gid);
            prev_id = Some(gid);
        }
        self.mark_dirty(dirty);
    }

    pub fn draw_text_centered(
        &mut self,
        font: &FontVec,
        text: &str,
        cx: f32,
        cy: f32,
        px_size: f32,
        color: Rgba,
    ) {
        let (w, ascent, _descent) = measure_text(font, text, px_size);
        let x = cx - w * 0.5;
        // Cap height in Segoe UI is ~0.71 of ascent, so visual vertical center sits at baseline = cy + cap_h / 2.
        let baseline_y = cy + ascent * 0.34;
        self.draw_text(font, text, x, baseline_y, px_size, color);
    }
}

pub fn measure_text(font: &FontVec, text: &str, px_size: f32) -> (f32, f32, f32) {
    let scale = PxScale::from(px_size);
    let scaled = font.as_scaled(scale);
    let mut width = 0.0f32;
    let mut prev_id = None;
    for ch in text.chars() {
        let gid = font.glyph_id(ch);
        if let Some(prev) = prev_id {
            width += scaled.kern(prev, gid);
        }
        width += scaled.h_advance(gid);
        prev_id = Some(gid);
    }
    (width, scaled.ascent(), scaled.descent())
}

pub struct FontBank {
    pub semibold: FontVec,
    pub bold: FontVec,
}

impl FontBank {
    pub fn load_system() -> Option<Self> {
        let load = |paths: &[&str]| -> Option<FontVec> {
            for p in paths {
                if let Ok(bytes) = std::fs::read(p) {
                    if let Ok(font) = FontVec::try_from_vec(bytes) {
                        return Some(font);
                    }
                }
            }
            None
        };
        let semibold = load(&[
            r"C:\Windows\Fonts\seguisb.ttf",
            r"C:\Windows\Fonts\segoeuib.ttf",
            r"C:\Windows\Fonts\arialbd.ttf",
            r"C:\Windows\Fonts\segoeui.ttf",
            r"C:\Windows\Fonts\arial.ttf",
        ])?;
        let bold = load(&[
            r"C:\Windows\Fonts\segoeuib.ttf",
            r"C:\Windows\Fonts\arialbd.ttf",
            r"C:\Windows\Fonts\seguisb.ttf",
            r"C:\Windows\Fonts\segoeui.ttf",
            r"C:\Windows\Fonts\arial.ttf",
        ])?;

        Some(Self { semibold, bold })
    }
}
