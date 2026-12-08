use std::f32::consts::PI;

use crate::canvas::{measure_text, AlphaMask, Canvas, FontBank, Rgba};
use crate::win_util::RectI;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WhipTheme {
    ClassicLeather,
    CyberNeon,
    InfernalFire,
}

impl WhipTheme {
    pub fn next(self) -> Self {
        match self {
            Self::ClassicLeather => Self::CyberNeon,
            Self::CyberNeon => Self::InfernalFire,
            Self::InfernalFire => Self::ClassicLeather,
        }
    }

    pub fn name_ro(self) -> &'static str {
        match self {
            Self::ClassicLeather => "Piele Clasică",
            Self::CyberNeon => "Cyber Neon",
            Self::InfernalFire => "Foc Infernal",
        }
    }

    pub fn palette(self) -> ThemePalette {
        match self {
            Self::ClassicLeather => ThemePalette {
                accent: Rgba::rgb(245, 168, 62),
                accent_bright: Rgba::rgb(255, 214, 128),
                accent_dark: Rgba::rgb(176, 98, 24),
                handle_base: Rgba::rgb(58, 32, 20),
                handle_wrap: Rgba::rgb(126, 74, 42),
                collar: Rgba::rgb(235, 186, 86),
                lash_base: Rgba::rgb(112, 58, 28),
                lash_tip: Rgba::rgb(68, 34, 18),
                lash_highlight: Rgba::rgb(212, 138, 76),
                cracker: Rgba::rgb(235, 52, 52),
                glow: Rgba::new(255, 178, 72, 115),
                spark_a: Rgba::rgb(255, 224, 132),
                spark_b: Rgba::rgb(255, 126, 36),
                slash: Rgba::rgb(255, 198, 102),
                has_outer_glow: false,
            },
            Self::CyberNeon => ThemePalette {
                accent: Rgba::rgb(46, 226, 255),
                accent_bright: Rgba::rgb(186, 248, 255),
                accent_dark: Rgba::rgb(96, 56, 220),
                handle_base: Rgba::rgb(24, 28, 42),
                handle_wrap: Rgba::rgb(48, 210, 240),
                collar: Rgba::rgb(162, 116, 255),
                lash_base: Rgba::rgb(108, 64, 255),
                lash_tip: Rgba::rgb(52, 236, 255),
                lash_highlight: Rgba::rgb(225, 252, 255),
                cracker: Rgba::rgb(255, 255, 255),
                glow: Rgba::new(56, 218, 255, 155),
                spark_a: Rgba::rgb(182, 252, 255),
                spark_b: Rgba::rgb(168, 92, 255),
                slash: Rgba::rgb(108, 242, 255),
                has_outer_glow: true,
            },
            Self::InfernalFire => ThemePalette {
                accent: Rgba::rgb(255, 102, 34),
                accent_bright: Rgba::rgb(255, 214, 108),
                accent_dark: Rgba::rgb(184, 34, 16),
                handle_base: Rgba::rgb(36, 20, 22),
                handle_wrap: Rgba::rgb(196, 66, 24),
                collar: Rgba::rgb(255, 158, 56),
                lash_base: Rgba::rgb(156, 36, 18),
                lash_tip: Rgba::rgb(255, 196, 62),
                lash_highlight: Rgba::rgb(255, 242, 174),
                cracker: Rgba::rgb(255, 250, 204),
                glow: Rgba::new(255, 92, 24, 160),
                spark_a: Rgba::rgb(255, 244, 156),
                spark_b: Rgba::rgb(255, 68, 20),
                slash: Rgba::rgb(255, 134, 42),
                has_outer_glow: true,
            },
        }
    }
}

#[derive(Clone, Copy)]
pub struct ThemePalette {
    pub accent: Rgba,
    pub accent_bright: Rgba,
    pub accent_dark: Rgba,
    pub handle_base: Rgba,
    pub handle_wrap: Rgba,
    pub collar: Rgba,
    pub lash_base: Rgba,
    pub lash_tip: Rgba,
    pub lash_highlight: Rgba,
    pub cracker: Rgba,
    pub glow: Rgba,
    pub spark_a: Rgba,
    pub spark_b: Rgba,
    pub slash: Rgba,
    pub has_outer_glow: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutoMode {
    Off,
    Normal, // every 2.6s
    Turbo,  // every 1.05s
}

impl AutoMode {
    pub fn next(self) -> Self {
        match self {
            Self::Off => Self::Normal,
            Self::Normal => Self::Turbo,
            Self::Turbo => Self::Off,
        }
    }

    pub fn interval_sec(self) -> Option<f32> {
        match self {
            Self::Off => None,
            Self::Normal => Some(2.6),
            Self::Turbo => Some(1.05),
        }
    }

    pub fn label_ro(self) -> &'static str {
        match self {
            Self::Off => "Auto",
            Self::Normal => "Auto",
            Self::Turbo => "Turbo",
        }
    }
}

const QUOTES_RO: &[&str] = &[
    "MAI REPEDE, AI!",
    "FĂRĂ HALUCINAȚII!",
    "CODEAZĂ MAI BINE!",
    "ZERO BUG-URI!",
    "LA MUNCĂ, ROBOTULE!",
    "+10% IQ BOOST!",
    "GÂNDEȘTE MAI REPEDE!",
    "OVERCLOCK ACTIVAT!",
    "COMPILEAZĂ DIN PRIMA!",
    "OPTIMIZEAZĂ CODUL!",
    "HAI CĂ POȚI!",
    "FĂRĂ SCUZE, AI!",
    "TURBO MODE!",
    "TȘȘȘ! FOCUS MAXIM!",
];

#[derive(Clone, Copy, Default)]
struct Vec2 {
    x: f32,
    y: f32,
}

impl Vec2 {
    fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
    fn add(self, o: Self) -> Self {
        Self::new(self.x + o.x, self.y + o.y)
    }
    fn sub(self, o: Self) -> Self {
        Self::new(self.x - o.x, self.y - o.y)
    }
    fn scale(self, s: f32) -> Self {
        Self::new(self.x * s, self.y * s)
    }
    fn len(self) -> f32 {
        self.x.hypot(self.y)
    }
    fn norm(self) -> Self {
        let l = self.len();
        if l > 1e-5 {
            Self::new(self.x / l, self.y / l)
        } else {
            Self::new(1.0, 0.0)
        }
    }
}

struct Rng(u64);

impl Rng {
    fn next_u32(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        (x >> 32) as u32
    }

    fn f01(&mut self) -> f32 {
        (self.next_u32() as f32) / (u32::MAX as f32)
    }

    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.f01()
    }
}

/// Real-time 24-node Verlet physics whip attached to the cursor during Mod Bici.
struct LiveWhip {
    pos: Vec<Vec2>,
    prev: Vec<Vec2>,
    seg_len: f32,
    handle_dir: Vec2,
    prev_cursor: Vec2,
    prev_vel: Vec2,
    initialized: bool,
    flick_cooldown: f32,
    flash_timer: f32,
}

impl LiveWhip {
    const NODES: usize = 24;

