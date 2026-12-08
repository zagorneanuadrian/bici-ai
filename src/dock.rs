use crate::canvas::{Canvas, FontBank, Rgba};
use crate::whip::{AutoMode, ThemePalette, WhipEngine};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DockAction {
    None,
    Drag,
    StrikeNow,
    ToggleWhipMode,
    CycleAuto,
    CycleTheme,
    ToggleMute,
    HideToTray,
    Exit,
}

#[derive(Clone, Copy)]
struct RectF {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

impl RectF {
    const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    fn contains(self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }
}

/// Sleek glassmorphic floating capsule dock rendered with per-pixel alpha anti-aliasing.
pub struct DockWidget {
    pub hover: DockAction,
    pub pressed: DockAction,
    pub scale: f32,
}

impl DockWidget {
    pub const PAD: f32 = 14.0;
    pub const PILL_W: f32 = 484.0;
    pub const PILL_H: f32 = 58.0;

    // Logical hit rects (relative to pill top-left)
    const BTN_STRIKE: RectF = RectF::new(130.0, 11.0, 68.0, 34.0);
    const BTN_WHIP_MODE: RectF = RectF::new(205.0, 11.0, 88.0, 34.0);
    const BTN_AUTO: RectF = RectF::new(300.0, 11.0, 62.0, 34.0);
    const BTN_THEME: RectF = RectF::new(369.0, 15.0, 26.0, 26.0);
    const BTN_MUTE: RectF = RectF::new(399.0, 15.0, 26.0, 26.0);
    const BTN_HIDE: RectF = RectF::new(430.0, 17.0, 22.0, 22.0);
    const BTN_EXIT: RectF = RectF::new(455.0, 17.0, 22.0, 22.0);

    pub fn new(scale: f32) -> Self {
        Self {
            hover: DockAction::None,
            pressed: DockAction::None,
            scale,
        }
    }

    pub fn pixel_size(&self) -> (i32, i32) {
        let w = ((Self::PILL_W + Self::PAD * 2.0) * self.scale).ceil() as i32;
        let h = ((Self::PILL_H + Self::PAD * 2.0) * self.scale).ceil() as i32;
        (w, h)
    }

    pub fn hit_test(&self, px_x: i32, px_y: i32) -> DockAction {
        let lx = (px_x as f32 / self.scale) - Self::PAD;
        let ly = (px_y as f32 / self.scale) - Self::PAD;

        if lx < 0.0 || ly < 0.0 || lx > Self::PILL_W || ly > Self::PILL_H {
            return DockAction::None;
        }
        // Check capsule rounded corners
        let r = Self::PILL_H * 0.5;
        if lx < r {
            let dx = lx - r;
            let dy = ly - r;
            if dx * dx + dy * dy > r * r {
                return DockAction::None;
            }
        } else if lx > Self::PILL_W - r {
            let dx = lx - (Self::PILL_W - r);
            let dy = ly - r;
            if dx * dx + dy * dy > r * r {
                return DockAction::None;
            }
        }

        if Self::BTN_STRIKE.contains(lx, ly) {
            return DockAction::StrikeNow;
        }
        if Self::BTN_WHIP_MODE.contains(lx, ly) {
            return DockAction::ToggleWhipMode;
        }
        if Self::BTN_AUTO.contains(lx, ly) {
            return DockAction::CycleAuto;
        }
        if Self::BTN_THEME.contains(lx, ly) {
            return DockAction::CycleTheme;
        }
        if Self::BTN_MUTE.contains(lx, ly) {
            return DockAction::ToggleMute;
        }
        if Self::BTN_HIDE.contains(lx, ly) {
            return DockAction::HideToTray;
        }
        if Self::BTN_EXIT.contains(lx, ly) {
            return DockAction::Exit;
        }
        DockAction::Drag
    }

