use std::ptr::null_mut;

use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};

/// Procedural bullwhip sound synthesizer.
/// Generates realistic whip-crack WAV buffers once in memory (<250 KB total)
/// and plays them with zero background threads and 0% idle CPU via WinMM `PlaySoundW`.
pub struct WhipAudio {
    cracks: Vec<Vec<u8>>,
    next_variant: usize,
    pub muted: bool,
}

impl WhipAudio {
    pub fn new() -> Self {
        let mut cracks = Vec::with_capacity(4);
        // 4 subtle variations in pitch, snap timing, and room resonance so rapid whipping feels organic.
        let configs = [
            (0xA1B2_C3D4_E5F6_0123u64, 1.00f32, 1.00f32),
            (0x9876_5432_10FE_DCBAu64, 1.11f32, 0.94f32),
            (0x55AA_33CC_77EE_1199u64, 0.91f32, 1.07f32),
            (0xCAFE_BABE_1337_4242u64, 1.06f32, 0.98f32),
        ];
        for (seed, brightness, body_scale) in configs {
            cracks.push(synthesize_whip_crack_wav(seed, brightness, body_scale));
        }
        Self {
            cracks,
            next_variant: 0,
            muted: false,
        }
    }

    pub fn play_crack(&mut self) {
        if self.muted || self.cracks.is_empty() {
            return;
        }
        let wav = &self.cracks[self.next_variant % self.cracks.len()];
        self.next_variant = self.next_variant.wrapping_add(1);
        unsafe {
            PlaySoundW(
                wav.as_ptr().cast(),
                null_mut(),
                SND_MEMORY | SND_ASYNC | SND_NODEFAULT,
            );
        }
    }
}

struct FastRng(u64);

impl FastRng {
    fn next_f32(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        // Uniform in [-1.0, 1.0]
        ((x >> 40) as f32 / ((1u32 << 24) as f32)) * 2.0 - 1.0
    }
}

fn synthesize_whip_crack_wav(seed: u64, brightness: f32, body_scale: f32) -> Vec<u8> {
    const SAMPLE_RATE: u32 = 44_100;
    const DURATION_SEC: f32 = 0.24;
    let num_samples = (SAMPLE_RATE as f32 * DURATION_SEC) as usize;
    let sr = SAMPLE_RATE as f32;

    let mut rng = FastRng(seed);
    let mut dry = vec![0.0f32; num_samples];

    // Fast-rising whip air-cut whoosh (0..18ms) culminating in supersonic crack at t = 18ms.
    let t_crack = 0.018f32;

    // 2-pole state-variable bandpass filter state for sweeping whoosh
    let mut bp_low = 0.0f32;
    let mut bp_band = 0.0f32;

    // High-pass filter state for the supersonic snap crackle
    let mut hp_prev_in = 0.0f32;
    let mut hp_prev_out = 0.0f32;

    // Mid-punch resonator state
    let mut mid_lp = 0.0f32;

    for (i, out) in dry.iter_mut().enumerate() {
        let t = i as f32 / sr;
        let noise = rng.next_f32();

        // 1. Pre-snap sweeping air whoosh
        let whoosh = if t < t_crack + 0.012 {
            let p = (t / t_crack).clamp(0.0, 1.0);
            let freq = (420.0 + 2800.0 * p * p) * brightness;
            let f = (2.0 * std::f32::consts::PI * freq / sr).min(0.85);
            let q = 0.55;
            let high = noise - bp_low - q * bp_band;
            bp_band += f * high;
            bp_low += f * bp_band;
            let env = if t < t_crack {
                p * p * 0.55
            } else {
                0.55 * (-(t - t_crack) / 0.004).exp()
            };
            bp_band * env
        } else {
            0.0
        };

        // 2. Supersonic crack N-wave + sculpted broadband shock transient
        let crack = if t >= t_crack {
            let dt = t - t_crack;

            // Sharp acoustic N-wave shock pulse (~1.1ms)
            let n_wave = if dt < 0.0012 {
                let u = dt / 0.0012;
                (1.0 - 2.0 * u) * (1.0 - u * 0.35) * 1.45
            } else {
                0.0
            };

            // High-frequency crisp snap (1.8 kHz+ high-passed noise)
            let hp_alpha = 0.78;
            let hp = hp_alpha * (hp_prev_out + noise - hp_prev_in);
            hp_prev_in = noise;
            hp_prev_out = hp;
            let snap_env = (-dt / (0.0055 / brightness)).exp() + 0.28 * (-dt / 0.022).exp();

            // Mid-range leather body crack (~900 Hz)
            let lp_alpha = (0.16 * body_scale).clamp(0.05, 0.35);
            mid_lp += lp_alpha * (noise - mid_lp);
            let body_env = (-dt / 0.014).exp() * 0.75;

            // Subtle crisp damped harmonic ring (leather whip fall slap)
            let slap = (2.0 * std::f32::consts::PI * 1650.0 * brightness * dt).sin()
                * (-dt / 0.004).exp()
                * 0.35;

            n_wave + hp * snap_env * 1.35 + mid_lp * body_env + slap
        } else {
            0.0
        };

        *out = whoosh + crack;
    }

    // 3. Short physical room early reflections + low-pass damping tail
    let taps: &[(usize, f32)] = &[
        ((0.0065 * sr) as usize, 0.30),
        ((0.0132 * sr) as usize, 0.22),
        ((0.0218 * sr) as usize, 0.16),
        ((0.0345 * sr) as usize, 0.11),
        ((0.0520 * sr) as usize, 0.07),
        ((0.0740 * sr) as usize, 0.045),
    ];
    let mut wet = vec![0.0f32; num_samples];
    let mut damp = 0.0f32;
    for i in 0..num_samples {
        let mut refl = 0.0f32;
        for &(delay, gain) in taps {
            if i >= delay {
                refl += dry[i - delay] * gain;
            }
        }
        damp += 0.34 * (refl - damp);
        // Smooth fade-out on the last 12ms to guarantee zero end-click
        let tail_env = if i > num_samples - 530 {
            ((num_samples - i) as f32 / 530.0).clamp(0.0, 1.0)
        } else {
            1.0
        };
        // Punchy soft saturation limiter
        let mixed = (dry[i] + damp) * 0.92;
        wet[i] = (mixed * 1.35).tanh() * 0.84 * tail_env;
    }

    encode_wav_pcm16_mono(&wet, SAMPLE_RATE)
}

fn encode_wav_pcm16_mono(samples: &[f32], sample_rate: u32) -> Vec<u8> {
    let data_bytes = (samples.len() * 2) as u32;
    let riff_size = 36 + data_bytes;
    let byte_rate = sample_rate * 2;
    let mut wav = Vec::with_capacity(44 + data_bytes as usize);

    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&riff_size.to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes()); // PCM chunk size
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM format
    wav.extend_from_slice(&1u16.to_le_bytes()); // Mono
    wav.extend_from_slice(&sample_rate.to_le_bytes());
    wav.extend_from_slice(&byte_rate.to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes()); // Block align
    wav.extend_from_slice(&16u16.to_le_bytes()); // Bits per sample
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_bytes.to_le_bytes());

    for &s in samples {
        let clamped = (s.clamp(-1.0, 1.0) * 32767.0).round() as i16;
        wav.extend_from_slice(&clamped.to_le_bytes());
    }
    wav
}