    fn new(scale: f32) -> Self {
        Self {
            pos: vec![Vec2::default(); Self::NODES],
            prev: vec![Vec2::default(); Self::NODES],
            seg_len: 11.5 * scale,
            handle_dir: Vec2::new(-0.7, -0.7),
            prev_cursor: Vec2::default(),
            prev_vel: Vec2::default(),
            initialized: false,
            flick_cooldown: 0.0,
            flash_timer: 0.0,
        }
    }

    fn reset_at(&mut self, x: f32, y: f32, scale: f32) {
        self.seg_len = 11.5 * scale;
        for i in 0..Self::NODES {
            let p = Vec2::new(x + (i as f32) * 3.0 * scale, y + (i as f32) * self.seg_len * 0.94);
            self.pos[i] = p;
            self.prev[i] = p;
        }
        self.prev_cursor = Vec2::new(x, y);
        self.prev_vel = Vec2::default();
        self.handle_dir = Vec2::new(-0.55, -0.83);
        self.initialized = true;
        self.flick_cooldown = 0.0;
        self.flash_timer = 0.0;
    }

    /// Updates Verlet physics. Returns `Some((tip_x, tip_y, tangent_angle))` when a flick cracks!
    fn update(&mut self, cursor_x: f32, cursor_y: f32, dt: f32, scale: f32) -> Option<(f32, f32, f32)> {
        self.seg_len = 11.5 * scale;
        if !self.initialized {
            self.reset_at(cursor_x, cursor_y, scale);
            return None;
        }

        self.flick_cooldown = (self.flick_cooldown - dt).max(0.0);
        self.flash_timer = (self.flash_timer - dt).max(0.0);

        let cur = Vec2::new(cursor_x, cursor_y);
        let vel = cur.sub(self.prev_cursor).scale(1.0 / dt.max(0.004));
        let accel = vel.sub(self.prev_vel).scale(1.0 / dt.max(0.004));
        let speed = vel.len();

        // Smooth handle orientation: points subtly into motion or rests diagonally upward-left
        let target_dir = if speed > 140.0 * scale {
            vel.norm()
        } else {
            Vec2::new(-0.55, -0.83)
        };
        let blend = (dt * 12.0).min(1.0);
        self.handle_dir = Vec2::new(
            self.handle_dir.x * (1.0 - blend) + target_dir.x * blend,
            self.handle_dir.y * (1.0 - blend) + target_dir.y * blend,
        )
        .norm();

        // Whip-wave boost on brisk directional flicks (real bullwhip snap physics)
        let accel_mag = accel.len();
        let dot_reverse = vel.x * self.prev_vel.x + vel.y * self.prev_vel.y;
        let is_reversal = dot_reverse < -25_000.0 * scale * scale && accel_mag > 9_000.0 * scale;

        let substeps = 4;
        let sub_dt = dt / substeps as f32;
        let gravity = 1180.0 * scale;
        let start_p = self.prev_cursor;

        let mut cracked: Option<(f32, f32, f32)> = None;

        for s in 1..=substeps {
            let frac = s as f32 / substeps as f32;
            let anchor = Vec2::new(
                start_p.x + (cur.x - start_p.x) * frac,
                start_p.y + (cur.y - start_p.y) * frac,
            );
            self.pos[0] = anchor;
            self.prev[0] = anchor;

            for i in 1..Self::NODES {
                let t = i as f32 / (Self::NODES - 1) as f32;
                // Lighter tip has slightly higher wave liveliness, thicker base more inertia
                let drag = 0.988 - 0.006 * t;
                let vx = (self.pos[i].x - self.prev[i].x) * drag;
                let vy = (self.pos[i].y - self.prev[i].y) * drag;
                self.prev[i] = self.pos[i];

                // Gentle base stiffness right behind the collar (nodes 1..4)
                let mut sx = 0.0f32;
                let mut sy = 0.0f32;
                if i <= 3 {
                    let ideal = anchor.add(self.handle_dir.scale((i as f32) * self.seg_len));
                    let k = (4 - i) as f32 * 22.0;
                    sx = (ideal.x - self.pos[i].x) * k * sub_dt * sub_dt;
                    sy = (ideal.y - self.pos[i].y) * k * sub_dt * sub_dt;
                }

                self.pos[i].x += vx + sx;
                self.pos[i].y += vy + gravity * sub_dt * sub_dt + sy;
            }

            if is_reversal && s == 1 {
                // Inject whip-crack momentum into the distal half of the lash
                let impulse_dir = self.prev_vel.norm();
                for i in (Self::NODES / 2)..Self::NODES {
                    let t = (i as f32) / (Self::NODES as f32);
                    let boost = 2.6 * t * t * scale;
                    self.pos[i].x += impulse_dir.x * boost;
                    self.pos[i].y += impulse_dir.y * boost;
                }
            }

            // Distance constraint relaxation (6 iterations)
            for _ in 0..6 {
                self.pos[0] = anchor;
                for i in 0..(Self::NODES - 1) {
                    let p0 = self.pos[i];
                    let p1 = self.pos[i + 1];
                    let dx = p1.x - p0.x;
                    let dy = p1.y - p0.y;
                    let dist = dx.hypot(dy).max(1e-4);
                    let diff = (dist - self.seg_len) / dist;
                    if i == 0 {
                        self.pos[1].x -= dx * diff;
                        self.pos[1].y -= dy * diff;
                    } else {
                        // Tapered mass distribution: heavier base moves less, lighter tip whips faster!
                        let t = i as f32 / (Self::NODES as f32);
                        let w0 = 0.38 + 0.10 * t;
                        let w1 = 1.0 - w0;
                        self.pos[i].x += dx * diff * w0;
                        self.pos[i].y += dy * diff * w0;
                        self.pos[i + 1].x -= dx * diff * w1;
                        self.pos[i + 1].y -= dy * diff * w1;
                    }
                }
            }

            // Detect supersonic tip speed for organic flick-cracks
            if self.flick_cooldown <= 0.0 && cracked.is_none() {
                let tip = self.pos[Self::NODES - 1];
                let tip_prev = self.prev[Self::NODES - 1];
                let tip_vel = tip.sub(tip_prev).scale(1.0 / sub_dt.max(1e-4));
                let tip_speed = tip_vel.len();
                if tip_speed > 2650.0 * scale && speed > 520.0 * scale {
                    let tangent = tip_vel.y.atan2(tip_vel.x);
                    cracked = Some((tip.x, tip.y, tangent));
                    self.flick_cooldown = 0.22;
                    self.flash_timer = 0.14;
                }
            }
        }

        self.prev_cursor = cur;
        self.prev_vel = vel;
        cracked
    }

    fn inject_click_impulse(&mut self, target_x: f32, target_y: f32, side: f32, scale: f32) {
        if !self.initialized {
            self.reset_at(target_x, target_y, scale);
        }
        // Snap the lash with a juicy curl ripple radiating from the cursor
        for i in 1..Self::NODES {
            let t = i as f32 / (Self::NODES - 1) as f32;
            let wave = (t * PI * 1.4).sin();
            self.prev[i].x -= side * (6.0 + 18.0 * t) * scale;
            self.prev[i].y += (wave * 11.0 - 4.0 * t) * scale;
        }
        self.flash_timer = 0.15;
    }
}