    pub fn render(
        &self,
        canvas: &mut Canvas<'_>,
        fonts: &FontBank,
        engine: &WhipEngine,
        muted: bool,
    ) {
        let s = self.scale;
        let ox = Self::PAD * s;
        let oy = Self::PAD * s;
        let pw = Self::PILL_W * s;
        let ph = Self::PILL_H * s;
        let radius = ph * 0.5;
        let pal = engine.theme.palette();
        let pulse = engine.dock_pulse;

        // 1. Soft multi-layer ambient shadow
        canvas.draw_rounded_shadow(
            ox,
            oy + 4.0 * s,
            pw,
            ph,
            radius,
            11.0 * s,
            Rgba::new(0, 0, 0, 138),
        );
        if pulse > 0.02 {
            canvas.draw_rounded_shadow(
                ox,
                oy,
                pw,
                ph,
                radius,
                10.0 * s,
                pal.accent.with_alpha(pulse * 0.36),
            );
        }

        // 2. Obsidian glass pill fill
        canvas.fill_rounded_rect_vgrad(
            ox,
            oy,
            pw,
            ph,
            radius,
            Rgba::new(26, 27, 37, 238),
            Rgba::new(14, 15, 22, 245),
        );

        // Subtle top glass rim sheen
        canvas.stroke_rounded_rect(
            ox + 0.6 * s,
            oy + 0.6 * s,
            pw - 1.2 * s,
            ph - 1.2 * s,
            radius - 0.6 * s,
            1.1 * s,
            Rgba::new(255, 255, 255, 32).lerp(pal.accent_bright.with_alpha(0.75), pulse * 0.8),
        );

        // 3. Bottom AI Motivation Energy Bar (inset inside lower rim)
        let bar_x = ox + 32.0 * s;
        let bar_y = oy + 52.0 * s;
        let bar_w = pw - 64.0 * s;
        let bar_h = 2.6 * s;
        canvas.fill_rounded_rect(
            bar_x,
            bar_y,
            bar_w,
            bar_h,
            bar_h * 0.5,
            Rgba::new(255, 255, 255, 16),
        );
        let fill_w = (bar_w * engine.motivation).clamp(0.0, bar_w);
        if fill_w > 2.0 * s {
            canvas.fill_rounded_rect(
                bar_x,
                bar_y,
                fill_w,
                bar_h,
                bar_h * 0.5,
                pal.accent.lerp(pal.accent_bright, pulse * 0.65),
            );
            canvas.fill_radial_glow(
                bar_x + fill_w,
                bar_y + bar_h * 0.5,
                7.0 * s,
                pal.accent_bright.with_alpha(0.7),
                true,
            );
        }

        // 4. Left Brand Emblem + Live Strike Counter
        let ecx = ox + 30.0 * s;
        let ecy = oy + 28.0 * s;
        canvas.fill_circle(
            ecx,
            ecy,
            15.5 * s,
            Rgba::new(255, 255, 255, 14).lerp(pal.accent.with_alpha(0.32), pulse),
            false,
        );
        canvas.stroke_ring(
            ecx,
            ecy,
            15.5 * s,
            1.1 * s,
            pal.accent.with_alpha(0.45 + 0.45 * pulse),
            false,
        );
        self.draw_whip_emblem(canvas, ecx, ecy, s, pal);

        let count_str = engine.strike_count.to_string();
        let count_col = Rgba::rgb(250, 249, 245).lerp(pal.accent_bright, pulse * 0.85);
        canvas.draw_text(
            &fonts.bold,
            &count_str,
            ox + 53.0 * s,
            oy + 28.5 * s,
            16.5 * s,
            count_col,
        );

        let sub_text = if engine.combo >= 2 {
            format!("COMBO x{}", engine.combo)
        } else if engine.motivation >= 0.08 {
            format!("AI {}%", (engine.motivation * 100.0).round() as i32)
        } else {
            "BICI AI".to_string()
        };
        let sub_col = if engine.combo >= 2 {
            pal.accent_bright
        } else {
            Rgba::new(165, 170, 186, 220)
        };
        canvas.draw_text(
            &fonts.semibold,
            &sub_text,
            ox + 53.0 * s,
            oy + 42.0 * s,
            10.2 * s,
            sub_col,
        );

        // Vertical hairline divider
        canvas.draw_line(
            ox + 121.0 * s,
            oy + 14.0 * s,
            ox + 121.0 * s,
            oy + 42.0 * s,
            0.6 * s,
            Rgba::new(255, 255, 255, 22),
            false,
        );

        // 5. Primary "Bici!" Button
        self.draw_primary_button(canvas, fonts, ox, oy, s, Self::BTN_STRIKE, "Bici!", pal);

        // 6. Toggle "Mod Bici" Button
        self.draw_toggle_button(
            canvas,
            fonts,
            ox,
            oy,
            s,
            Self::BTN_WHIP_MODE,
            "Mod Bici",
            engine.whip_mode,
            false,
            DockAction::ToggleWhipMode,
            pal,
        );

        // 7. Cycle "Auto / Turbo" Button
        self.draw_toggle_button(
            canvas,
            fonts,
            ox,
            oy,
            s,
            Self::BTN_AUTO,
            engine.auto_mode.label_ro(),
            engine.auto_mode != AutoMode::Off,
            engine.auto_mode == AutoMode::Turbo,
            DockAction::CycleAuto,
            pal,
        );

        // 8. Theme Color Orb Button
        self.draw_theme_button(canvas, ox, oy, s, Self::BTN_THEME, pal);

        // 9. Sound Mute/Unmute Icon Button
        self.draw_sound_button(canvas, ox, oy, s, Self::BTN_MUTE, muted, pal);

        // 10. Minimize to Tray & Close Buttons
        self.draw_utility_button(canvas, ox, oy, s, Self::BTN_HIDE, DockAction::HideToTray, false);
        self.draw_utility_button(canvas, ox, oy, s, Self::BTN_EXIT, DockAction::Exit, true);
    }

