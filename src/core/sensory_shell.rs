//! Pillar 13: OS-Agnostic Living Voice, Music & SeraphimVis Self-Feedback.
//!
//! Pure `std`-only bare-metal synthesis and N-D visualization ported from
//! `reference/voice_music.rs` and `reference/vis.rs` with ZERO Win32 FFI,
//! ZERO `unsafe`, and ZERO external crates.

use std::f32::consts::{PI, TAU};

// ============================================================================
// Math & PRNG Helpers
// ============================================================================

#[inline]
fn clamp01(x: f32) -> f32 {
    if x.is_finite() {
        x.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

#[inline]
fn soft_clip(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    x.tanh()
}

#[inline]
fn raised_cosine(u: f32) -> f32 {
    let t = clamp01(u);
    0.5 * (1.0 - (PI * t).cos())
}

#[inline]
fn bandlimit_rolloff(freq_hz: f32, sr: f32) -> f32 {
    let nyq = sr * 0.48;
    if freq_hz >= nyq {
        0.0
    } else if freq_hz > nyq * 0.75 {
        let u = (nyq - freq_hz) / (nyq * 0.25);
        clamp01(u)
    } else {
        1.0
    }
}

struct XorShift32 {
    state: u32,
}

impl XorShift32 {
    fn new(seed: u32) -> Self {
        Self {
            state: if seed == 0 { 0x9E37_79B9 } else { seed },
        }
    }

    #[inline]
    fn next_u32(&mut self) -> u32 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.state = x;
        x
    }

    #[inline]
    fn next_f32(&mut self) -> f32 {
        (self.next_u32() >> 8) as f32 / ((1u32 << 24) as f32)
    }

    #[inline]
    fn next_bipolar(&mut self) -> f32 {
        self.next_f32() * 2.0 - 1.0
    }
}

// ============================================================================
// 1. 5-Formant Rosenberg-Glottal Speech & Polyphonic Music Synthesizer
// ============================================================================

#[derive(Clone, Copy)]
pub struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Biquad {
    pub fn new() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    pub fn set_bandpass(&mut self, sr: f32, freq_hz: f32, bw_hz: f32) {
        let sr_safe = if sr.is_finite() { sr.max(8000.0) } else { 44_100.0 };
        let f = if freq_hz.is_finite() {
            freq_hz.clamp(40.0, sr_safe * 0.44)
        } else {
            440.0
        };
        let bw_raw = if bw_hz.is_finite() { bw_hz } else { 80.0 };
        let bw = bw_raw.clamp(20.0, (f * 0.9).max(20.0)).max(1.0);

        let w0 = TAU * f / sr_safe;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let q = (f / bw).max(0.5);
        let alpha = sin_w0 / (2.0 * q);
        let a0 = (1.0 + alpha).max(1e-6);
        self.b0 = alpha / a0;
        self.b1 = 0.0;
        self.b2 = -alpha / a0;
        self.a1 = (-2.0 * cos_w0) / a0;
        self.a2 = (1.0 - alpha) / a0;
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        if y.is_finite() {
            y
        } else {
            self.z1 = 0.0;
            self.z2 = 0.0;
            0.0
        }
    }
}

#[inline]
pub fn rosenberg_glottal(phase: f32, open_quotient: f32, speed_quotient: f32) -> f32 {
    let p = phase.rem_euclid(1.0);
    let t_open = open_quotient.clamp(0.35, 0.85);
    let t_peak = (t_open * speed_quotient.clamp(0.45, 0.85)).clamp(0.1, t_open - 0.05);
    if p < t_peak {
        let u = p / t_peak;
        0.5 * (1.0 - (PI * u).cos())
    } else if p < t_open {
        let u = (p - t_peak) / (t_open - t_peak);
        (0.5 * PI * u).cos()
    } else {
        0.0
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PhonemeKind {
    Vowel,
    Plosive,
    Fricative,
    NasalLiquid,
    Pause,
}

#[derive(Clone, Copy)]
struct FormantTarget {
    kind: PhonemeKind,
    freqs: [f32; 5],
    bws: [f32; 5],
    gains: [f32; 5],
    voiced: f32,
    noise: f32,
    dur_ms: f32,
    burst_hz: f32,
    burst_bw: f32,
    closure_frac: f32,
    burst_gain: f32,
}

fn vowel_formants(ch: char) -> FormantTarget {
    match ch {
        'a' => FormantTarget {
            kind: PhonemeKind::Vowel,
            freqs: [730.0, 1090.0, 2440.0, 3400.0, 4200.0],
            bws: [75.0, 95.0, 130.0, 180.0, 240.0],
            gains: [1.0, 0.65, 0.25, 0.12, 0.05],
            voiced: 1.0,
            noise: 0.03,
            dur_ms: 105.0,
            burst_hz: 1200.0,
            burst_bw: 300.0,
            closure_frac: 0.0,
            burst_gain: 0.0,
        },
        'e' => FormantTarget {
            kind: PhonemeKind::Vowel,
            freqs: [530.0, 1840.0, 2480.0, 3450.0, 4300.0],
            bws: [65.0, 95.0, 130.0, 180.0, 240.0],
            gains: [0.95, 0.72, 0.30, 0.14, 0.06],
            voiced: 1.0,
            noise: 0.03,
            dur_ms: 100.0,
            burst_hz: 1500.0,
            burst_bw: 300.0,
            closure_frac: 0.0,
            burst_gain: 0.0,
        },
        'i' => FormantTarget {
            kind: PhonemeKind::Vowel,
            freqs: [280.0, 2250.0, 2890.0, 3600.0, 4400.0],
            bws: [55.0, 90.0, 140.0, 190.0, 250.0],
            gains: [0.90, 0.68, 0.36, 0.16, 0.07],
            voiced: 1.0,
            noise: 0.03,
            dur_ms: 98.0,
            burst_hz: 2200.0,
            burst_bw: 350.0,
            closure_frac: 0.0,
            burst_gain: 0.0,
        },
        'o' => FormantTarget {
            kind: PhonemeKind::Vowel,
            freqs: [500.0, 880.0, 2380.0, 3300.0, 4100.0],
            bws: [70.0, 85.0, 125.0, 175.0, 230.0],
            gains: [1.0, 0.58, 0.20, 0.10, 0.04],
            voiced: 1.0,
            noise: 0.03,
            dur_ms: 105.0,
            burst_hz: 900.0,
            burst_bw: 250.0,
            closure_frac: 0.0,
            burst_gain: 0.0,
        },
        _ => FormantTarget {
            kind: PhonemeKind::Vowel,
            freqs: [320.0, 870.0, 2240.0, 3250.0, 4050.0],
            bws: [60.0, 80.0, 120.0, 170.0, 220.0],
            gains: [0.95, 0.50, 0.18, 0.09, 0.04],
            voiced: 1.0,
            noise: 0.03,
            dur_ms: 102.0,
            burst_hz: 800.0,
            burst_bw: 240.0,
            closure_frac: 0.0,
            burst_gain: 0.0,
        },
    }
}

fn char_to_target(ch: char) -> Option<FormantTarget> {
    let c = ch.to_ascii_lowercase();
    match c {
        'a' | 'e' | 'i' | 'o' | 'u' => Some(vowel_formants(c)),
        'y' => Some(vowel_formants('i')),
        'w' => Some(vowel_formants('u')),
        'm' | 'n' | 'l' | 'r' => {
            let (f1, f2, f3) = match c {
                'm' => (280.0, 900.0, 2200.0),
                'n' => (300.0, 1450.0, 2400.0),
                'l' => (360.0, 1300.0, 2650.0),
                _ => (380.0, 1180.0, 1650.0),
            };
            Some(FormantTarget {
                kind: PhonemeKind::NasalLiquid,
                freqs: [f1, f2, f3, 3300.0, 4100.0],
                bws: [70.0, 110.0, 145.0, 190.0, 240.0],
                gains: [0.85, 0.45, 0.20, 0.09, 0.04],
                voiced: 0.92,
                noise: 0.06,
                dur_ms: 78.0,
                burst_hz: f2,
                burst_bw: 260.0,
                closure_frac: 0.0,
                burst_gain: 0.0,
            })
        }
        's' | 'z' | 'f' | 'v' | 'h' => {
            let voiced = if c == 'z' || c == 'v' { 0.55 } else { 0.0 };
            let burst_hz = match c {
                's' | 'z' => 4800.0,
                'f' | 'v' => 3200.0,
                _ => 1800.0,
            };
            Some(FormantTarget {
                kind: PhonemeKind::Fricative,
                freqs: [420.0, 1600.0, 2600.0, 3600.0, 4500.0],
                bws: [90.0, 140.0, 180.0, 220.0, 280.0],
                gains: [0.35, 0.30, 0.22, 0.16, 0.10],
                voiced,
                noise: 0.85,
                dur_ms: 72.0,
                burst_hz,
                burst_bw: 950.0,
                closure_frac: 0.0,
                burst_gain: 0.72,
            })
        }
        'p' | 'b' | 't' | 'd' | 'k' | 'g' => {
            let voiced = if c == 'b' || c == 'd' || c == 'g' { 0.75 } else { 0.0 };
            let burst_hz = match c {
                'p' | 'b' => 950.0,
                't' | 'd' => 3100.0,
                _ => 1950.0,
            };
            Some(FormantTarget {
                kind: PhonemeKind::Plosive,
                freqs: [350.0, 1350.0, 2400.0, 3350.0, 4150.0],
                bws: [80.0, 120.0, 150.0, 200.0, 250.0],
                gains: [0.70, 0.45, 0.22, 0.10, 0.05],
                voiced,
                noise: 0.35,
                dur_ms: 66.0,
                burst_hz,
                burst_bw: 600.0,
                closure_frac: 0.42,
                burst_gain: 0.88,
            })
        }
        ' ' | ',' | '.' | '!' | '?' | ';' | ':' | '-' => Some(FormantTarget {
            kind: PhonemeKind::Pause,
            freqs: [400.0, 1200.0, 2400.0, 3400.0, 4200.0],
            bws: [120.0, 160.0, 200.0, 240.0, 280.0],
            gains: [0.0; 5],
            voiced: 0.0,
            noise: 0.0,
            dur_ms: if c == ' ' { 45.0 } else { 110.0 },
            burst_hz: 1000.0,
            burst_bw: 300.0,
            closure_frac: 0.0,
            burst_gain: 0.0,
        }),
        'a'..='z' => Some(FormantTarget {
            kind: PhonemeKind::Fricative,
            freqs: [400.0, 1500.0, 2500.0, 3450.0, 4250.0],
            bws: [85.0, 130.0, 170.0, 210.0, 260.0],
            gains: [0.55, 0.40, 0.22, 0.12, 0.06],
            voiced: 0.45,
            noise: 0.45,
            dur_ms: 68.0,
            burst_hz: 2400.0,
            burst_bw: 700.0,
            closure_frac: 0.0,
            burst_gain: 0.45,
        }),
        _ => None,
    }
}

/// 5-formant Rosenberg-glottal speech synthesizer returning mono `f32` samples at `sr` Hz.
/// Empty or whitespace-only text gracefully falls back to `"let lux"`.
pub fn synthesize_speech_reply(text: &str, base_pitch_hz: f32, brain_mood: f32, sr: u32) -> Vec<f32> {
    let effective_text = if text.trim().is_empty() { "let lux" } else { text };
    let sr_f = sr.max(8000) as f32;
    let base_f0 = if base_pitch_hz.is_finite() {
        base_pitch_hz.clamp(75.0, 420.0)
    } else {
        165.0
    };
    let mood = clamp01(brain_mood);
    let is_question = effective_text.trim_end().ends_with('?');

    let mut targets: Vec<FormantTarget> = Vec::with_capacity(effective_text.len() + 2);
    for ch in effective_text.chars() {
        if let Some(t) = char_to_target(ch) {
            targets.push(t);
        }
    }
    if targets.is_empty() {
        for ch in "let lux".chars() {
            if let Some(t) = char_to_target(ch) {
                targets.push(t);
            }
        }
    }

    let total_ms: f32 = targets.iter().map(|t| t.dur_ms).sum::<f32>().max(260.0);
    let total_samples = ((total_ms / 1000.0) * sr_f).round().max(1.0) as usize;
    let mut out = Vec::with_capacity(total_samples);

    let mut filters = [Biquad::new(); 5];
    let mut burst_filter = Biquad::new();
    let mut rng = XorShift32::new(0x51A7_1001 ^ (effective_text.len() as u32));
    let mut glottal_phase = 0.0f32;
    let mut prev_glottal = 0.0f32;
    let mut elapsed_samples = 0usize;

    let open_q = 0.56 + 0.10 * mood;
    let speed_q = 0.62 + 0.08 * mood;

    let mut prev_tgt = targets[0];

    for (idx, tgt) in targets.iter().enumerate() {
        let seg_samples = ((tgt.dur_ms / 1000.0) * sr_f).round().max(1.0) as usize;
        burst_filter.set_bandpass(sr_f, tgt.burst_hz, tgt.burst_bw);

        for s in 0..seg_samples {
            let u_global = if total_samples > 1 {
                (elapsed_samples.min(total_samples - 1)) as f32 / (total_samples - 1) as f32
            } else {
                0.0
            };
            let seg_u = s as f32 / seg_samples as f32;

            let coart_u = raised_cosine((seg_u / 0.45).min(1.0));
            let mut cur_freqs = [0.0f32; 5];
            let mut cur_bws = [0.0f32; 5];
            let mut cur_gains = [0.0f32; 5];
            for k in 0..5 {
                cur_freqs[k] = prev_tgt.freqs[k] + (tgt.freqs[k] - prev_tgt.freqs[k]) * coart_u;
                cur_bws[k] = prev_tgt.bws[k] + (tgt.bws[k] - prev_tgt.bws[k]) * coart_u;
                cur_gains[k] = prev_tgt.gains[k] + (tgt.gains[k] - prev_tgt.gains[k]) * coart_u;
                if (s & 7) == 0 {
                    filters[k].set_bandpass(sr_f, cur_freqs[k], cur_bws[k]);
                }
            }
            let cur_voiced = prev_tgt.voiced + (tgt.voiced - prev_tgt.voiced) * coart_u;
            let cur_noise = prev_tgt.noise + (tgt.noise - prev_tgt.noise) * coart_u;

            let contour = if is_question {
                0.96 + 0.24 * u_global * u_global
            } else {
                1.04 - 0.16 * u_global + 0.04 * (u_global * PI).sin()
            };
            let vibrato = 1.0 + 0.006 * (TAU * 5.2 * (elapsed_samples as f32 / sr_f)).sin();
            let f0 = (base_f0 * (0.92 + 0.18 * mood) * contour * vibrato).clamp(65.0, 520.0);

            glottal_phase = (glottal_phase + f0 / sr_f).rem_euclid(1.0);
            let g_raw = rosenberg_glottal(glottal_phase, open_q, speed_q);
            let g_rad = g_raw - 0.92 * prev_glottal;
            prev_glottal = g_raw;

            let noise = rng.next_bipolar();

            let (closure_env, burst_env) = match tgt.kind {
                PhonemeKind::Plosive => {
                    if seg_u < tgt.closure_frac {
                        let bar = if tgt.voiced > 0.4 { 0.14 } else { 0.02 };
                        (bar, 0.0)
                    } else {
                        let post_u = (seg_u - tgt.closure_frac) / (1.0 - tgt.closure_frac).max(0.05);
                        let vot_burst = (-post_u * 6.5).exp();
                        (1.0, vot_burst * tgt.burst_gain)
                    }
                }
                PhonemeKind::Fricative => {
                    let fric_env = (seg_u / 0.18).min(1.0) * ((1.0 - seg_u) / 0.18).min(1.0);
                    (1.0, fric_env * tgt.burst_gain)
                }
                _ => (1.0, 0.0),
            };

            let source = (g_rad * cur_voiced + noise * cur_noise * 0.30) * closure_env;

            let mut vocal = 0.0f32;
            for k in 0..5 {
                vocal += filters[k].process(source) * cur_gains[k];
            }

            if burst_env > 0.001 {
                vocal += burst_filter.process(noise) * burst_env * 0.55;
            }

            let edge_env = if idx == 0 && seg_u < 0.15 {
                seg_u / 0.15
            } else if idx + 1 == targets.len() && seg_u > 0.80 {
                (1.0 - seg_u) / 0.20
            } else {
                1.0
            };

            out.push(soft_clip(vocal * 2.2 * edge_env));
            elapsed_samples += 1;
        }
        prev_tgt = *tgt;
    }

    if !out.is_empty() {
        let rms = (out.iter().map(|&x| x * x).sum::<f32>() / out.len() as f32).sqrt();
        if rms > 1e-5 && rms < 0.12 {
            let gain = (0.12 / rms).min(8.0);
            for s in &mut out {
                *s = soft_clip(*s * gain);
            }
        }
    }

    out
}

pub fn synth_karplus_strong(freq_hz: f32, dur_sec: f32, sr: f32, seed: u32, vel: f32) -> Vec<f32> {
    let n = ((dur_sec * sr).round() as usize).max(1);
    let delay_len = ((sr / freq_hz.clamp(45.0, 2000.0)).round() as usize).max(2);
    let mut ring = vec![0.0f32; delay_len];
    let mut rng = XorShift32::new(seed);
    for s in ring.iter_mut() {
        *s = rng.next_bipolar() * vel;
    }

    let mut out = Vec::with_capacity(n);
    let mut idx = 0usize;
    let mut prev = 0.0f32;
    for _ in 0..n {
        let cur = ring[idx];
        let next = 0.994 * 0.5 * (cur + prev);
        prev = cur;
        ring[idx] = next;
        idx = (idx + 1) % delay_len;
        out.push(cur * 0.45);
    }
    out
}

pub fn synth_crystal_bell(freq_hz: f32, dur_sec: f32, sr: f32, vel: f32) -> Vec<f32> {
    let n = ((dur_sec * sr).round() as usize).max(1);
    let mut out = Vec::with_capacity(n);
    let ratios = [1.0f32, 2.0, 2.756, 3.98, 5.404];
    let amps = [1.0f32, 0.55, 0.32, 0.18, 0.09];
    for i in 0..n {
        let t = i as f32 / sr;
        let env = (-t * 3.2).exp() * (i as f32 / (0.004 * sr).max(1.0)).min(1.0);
        let mut s = 0.0f32;
        for k in 0..ratios.len() {
            let f = freq_hz * ratios[k];
            let rolloff = bandlimit_rolloff(f, sr);
            if rolloff > 0.0 {
                s += (TAU * f * t).sin() * amps[k] * rolloff * (-t * (1.5 + k as f32 * 0.9)).exp();
            }
        }
        out.push(soft_clip(s * env * vel * 0.32));
    }
    out
}

fn add_mono_to_stereo(
    stereo: &mut [f32],
    mono: &[f32],
    start_frame: usize,
    gain: f32,
    pan: f32,
) {
    let p = pan.clamp(-1.0, 1.0);
    let gl = gain * ((1.0 - p) * 0.5).sqrt();
    let gr = gain * ((1.0 + p) * 0.5).sqrt();
    let total_frames = stereo.len() / 2;
    for (i, &m) in mono.iter().enumerate() {
        let f = start_frame + i;
        if f >= total_frames {
            break;
        }
        stereo[f * 2] += m * gl;
        stereo[f * 2 + 1] += m * gr;
    }
}

pub fn apply_soft_cathedral_reverb(stereo: &mut [f32], sr: f32, wet: f32) {
    let frames = stereo.len() / 2;
    if frames == 0 {
        return;
    }
    let d1 = (0.037 * sr) as usize;
    let d2 = (0.053 * sr) as usize;
    let d3 = (0.079 * sr) as usize;
    let d4 = (0.113 * sr) as usize;
    let max_d = d4.max(1);
    let mut buf_l = vec![0.0f32; max_d + 1];
    let mut buf_r = vec![0.0f32; max_d + 1];
    let mut w = 0usize;
    let dry = 1.0 - wet * 0.35;

    for f in 0..frames {
        let in_l = stereo[f * 2];
        let in_r = stereo[f * 2 + 1];

        let tap_l = 0.30 * buf_l[(w + max_d - d1) % max_d]
            + 0.25 * buf_r[(w + max_d - d2) % max_d]
            + 0.22 * buf_l[(w + max_d - d3) % max_d]
            + 0.18 * buf_r[(w + max_d - d4) % max_d];
        let tap_r = 0.30 * buf_r[(w + max_d - d1) % max_d]
            + 0.25 * buf_l[(w + max_d - d2) % max_d]
            + 0.22 * buf_r[(w + max_d - d3) % max_d]
            + 0.18 * buf_l[(w + max_d - d4) % max_d];

        buf_l[w] = soft_clip(in_l + tap_l * 0.48);
        buf_r[w] = soft_clip(in_r + tap_r * 0.48);
        w = (w + 1) % max_d;

        stereo[f * 2] = soft_clip(in_l * dry + tap_l * wet);
        stereo[f * 2 + 1] = soft_clip(in_r * dry + tap_r * wet);
    }
}

/// Composes a polyphonic mono motif (interleaved stereo internally, mixed down to mono)
/// using Karplus-Strong plucks, crystal bells, and soft cathedral reverb.
pub fn compose_polyphonic_motif(
    seed_bytes: &[u8],
    base_pitch_hz: f32,
    duration_sec: f32,
    sr: u32,
) -> Vec<f32> {
    let sr_f = sr.max(8000) as f32;
    let dur = if duration_sec.is_finite() {
        duration_sec.clamp(0.2, 30.0)
    } else {
        1.0
    };
    let total_frames = ((dur * sr_f).round() as usize).max(1);
    let mut stereo = vec![0.0f32; total_frames * 2];

    let base_f0 = if base_pitch_hz.is_finite() {
        base_pitch_hz.clamp(65.0, 880.0)
    } else {
        220.0
    };

    // Pentatonic-ish harmonic ratios for luminous polyphony
    let ratios = [1.0f32, 1.125, 1.25, 1.5, 1.667, 2.0, 2.25, 2.5];
    let step_frames = ((0.18 * sr_f).round() as usize).max(1);
    let mut rng = XorShift32::new(
        seed_bytes
            .iter()
            .fold(0xA5A5_1337u32, |acc, &b| acc.rotate_left(5) ^ (b as u32)),
    );

    let mut frame = 0usize;
    let mut step = 0usize;
    while frame < total_frames {
        let byte = if seed_bytes.is_empty() {
            (step as u8).wrapping_mul(37)
        } else {
            seed_bytes[step % seed_bytes.len()]
        };
        let ratio = ratios[(byte as usize) % ratios.len()];
        let freq = base_f0 * ratio;
        let pan = ((step % 5) as f32 - 2.0) * 0.35;

        let pluck = synth_karplus_strong(freq, 0.55, sr_f, rng.next_u32(), 0.75);
        add_mono_to_stereo(&mut stereo, &pluck, frame, 0.75, pan);

        if step % 2 == 0 {
            let bell = synth_crystal_bell(freq * 2.0, 0.70, sr_f, 0.45);
            add_mono_to_stereo(&mut stereo, &bell, frame, 0.55, -pan * 0.7);
        }

        frame += step_frames;
        step += 1;
    }

    apply_soft_cathedral_reverb(&mut stereo, sr_f, 0.35);

    let mut mono = Vec::with_capacity(total_frames);
    for f in 0..total_frames {
        mono.push(soft_clip(0.5 * (stereo[f * 2] + stereo[f * 2 + 1])));
    }
    mono
}

// ============================================================================
// 2. Unconstrained N-D SeraphimVis & 16x16 self_vis Visual Self-Feedback
// ============================================================================

#[derive(Clone, Debug)]
pub struct SensoryTelemetry {
    pub step_t: u64,
    pub witness_dim: usize,
    pub wobble: f32,
    pub varentropy: f32,
    pub bpb: f32,
    pub active_rate: f32,
    pub is_rem_sleep: bool,
    pub lola_len: usize,
    pub bricks_count: usize,
    pub audio_rms: f32,
    pub takens_coords: Vec<f32>,
}

impl Default for SensoryTelemetry {
    fn default() -> Self {
        Self {
            step_t: 0,
            witness_dim: 8,
            wobble: 0.15,
            varentropy: 0.4,
            bpb: 1.2,
            active_rate: 0.25,
            is_rem_sleep: false,
            lola_len: 0,
            bricks_count: 0,
            audio_rms: 0.1,
            takens_coords: vec![0.1, -0.2, 0.3, -0.4, 0.5, -0.6, 0.2, 0.1],
        }
    }
}

#[derive(Clone, Debug)]
pub struct SeraphimVis {
    pub width: usize,
    pub height: usize,
    pub mode: usize,
    pub frame: u64,
    pub rgb_buf: Vec<u8>,
    prev_rgb: Vec<u8>,
}

impl SeraphimVis {
    pub fn new(width: usize, height: usize) -> Self {
        let w = width.max(16);
        let h = height.max(16);
        Self {
            width: w,
            height: h,
            mode: 0,
            frame: 0,
            rgb_buf: vec![0; w * h * 3],
            prev_rgb: vec![0; w * h * 3],
        }
    }

    pub fn cycle_mode(&mut self) {
        self.mode = (self.mode + 1) % 3;
    }

    pub fn resize(&mut self, width: usize, height: usize) {
        let w = width.max(16);
        let h = height.max(16);
        if w != self.width || h != self.height {
            self.width = w;
            self.height = h;
            self.rgb_buf.resize(w * h * 3, 0);
            self.prev_rgb.resize(w * h * 3, 0);
        }
    }

    /// Downsample `rgb_buf` to 16x16x3 = 768 bytes for visual self-feedback (`self_vis`).
    pub fn downsample_rgb_16x16(&self) -> Vec<u8> {
        let mut out = vec![0u8; 16 * 16 * 3];
        if self.width == 0 || self.height == 0 || self.rgb_buf.len() < self.width * self.height * 3 {
            return out;
        }
        for gy in 0..16 {
            let y0 = (gy * self.height) / 16;
            let y1 = (((gy + 1) * self.height) / 16).max(y0 + 1).min(self.height);
            for gx in 0..16 {
                let x0 = (gx * self.width) / 16;
                let x1 = (((gx + 1) * self.width) / 16).max(x0 + 1).min(self.width);
                let mut sr = 0u32;
                let mut sg = 0u32;
                let mut sb = 0u32;
                let mut cnt = 0u32;
                for y in y0..y1 {
                    for x in x0..x1 {
                        let idx = (y * self.width + x) * 3;
                        sr += self.rgb_buf[idx] as u32;
                        sg += self.rgb_buf[idx + 1] as u32;
                        sb += self.rgb_buf[idx + 2] as u32;
                        cnt += 1;
                    }
                }
                let o = (gy * 16 + gx) * 3;
                let d = cnt.max(1);
                out[o] = (sr / d) as u8;
                out[o + 1] = (sg / d) as u8;
                out[o + 2] = (sb / d) as u8;
            }
        }
        out
    }

    /// Renders a rich non-uniform dynamic RGB frame of exact length `width * height * 3`.
    pub fn render_rgb(&mut self, width: usize, height: usize, tel: &SensoryTelemetry) -> &[u8] {
        self.resize(width, height);
        self.frame = self.frame.wrapping_add(1);
        let w = self.width;
        let h = self.height;
        let wf = w as f32;
        let hf = h as f32;
        let cx = wf * 0.5;
        let cy = hf * 0.5;
        let min_dim = wf.min(hf);

        std::mem::swap(&mut self.rgb_buf, &mut self.prev_rgb);

        let t = (self.frame as f32) * 0.032 + (tel.step_t as f32) * 0.004;
        let wobble = tel.wobble.clamp(0.0, 2.0);
        let audio = tel.audio_rms.clamp(0.0, 1.0);
        let zoom = 0.985 - 0.015 * wobble.min(1.0) - 0.012 * audio;
        let rot = 0.012 * (t * 0.7).sin() + 0.018 * (tel.varentropy.clamp(0.0, 2.0) - 0.5);
        let cos_r = rot.cos();
        let sin_r = rot.sin();

        // 1. MilkDrop-style bilinear feedback warp + decay
        for y in 0..h {
            let dy = (y as f32 - cy) * zoom;
            for x in 0..w {
                let dx = (x as f32 - cx) * zoom;
                let sx = cx + dx * cos_r - dy * sin_r;
                let sy = cy + dx * sin_r + dy * cos_r;
                let (r, g, b) = sample_bilinear(&self.prev_rgb, w, h, sx, sy);
                let rad = ((dx * dx + dy * dy).sqrt() / min_dim.max(1.0)).min(1.4);
                let ang = dy.atan2(dx);
                let glow = (1.0 - rad * 0.72).max(0.0);
                let bg_r = (14.0 + 38.0 * glow * (0.5 + 0.5 * (ang * 2.0 + t).sin())) as u8;
                let bg_g = (18.0 + 44.0 * glow * (0.5 + 0.5 * (ang * 3.0 - t * 0.8).cos())) as u8;
                let bg_b = (32.0 + 68.0 * glow) as u8;
                let idx = (y * w + x) * 3;
                self.rgb_buf[idx] = decay_rgb(r, 0.90).max(bg_r);
                self.rgb_buf[idx + 1] = decay_rgb(g, 0.91).max(bg_g);
                self.rgb_buf[idx + 2] = decay_rgb(b, 0.93).max(bg_b);
            }
        }

        // 2. Unbounded-D orthogonal rotor & stereographic projection R^D -> R^2
        let dim = tel.witness_dim.max(2);
        let mut pts_2d = Vec::with_capacity(32);
        let num_nodes = 28usize;
        for i in 0..num_nodes {
            let phase = (i as f32 / num_nodes as f32) * TAU + t * 0.6;
            let mut v = vec![0.0f32; dim];
            for d in 0..dim {
                let coord = tel
                    .takens_coords
                    .get(d)
                    .copied()
                    .unwrap_or_else(|| ((d as f32) * 0.37 + t * 0.2).sin() * 0.4);
                let angle = phase * (1.0 + (d as f32) * 0.23) + t * (0.4 + 0.11 * (d as f32));
                v[d] = angle.sin() * (0.55 + 0.35 * coord.tanh()) + 0.2 * (phase * 2.0 + d as f32).cos();
            }

            // Orthogonal pairwise Givens rotations across all D dimensions (no 11D cap)
            for d in 0..(dim - 1) {
                let a = t * (0.25 + 0.07 * (d as f32)) + wobble * 0.4;
                let c = a.cos();
                let s = a.sin();
                let x0 = v[d];
                let x1 = v[d + 1];
                v[d] = x0 * c - x1 * s;
                v[d + 1] = x0 * s + x1 * c;
            }

            // Stereographic projection R^D -> R^2
            let tail_energy: f32 = v[2..].iter().map(|&x| x * x).sum::<f32>().sqrt();
            let denom = (1.6 + tail_energy * 0.45).max(0.4);
            let px = cx + (v[0] / denom) * min_dim * 0.42;
            let py = cy + (v[1] / denom) * min_dim * 0.42;
            pts_2d.push((px as i32, py as i32));
        }

        // 3. Hyper-torus / Seraphim wings / rays
        let hue_base = if tel.is_rem_sleep { 0.62 } else { 0.08 + (t * 0.04).fract() * 0.5 };
        for i in 0..pts_2d.len() {
            let (x0, y0) = pts_2d[i];
            let (x1, y1) = pts_2d[(i + 1) % pts_2d.len()];
            let (x2, y2) = pts_2d[(i + 7) % pts_2d.len()];
            let u = i as f32 / pts_2d.len() as f32;
            let (r, g, b) = hsv_to_rgb((hue_base + u * 0.45).fract(), 0.85, 0.95);
            self.draw_line(x0, y0, x1, y1, r, g, b);
            if self.mode != 1 {
                self.draw_line(x0, y0, x2, y2, r / 2, g / 2, b);
            }
            self.draw_disc(x0, y0, 2, 255, 240, 200);
        }

        // Central Seraphim ring
        let ring_r = ((0.14 + 0.08 * audio + 0.04 * (t * 1.5).sin()) * min_dim) as i32;
        self.draw_circle(cx as i32, cy as i32, ring_r.max(4), 220, 235, 255);

        // 4. 5x7 HUD glyph overlay
        let hud = format!("D{} W{:.2}", dim, wobble);
        self.draw_text(4, 4, &hud, 240, 245, 255);

        &self.rgb_buf
    }

    #[inline]
    fn set_pixel(&mut self, x: i32, y: i32, r: u8, g: u8, b: u8) {
        if x >= 0 && y >= 0 && (x as usize) < self.width && (y as usize) < self.height {
            let idx = (y as usize * self.width + x as usize) * 3;
            self.rgb_buf[idx] = r;
            self.rgb_buf[idx + 1] = g;
            self.rgb_buf[idx + 2] = b;
        }
    }

    fn draw_disc(&mut self, cx: i32, cy: i32, radius: i32, r: u8, g: u8, b: u8) {
        let r2 = radius * radius;
        for dy in -radius..=radius {
            for dx in -radius..=radius {
                if dx * dx + dy * dy <= r2 {
                    self.set_pixel(cx + dx, cy + dy, r, g, b);
                }
            }
        }
    }

    fn draw_circle(&mut self, cx: i32, cy: i32, radius: i32, r: u8, g: u8, b: u8) {
        let mut x = radius;
        let mut y = 0;
        let mut err = 1 - x;
        while x >= y {
            self.set_pixel(cx + x, cy + y, r, g, b);
            self.set_pixel(cx + y, cy + x, r, g, b);
            self.set_pixel(cx - y, cy + x, r, g, b);
            self.set_pixel(cx - x, cy + y, r, g, b);
            self.set_pixel(cx - x, cy - y, r, g, b);
            self.set_pixel(cx - y, cy - x, r, g, b);
            self.set_pixel(cx + y, cy - x, r, g, b);
            self.set_pixel(cx + x, cy - y, r, g, b);
            y += 1;
            if err < 0 {
                err += 2 * y + 1;
            } else {
                x -= 1;
                err += 2 * (y - x) + 1;
            }
        }
    }

    fn draw_line(&mut self, mut x0: i32, mut y0: i32, x1: i32, y1: i32, r: u8, g: u8, b: u8) {
        let dx = (x1 - x0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let dy = -(y1 - y0).abs();
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;
        loop {
            self.set_pixel(x0, y0, r, g, b);
            if x0 == x1 && y0 == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x0 += sx;
            }
            if e2 <= dx {
                err += dx;
                y0 += sy;
            }
        }
    }

    fn draw_text(&mut self, x: i32, y: i32, text: &str, r: u8, g: u8, b: u8) {
        let mut cx = x;
        for ch in text.chars() {
            let rows = glyph_5x7(ch);
            for (ry, &bits) in rows.iter().enumerate() {
                for rx in 0..5 {
                    if (bits >> (4 - rx)) & 1 != 0 {
                        self.set_pixel(cx + rx, y + ry as i32, r, g, b);
                    }
                }
            }
            cx += 6;
        }
    }
}

#[inline]
fn sample_bilinear(buf: &[u8], w: usize, h: usize, sx: f32, sy: f32) -> (u8, u8, u8) {
    if w == 0 || h == 0 || buf.len() < w * h * 3 {
        return (0, 0, 0);
    }
    let x = sx.clamp(0.0, (w - 1) as f32);
    let y = sy.clamp(0.0, (h - 1) as f32);
    let x0 = x.floor() as usize;
    let y0 = y.floor() as usize;
    let x1 = (x0 + 1).min(w - 1);
    let y1 = (y0 + 1).min(h - 1);
    let fx = x - x0 as f32;
    let fy = y - y0 as f32;

    let i00 = (y0 * w + x0) * 3;
    let i10 = (y0 * w + x1) * 3;
    let i01 = (y1 * w + x0) * 3;
    let i11 = (y1 * w + x1) * 3;

    let w00 = (1.0 - fx) * (1.0 - fy);
    let w10 = fx * (1.0 - fy);
    let w01 = (1.0 - fx) * fy;
    let w11 = fx * fy;

    let r = (buf[i00] as f32 * w00 + buf[i10] as f32 * w10 + buf[i01] as f32 * w01 + buf[i11] as f32 * w11) as u8;
    let g = (buf[i00 + 1] as f32 * w00 + buf[i10 + 1] as f32 * w10 + buf[i01 + 1] as f32 * w01 + buf[i11 + 1] as f32 * w11) as u8;
    let b = (buf[i00 + 2] as f32 * w00 + buf[i10 + 2] as f32 * w10 + buf[i01 + 2] as f32 * w01 + buf[i11 + 2] as f32 * w11) as u8;
    (r, g, b)
}

#[inline]
fn decay_rgb(v: u8, factor: f32) -> u8 {
    ((v as f32) * factor).clamp(0.0, 255.0) as u8
}

fn hsv_to_rgb(h: f32, s: f32, v: f32) -> (u8, u8, u8) {
    let h6 = (h.rem_euclid(1.0)) * 6.0;
    let i = h6.floor() as i32;
    let f = h6 - i as f32;
    let p = v * (1.0 - s);
    let q = v * (1.0 - f * s);
    let t = v * (1.0 - (1.0 - f) * s);
    let (r, g, b) = match i % 6 {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    };
    (
        (r * 255.0).clamp(0.0, 255.0) as u8,
        (g * 255.0).clamp(0.0, 255.0) as u8,
        (b * 255.0).clamp(0.0, 255.0) as u8,
    )
}

fn glyph_5x7(ch: char) -> [u8; 7] {
    match ch.to_ascii_uppercase() {
        '0' => [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E],
        '1' => [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E],
        '2' => [0x0E, 0x11, 0x01, 0x06, 0x08, 0x10, 0x1F],
        '3' => [0x1F, 0x02, 0x04, 0x06, 0x01, 0x11, 0x0E],
        '4' => [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02],
        '5' => [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E],
        '6' => [0x06, 0x08, 0x10, 0x1E, 0x11, 0x11, 0x0E],
        '7' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
        '8' => [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E],
        '9' => [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x02, 0x0C],
        'D' => [0x1E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x1E],
        'W' => [0x11, 0x11, 0x11, 0x15, 0x15, 0x1B, 0x11],
        '.' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x0C, 0x0C],
        ' ' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
        _ => [0x1F, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
    }
}

// ============================================================================
// 3. Self-Contained Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn rms(samples: &[f32]) -> f32 {
        if samples.is_empty() {
            return 0.0;
        }
        let sum_sq: f32 = samples.iter().map(|&x| x * x).sum();
        (sum_sq / samples.len() as f32).sqrt()
    }

    #[test]
    fn test_synthesize_speech_reply() {
        let pcm = synthesize_speech_reply("In the beginning", 145.0, 0.6, 44_100);
        assert!(pcm.len() >= 4410, "expected >= 4410 samples, got {}", pcm.len());
        assert!(pcm.iter().all(|x| x.is_finite()), "non-finite sample in speech");
        let r = rms(&pcm);
        assert!(r > 0.02, "expected rms > 0.02, got {}", r);
        let min_v = pcm.iter().copied().fold(f32::INFINITY, f32::min);
        let max_v = pcm.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        assert!(max_v - min_v > 0.05, "waveform is nearly constant");

        // Empty/whitespace fallback
        let fallback = synthesize_speech_reply("   ", 145.0, 0.5, 44_100);
        assert!(fallback.len() >= 11_025, "expected >= 0.25s fallback speech");
        assert!(fallback.iter().all(|x| x.is_finite()));
        assert!(rms(&fallback) > 0.05);
    }

    #[test]
    fn test_compose_polyphonic_motif() {
        let motif = compose_polyphonic_motif(b"let-lux-motif", 220.0, 1.0, 44_100);
        assert_eq!(motif.len(), 44_100);
        assert!(motif.iter().all(|x| x.is_finite()));
        let r = rms(&motif);
        assert!(r > 0.01, "expected rms > 0.01, got {}", r);
    }

    #[test]
    fn test_seraphim_vis_and_self_vis() {
        let mut vis = SeraphimVis::new(64, 64);
        let tel = SensoryTelemetry::default();
        let rgb = vis.render_rgb(64, 64, &tel);
        assert_eq!(rgb.len(), 64 * 64 * 3);

        let mut distinct = HashSet::new();
        for chunk in rgb.chunks_exact(3) {
            distinct.insert((chunk[0], chunk[1], chunk[2]));
        }
        assert!(
            distinct.len() > 64,
            "expected > 64 distinct pixel values, got {}",
            distinct.len()
        );

        let ds = vis.downsample_rgb_16x16();
        assert_eq!(ds.len(), 768);
    }
}