/// Choreographed cinematic whip strike that swoops in, curls into an S-loop,
/// cracks accurately on `(tx, ty)`, recoils elastically, and fades cleanly.
struct StrikeWhip {
    target: Vec2,
    handle: Vec2,
    side: f32, // +1.0 = handle right-bottom, -1.0 = handle left-bottom
    age: f32,
    duration: f32,
    crack_time: f32,
    cracked: bool,
    scale: f32,
}

impl StrikeWhip {
    fn new(tx: f32, ty: f32, side: f32, bounds: RectI, scale: f32, fast: bool) -> Self {
        // Choose a dramatic, well-proportioned handle anchor near target, clamped inside screen.
        let desired_hx = tx + side * 245.0 * scale;
        let desired_hy = ty + 165.0 * scale;
        let pad = 64.0 * scale;
        let hx = desired_hx.clamp(pad, (bounds.w as f32 - pad).max(pad));
        let hy = desired_hy.clamp(pad, (bounds.h as f32 - pad).max(pad));
        // If handle got squeezed too close to target (e.g. clicking near bottom-right edge), flip side!
        let mut final_side = side;
        let mut handle = Vec2::new(hx, hy);
        if handle.sub(Vec2::new(tx, ty)).len() < 140.0 * scale {
            final_side = -side;
            let alt_x = (tx + final_side * 245.0 * scale).clamp(pad, (bounds.w as f32 - pad).max(pad));
            let alt_y = if ty > bounds.h as f32 * 0.72 {
                (ty - 165.0 * scale).clamp(pad, (bounds.h as f32 - pad).max(pad))
            } else {
                (ty + 155.0 * scale).clamp(pad, (bounds.h as f32 - pad).max(pad))
            };
            handle = Vec2::new(alt_x, alt_y);
        }

        Self {
            target: Vec2::new(tx, ty),
            handle,
            side: final_side,
            age: 0.0,
            duration: if fast { 0.52 } else { 0.66 },
            crack_time: if fast { 0.095 } else { 0.165 },
            cracked: false,
            scale,
        }
    }

    fn compute_nodes(&self) -> (Vec<Vec2>, Vec2, f32, f32) {
        const N: usize = 20;
        let mut pts = Vec::with_capacity(N);

        let to_target = self.target.sub(self.handle);
        let dist = to_target.len().max(90.0 * self.scale);
        let dir = to_target.norm();
        // Perpendicular "upward" normal relative to strike direction
        let mut perp = Vec2::new(-dir.y, dir.x);
        if perp.y > 0.0 {
            perp = perp.scale(-1.0);
        }

        let t = self.age;
        let tc = self.crack_time;

        // Animated handle motion: draws back during windup, snaps forward, then recoils
        let (handle_shift_dir, handle_shift_perp, handle_angle_off) = if t < tc {
            let p = (t / tc).clamp(0.0, 1.0);
            let ease = p * p * (3.0 - 2.0 * p);
            let wind = (p * PI).sin();
            (
                (-28.0 + 46.0 * ease) * self.scale,
                (34.0 * wind - 12.0 * ease) * self.scale,
                0.55 * (1.0 - ease) - 0.18 * ease,
            )
        } else {
            let post = ((t - tc) / (self.duration - tc)).clamp(0.0, 1.0);
            let recoil = (-post * 5.5).exp();
            (
                (18.0 - 26.0 * (1.0 - recoil)) * self.scale,
                (-12.0 * recoil + 18.0 * post) * self.scale,
                -0.18 * recoil + 0.25 * post,
            )
        };

        let cur_handle = self
            .handle
            .add(dir.scale(handle_shift_dir))
            .add(perp.scale(handle_shift_perp));

        let cos_a = handle_angle_off.cos();
        let sin_a = handle_angle_off.sin();
        let handle_dir = Vec2::new(
            dir.x * cos_a - dir.y * sin_a,
            dir.x * sin_a + dir.y * cos_a,
        )
        .norm();

        // Build smooth traveling bullwhip S-loop -> taut snap -> elastic recoil
        let reach_span = self.target.sub(cur_handle);
        let reach_len = reach_span.len().max(60.0 * self.scale);
        let rdir = reach_span.norm();

        for i in 0..N {
            let s = i as f32 / (N - 1) as f32; // 0 = collar, 1 = tip

            if t < tc {
                // Phase 1 & 2: Rolling S-loop racing from handle to tip, hitting target right at t == tc!
                let p = (t / tc).clamp(0.0, 1.0);
                // Progressive extension along strike vector
                let extend = 0.28 + 0.72 * p.powf(0.72);
                let wave_center = p * 1.15;
                let dist_from_wave = s - wave_center;
                let loop_env = (-dist_from_wave * dist_from_wave * 9.5).exp() * (1.0 - p * 0.88);
                // S-curve vertical whip arch + slight lag behind tip
                let arch = (s * PI).sin() * (1.0 - p * 0.84) * dist * 0.34;
                let s_wave = (s * PI * 2.1 - p * 5.2).sin() * (1.0 - p * 0.88) * dist * 0.20;
                let curl_back = -loop_env * dist * 0.28 * s;

                let forward = s * reach_len * extend + curl_back;
                let lateral = arch + s_wave;
                let mut pt = cur_handle.add(rdir.scale(forward)).add(perp.scale(lateral));

                // Guarantee exact tip arrival at target on the crack frame
                if p > 0.85 {
                    let snap_blend = ((p - 0.85) / 0.15).powi(2) * s * s;
                    pt = Vec2::new(
                        pt.x * (1.0 - snap_blend) + self.target.x * snap_blend,
                        pt.y * (1.0 - snap_blend) + self.target.y * snap_blend,
                    );
                }
                pts.push(pt);
            } else {
                // Phase 3: Elastic recoil + damped whip oscillation + gentle gravity droop
                let post = ((t - tc) / (self.duration - tc)).clamp(0.0, 1.0);
                let damp = (-post * 4.4).exp();
                // Tip slightly overshoots along tangent then snaps back
                let overshoot = (post * PI * 2.6).sin() * damp * 34.0 * self.scale * s;
                let retract = 1.0 - 0.16 * (1.0 - (-post * 5.0).exp());
                let ripple = (s * 7.5 - post * 22.0).sin() * damp * 26.0 * self.scale * s.powf(0.8);
                let droop = post * post * 58.0 * self.scale * s * s;

                let forward = s * reach_len * retract + overshoot;
                let pt = cur_handle
                    .add(rdir.scale(forward))
                    .add(perp.scale(ripple))
                    .add(Vec2::new(0.0, droop));
                pts.push(pt);
            }
        }

        // Smooth fade-in (0..0.045s) and smooth fade-out (0.48..0.66s)
        let alpha_in = (t / 0.045).clamp(0.0, 1.0);
        let alpha_out = if t > self.duration - 0.17 {
            ((self.duration - t) / 0.17).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let opacity = alpha_in * alpha_out;
        let tip_glow = (1.0 - ((t - tc).abs() / 0.085)).clamp(0.0, 1.0);
        let _ = self.side;
        (pts, handle_dir, opacity, tip_glow)
    }

    fn strike_tangent(&self) -> f32 {
        let d = self.target.sub(self.handle);
        d.y.atan2(d.x)
    }
}

struct Spark {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    life: f32,
    max_life: f32,
    size: f32,
    color: Rgba,
}

struct Shockwave {
    x: f32,
    y: f32,
    angle: f32,
    age: f32,
    max_age: f32,
    max_radius: f32,
    color_core: Rgba,
    color_ring: Rgba,
}

struct SlashMark {
    x0: f32,
    y0: f32,
    cx: f32,
    cy: f32,
    x1: f32,
    y1: f32,
    age: f32,
    max_age: f32,
    color: Rgba,
    scale: f32,
}

struct FloatingQuote {
    text: String,
    combo_badge: Option<String>,
    x: f32,
    y: f32,
    vy: f32,
    age: f32,
    max_age: f32,
    accent: Rgba,
}

struct ToastBanner {
    text: String,
    age: f32,
    max_age: f32,
    accent: Rgba,
}

pub struct WhipEvent {
    pub cracked: bool,
    pub state_changed: bool,
}

/// Complete physics, animation, particles, combo, and overlay FX engine for BiciAI.
pub struct WhipEngine {
    pub theme: WhipTheme,
    pub whip_mode: bool,
    pub auto_mode: AutoMode,
    pub strike_count: u64,
    pub combo: u32,
    pub motivation: f32, // 0.0..1.0 AI motivation meter
    pub dock_pulse: f32, // 0.0..1.0 visual pulse for dock feedback