    fn draw_whip_emblem(&self, canvas: &mut Canvas<'_>, cx: f32, cy: f32, s: f32, pal: ThemePalette) {
        // Stylized S-curve coiled bullwhip icon inside the circular badge
        let pts: [(f32, f32, f32); 7] = [
            (-7.0, 6.5, 2.0),
            (-3.2, 3.0, 1.65),
            (-4.8, -2.0, 1.35),
            (0.0, -5.8, 1.15),
            (5.2, -4.4, 0.95),
            (7.4, 0.2, 0.78),
            (4.8, 4.0, 0.62),
        ];
        for i in 0..pts.len() - 1 {
            let (x0, y0, r0) = pts[i];
            let (x1, y1, r1) = pts[i + 1];
            let col = if i == 0 {
                pal.collar
            } else if i == pts.len() - 2 {
                pal.cracker
            } else {
                pal.accent
            };
            canvas.draw_tapered_capsule(
                cx + x0 * s,
                cy + y0 * s,
                r0 * s,
                cx + x1 * s,
                cy + y1 * s,
                r1 * s,
                col,
                false,
            );
        }
        // Tiny golden spark near upper right
        canvas.fill_radial_glow(
            cx + 6.2 * s,
            cy - 6.0 * s,
            4.5 * s,
            pal.accent_bright.with_alpha(0.9),
            true,
        );
        canvas.fill_circle(
            cx + 6.2 * s,
            cy - 6.0 * s,
            1.25 * s,
            Rgba::rgb(255, 255, 245),
            true,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_primary_button(
        &self,
        canvas: &mut Canvas<'_>,
        fonts: &FontBank,
        ox: f32,
        oy: f32,
        s: f32,
        r: RectF,
        label: &str,
        pal: ThemePalette,
    ) {
        let hovered = self.hover == DockAction::StrikeNow;
        let pressed = self.pressed == DockAction::StrikeNow;
        let bx = ox + r.x * s;
        let by = oy + r.y * s + if pressed { 0.8 * s } else { 0.0 };
        let bw = r.w * s;
        let bh = r.h * s;
        let rad = bh * 0.5;

        let top = if pressed {
            pal.accent
        } else if hovered {
            pal.accent_bright
        } else {
            pal.accent.lerp(pal.accent_bright, 0.25)
        };
        let bot = if hovered {
            pal.accent
        } else {
            pal.accent_dark
        };

        if hovered {
            canvas.draw_rounded_shadow(bx, by, bw, bh, rad, 6.0 * s, pal.accent.with_alpha(0.45));
        }
        canvas.fill_rounded_rect_vgrad(bx, by, bw, bh, rad, top, bot);
        canvas.stroke_rounded_rect(
            bx,
            by,
            bw,
            bh,
            rad,
            1.0 * s,
            Rgba::new(255, 255, 255, if hovered { 115 } else { 64 }),
        );
        canvas.draw_text_centered(
            &fonts.bold,
            label,
            bx + bw * 0.5,
            by + bh * 0.5,
            13.5 * s,
            Rgba::rgb(20, 15, 16),
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_toggle_button(
        &self,
        canvas: &mut Canvas<'_>,
        fonts: &FontBank,
        ox: f32,
        oy: f32,
        s: f32,
        r: RectF,
        label: &str,
        active: bool,
        strong_active: bool,
        action: DockAction,
        pal: ThemePalette,
    ) {
        let hovered = self.hover == action;
        let pressed = self.pressed == action;
        let bx = ox + r.x * s;
        let by = oy + r.y * s + if pressed { 0.8 * s } else { 0.0 };
        let bw = r.w * s;
        let bh = r.h * s;
        let rad = bh * 0.5;

        if active {
            let fill_alpha = if strong_active { 0.34 } else { 0.22 };
            let hover_boost = if hovered { 0.08 } else { 0.0 };
            canvas.fill_rounded_rect(
                bx,
                by,
                bw,
                bh,
                rad,
                pal.accent.with_alpha(fill_alpha + hover_boost),
            );
            canvas.stroke_rounded_rect(
                bx,
                by,
                bw,
                bh,
                rad,
                1.25 * s,
                pal.accent.lerp(pal.accent_bright, if strong_active { 0.5 } else { 0.15 }),
            );
            // Glowing active dot
            let dx = bx + 12.0 * s;
            let dy = by + bh * 0.5;
            canvas.fill_radial_glow(dx, dy, 6.0 * s, pal.accent_bright.with_alpha(0.75), true);
            canvas.fill_circle(dx, dy, 3.0 * s, pal.accent_bright, false);
            canvas.draw_text_centered(
                &fonts.semibold,
                label,
                bx + bw * 0.5 + 4.5 * s,
                by + bh * 0.5,
                12.5 * s,
                pal.accent_bright,
            );
        } else {
            let bg = if hovered {
                Rgba::new(255, 255, 255, 28)
            } else {
                Rgba::new(255, 255, 255, 14)
            };
            canvas.fill_rounded_rect(bx, by, bw, bh, rad, bg);
            canvas.stroke_rounded_rect(
                bx,
                by,
                bw,
                bh,
                rad,
                1.0 * s,
                Rgba::new(255, 255, 255, if hovered { 54 } else { 26 }),
            );
            canvas.draw_text_centered(
                &fonts.semibold,
                label,
                bx + bw * 0.5,
                by + bh * 0.5,
                12.5 * s,
                Rgba::new(228, 232, 242, 242),
            );
        }
    }

    fn draw_theme_button(
        &self,
        canvas: &mut Canvas<'_>,
        ox: f32,
        oy: f32,
        s: f32,
        r: RectF,
        pal: ThemePalette,
    ) {
        let hovered = self.hover == DockAction::CycleTheme;
        let cx = ox + (r.x + r.w * 0.5) * s;
        let cy = oy + (r.y + r.h * 0.5) * s;
        let rad = r.w * 0.5 * s;

        canvas.fill_circle(
            cx,
            cy,
            rad,
            Rgba::new(255, 255, 255, if hovered { 30 } else { 14 }),
            false,
        );
        canvas.stroke_ring(
            cx,
            cy,
            rad,
            1.0 * s,
            if hovered {
                pal.accent_bright.with_alpha(0.75)
            } else {
                Rgba::new(255, 255, 255, 28)
            },
            false,
        );
        // Inner glowing theme orb
        canvas.fill_radial_glow(cx, cy, 9.0 * s, pal.accent.with_alpha(0.55), true);
        canvas.fill_circle(cx, cy, 6.2 * s, pal.accent, false);
        canvas.fill_circle(
            cx - 1.8 * s,
            cy - 1.8 * s,
            2.4 * s,
            pal.accent_bright.with_alpha(0.9),
            false,
        );
    }

    fn draw_sound_button(
        &self,
        canvas: &mut Canvas<'_>,
        ox: f32,
        oy: f32,
        s: f32,
        r: RectF,
        muted: bool,
        pal: ThemePalette,
    ) {
        let hovered = self.hover == DockAction::ToggleMute;
        let cx = ox + (r.x + r.w * 0.5) * s;
        let cy = oy + (r.y + r.h * 0.5) * s;
        let rad = r.w * 0.5 * s;

        canvas.fill_circle(
            cx,
            cy,
            rad,
            Rgba::new(255, 255, 255, if hovered { 30 } else { 14 }),
            false,
        );
        canvas.stroke_ring(
            cx,
            cy,
            rad,
            1.0 * s,
            Rgba::new(255, 255, 255, if hovered { 58 } else { 26 }),
            false,
        );

        let icon_col = if muted {
            Rgba::new(150, 155, 170, 210)
        } else if hovered {
            pal.accent_bright
        } else {
            Rgba::new(232, 236, 245, 240)
        };

        // Speaker body (compact clean vector)
        canvas.fill_rounded_rect(
            cx - 6.2 * s,
            cy - 2.6 * s,
            3.6 * s,
            5.2 * s,
            1.0 * s,
            icon_col,
        );
        // Speaker cone
        canvas.draw_tapered_capsule(
            cx - 3.0 * s,
            cy,
            2.3 * s,
            cx + 0.5 * s,
            cy,
            4.8 * s,
            icon_col,
            false,
        );

        if muted {
            // Diagonal mute slash
            canvas.draw_line(
                cx - 6.0 * s,
                cy - 5.6 * s,
                cx + 6.0 * s,
                cy + 5.6 * s,
                1.3 * s,
                Rgba::rgb(240, 88, 88),
                false,
            );
        } else {
            // Sound wave arcs (represented crisply with small curved strokes)
            canvas.draw_line(
                cx + 3.2 * s,
                cy - 2.6 * s,
                cx + 4.3 * s,
                cy,
                0.9 * s,
                icon_col,
                false,
            );
            canvas.draw_line(
                cx + 4.3 * s,
                cy,
                cx + 3.2 * s,
                cy + 2.6 * s,
                0.9 * s,
                icon_col,
                false,
            );
            canvas.draw_line(
                cx + 5.6 * s,
                cy - 4.4 * s,
                cx + 7.1 * s,
                cy,
                0.9 * s,
                icon_col.with_alpha(0.75),
                false,
            );
            canvas.draw_line(
                cx + 7.1 * s,
                cy,
                cx + 5.6 * s,
                cy + 4.4 * s,
                0.9 * s,
                icon_col.with_alpha(0.75),
                false,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_utility_button(
        &self,
        canvas: &mut Canvas<'_>,
        ox: f32,
        oy: f32,
        s: f32,
        r: RectF,
        action: DockAction,
        is_close: bool,
    ) {
        let hovered = self.hover == action;
        let cx = ox + (r.x + r.w * 0.5) * s;
        let cy = oy + (r.y + r.h * 0.5) * s;
        let rad = r.w * 0.5 * s;

        let bg = if hovered && is_close {
            Rgba::new(225, 62, 68, 215)
        } else if hovered {
            Rgba::new(255, 255, 255, 34)
        } else {
            Rgba::new(255, 255, 255, 10)
        };
        canvas.fill_circle(cx, cy, rad, bg, false);

        let fg = if hovered {
            Rgba::rgb(255, 255, 255)
        } else {
            Rgba::new(182, 188, 204, 215)
        };

        if is_close {
            let d = 3.8 * s;
            canvas.draw_line(cx - d, cy - d, cx + d, cy + d, 1.15 * s, fg, false);
            canvas.draw_line(cx + d, cy - d, cx - d, cy + d, 1.15 * s, fg, false);
        } else {
            // Minimize / Hide to tray dash
            let d = 4.2 * s;
            canvas.draw_line(cx - d, cy + 0.5 * s, cx + d, cy + 0.5 * s, 1.15 * s, fg, false);
        }
    }
}