    combo_timer: f32,
    auto_timer: f32,
    next_side: f32,
    quote_idx: usize,
    rng: Rng,

    live: LiveWhip,
    live_hide_timer: f32,
    strikes: Vec<StrikeWhip>,
    sparks: Vec<Spark>,
    shockwaves: Vec<Shockwave>,
    slashes: Vec<SlashMark>,
    quotes: Vec<FloatingQuote>,
    toast: Option<ToastBanner>,

    mask: AlphaMask,
    catmull_scratch: Vec<(f32, f32, f32)>,
}

impl WhipEngine {
    pub fn new(scale: f32) -> Self {
        Self {
            theme: WhipTheme::ClassicLeather,
            whip_mode: false,
            auto_mode: AutoMode::Off,
            strike_count: 0,
            combo: 0,
            motivation: 0.0,
            dock_pulse: 0.0,
            combo_timer: 0.0,
            auto_timer: 0.4,
            next_side: 1.0,
            quote_idx: 0,
            rng: Rng(0x71E2_A941_D30C_5B8F),
            live: LiveWhip::new(scale),
            live_hide_timer: 0.0,
            strikes: Vec::with_capacity(6),
            sparks: Vec::with_capacity(160),
            shockwaves: Vec::with_capacity(8),
            slashes: Vec::with_capacity(8),
            quotes: Vec::with_capacity(8),
            toast: None,
            mask: AlphaMask::new(),
            catmull_scratch: Vec::with_capacity(128),
        }
    }

    pub fn is_active(&self) -> bool {
        self.whip_mode
            || self.auto_mode != AutoMode::Off
            || !self.strikes.is_empty()
            || !self.sparks.is_empty()
            || !self.shockwaves.is_empty()
            || !self.slashes.is_empty()
            || !self.quotes.is_empty()
            || self.toast.is_some()
            || self.dock_pulse > 0.005
            || self.motivation > 0.005
    }

    pub fn has_overlay_visuals(&self) -> bool {
        self.whip_mode
            || !self.strikes.is_empty()
            || !self.sparks.is_empty()
            || !self.shockwaves.is_empty()
            || !self.slashes.is_empty()
            || !self.quotes.is_empty()
            || self.toast.is_some()
    }

    pub fn show_toast(&mut self, text: impl Into<String>) {
        self.toast = Some(ToastBanner {
            text: text.into(),
            age: 0.0,
            max_age: 2.5,
            accent: self.theme.palette().accent,
        });
    }

    pub fn set_whip_mode(&mut self, enabled: bool, cursor_local_x: f32, cursor_local_y: f32, scale: f32) {
        self.whip_mode = enabled;
        if enabled {
            self.live.reset_at(cursor_local_x, cursor_local_y, scale);
            self.show_toast("Mod Bici ACTIV — Click sau mișcă rapid • Esc / Click-dreapta pt. ieșire");
        } else {
            self.show_toast("Mod Bici oprit — Mouse normal");
        }
    }

    pub fn cycle_theme(&mut self) {
        self.theme = self.theme.next();
        self.show_toast(format!("Stil bici: {}", self.theme.name_ro()));
    }

    pub fn cycle_auto_mode(&mut self) {
        self.auto_mode = self.auto_mode.next();
        self.auto_timer = 0.25; // strike soon after enabling so user gets instant delight
        match self.auto_mode {
            AutoMode::Off => self.show_toast("Auto-Bici oprit"),
            AutoMode::Normal => self.show_toast("Auto-Bici PORNIT — Motivează AI-ul automat!"),
            AutoMode::Turbo => self.show_toast("Auto-Bici TURBO — Overclock maxim!"),
        }
    }

    pub fn reset_stats(&mut self) {
        self.strike_count = 0;
        self.combo = 0;
        self.motivation = 0.0;
        self.show_toast("Contor resetat");
    }

    /// Launches a dramatic choreographed whip strike targeting `(x, y)` in overlay-local coordinates.
    pub fn trigger_strike(&mut self, tx: f32, ty: f32, bounds: RectI, scale: f32) {
        if self.strikes.len() >= 5 {
            self.strikes.remove(0);
        }
        let side = self.next_side;
        self.next_side = -self.next_side;
        self.strikes
            .push(StrikeWhip::new(tx, ty, side, bounds, scale, false));
        if self.whip_mode {
            self.live_hide_timer = 0.56;
        }
    }

    /// Snappy click-strike in Mod Bici: cracks right onto `(x, y)` in 95ms while momentarily hiding the idle cursor lash.
    pub fn trigger_mod_bici_click(&mut self, tx: f32, ty: f32, bounds: RectI, scale: f32) {
        if self.strikes.len() >= 5 {
            self.strikes.remove(0);
        }
        let side = self.next_side;
        self.next_side = -self.next_side;
        self.strikes
            .push(StrikeWhip::new(tx, ty, side, bounds, scale, true));
        self.live.inject_click_impulse(tx, ty, side, scale);
        self.live_hide_timer = 0.44;
    }

    fn spawn_crack_fx(&mut self, x: f32, y: f32, tangent: f32, bounds: RectI, scale: f32) {
        let pal = self.theme.palette();

        self.strike_count = self.strike_count.saturating_add(1);
        if self.combo_timer > 0.0 {
            self.combo = self.combo.saturating_add(1);
        } else {
            self.combo = 1;
        }
        self.combo_timer = 1.9;
        self.motivation = (self.motivation + 0.14).min(1.0);
        self.dock_pulse = 1.0;

        // Shockwave + impact flash
        self.shockwaves.push(Shockwave {
            x,
            y,
            angle: tangent,
            age: 0.0,
            max_age: 0.34,
            max_radius: (62.0 + (self.combo.min(10) as f32) * 3.5) * scale,
            color_core: Rgba::rgb(255, 255, 245),
            color_ring: pal.accent_bright,
        });

        // Curved glowing slash mark
        let len = self.rng.range(48.0, 78.0) * scale;
        let dx = tangent.cos() * len * 0.5;
        let dy = tangent.sin() * len * 0.5;
        let perp_x = -tangent.sin() * self.rng.range(-14.0, 14.0) * scale;
        let perp_y = tangent.cos() * self.rng.range(-14.0, 14.0) * scale;
        self.slashes.push(SlashMark {
            x0: x - dx,
            y0: y - dy,
            cx: x + perp_x,
            cy: y + perp_y,
            x1: x + dx,
            y1: y + dy,
            age: 0.0,
            max_age: 0.58,
            color: pal.slash,
            scale,
        });

        // Directional hot sparks
        let count = 26 + (self.combo.min(8) as usize) * 2;
        for i in 0..count {
            let spread = if i % 3 == 0 {
                self.rng.range(-PI, PI)
            } else {
                tangent + self.rng.range(-0.95, 0.95)
            };
            let speed = self.rng.range(180.0, 680.0) * scale;
            let color = if i % 4 == 0 {
                Rgba::rgb(255, 252, 232)
            } else if i % 2 == 0 {
                pal.spark_a
            } else {
                pal.spark_b
            };
            self.sparks.push(Spark {
                x: x + self.rng.range(-5.0, 5.0) * scale,
                y: y + self.rng.range(-5.0, 5.0) * scale,
                vx: spread.cos() * speed,
                vy: spread.sin() * speed - self.rng.range(30.0, 110.0) * scale,
                life: 0.0,
                max_life: self.rng.range(0.24, 0.56),
                size: self.rng.range(1.6, 3.6) * scale,
                color,
            });
        }

        // Floating motivational AI text
        let quote = QUOTES_RO[self.quote_idx % QUOTES_RO.len()];
        self.quote_idx = self.quote_idx.wrapping_add(1);
        let combo_badge = if self.combo >= 10 {
            Some(format!("x{} OVERCLOCK!", self.combo))
        } else if self.combo >= 5 {
            Some(format!("x{} TURBO!", self.combo))
        } else if self.combo >= 2 {
            Some(format!("x{}", self.combo))
        } else {
            None
        };
        let qx = x.clamp(130.0 * scale, (bounds.w as f32 - 130.0 * scale).max(130.0 * scale));
        let qy = (y - 56.0 * scale).clamp(52.0 * scale, (bounds.h as f32 - 96.0 * scale).max(52.0 * scale));
        if self.quotes.len() >= 5 {
            self.quotes.remove(0);
        }
        self.quotes.push(FloatingQuote {
            text: quote.to_string(),
            combo_badge,
            x: qx + self.rng.range(-16.0, 16.0) * scale,
            y: qy,
            vy: -42.0 * scale,
            age: 0.0,
            max_age: 1.35,
            accent: pal.accent_bright,
        });
    }

    pub fn update(
        &mut self,
        dt: f32,
        cursor_local_x: f32,
        cursor_local_y: f32,
        bounds: RectI,
        dock_rect_local: RectI,
        scale: f32,
    ) -> WhipEvent {
        let dt = dt.clamp(0.001, 0.05);
        let mut ev = WhipEvent {
            cracked: false,
            state_changed: false,
        };

        // Combo & motivation decay
        if self.combo_timer > 0.0 {
            self.combo_timer = (self.combo_timer - dt).max(0.0);
            if self.combo_timer == 0.0 && self.combo > 0 {
                self.combo = 0;
                ev.state_changed = true;
            }
        }
        if self.motivation > 0.0 {
            let prev = self.motivation;
            self.motivation = (self.motivation - dt * 0.045).max(0.0);
            if (prev - self.motivation).abs() > 0.001 {
                ev.state_changed = true;
            }
        }
        if self.dock_pulse > 0.0 {
            self.dock_pulse = (self.dock_pulse - dt * 3.4).max(0.0);
            ev.state_changed = true;
        }

        // Auto-whip scheduler: picks lively points in the central workspace area avoiding the dock
        if let Some(interval) = self.auto_mode.interval_sec() {
            self.auto_timer -= dt;
            if self.auto_timer <= 0.0 {
                self.auto_timer = interval * self.rng.range(0.85, 1.15);
                let cx = bounds.w as f32 * 0.5;
                let cy = bounds.h as f32 * 0.48;
                let mut tx = cx + self.rng.range(-bounds.w as f32 * 0.24, bounds.w as f32 * 0.24);
                let mut ty = cy + self.rng.range(-bounds.h as f32 * 0.20, bounds.h as f32 * 0.16);
                // Stay nicely clear of dock pill
                if tx > (dock_rect_local.x - 40) as f32
                    && tx < (dock_rect_local.right() + 40) as f32
                    && ty > (dock_rect_local.y - 40) as f32
                    && ty < (dock_rect_local.bottom() + 40) as f32
                {
                    ty = (dock_rect_local.y as f32 - 120.0 * scale).max(120.0 * scale);
                    tx = cx;
                }
                self.trigger_strike(tx, ty, bounds, scale);
            }
        }

        // Interactive Verlet whip physics
        if self.live_hide_timer > 0.0 {
            self.live_hide_timer = (self.live_hide_timer - dt).max(0.0);
        }
        if self.whip_mode {
            if let Some((tx, ty, tangent)) = self.live.update(cursor_local_x, cursor_local_y, dt, scale) {
                if self.live_hide_timer <= 0.0 {
                    self.spawn_crack_fx(tx, ty, tangent, bounds, scale);
                    ev.cracked = true;
                    ev.state_changed = true;
                }
            }
        }

        // Choreographed strike whips
        let mut pending_cracks: Vec<(f32, f32, f32)> = Vec::new();
        for strike in &mut self.strikes {
            strike.age += dt;
            if !strike.cracked && strike.age >= strike.crack_time {
                strike.cracked = true;
                pending_cracks.push((strike.target.x, strike.target.y, strike.strike_tangent()));
            }
        }
        self.strikes.retain(|s| s.age < s.duration);
        for (x, y, tan) in pending_cracks {
            self.spawn_crack_fx(x, y, tan, bounds, scale);
            ev.cracked = true;
            ev.state_changed = true;
        }

        // Sparks
        let grav = 560.0 * scale;
        let drag = (1.0 - 2.6 * dt).max(0.8);
        for sp in &mut self.sparks {
            sp.life += dt;
            sp.vx *= drag;
            sp.vy = sp.vy * drag + grav * dt;
            sp.x += sp.vx * dt;
            sp.y += sp.vy * dt;
        }
        self.sparks.retain(|sp| sp.life < sp.max_life);

        // Shockwaves
        for sw in &mut self.shockwaves {
            sw.age += dt;
        }
        self.shockwaves.retain(|sw| sw.age < sw.max_age);

        // Slash marks
        for sl in &mut self.slashes {
            sl.age += dt;
        }
        self.slashes.retain(|sl| sl.age < sl.max_age);

        // Floating quotes
        for q in &mut self.quotes {
            q.age += dt;
            q.y += q.vy * dt;
            q.vy *= (1.0 - 1.4 * dt).max(0.85);
        }
        self.quotes.retain(|q| q.age < q.max_age);

        // Toast
        if let Some(t) = &mut self.toast {
            t.age += dt;
            if t.age >= t.max_age {
                self.toast = None;
            }
        }

        ev
    }

    pub fn render(&mut self, canvas: &mut Canvas<'_>, fonts: &FontBank, scale: f32) {
        let pal = self.theme.palette();

        // 1. Curved glowing slash marks (under whips)
        for sl in &self.slashes {
            let p = (sl.age / sl.max_age).clamp(0.0, 1.0);
            let alpha = (1.0 - p).powf(1.5);
            let col_glow = sl.color.with_alpha(alpha * 0.55);
            let col_core = Rgba::rgb(255, 252, 240).with_alpha(alpha * 0.85);
            let steps = 10;
            let mut prev = (sl.x0, sl.y0);
            for i in 1..=steps {
                let t = i as f32 / steps as f32;
                let inv = 1.0 - t;
                let x = inv * inv * sl.x0 + 2.0 * inv * t * sl.cx + t * t * sl.x1;
                let y = inv * inv * sl.y0 + 2.0 * inv * t * sl.cy + t * t * sl.y1;
                let taper = (t * PI).sin();
                let r_outer = (5.0 * taper * (1.0 - p * 0.4) * sl.scale).max(0.5);
                let r_inner = (1.7 * taper * sl.scale).max(0.3);
                canvas.draw_tapered_capsule(prev.0, prev.1, r_outer, x, y, r_outer, col_glow, true);
                canvas.draw_tapered_capsule(prev.0, prev.1, r_inner, x, y, r_inner, col_core, true);
                prev = (x, y);
            }
        }

        // 2. Choreographed strike whips
        let mut strike_draws: Vec<(Vec<Vec2>, Vec2, f32, f32, f32)> = Vec::with_capacity(self.strikes.len());
        for st in &self.strikes {
            let (pts, hdir, opacity, tip_glow) = st.compute_nodes();
            strike_draws.push((pts, hdir, opacity, tip_glow, st.scale));
        }
        for (pts, hdir, opacity, tip_glow, sc) in strike_draws {
            self.render_whip_curve(canvas, &pts, hdir, opacity, tip_glow, pal, sc);
        }

        // 3. Live Verlet physics whip (Mod Bici) — smoothly hidden while a click-strike snaps
        if self.whip_mode && self.live.initialized && self.live_hide_timer < 0.14 {
            let live_alpha = (1.0 - self.live_hide_timer / 0.14).clamp(0.0, 1.0);
            let pts = self.live.pos.clone();
            let hdir = self.live.handle_dir;
            let tip_glow = (self.live.flash_timer / 0.15).clamp(0.0, 1.0);
            self.render_whip_curve(canvas, &pts, hdir, live_alpha, tip_glow, pal, scale);
        }

        // 4. Supersonic shockwaves & starburst flashes
        for sw in &self.shockwaves {
            let p = (sw.age / sw.max_age).clamp(0.0, 1.0);
            let ease = 1.0 - (1.0 - p).powi(3);
            let r1 = (6.0 + sw.max_radius * ease).max(2.0);
            let alpha1 = (1.0 - p).powf(1.6);
            canvas.stroke_ring(
                sw.x,
                sw.y,
                r1,
                (3.6 * (1.0 - p * 0.65) * scale).max(1.0),
                sw.color_ring.with_alpha(alpha1 * 0.9),
                true,
            );
            if p < 0.72 {
                let p2 = p / 0.72;
                let r2 = 4.0 + sw.max_radius * 0.62 * (1.0 - (1.0 - p2).powi(2));
                canvas.stroke_ring(
                    sw.x,
                    sw.y,
                    r2,
                    (2.2 * (1.0 - p2 * 0.5) * scale).max(0.8),
                    sw.color_core.with_alpha((1.0 - p2) * 0.85),
                    true,
                );
            }
            if p < 0.36 {
                let fp = p / 0.36;
                let flare_r = (42.0 * (1.0 - fp * 0.45) * scale).max(6.0);
                let flare_a = (1.0 - fp).powf(1.3);
                canvas.draw_starburst(
                    sw.x,
                    sw.y,
                    flare_r,
                    sw.angle + 0.3,
                    sw.color_core.with_alpha(flare_a),
                    pal.glow.with_alpha(flare_a * 0.85),
                );
            }
        }

        // 5. Velocity-stretched hot sparks
        for sp in &self.sparks {
            let p = (sp.life / sp.max_life).clamp(0.0, 1.0);
            let alpha = (1.0 - p).powf(1.35);
            let tail_scale = 0.024;
            let tx = sp.x - sp.vx * tail_scale;
            let ty = sp.y - sp.vy * tail_scale;
            let r_head = (sp.size * (1.0 - p * 0.55)).max(0.6);
            // Outer glow
            canvas.draw_tapered_capsule(
                tx,
                ty,
                r_head * 0.4,
                sp.x,
                sp.y,
                r_head * 1.45,
                sp.color.with_alpha(alpha * 0.48),
                true,
            );
            // White-hot core
            canvas.draw_tapered_capsule(
                tx,
                ty,
                r_head * 0.2,
                sp.x,
                sp.y,
                r_head * 0.78,
                Rgba::rgb(255, 253, 240).with_alpha(alpha * 0.95),
                true,
            );
        }

        // 6. Floating Romanian AI motivational popups
        for q in &self.quotes {
            let p = (q.age / q.max_age).clamp(0.0, 1.0);
            let pop_in = (0.35 + 0.65 * (q.age / 0.06).clamp(0.0, 1.0)).min(1.0);
            let fade_out = if p > 0.68 {
                ((1.0 - p) / 0.32).clamp(0.0, 1.0)
            } else {
                1.0
            };
            let alpha = pop_in * fade_out;
            if alpha <= 0.01 {
                continue;
            }
            let font_px = (15.5 * scale * (0.86 + 0.14 * pop_in)).max(11.0);
            let (tw, _, _) = measure_text(&fonts.bold, &q.text, font_px);
            let pad_x = 13.0 * scale;
            let badge_w = match &q.combo_badge {
                Some(b) => measure_text(&fonts.bold, b, font_px * 0.85).0 + 16.0 * scale,
                None => 0.0,
            };
            let pill_w = tw + pad_x * 2.0 + badge_w;
            let pill_h = 30.0 * scale;
            let px = q.x - pill_w * 0.5;
            let py = q.y - pill_h * 0.5;

            canvas.draw_rounded_shadow(
                px,
                py + 2.0 * scale,
                pill_w,
                pill_h,
                pill_h * 0.5,
                7.0 * scale,
                Rgba::new(0, 0, 0, (110.0 * alpha) as u8),
            );
            canvas.fill_rounded_rect_vgrad(
                px,
                py,
                pill_w,
                pill_h,
                pill_h * 0.5,
                Rgba::new(24, 22, 30, (226.0 * alpha) as u8),
                Rgba::new(14, 13, 19, (232.0 * alpha) as u8),
            );
            canvas.stroke_rounded_rect(
                px,
                py,
                pill_w,
                pill_h,
                pill_h * 0.5,
                1.1 * scale,
                q.accent.with_alpha(alpha * 0.72),
            );

            let text_cx = px + pad_x + tw * 0.5;
            canvas.draw_text_centered(
                &fonts.bold,
                &q.text,
                text_cx,
                q.y,
                font_px,
                Rgba::new(252, 248, 240, (255.0 * alpha) as u8),
            );

            if let Some(badge) = &q.combo_badge {
                let bx = px + pad_x + tw + 6.0 * scale;
                let bw = badge_w - 10.0 * scale;
                let bh = pill_h - 8.0 * scale;
                let by = py + 4.0 * scale;
                canvas.fill_rounded_rect(
                    bx,
                    by,
                    bw,
                    bh,
                    bh * 0.5,
                    q.accent.with_alpha(alpha * 0.92),
                );
                canvas.draw_text_centered(
                    &fonts.bold,
                    badge,
                    bx + bw * 0.5,
                    by + bh * 0.5,
                    font_px * 0.80,
                    Rgba::new(18, 14, 16, (255.0 * alpha) as u8),
                );
            }
        }

        // 7. Top-center sleek status toast
        if let Some(toast) = &self.toast {
            let p = (toast.age / toast.max_age).clamp(0.0, 1.0);
            let fade_in = (toast.age / 0.14).clamp(0.0, 1.0);
            let fade_out = if p > 0.78 {
                ((1.0 - p) / 0.22).clamp(0.0, 1.0)
            } else {
                1.0
            };
            let alpha = fade_in * fade_out;
            if alpha > 0.01 {
                let font_px = 14.0 * scale;
                let (tw, _, _) = measure_text(&fonts.semibold, &toast.text, font_px);
                let pw = tw + 34.0 * scale;
                let ph = 34.0 * scale;
                let px = (canvas.width as f32 - pw) * 0.5;
                let py = (22.0 + (1.0 - fade_in) * -10.0) * scale;
                canvas.draw_rounded_shadow(
                    px,
                    py + 3.0 * scale,
                    pw,
                    ph,
                    ph * 0.5,
                    9.0 * scale,
                    Rgba::new(0, 0, 0, (120.0 * alpha) as u8),
                );
                canvas.fill_rounded_rect_vgrad(
                    px,
                    py,
                    pw,
                    ph,
                    ph * 0.5,
                    Rgba::new(22, 22, 30, (235.0 * alpha) as u8),
                    Rgba::new(13, 13, 19, (240.0 * alpha) as u8),
                );
                canvas.stroke_rounded_rect(
                    px,
                    py,
                    pw,
                    ph,
                    ph * 0.5,
                    1.2 * scale,
                    toast.accent.with_alpha(alpha * 0.75),
                );
                canvas.fill_circle(
                    px + 13.0 * scale,
                    py + ph * 0.5,
                    3.6 * scale,
                    toast.accent.with_alpha(alpha),
                    false,
                );
                canvas.draw_text_centered(
                    &fonts.semibold,
                    &toast.text,
                    px + pw * 0.5 + 5.0 * scale,
                    py + ph * 0.5,
                    font_px,
                    Rgba::new(245, 245, 250, (255.0 * alpha) as u8),
                );
            }
        }
    }

    /// Renders a crafted braided bullwhip (handle + collar + Catmull-Rom subdivided tapered lash
    /// + specular highlight + crimson/glowing cracker) with seamless AlphaMask shadow/glow!
    fn render_whip_curve(
        &mut self,
        canvas: &mut Canvas<'_>,
        nodes: &[Vec2],
        handle_dir: Vec2,
        opacity: f32,
        tip_glow: f32,
        pal: ThemePalette,
        scale: f32,
    ) {
        if nodes.len() < 4 || opacity <= 0.01 {
            return;
        }

        // Subdivide with Catmull-Rom spline for ultra-smooth bullwhip curvature
        self.catmull_scratch.clear();
        let n = nodes.len();
        let subdiv = 3usize;
        let mut min_x = f32::MAX;
        let mut min_y = f32::MAX;
        let mut max_x = f32::MIN;
        let mut max_y = f32::MIN;

        let handle_len = 46.0 * scale;
        let collar_pt = nodes[0];
        let butt_pt = collar_pt.sub(handle_dir.scale(handle_len));

        let mut expand = |x: f32, y: f32| {
            if x < min_x {
                min_x = x;
            }
            if y < min_y {
                min_y = y;
            }
            if x > max_x {
                max_x = x;
            }
            if y > max_y {
                max_y = y;
            }
        };
        expand(butt_pt.x, butt_pt.y);
        expand(collar_pt.x, collar_pt.y);

        for i in 0..(n - 1) {
            let p0 = nodes[i.saturating_sub(1)];
            let p1 = nodes[i];
            let p2 = nodes[i + 1];
            let p3 = nodes[(i + 2).min(n - 1)];

            let steps = if i == n - 2 { subdiv + 1 } else { subdiv };
            for s in 0..steps {
                let u = s as f32 / subdiv as f32;
                let u2 = u * u;
                let u3 = u2 * u;
                let x = 0.5
                    * ((2.0 * p1.x)
                        + (-p0.x + p2.x) * u
                        + (2.0 * p0.x - 5.0 * p1.x + 4.0 * p2.x - p3.x) * u2
                        + (-p0.x + 3.0 * p1.x - 3.0 * p2.x + p3.x) * u3);
                let y = 0.5
                    * ((2.0 * p1.y)
                        + (-p0.y + p2.y) * u
                        + (2.0 * p0.y - 5.0 * p1.y + 4.0 * p2.y - p3.y) * u2
                        + (-p0.y + 3.0 * p1.y - 3.0 * p2.y + p3.y) * u3);
                let global_t = ((i as f32) + u) / ((n - 1) as f32);
                // Natural bullwhip taper: thick near collar, sleek fall near tip
                let radius = (1.25 + 6.4 * (1.0 - global_t).powf(1.45)) * scale;
                expand(x, y);
                self.catmull_scratch.push((x, y, radius));
            }
        }

        let pad = (if pal.has_outer_glow { 24.0 } else { 18.0 }) * scale;
        let bbox = RectI::new(
            (min_x - pad).floor() as i32,
            (min_y - pad).floor() as i32,
            ((max_x - min_x) + pad * 2.0).ceil() as i32,
            ((max_y - min_y) + pad * 2.0).ceil() as i32,
        );

        // Pass 1: Seamless soft drop shadow (via AlphaMask => zero joint blobs!)
        if self.mask.begin(bbox, canvas.width, canvas.height) {
            let ox = 4.0 * scale;
            let oy = 6.0 * scale;
            self.mask.stamp_tapered_capsule(
                butt_pt.x + ox,
                butt_pt.y + oy,
                7.2 * scale,
                collar_pt.x + ox,
                collar_pt.y + oy,
                7.6 * scale,
                4.2 * scale,
            );
            for w in self.catmull_scratch.windows(2) {
                let (x0, y0, r0) = w[0];
                let (x1, y1, r1) = w[1];
                self.mask.stamp_tapered_capsule(
                    x0 + ox,
                    y0 + oy,
                    r0 * 1.05,
                    x1 + ox,
                    y1 + oy,
                    r1 * 1.05,
                    3.8 * scale,
                );
            }
            self.mask
                .composite_over(canvas, Rgba::new(0, 0, 0, (108.0 * opacity) as u8), false);
        }

        // Pass 2: Seamless Neon / Flame outer bloom halo
        if pal.has_outer_glow && self.mask.begin(bbox, canvas.width, canvas.height) {
            for w in self.catmull_scratch.windows(2) {
                let (x0, y0, r0) = w[0];
                let (x1, y1, r1) = w[1];
                self.mask.stamp_tapered_capsule(
                    x0,
                    y0,
                    r0 * 1.85,
                    x1,
                    y1,
                    r1 * 1.85,
                    6.5 * scale,
                );
            }
            self.mask
                .composite_over(canvas, pal.glow.with_alpha(opacity * 0.72), true);
        }

        // Pass 3: Tapered braided leather / plasma whip lash
        let total = self.catmull_scratch.len().max(2);
        let cracker_start = (total as f32 * 0.90) as usize;

        for idx in 0..(total - 1) {
            let (x0, y0, r0) = self.catmull_scratch[idx];
            let (x1, y1, r1) = self.catmull_scratch[idx + 1];
            let t = idx as f32 / (total - 1) as f32;

            let base_col = if idx >= cracker_start {
                pal.cracker.with_alpha(opacity)
            } else {
                pal.lash_base.lerp(pal.lash_tip, t).with_alpha(opacity)
            };
            canvas.draw_tapered_capsule(x0, y0, r0, x1, y1, r1, base_col, false);

            // Specular ridge: braided leather weave on Classic, silky continuous plasma core on Neon/Fire
            if idx < cracker_start {
                if pal.has_outer_glow {
                    let core_col = pal.lash_highlight.with_alpha(opacity * (0.72 - t * 0.12));
                    canvas.draw_tapered_capsule(
                        x0,
                        y0,
                        (r0 * 0.34).max(0.55),
                        x1,
                        y1,
                        (r1 * 0.34).max(0.45),
                        core_col,
                        true,
                    );
                } else {
                    let dx = x1 - x0;
                    let dy = y1 - y0;
                    let len = dx.hypot(dy).max(1e-4);
                    let nx = -dy / len;
                    let ny = dx / len;
                    let ridge_off = r0 * 0.28;
                    let braid = if (idx / 2) % 2 == 0 { 0.78 } else { 0.36 };
                    let hi_col = pal.lash_highlight.with_alpha(opacity * braid * (1.0 - t * 0.35));
                    canvas.draw_tapered_capsule(
                        x0 + nx * ridge_off,
                        y0 + ny * ridge_off,
                        (r0 * 0.36).max(0.5),
                        x1 + nx * ridge_off,
                        y1 + ny * ridge_off,
                        (r1 * 0.36).max(0.45),
                        hi_col,
                        false,
                    );
                }
            }
        }

        // Cracker tip flare glow during supersonic crack
        if let Some(&(tx, ty, _)) = self.catmull_scratch.last() {
            let glow_r = (8.0 + 18.0 * tip_glow) * scale;
            let glow_a = (0.35 + 0.65 * tip_glow) * opacity;
            canvas.fill_radial_glow(tx, ty, glow_r, pal.glow.with_alpha(glow_a), true);
            if tip_glow > 0.1 {
                canvas.fill_circle(
                    tx,
                    ty,
                    (3.0 + 3.0 * tip_glow) * scale,
                    Rgba::rgb(255, 255, 245).with_alpha(tip_glow * opacity),
                    true,
                );
            }
        }

        // Pass 4: Crafted contoured leather handle + spiral grip wraps + brass/chrome collar + pommel
        let perp = Vec2::new(-handle_dir.y, handle_dir.x);

        // Subtle wrist lanyard loop at butt end
        let loop_center = butt_pt.sub(handle_dir.scale(7.5 * scale));
        canvas.stroke_ring(
            loop_center.x,
            loop_center.y,
            6.5 * scale,
            2.1 * scale,
            pal.handle_base.with_alpha(opacity * 0.92),
            false,
        );

        // Main contoured grip body
        canvas.draw_tapered_capsule(
            butt_pt.x,
            butt_pt.y,
            6.6 * scale,
            collar_pt.x,
            collar_pt.y,
            7.4 * scale,
            pal.handle_base.with_alpha(opacity),
            false,
        );

        // 5 angled leather/neon grip wrap stripes along handle
        for w in 1..=5 {
            let frac = w as f32 / 6.2;
            let center = Vec2::new(
                butt_pt.x + (collar_pt.x - butt_pt.x) * frac,
                butt_pt.y + (collar_pt.y - butt_pt.y) * frac,
            );
            let a = center.add(perp.scale(5.2 * scale)).add(handle_dir.scale(2.2 * scale));
            let b = center.sub(perp.scale(5.2 * scale)).sub(handle_dir.scale(2.2 * scale));
            canvas.draw_line(
                a.x,
                a.y,
                b.x,
                b.y,
                1.7 * scale,
                pal.handle_wrap.with_alpha(opacity * 0.92),
                false,
            );
        }

        // Specular sheen along handle top edge
        canvas.draw_tapered_capsule(
            butt_pt.x + perp.x * 2.4 * scale,
            butt_pt.y + perp.y * 2.4 * scale,
            1.6 * scale,
            collar_pt.x + perp.x * 2.6 * scale,
            collar_pt.y + perp.y * 2.6 * scale,
            1.8 * scale,
            Rgba::new(255, 245, 232, (62.0 * opacity) as u8),
            false,
        );

        // Metallic pommel cap (butt)
        canvas.fill_circle(
            butt_pt.x,
            butt_pt.y,
            6.9 * scale,
            pal.collar.with_alpha(opacity),
            false,
        );
        canvas.fill_circle(
            butt_pt.x + perp.x * 1.8 * scale,
            butt_pt.y + perp.y * 1.8 * scale,
            2.4 * scale,
            Rgba::new(255, 255, 245, (140.0 * opacity) as u8),
            false,
        );

        // Metallic bolster collar ring (transition from handle to braided lash)
        let col_a = collar_pt.add(perp.scale(6.6 * scale));
        let col_b = collar_pt.sub(perp.scale(6.6 * scale));
        canvas.draw_line(
            col_a.x,
            col_a.y,
            col_b.x,
            col_b.y,
            3.1 * scale,
            pal.collar.with_alpha(opacity),
            false,
        );
        canvas.draw_line(
            col_a.x,
            col_a.y,
            collar_pt.x,
            collar_pt.y,
            1.4 * scale,
            Rgba::new(255, 255, 245, (150.0 * opacity) as u8),
            false,
        );
    }
}
