//! Poplet: Bare-Metal Search-Driven Music Generator & Geometric Pun Evaluator.
//!
//! Zero external dependencies (`std`-only). Uses `crate::core::primitives::{lz_zip_len, varentropy, takens_lift}`
//! and `crate::core::let_core::Quat` to evaluate 4D musical trajectories for:
//! - Dim 1: Spine / Pulse (16-step rhythm mask + dynamic energy)
//! - Dim 2: Quotient Melody Motif `q = pi(x_t)` (8-step scale-degree/interval hook)
//! - Dim 3: Tonnetz / Chord-Orbifold Sheet (root, quality, bass pedal, Neo-Riemannian ops)
//! - Dim 4: Timbral & Counterpoint Fiber (8-layer instrument mask + counter-polarity)

use std::f32::consts::PI;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

use crate::core::let_core::Quat;
use crate::core::primitives::{lz_zip_len, takens_lift, varentropy};

pub const SAMPLE_RATE: u32 = 44_100;

/// 8 timbral layer flags for Dim 4 (`layer_mask: u8`).
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayerFlag {
    SakamotoBell = 1 << 0,
    VelvetPad = 1 << 1,
    WaveguidePluck = 1 << 2,
    BrassSection = 1 << 3,
    SubtoneBass = 1 << 4,
    FormantChoir = 1 << 5,
    DrumKit = 1 << 6,
    HeroLead = 1 << 7,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChordQuality {
    Major7 = 0,
    Minor7 = 1,
    Sus4 = 2,
    HalfDim7 = 3,
    Dom7 = 4,
    BorrowedMinorIV = 5,
}

impl ChordQuality {
    pub fn from_u8(v: u8) -> Self {
        match v % 6 {
            0 => Self::Major7,
            1 => Self::Minor7,
            2 => Self::Sus4,
            3 => Self::HalfDim7,
            4 => Self::Dom7,
            _ => Self::BorrowedMinorIV,
        }
    }

    /// 4-voice semitone offsets relative to `root_pc`.
    pub fn intervals(self) -> [i8; 4] {
        match self {
            Self::Major7 => [0, 4, 7, 11],
            Self::Minor7 => [0, 3, 7, 10],
            Self::Sus4 => [0, 5, 7, 10],
            Self::HalfDim7 => [0, 3, 6, 10],
            Self::Dom7 => [0, 4, 7, 10],
            Self::BorrowedMinorIV => [0, 3, 7, 9],
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Major7 => "Maj7",
            Self::Minor7 => "Min7",
            Self::Sus4 => "Sus4",
            Self::HalfDim7 => "HalfDim7",
            Self::Dom7 => "Dom7",
            Self::BorrowedMinorIV => "MinIV",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SectionKind {
    Intro,
    Verse,
    PreChorus,
    Chorus,
    Bridge,
    FinalClimax,
    Outro,
}

impl SectionKind {
    pub fn target_dim(self) -> u8 {
        match self {
            Self::Intro => 1,
            Self::Verse => 2,
            Self::PreChorus => 3,
            Self::Chorus => 4,
            Self::Bridge => 3,
            Self::FinalClimax => 4,
            Self::Outro => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Archetype {
    WinterBeachLawrence,
    NeonTearsCityPop,
    AshToGloryCathedral,
    MidnightHeroOverdrive,
    ControlLowPunFlat,
}

impl Archetype {
    pub fn all_musical() -> [Self; 4] {
        [
            Self::WinterBeachLawrence,
            Self::NeonTearsCityPop,
            Self::AshToGloryCathedral,
            Self::MidnightHeroOverdrive,
        ]
    }

    pub fn filename(self) -> &'static str {
        match self {
            Self::WinterBeachLawrence => "01_winter_beach_lawrence.wav",
            Self::NeonTearsCityPop => "02_neon_tears_citypop.wav",
            Self::AshToGloryCathedral => "03_ash_to_glory_cathedral.wav",
            Self::MidnightHeroOverdrive => "04_midnight_hero_overdrive.wav",
            Self::ControlLowPunFlat => "00_control_low_pun_flat.wav",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::WinterBeachLawrence => "WinterBeachLawrence",
            Self::NeonTearsCityPop => "NeonTearsCityPop",
            Self::AshToGloryCathedral => "AshToGloryCathedral",
            Self::MidnightHeroOverdrive => "MidnightHeroOverdrive",
            Self::ControlLowPunFlat => "ControlLowPunFlat",
        }
    }

    pub fn default_bpm(self) -> f32 {
        match self {
            Self::WinterBeachLawrence => 90.0,
            Self::NeonTearsCityPop => 124.0,
            Self::AshToGloryCathedral => 134.0,
            Self::MidnightHeroOverdrive => 142.0,
            Self::ControlLowPunFlat => 120.0,
        }
    }

    /// Tonic pitch class (0 = C, 2 = D, 4 = E, 6 = F#, etc.)
    pub fn tonic_pc(self) -> u8 {
        match self {
            Self::WinterBeachLawrence => 2,  // D major / B minor
            Self::NeonTearsCityPop => 6,     // F# minor / A major
            Self::AshToGloryCathedral => 0,  // C minor -> C major
            Self::MidnightHeroOverdrive => 4,// E minor -> E major
            Self::ControlLowPunFlat => 0,    // C
        }
    }
}

/// 4D Bar State (`BarState4D`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BarState4D {
    // Dim 1: Spine / Pulse
    pub rhythm_mask: u16,
    pub energy: f32, // 0.08 .. 1.0
    // Dim 2: Quotient Melody Motif q = pi(x_t)
    pub motif: [i8; 8], // -12..=24 semitones relative to tonic, -128 = rest/sustain
    // Dim 3: Tonnetz / Chord-Orbifold Sheet
    pub root_pc: u8,
    pub quality: ChordQuality,
    pub bass_pc: u8,
    // Dim 4: Timbral & Counterpoint Fiber
    pub layer_mask: u8,
    pub counter_polarity: i8, // -1, 0, +1
}

impl BarState4D {
    /// Canonical byte serialization for MDL / LZ-complexity evaluation.
    pub fn to_kjv_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(16);
        out.extend_from_slice(&self.rhythm_mask.to_le_bytes());
        let eq = (self.energy.clamp(0.0, 1.0) * 63.0).round() as u8;
        out.push(eq);
        for &m in &self.motif {
            out.push(m as u8);
        }
        out.push(self.root_pc % 12);
        out.push(self.quality as u8);
        out.push(self.bass_pc % 12);
        out.push(self.layer_mask);
        out.push((self.counter_polarity + 1) as u8);
        out
    }

    /// 4-voice MIDI-like pitches in octave 4..5 for geodesic voice-leading distance.
    pub fn chord_voices(&self) -> [i32; 4] {
        let iv = self.quality.intervals();
        let root = 60 + (self.root_pc % 12) as i32;
        [
            root + iv[0] as i32,
            root + iv[1] as i32,
            root + iv[2] as i32,
            root + iv[3] as i32,
        ]
    }
}

#[derive(Clone, Debug)]
pub struct PopletTrajectory {
    pub archetype: Archetype,
    pub bpm: f32,
    pub tonic_pc: u8,
    pub bars: Vec<BarState4D>,
    pub sections: Vec<SectionKind>,
}

#[derive(Clone, Debug)]
pub struct TrajectoryMetrics {
    pub mean_pun_step: f64,
    pub top_q_pun_step: f64,
    pub su2_wobble: f64,
    pub pitch_varentropy: f64,
    pub takens_dim_score: f64,
    pub dim_lift_score: f64,
    pub dynamic_arc_db: f64,
    pub tonic_resolved: bool,
    pub fitness: f64,
    pub label: i8, // +1 high pun, 0 neutral, -1 low pun
}

/// Exact `PunStep(t)` between bar `x_t` and bar `x_{t+1}`.
pub fn pun_step(x_t: &BarState4D, x_next: &BarState4D) -> f64 {
    let b_t = x_t.to_kjv_bytes();
    let b_next = x_next.to_kjv_bytes();
    let mut concat = Vec::with_capacity(b_t.len() + b_next.len());
    concat.extend_from_slice(&b_t);
    concat.extend_from_slice(&b_next);

    let mdl_gain = (lz_zip_len(&b_t) + lz_zip_len(&b_next)) as isize - lz_zip_len(&concat) as isize;

    // Fiber holonomy: actual sheet change in Dim 3 + Dim 4.
    // Explicitly 0.0 when Dim 3 and Dim 4 are identical!
    let dim3_same = x_t.root_pc % 12 == x_next.root_pc % 12
        && x_t.quality == x_next.quality
        && x_t.bass_pc % 12 == x_next.bass_pc % 12;
    let dim4_same =
        x_t.layer_mask == x_next.layer_mask && x_t.counter_polarity == x_next.counter_polarity;

    if dim3_same && dim4_same {
        return 0.0;
    }

    let mut fiber_holonomy = 0.0_f64;
    if x_t.root_pc % 12 != x_next.root_pc % 12 {
        fiber_holonomy += 1.0;
    }
    if x_t.quality != x_next.quality {
        fiber_holonomy += 0.85;
    }
    if x_t.bass_pc % 12 != x_next.bass_pc % 12 {
        fiber_holonomy += 0.65;
    }
    let layer_diff = (x_t.layer_mask ^ x_next.layer_mask).count_ones() as f64;
    fiber_holonomy += 0.25 * layer_diff;
    if x_t.counter_polarity != x_next.counter_polarity {
        fiber_holonomy += 0.5;
    }

    // Quotient drift: normalized contour/interval distance between pi(x_t) and pi(x_{t+1}).
    let mut motif_diff = 0.0_f64;
    let mut active_pairs = 0.0_f64;
    for i in 0..8 {
        let a = x_t.motif[i];
        let b = x_next.motif[i];
        match (a <= -127, b <= -127) {
            (true, true) => {}
            (true, false) | (false, true) => {
                motif_diff += 4.0;
                active_pairs += 1.0;
            }
            (false, false) => {
                motif_diff += (a as f64 - b as f64).abs();
                active_pairs += 1.0;
            }
        }
    }
    let rhythm_hamming = (x_t.rhythm_mask ^ x_next.rhythm_mask).count_ones() as f64 / 16.0;
    let quotient_drift = (motif_diff / (active_pairs.max(1.0) * 6.0)) + 0.5 * rhythm_hamming;

    // Geodesic cost: minimal 4-voice semitone voice-leading distance.
    let v_t = x_t.chord_voices();
    let v_next = x_next.chord_voices();
    let mut voice_sum = 0.0_f64;
    for i in 0..4 {
        let mut d = (v_next[i] - v_t[i]).abs() % 12;
        if d > 6 {
            d = 12 - d;
        }
        voice_sum += d as f64;
    }
    let geodesic_cost = voice_sum / 4.0;

    ((mdl_gain.max(0) as f64 + 1.0) * fiber_holonomy)
        / ((1.0 + 3.5 * quotient_drift) * (1.0 + 0.35 * geodesic_cost))
}

/// Evaluate full trajectory PunStrength & PopletFitness.
pub fn evaluate_trajectory(traj: &PopletTrajectory) -> TrajectoryMetrics {
    let n = traj.bars.len();
    if n < 2 {
        return TrajectoryMetrics {
            mean_pun_step: 0.0,
            top_q_pun_step: 0.0,
            su2_wobble: 0.0,
            pitch_varentropy: 0.0,
            takens_dim_score: 0.0,
            dim_lift_score: 0.0,
            dynamic_arc_db: 0.0,
            tonic_resolved: false,
            fitness: 0.0,
            label: -1,
        };
    }

    let mut steps = Vec::with_capacity(n - 1);
    for i in 0..(n - 1) {
        steps.push(pun_step(&traj.bars[i], &traj.bars[i + 1]));
    }
    let mean_pun_step = steps.iter().sum::<f64>() / steps.len() as f64;
    let mut sorted = steps.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let q_idx = (sorted.len() * 3) / 4;
    let top_q_pun_step = sorted[q_idx.min(sorted.len() - 1)];

    // SU(2) quaternion commutator wobble [R_dim2, R_dim3]
    let mut wobble_sum = 0.0_f64;
    for i in 0..(n - 1) {
        let a = &traj.bars[i];
        let b = &traj.bars[i + 1];
        let d_mel = (b.motif[0] as f32 - a.motif[0] as f32) * 0.08;
        let d_chd = ((b.root_pc as i32 - a.root_pc as i32) as f32) * 0.15;
        let q2_raw = Quat(1.0, d_mel, 0.0, 0.0);
        let q3_raw = Quat(1.0, 0.0, d_chd, 0.0);
        let n2 = (q2_raw.0 * q2_raw.0 + q2_raw.1 * q2_raw.1 + q2_raw.2 * q2_raw.2 + q2_raw.3 * q2_raw.3).sqrt().max(1e-6);
        let n3 = (q3_raw.0 * q3_raw.0 + q3_raw.1 * q3_raw.1 + q3_raw.2 * q3_raw.2 + q3_raw.3 * q3_raw.3).sqrt().max(1e-6);
        let q2 = Quat(q2_raw.0 / n2, q2_raw.1 / n2, q2_raw.2 / n2, q2_raw.3 / n2);
        let q3 = Quat(q3_raw.0 / n3, q3_raw.1 / n3, q3_raw.2 / n3, q3_raw.3 / n3);
        let q23 = q2.mul(q3);
        let q32 = q3.mul(q2);
        let comm = ((q23.0 - q32.0).powi(2)
            + (q23.1 - q32.1).powi(2)
            + (q23.2 - q32.2).powi(2)
            + (q23.3 - q32.3).powi(2))
        .sqrt() as f64;
        wobble_sum += comm;
    }
    let su2_wobble = wobble_sum / (n - 1) as f64;
    let wobble_bonus = if su2_wobble < 0.03 {
        0.05
    } else if (0.08..=0.48).contains(&su2_wobble) {
        1.0
    } else {
        (1.0 - (su2_wobble - 0.28).abs() * 1.5).max(0.15)
    };

    // Pitch-class varentropy across all active motif notes + chord roots, plus breathing rest/tie ratio
    let mut pc_counts = [0.0_f64; 12];
    let mut total_notes = 0.0_f64;
    let mut rest_tie_slots = 0usize;
    let mut total_slots = 0usize;
    let mut energy_series = Vec::with_capacity(n);
    for bar in &traj.bars {
        pc_counts[(bar.root_pc % 12) as usize] += 1.0;
        total_notes += 1.0;
        for &m in &bar.motif {
            total_slots += 1;
            if m <= -127 {
                rest_tie_slots += 1;
            } else {
                let pc = ((traj.tonic_pc as i32 + m as i32).rem_euclid(12)) as usize;
                pc_counts[pc] += 1.0;
                total_notes += 1.0;
            }
        }
        energy_series.push(bar.energy);
    }
    let rest_tie_frac = rest_tie_slots as f64 / total_slots.max(1) as f64;
    let breathing_bonus = if (0.20..=0.45).contains(&rest_tie_frac) {
        1.0
    } else if rest_tie_frac < 0.12 {
        0.55 // penalize machine-gun 100%-retriggered 8th-note bars
    } else {
        (1.0 - (rest_tie_frac - 0.325).abs() * 1.6).max(0.45)
    };

    // Anti-flicker penalty: penalize layer_mask changing on two consecutive non-section-boundary bars
    let mut flicker_count = 0usize;
    for t in 1..(n - 1) {
        if traj.sections[t - 1] == traj.sections[t]
            && traj.sections[t] == traj.sections[t + 1]
            && traj.bars[t - 1].layer_mask != traj.bars[t].layer_mask
            && traj.bars[t].layer_mask != traj.bars[t + 1].layer_mask
        {
            flicker_count += 1;
        }
    }
    let flicker_factor = 1.0 / (1.0 + 0.25 * flicker_count as f64);
    let probs: Vec<f64> = pc_counts
        .iter()
        .map(|&c| c / total_notes.max(1.0))
        .filter(|&p| p > 0.0)
        .collect();
    let pitch_varentropy = varentropy(&probs);

    // Takens embedding check on energy + harmonic trajectory
    let lifted = takens_lift(&energy_series, 4, 1);
    let takens_dim_score = if lifted.is_empty() {
        0.0
    } else {
        (lifted.len() as f64).min(24.0) / 24.0
    };

    // Monotonic dimensional lift 1D -> 2D -> 3D -> 4D into climax
    let mut dim_hits = 0.0_f64;
    for (bar, &sec) in traj.bars.iter().zip(traj.sections.iter()) {
        let layers = bar.layer_mask.count_ones();
        let ok = match sec.target_dim() {
            1 => layers <= 2 && bar.energy < 0.35,
            2 => (2..=4).contains(&layers),
            3 => (3..=6).contains(&layers),
            4 => layers >= 5 && bar.energy >= 0.70,
            _ => true,
        };
        if ok {
            dim_hits += 1.0;
        }
    }
    let dim_lift_score = dim_hits / n as f64;

    // Dynamic range arc (+13 dB .. +20 dB climax vs intro)
    let intro_e = traj.bars.iter().take(2).map(|b| b.energy as f64).sum::<f64>() / 2.0;
    let climax_e = traj
        .bars
        .iter()
        .map(|b| b.energy as f64)
        .fold(0.0_f64, f64::max);
    let dynamic_arc_db = 20.0 * (climax_e.max(1e-4) / intro_e.max(1e-4)).log10();
    let arc_bonus = if (13.0..=20.5).contains(&dynamic_arc_db) {
        1.0
    } else {
        (1.0 - (dynamic_arc_db - 16.5).abs() * 0.08).max(0.1)
    };

    let tonic_resolved = traj
        .bars
        .last()
        .map(|b| b.root_pc % 12 == traj.tonic_pc % 12)
        .unwrap_or(false);

    let fitness = (0.45 * mean_pun_step + 0.35 * top_q_pun_step)
        * (0.5 + 0.5 * wobble_bonus)
        * (0.5 + 0.5 * dim_lift_score)
        * (0.5 + 0.5 * arc_bonus)
        * (0.55 + 0.45 * breathing_bonus)
        * flicker_factor
        * (1.0 + 0.15 * pitch_varentropy.min(2.0))
        * (0.8 + 0.2 * takens_dim_score)
        * if tonic_resolved { 1.15 } else { 0.85 };

    let label = if mean_pun_step >= 0.55 && fitness >= 0.65 {
        1
    } else if mean_pun_step < 0.20 {
        -1
    } else {
        0
    };

    TrajectoryMetrics {
        mean_pun_step,
        top_q_pun_step,
        su2_wobble,
        pitch_varentropy,
        takens_dim_score,
        dim_lift_score,
        dynamic_arc_db,
        tonic_resolved,
        fitness,
        label,
    }
}

/// Fast deterministic xorshift64 PRNG.
#[derive(Clone, Copy)]
pub struct Rng64(pub u64);

impl Rng64 {
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    pub fn next_usize(&mut self, bound: usize) -> usize {
        (self.next_u64() % bound as u64) as usize
    }

    pub fn next_f32(&mut self) -> f32 {
        ((self.next_u64() >> 40) as f32) / ((1u64 << 24) as f32)
    }
}

/// 24-bar section layout: Intro(2) -> Verse(4) -> PreChorus(4) -> Chorus(4) -> Bridge(4) -> FinalClimax(4) -> Outro(2)
pub fn default_sections_24() -> Vec<SectionKind> {
    let mut s = Vec::with_capacity(24);
    s.extend([SectionKind::Intro; 2]);
    s.extend([SectionKind::Verse; 4]);
    s.extend([SectionKind::PreChorus; 4]);
    s.extend([SectionKind::Chorus; 4]);
    s.extend([SectionKind::Bridge; 4]);
    s.extend([SectionKind::FinalClimax; 4]);
    s.extend([SectionKind::Outro; 2]);
    s
}

/// Generate a candidate 24-bar trajectory for `archetype`.
pub fn generate_candidate(archetype: Archetype, rng: &mut Rng64) -> PopletTrajectory {
    let sections = default_sections_24();
    let tonic = archetype.tonic_pc();
    let bpm = archetype.default_bpm();

    if archetype == Archetype::ControlLowPunFlat {
        // Deliberate low-PunStrength control: static chord, static layer, flat energy.
        let static_bar = BarState4D {
            rhythm_mask: 0b1000_1000_1000_1000,
            energy: 0.45,
            motif: [0, -128, 0, -128, 0, -128, 0, -128],
            root_pc: tonic,
            quality: ChordQuality::Major7,
            bass_pc: tonic,
            layer_mask: LayerFlag::VelvetPad as u8 | LayerFlag::SubtoneBass as u8,
            counter_polarity: 0,
        };
        return PopletTrajectory {
            archetype,
            bpm,
            tonic_pc: tonic,
            bars: vec![static_bar; 24],
            sections,
        };
    }

    // Archetype-specific invariant motif hook (Dim 2) with breathing rests (-128) & sustains (-127)
    let base_motif: [i8; 8] = match archetype {
        Archetype::WinterBeachLawrence => [0, 2, 7, -127, 9, 7, 4, -128],
        Archetype::NeonTearsCityPop => [0, 3, -127, 7, 10, 12, -127, -128],
        Archetype::AshToGloryCathedral => [0, 7, 12, -127, 11, 12, 14, -128],
        Archetype::MidnightHeroOverdrive => [0, 4, 7, -127, 12, 11, 7, -128],
        Archetype::ControlLowPunFlat => [0; 8],
    };

    // Archetype-specific Neo-Riemannian / Sakamoto chord progression templates
    let prog_roots: [u8; 8] = match archetype {
        Archetype::WinterBeachLawrence => [0, 9, 5, 7, 0, 4, 5, 7],
        Archetype::NeonTearsCityPop => [0, 5, 10, 3, 8, 5, 7, 0],
        Archetype::AshToGloryCathedral => [0, 8, 3, 10, 5, 8, 7, 0],
        Archetype::MidnightHeroOverdrive => [0, 9, 5, 7, 4, 9, 2, 7],
        Archetype::ControlLowPunFlat => [0; 8],
    };

    let mut bars = Vec::with_capacity(24);
    for (idx, &sec) in sections.iter().enumerate() {
        let step = idx % 8;
        let root_pc = (tonic + prog_roots[step]) % 12;
        let bass_pc = if rng.next_f32() < 0.35 && sec != SectionKind::Intro {
            // Sakamoto descending/chromatic bass pedal
            (root_pc + 11) % 12
        } else {
            root_pc
        };

        let quality = match (archetype, sec, step % 4) {
            (_, SectionKind::Intro, _) => ChordQuality::Sus4,
            (Archetype::WinterBeachLawrence, _, 2) => ChordQuality::BorrowedMinorIV,
            (Archetype::NeonTearsCityPop, _, 1) => ChordQuality::Minor7,
            (Archetype::AshToGloryCathedral, SectionKind::FinalClimax, _) => ChordQuality::Major7,
            (_, _, 3) => ChordQuality::Dom7,
            (_, _, 1) => ChordQuality::Minor7,
            _ => ChordQuality::Major7,
        };

        let energy = match (archetype, sec) {
            (Archetype::AshToGloryCathedral, SectionKind::Intro) => 0.06 + 0.03 * rng.next_f32(),
            (_, SectionKind::Intro) => 0.10 + 0.04 * rng.next_f32(),
            (_, SectionKind::Verse) => 0.28 + 0.08 * rng.next_f32(),
            (_, SectionKind::PreChorus) => 0.48 + 0.10 * rng.next_f32(),
            (_, SectionKind::Chorus) => 0.78 + 0.10 * rng.next_f32(),
            (_, SectionKind::Bridge) => 0.55 + 0.10 * rng.next_f32(),
            (_, SectionKind::FinalClimax) => 0.90 + 0.08 * rng.next_f32(),
            (_, SectionKind::Outro) => 0.16 + 0.05 * rng.next_f32(),
        };

        let rhythm_mask: u16 = match sec {
            SectionKind::Intro => 0b1000_0000_1000_0000,
            SectionKind::Verse => 0b1000_1000_1010_1000,
            SectionKind::PreChorus => 0b1010_1010_1100_1010,
            SectionKind::Chorus | SectionKind::FinalClimax => 0b1101_1010_1101_1110,
            SectionKind::Bridge => 0b1001_0010_1001_0100,
            SectionKind::Outro => 0b1000_0000_0100_0000,
        };

        let layer_mask: u8 = match sec {
            SectionKind::Intro => LayerFlag::SakamotoBell as u8 | LayerFlag::VelvetPad as u8,
            SectionKind::Verse => {
                LayerFlag::SakamotoBell as u8
                    | LayerFlag::VelvetPad as u8
                    | LayerFlag::SubtoneBass as u8
                    | LayerFlag::WaveguidePluck as u8
            }
            SectionKind::PreChorus => {
                LayerFlag::SakamotoBell as u8
                    | LayerFlag::VelvetPad as u8
                    | LayerFlag::SubtoneBass as u8
                    | LayerFlag::DrumKit as u8
                    | LayerFlag::BrassSection as u8
            }
            SectionKind::Chorus | SectionKind::FinalClimax => {
                LayerFlag::SakamotoBell as u8
                    | LayerFlag::VelvetPad as u8
                    | LayerFlag::SubtoneBass as u8
                    | LayerFlag::DrumKit as u8
                    | LayerFlag::BrassSection as u8
                    | LayerFlag::FormantChoir as u8
                    | LayerFlag::HeroLead as u8
            }
            SectionKind::Bridge => {
                LayerFlag::VelvetPad as u8
                    | LayerFlag::WaveguidePluck as u8
                    | LayerFlag::FormantChoir as u8
                    | LayerFlag::SubtoneBass as u8
            }
            SectionKind::Outro => LayerFlag::SakamotoBell as u8 | LayerFlag::VelvetPad as u8,
        };

        // Small motif variation preserving quotient contour
        let mut motif = base_motif;
        if rng.next_f32() < 0.35 {
            let slot = rng.next_usize(8);
            if motif[slot] != -128 {
                let shift = if rng.next_f32() < 0.5 { 2 } else { -2 };
                motif[slot] = (motif[slot] + shift).clamp(-12, 24);
            }
        }

        let counter_polarity = match sec {
            SectionKind::Intro | SectionKind::Outro => 0,
            SectionKind::Bridge | SectionKind::Verse => -1,
            SectionKind::Chorus | SectionKind::FinalClimax => 1,
            SectionKind::PreChorus => if rng.next_f32() < 0.5 { -1 } else { 1 },
        };

        bars.push(BarState4D {
            rhythm_mask,
            energy,
            motif,
            root_pc: if idx == 23 { tonic } else { root_pc },
            quality,
            bass_pc: if idx == 23 { tonic } else { bass_pc },
            layer_mask,
            counter_polarity,
        });
    }

    PopletTrajectory {
        archetype,
        bpm,
        tonic_pc: tonic,
        bars,
        sections,
    }
}

#[derive(Clone, Debug)]
pub struct SearchResult {
    pub best: PopletTrajectory,
    pub best_metrics: TrajectoryMetrics,
    pub gen0_best_fit: f64,
    pub gen12_best_fit: f64,
    pub total_evals: usize,
    pub sampled: Vec<(PopletTrajectory, TrajectoryMetrics)>,
    pub elites_pos1: Vec<(PopletTrajectory, TrajectoryMetrics)>,
    pub medians_zero: Vec<(PopletTrajectory, TrajectoryMetrics)>,
    pub negatives_neg1: Vec<(PopletTrajectory, TrajectoryMetrics)>,
}

/// Mutate a 24-bar trajectory across all 4 dimensions:
/// - Dim 1: Rhythm mask & smooth phrase energy
/// - Dim 2: Motif phrasing with -128 (Rest) & -127 (Sustain/Tie)
/// - Dim 3: Neo-Riemannian (P, R, L, ModalBorrow) & SakamotoPedal
/// - Dim 4: Section-coherent layer_mask & counter_polarity
pub fn mutate_trajectory(parent: &PopletTrajectory, rng: &mut Rng64) -> PopletTrajectory {
    let mut child = parent.clone();
    let n = child.bars.len();
    if n == 0 {
        return child;
    }
    let bar_idx = rng.next_usize(n);
    let sec = child.sections[bar_idx];

    // Dim 1: Rhythm / Energy mutation
    if rng.next_f32() < 0.65 {
        let bit = rng.next_usize(16);
        child.bars[bar_idx].rhythm_mask ^= 1u16 << bit;
        let delta_e = (rng.next_f32() - 0.5) * 0.08;
        let (e_min, e_max) = match sec {
            SectionKind::Intro => (0.05_f32, 0.18_f32),
            SectionKind::Verse => (0.20, 0.42),
            SectionKind::PreChorus => (0.38, 0.64),
            SectionKind::Chorus => (0.68, 0.92),
            SectionKind::Bridge => (0.42, 0.70),
            SectionKind::FinalClimax => (0.82, 1.00),
            SectionKind::Outro => (0.10, 0.28),
        };
        child.bars[bar_idx].energy = (child.bars[bar_idx].energy + delta_e).clamp(e_min, e_max);
    }

    // Dim 2: Motif phrasing with breathing rests (-128) & sustains (-127)
    if rng.next_f32() < 0.75 {
        let mut num_edits = 1 + rng.next_usize(2);
        while num_edits > 0 {
            num_edits -= 1;
            let slot = rng.next_usize(8);
            let r = rng.next_f32();
            if r < 0.22 && slot > 0 {
                child.bars[bar_idx].motif[slot] = -127; // Sustain/Tie
            } else if r < 0.38 {
                child.bars[bar_idx].motif[slot] = -128; // Rest
            } else {
                let cur = child.bars[bar_idx].motif[slot];
                let base = if cur <= -127 { 0 } else { cur };
                let shifts = [-5_i8, -3, -2, 2, 3, 5, 7];
                let s = shifts[rng.next_usize(shifts.len())];
                child.bars[bar_idx].motif[slot] = (base + s).clamp(-12, 24);
            }
        }
    }

    // Dim 3: Neo-Riemannian & Sakamoto Orbifold Search (P, R, L, ModalBorrow, SakamotoPedal)
    if rng.next_f32() < 0.80 && bar_idx < n - 1 {
        let op = rng.next_usize(5);
        let b = &mut child.bars[bar_idx];
        match op {
            0 => {
                // P (Parallel): Maj7 <-> Min7, same root
                b.quality = match b.quality {
                    ChordQuality::Major7 | ChordQuality::Dom7 => ChordQuality::Minor7,
                    _ => ChordQuality::Major7,
                };
            }
            1 => {
                // R (Relative): Maj7 <-> Min7 shifted by -3 / +3
                if matches!(b.quality, ChordQuality::Major7 | ChordQuality::Sus4) {
                    b.root_pc = (b.root_pc + 9) % 12;
                    b.quality = ChordQuality::Minor7;
                } else {
                    b.root_pc = (b.root_pc + 3) % 12;
                    b.quality = ChordQuality::Major7;
                }
                b.bass_pc = b.root_pc;
            }
            2 => {
                // L (Leading-Tone): Maj7 -> Min7 (+4), Min7 -> Maj7 (-4)
                if b.quality == ChordQuality::Major7 {
                    b.root_pc = (b.root_pc + 4) % 12;
                    b.quality = ChordQuality::Minor7;
                } else {
                    b.root_pc = (b.root_pc + 8) % 12;
                    b.quality = ChordQuality::Major7;
                }
                b.bass_pc = b.root_pc;
            }
            3 => {
                // ModalBorrow: iv -> I, bVI -> bVII -> I
                let tonic = child.tonic_pc % 12;
                let choice = rng.next_usize(3);
                match choice {
                    0 => {
                        b.root_pc = (tonic + 5) % 12;
                        b.quality = ChordQuality::BorrowedMinorIV;
                    }
                    1 => {
                        b.root_pc = (tonic + 8) % 12;
                        b.quality = ChordQuality::Major7;
                    }
                    _ => {
                        b.root_pc = (tonic + 10) % 12;
                        b.quality = ChordQuality::Dom7;
                    }
                }
                b.bass_pc = b.root_pc;
            }
            _ => {
                // SakamotoPedal: chromatic/modal bass motion under invariant motif
                let step = if rng.next_f32() < 0.5 { 11 } else { 10 };
                b.bass_pc = (b.root_pc + step) % 12;
            }
        }
    }

    // Dim 4: Section-coherent layer_mask & counter_polarity (anti-flicker)
    if rng.next_f32() < 0.40 {
        let mut s_start = bar_idx;
        while s_start > 0 && child.sections[s_start - 1] == sec {
            s_start -= 1;
        }
        let mut s_end = bar_idx + 1;
        while s_end < n && child.sections[s_end] == sec {
            s_end += 1;
        }
        let toggle_bit = 1u8 << rng.next_usize(8);
        let new_pol = match rng.next_usize(3) {
            0 => -1,
            1 => 0,
            _ => 1,
        };
        for k in s_start..s_end {
            child.bars[k].layer_mask ^= toggle_bit;
            if child.bars[k].layer_mask == 0 {
                child.bars[k].layer_mask = LayerFlag::VelvetPad as u8;
            }
            child.bars[k].counter_polarity = new_pol;
        }
    }

    child
}

/// True 12-generation Evolutionary Beam Search across all CPU threads via `std::thread::scope`.
/// `beam_width = 48`, `8` mutated children per elite per generation -> `5,760` evaluations per archetype.
pub fn search_archetype(archetype: Archetype, _num_candidates: usize, seed: u64) -> SearchResult {
    let beam_width = 48usize;
    let children_per_elite = 8usize;
    let gen0_count = 1152usize; // 1152 + 12 * (48 * 8 = 384) = 5,760 total evaluations
    let generations = 12usize;

    let threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .max(1);

    // Generation 0: parallel initial population
    let per_thread_0 = (gen0_count + threads - 1) / threads;
    let mut beam: Vec<(PopletTrajectory, TrajectoryMetrics)> = Vec::with_capacity(gen0_count);
    std::thread::scope(|s| {
        let mut handles = Vec::with_capacity(threads);
        for t in 0..threads {
            let count = if t == threads - 1 {
                gen0_count.saturating_sub(per_thread_0 * (threads - 1))
            } else {
                per_thread_0
            };
            let t_seed = seed ^ ((t as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
            handles.push(s.spawn(move || {
                let mut rng = Rng64(t_seed);
                let mut local = Vec::with_capacity(count);
                for _ in 0..count {
                    let traj = generate_candidate(archetype, &mut rng);
                    let metrics = evaluate_trajectory(&traj);
                    local.push((traj, metrics));
                }
                local
            }));
        }
        for h in handles {
            if let Ok(mut local) = h.join() {
                beam.append(&mut local);
            }
        }
    });

    beam.sort_by(|a, b| {
        b.1.fitness
            .partial_cmp(&a.1.fitness)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let gen0_best_fit = beam[0].1.fitness;
    let mut total_evals = gen0_count;

    // Keep diverse mid/low samples for dataset alongside elites
    let mut diverse_archive: Vec<(PopletTrajectory, TrajectoryMetrics)> = Vec::new();
    let mut medians_zero: Vec<(PopletTrajectory, TrajectoryMetrics)> = Vec::with_capacity(25);
    if beam.len() >= 50 {
        let mid_start = beam.len() / 2;
        for (t, m) in beam.iter().skip(mid_start).take(15) {
            let mut m0 = m.clone();
            m0.label = 0;
            medians_zero.push((t.clone(), m0));
        }
        diverse_archive.extend(beam.iter().skip(mid_start).take(15).cloned());
        diverse_archive.extend(beam.iter().rev().take(10).cloned());
    }
    beam.truncate(beam_width);

    // Generations 1..=12
    for gen in 1..=generations {
        let parents: Vec<&PopletTrajectory> = beam.iter().map(|(t, _)| t).collect();
        let total_children = parents.len() * children_per_elite;
        let per_thread = (total_children + threads - 1) / threads;
        let mut children: Vec<(PopletTrajectory, TrajectoryMetrics)> =
            Vec::with_capacity(total_children);

        std::thread::scope(|s| {
            let mut handles = Vec::with_capacity(threads);
            for t in 0..threads {
                let start = t * per_thread;
                let end = ((t + 1) * per_thread).min(total_children);
                if start >= end {
                    continue;
                }
                let t_seed = seed
                    ^ ((gen as u64 + 1).wrapping_mul(0xBF58_476D_1CE4_E5B9))
                    ^ ((t as u64 + 1).wrapping_mul(0x94D0_49BB_1331_11EB));
                let parents_ref = &parents;
                handles.push(s.spawn(move || {
                    let mut rng = Rng64(t_seed);
                    let mut local = Vec::with_capacity(end - start);
                    for idx in start..end {
                        let p = parents_ref[idx / children_per_elite];
                        let c_traj = mutate_trajectory(p, &mut rng);
                        let c_metrics = evaluate_trajectory(&c_traj);
                        local.push((c_traj, c_metrics));
                    }
                    local
                }));
            }
            for h in handles {
                if let Ok(mut local) = h.join() {
                    children.append(&mut local);
                }
            }
        });

        total_evals += children.len();
        beam.append(&mut children);
        beam.sort_by(|a, b| {
            b.1.fitness
                .partial_cmp(&a.1.fitness)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        if gen == 3 && beam.len() >= 20 {
            let mid_start = beam.len() / 2;
            for (t, m) in beam.iter().skip(mid_start).take(10) {
                if medians_zero.len() < 25 {
                    let mut m0 = m.clone();
                    m0.label = 0;
                    medians_zero.push((t.clone(), m0));
                }
            }
        }
        if gen == 6 && beam.len() > 100 {
            diverse_archive.extend(beam.iter().skip(beam.len() / 2).take(10).cloned());
        }
        beam.truncate(beam_width);
    }

    let (best, best_metrics) = beam[0].clone();
    let gen12_best_fit = best_metrics.fitness;

    // 25 Gen-12 elite winners (+1)
    let elites_pos1: Vec<(PopletTrajectory, TrajectoryMetrics)> = beam
        .iter()
        .take(25)
        .map(|(t, m)| {
            let mut m1 = m.clone();
            m1.label = 1;
            (t.clone(), m1)
        })
        .collect();

    // Ensure exactly 25 medians_zero (0)
    while medians_zero.len() < 25 && !beam.is_empty() {
        let idx = medians_zero.len() % beam.len();
        let (t, m) = &beam[idx];
        let mut m0 = m.clone();
        m0.label = 0;
        medians_zero.push((t.clone(), m0));
    }
    medians_zero.truncate(25);

    // 25 low-pun failures (-1): 12 stagnant/repetitive low-holonomy + 13 high-quotient-drift chaotic random walks
    let mut negatives_neg1: Vec<(PopletTrajectory, TrajectoryMetrics)> = Vec::with_capacity(25);
    let mut neg_rng = Rng64(seed ^ 0xBAD5_EED0_0000_0001);
    for _ in 0..12 {
        let mut traj = generate_candidate(archetype, &mut neg_rng);
        let b0 = traj.bars[0].clone();
        for b in &mut traj.bars {
            b.rhythm_mask = b0.rhythm_mask;
            b.energy = 0.25;
            b.motif = b0.motif;
            b.root_pc = b0.root_pc;
            b.bass_pc = b0.bass_pc;
            b.quality = b0.quality;
            b.layer_mask = b0.layer_mask;
            b.counter_polarity = 0;
        }
        let mut m = evaluate_trajectory(&traj);
        m.label = -1;
        negatives_neg1.push((traj, m));
    }
    for _ in 0..13 {
        let mut traj = generate_candidate(archetype, &mut neg_rng);
        for b in &mut traj.bars {
            b.rhythm_mask = (neg_rng.next_u64() & 0xFFFF) as u16;
            b.energy = neg_rng.next_f32();
            b.root_pc = neg_rng.next_usize(12) as u8;
            b.bass_pc = neg_rng.next_usize(12) as u8;
            b.layer_mask = (neg_rng.next_usize(15) + 1) as u8;
            b.counter_polarity = if neg_rng.next_f32() < 0.5 { -1 } else { 1 };
            for slot in &mut b.motif {
                *slot = (neg_rng.next_usize(25) as i8) - 12;
            }
        }
        let mut m = evaluate_trajectory(&traj);
        m.label = -1;
        negatives_neg1.push((traj, m));
    }

    let mut sampled: Vec<(PopletTrajectory, TrajectoryMetrics)> =
        beam.into_iter().take(35).collect();
    sampled.extend(diverse_archive);

    SearchResult {
        best,
        best_metrics,
        gen0_best_fit,
        gen12_best_fit,
        total_evals,
        sampled,
        elites_pos1,
        medians_zero,
        negatives_neg1,
    }
}

// ============================================================================
// Stereo DSP Synthesizer & WAV Writer (std-only)
// ============================================================================

#[inline]
fn midi_to_hz(midi: f32) -> f32 {
    440.0 * 2.0_f32.powf((midi - 69.0) / 12.0)
}

struct StereoChorus {
    buf_l: Vec<f32>,
    buf_r: Vec<f32>,
    write_idx: usize,
    phase: f32,
}

impl StereoChorus {
    fn new(sr: u32) -> Self {
        let len = (sr as usize / 20).max(512);
        Self {
            buf_l: vec![0.0; len],
            buf_r: vec![0.0; len],
            write_idx: 0,
            phase: 0.0,
        }
    }

    fn process(&mut self, l: f32, r: f32, sr: f32) -> (f32, f32) {
        let len = self.buf_l.len();
        self.buf_l[self.write_idx] = l;
        self.buf_r[self.write_idx] = r;

        self.phase += 0.35 / sr;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
        let lfo_l = (self.phase * 2.0 * PI).sin();
        let lfo_r = ((self.phase + 0.25) * 2.0 * PI).sin();

        let d_l = (0.012 * sr + lfo_l * 0.004 * sr) as usize;
        let d_r = (0.015 * sr + lfo_r * 0.004 * sr) as usize;

        let idx_l = (self.write_idx + len - (d_l % len)) % len;
        let idx_r = (self.write_idx + len - (d_r % len)) % len;

        self.write_idx = (self.write_idx + 1) % len;
        (0.78 * l + 0.22 * self.buf_l[idx_l], 0.78 * r + 0.22 * self.buf_r[idx_r])
    }
}

struct CathedralReverb {
    combs_l: [Vec<f32>; 4],
    combs_r: [Vec<f32>; 4],
    idx_l: [usize; 4],
    idx_r: [usize; 4],
}

impl CathedralReverb {
    fn new(sr: u32) -> Self {
        let scale = sr as f32 / 44100.0;
        let lens_l = [1557, 1617, 1491, 1422];
        let lens_r = [1580, 1640, 1514, 1445];
        Self {
            combs_l: lens_l.map(|l| vec![0.0; ((l as f32 * scale) as usize).max(64)]),
            combs_r: lens_r.map(|l| vec![0.0; ((l as f32 * scale) as usize).max(64)]),
            idx_l: [0; 4],
            idx_r: [0; 4],
        }
    }

    fn process(&mut self, l: f32, r: f32, wet: f32) -> (f32, f32) {
        let mut out_l = 0.0_f32;
        let mut out_r = 0.0_f32;
        for c in 0..4 {
            let nl = self.combs_l[c].len();
            let nr = self.combs_r[c].len();
            let yl = self.combs_l[c][self.idx_l[c]];
            let yr = self.combs_r[c][self.idx_r[c]];
            self.combs_l[c][self.idx_l[c]] = l + yl * 0.74;
            self.combs_r[c][self.idx_r[c]] = r + yr * 0.74;
            self.idx_l[c] = (self.idx_l[c] + 1) % nl;
            self.idx_r[c] = (self.idx_r[c] + 1) % nr;
            out_l += yl;
            out_r += yr;
        }
        out_l *= 0.25;
        out_r *= 0.25;
        (l * (1.0 - wet) + out_l * wet, r * (1.0 - wet) + out_r * wet)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum VoiceKind {
    Bell,
    Lead,
    Pad,
    Choir,
    Bass,
}

#[derive(Clone, Copy)]
struct PolyVoice {
    active: bool,
    releasing: bool,
    kind: VoiceKind,
    freq: f32,
    phase: f32,
    amp: f32,
    pan_l: f32,
    pan_r: f32,
    attack_samples: f32,
    release_coeff: f32,
    elapsed: f32,
    env_level: f32,
}

impl Default for PolyVoice {
    fn default() -> Self {
        Self {
            active: false,
            releasing: false,
            kind: VoiceKind::Bell,
            freq: 440.0,
            phase: 0.0,
            amp: 0.0,
            pan_l: 0.5,
            pan_r: 0.5,
            attack_samples: 441.0,
            release_coeff: 0.9995,
            elapsed: 0.0,
            env_level: 0.0,
        }
    }
}

struct VoicePool {
    voices: [PolyVoice; 32],
}

impl VoicePool {
    fn new() -> Self {
        Self {
            voices: [PolyVoice::default(); 32],
        }
    }

    fn release_kind(&mut self, kind: VoiceKind) {
        for v in &mut self.voices {
            if v.active && v.kind == kind && !v.releasing {
                v.releasing = true;
            }
        }
    }

    fn has_active_kind(&self, kind: VoiceKind) -> bool {
        self.voices.iter().any(|v| v.active && !v.releasing && v.kind == kind)
    }

    #[allow(clippy::too_many_arguments)]
    fn trigger(
        &mut self,
        kind: VoiceKind,
        freq: f32,
        amp: f32,
        pan_l: f32,
        pan_r: f32,
        attack_ms: f32,
        release_ms: f32,
        _note_tag: i32,
        sr_f: f32,
    ) {
        let mut slot_idx = self.voices.iter().position(|v| !v.active);
        if slot_idx.is_none() {
            // Steal quietest releasing voice, or quietest overall
            let mut best_i = 0usize;
            let mut min_env = f32::MAX;
            for (i, v) in self.voices.iter().enumerate() {
                let score = if v.releasing { v.env_level * 0.1 } else { v.env_level };
                if score < min_env {
                    min_env = score;
                    best_i = i;
                }
            }
            slot_idx = Some(best_i);
        }
        let idx = slot_idx.unwrap();
        let rel_samples = (release_ms * 0.001 * sr_f).max(64.0);
        self.voices[idx] = PolyVoice {
            active: true,
            releasing: false,
            kind,
            freq,
            phase: 0.0, // Always start at sin(0) = 0 for click-free onset
            amp,
            pan_l,
            pan_r,
            attack_samples: (attack_ms * 0.001 * sr_f).max(1.0),
            release_coeff: (-3.0 / rel_samples).exp(),
            elapsed: 0.0,
            env_level: 0.0,
        };
    }

    fn process(&mut self, sr_f: f32) -> (f32, f32) {
        let mut out_l = 0.0_f32;
        let mut out_r = 0.0_f32;
        for v in &mut self.voices {
            if !v.active {
                continue;
            }
            v.phase += v.freq / sr_f;
            if v.phase >= 1.0 {
                v.phase -= 1.0;
            }
            v.elapsed += 1.0;

            if !v.releasing {
                let att = (v.elapsed / v.attack_samples).min(1.0);
                // Smooth raised-cosine attack
                let smooth_att = 0.5 - 0.5 * (att * PI).cos();
                v.env_level = smooth_att;
            } else {
                v.env_level *= v.release_coeff;
                if v.env_level < 1e-4 {
                    v.active = false;
                    continue;
                }
            }

            let two_pi_p = 2.0 * PI * v.phase;
            let sig = match v.kind {
                VoiceKind::Bell => {
                    let t_sec = v.elapsed / sr_f;
                    let mod_idx = 1.6 * (-t_sec * 7.0).exp();
                    let mod_sig = (2.0 * two_pi_p).sin() * mod_idx;
                    (two_pi_p + mod_sig).sin() * (-t_sec * 3.2).exp()
                }
                VoiceKind::Lead => {
                    // Band-limited additive saw/brass (no aliasing, no raw sawtooth!)
                    let mut s = 0.0_f32;
                    let max_k = ((12_000.0 / v.freq.max(40.0)) as usize).clamp(1, 9);
                    for k in 1..=max_k {
                        let kf = k as f32;
                        s += (two_pi_p * kf).sin() / kf;
                    }
                    s * 0.55
                }
                VoiceKind::Pad => {
                    // Warm band-limited pad (fundamental + 2nd + 3rd)
                    0.65 * two_pi_p.sin()
                        + 0.25 * (2.0 * two_pi_p).sin()
                        + 0.10 * (3.0 * two_pi_p).sin()
                }
                VoiceKind::Choir => {
                    0.60 * two_pi_p.sin()
                        + 0.28 * (2.0 * two_pi_p).sin()
                        + 0.12 * (3.0 * two_pi_p).sin()
                }
                VoiceKind::Bass => {
                    0.75 * two_pi_p.sin() + 0.25 * (2.0 * two_pi_p).sin()
                }
            };

            let val = sig * v.env_level * v.amp;
            out_l += val * v.pan_l;
            out_r += val * v.pan_r;
        }
        (out_l, out_r)
    }
}

struct SvfLowpass {
    ic1eq: f32,
    ic2eq: f32,
}

impl SvfLowpass {
    fn new() -> Self {
        Self {
            ic1eq: 0.0,
            ic2eq: 0.0,
        }
    }

    #[inline]
    fn process(&mut self, v0: f32, cutoff_hz: f32, q: f32, sr_f: f32) -> f32 {
        let g = (PI * cutoff_hz.clamp(80.0, sr_f * 0.42) / sr_f).tan();
        let k = 1.0 / q.max(0.5);
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        let v3 = v0 - self.ic2eq;
        let v1 = a1 * self.ic1eq + a2 * v3;
        let v2 = self.ic2eq + a2 * self.ic1eq + a3 * v3;
        self.ic1eq = 2.0 * v1 - self.ic1eq;
        self.ic2eq = 2.0 * v2 - self.ic2eq;
        v2
    }
}

/// Render a `PopletTrajectory` to stereo 44.1 kHz `f32` buffers.
/// Uses a 32-slot polyphonic ring-out voice pool, band-limited additive harmonics,
/// 2-pole SVF lowpass warmth, and one-pole slew-smoothed dynamics.
pub fn render_trajectory_stereo(traj: &PopletTrajectory, sr: u32) -> (Vec<f32>, Vec<f32>) {
    let beats_per_bar = 4.0_f32;
    let sec_per_bar = beats_per_bar * 60.0 / traj.bpm.max(40.0);
    let samples_per_bar = (sec_per_bar * sr as f32).round() as usize;
    let total_samples = samples_per_bar * traj.bars.len();

    let mut left = vec![0.0_f32; total_samples];
    let mut right = vec![0.0_f32; total_samples];

    let mut chorus = StereoChorus::new(sr);
    let mut reverb = CathedralReverb::new(sr);
    let mut pool = VoicePool::new();
    let mut svf_l = SvfLowpass::new();
    let mut svf_r = SvfLowpass::new();

    let sr_f = sr as f32;
    let mut energy_smooth = traj.bars.first().map(|b| b.energy).unwrap_or(0.2).clamp(0.05, 1.0);

    for (bar_idx, bar) in traj.bars.iter().enumerate() {
        let bar_start = bar_idx * samples_per_bar;
        let voices = bar.chord_voices();
        let bass_hz = midi_to_hz(36.0 + (bar.bass_pc % 12) as f32);
        let step_len = (samples_per_bar / 16).max(1);
        let target_energy = bar.energy.clamp(0.05, 1.0);

        // Bar-level pad & choir triggers (smooth 80ms+ attack, 600ms+ release)
        pool.release_kind(VoiceKind::Pad);
        if (bar.layer_mask & LayerFlag::VelvetPad as u8) != 0 {
            for (vi, &midi) in voices.iter().enumerate() {
                let hz = midi_to_hz(midi as f32);
                let (pl, pr) = if vi % 2 == 0 { (0.13, 0.08) } else { (0.08, 0.13) };
                pool.trigger(VoiceKind::Pad, hz, 1.0, pl, pr, 85.0, 650.0, vi as i32, sr_f);
            }
        }

        pool.release_kind(VoiceKind::Choir);
        if (bar.layer_mask & LayerFlag::FormantChoir as u8) != 0 {
            let choir_hz = midi_to_hz(voices[2] as f32);
            pool.trigger(VoiceKind::Choir, choir_hz, 0.14, 0.45, 0.55, 95.0, 700.0, 0, sr_f);
        }

        let mut last_step = usize::MAX;
        let mut last_motif_idx = usize::MAX;

        for s in 0..samples_per_bar {
            let step = (s / step_len).min(15);
            let motif_idx = step / 2;

            // Step-level triggers (Bass, Drums)
            if step != last_step {
                last_step = step;
                if (bar.layer_mask & LayerFlag::SubtoneBass as u8) != 0
                    && ((bar.rhythm_mask & (1 << step)) != 0 || step == 0)
                {
                    pool.release_kind(VoiceKind::Bass);
                    pool.trigger(VoiceKind::Bass, bass_hz, 0.26, 0.5, 0.5, 10.0, 240.0, step as i32, sr_f);
                }
            }

            // 8th-note motif triggers (Bell, HeroLead/Brass) with -128 Rest & -127 Sustain/Tie
            if motif_idx != last_motif_idx {
                last_motif_idx = motif_idx;
                let motif_note = bar.motif[motif_idx];
                if motif_note == -128 {
                    // Rest: release active melody voices smoothly
                    pool.release_kind(VoiceKind::Bell);
                    pool.release_kind(VoiceKind::Lead);
                } else if motif_note == -127 {
                    // Sustain/Tie: keep currently ringing voice sustaining smoothly!
                    if !pool.has_active_kind(VoiceKind::Bell) && (bar.layer_mask & LayerFlag::SakamotoBell as u8) != 0 {
                        let note_hz = midi_to_hz((60.0 + traj.tonic_pc as f32).clamp(55.0, 79.0));
                        pool.trigger(VoiceKind::Bell, note_hz, 0.22, 0.54, 0.46, 10.0, 420.0, 0, sr_f);
                    }
                } else {
                    if (bar.layer_mask & LayerFlag::SakamotoBell as u8) != 0 {
                        pool.release_kind(VoiceKind::Bell);
                        let note_hz = midi_to_hz((60.0 + traj.tonic_pc as f32 + motif_note as f32).clamp(52.0, 84.0));
                        pool.trigger(VoiceKind::Bell, note_hz, 0.22, 0.54, 0.46, 10.0, 480.0, motif_note as i32, sr_f);
                    }
                    if (bar.layer_mask & LayerFlag::HeroLead as u8) != 0
                        || (bar.layer_mask & LayerFlag::BrassSection as u8) != 0
                    {
                        pool.release_kind(VoiceKind::Lead);
                        // Keep HeroLead / BrassSection in musical human register (MIDI 55..79)
                        let lead_midi = (60.0 + traj.tonic_pc as f32 + motif_note as f32).clamp(55.0, 79.0);
                        let lead_hz = midi_to_hz(lead_midi);
                        pool.trigger(VoiceKind::Lead, lead_hz, 0.18, 0.44, 0.56, 28.0, 320.0, motif_note as i32, sr_f);
                    }
                }
            }

            let (mut l, mut r) = pool.process(sr_f);

            // Dim 4: DrumKit with smooth >= 2.5ms attack ramp
            if (bar.layer_mask & LayerFlag::DrumKit as u8) != 0
                && (bar.rhythm_mask & (1 << step)) != 0
            {
                let drum_t = (s % step_len) as f32 / sr_f;
                let drum_att = (drum_t / 0.0025).min(1.0);
                if step % 4 == 0 {
                    let f_kick = 52.0 + 90.0 * (-drum_t * 36.0).exp();
                    let kick = (2.0 * PI * f_kick * drum_t).sin() * (-drum_t * 12.0).exp() * drum_att;
                    l += kick * 0.28;
                    r += kick * 0.28;
                } else {
                    let tick = ((drum_t * 4200.0).sin() * (drum_t * 6100.0).cos())
                        * (-drum_t * 42.0).exp()
                        * drum_att;
                    l += tick * 0.10;
                    r += tick * 0.12;
                }
            }

            // One-pole slew limiter on bar.energy (zero gain steps at bar boundaries)
            energy_smooth += (target_energy - energy_smooth) * 0.0004;
            l *= energy_smooth;
            r *= energy_smooth;

            // Warm 2-pole SVF lowpass filter tracking energy_smooth (1,200 Hz .. 5,500 Hz)
            let cutoff = 1200.0 + 4300.0 * energy_smooth;
            l = svf_l.process(l, cutoff, 0.75, sr_f);
            r = svf_r.process(r, cutoff, 0.75, sr_f);

            let (cl, cr) = chorus.process(l, r, sr_f);
            let (rl, rr) = reverb.process(cl, cr, 0.24);

            left[bar_start + s] = rl;
            right[bar_start + s] = rr;
        }
    }

    // DC blocker + gentle peak-preserving soft-tanh limiter
    let mut prev_in_l = 0.0_f32;
    let mut prev_out_l = 0.0_f32;
    let mut prev_in_r = 0.0_f32;
    let mut prev_out_r = 0.0_f32;
    let r_dc = 1.0 - (2.0 * PI * 18.0 / sr_f);

    for i in 0..total_samples {
        let xl = left[i];
        let yl = xl - prev_in_l + r_dc * prev_out_l;
        prev_in_l = xl;
        prev_out_l = yl;

        let xr = right[i];
        let yr = xr - prev_in_r + r_dc * prev_out_r;
        prev_in_r = xr;
        prev_out_r = yr;

        left[i] = (yl * 1.15).tanh() * 0.92;
        right[i] = (yr * 1.15).tanh() * 0.92;
    }

    (left, right)
}

/// Write stereo 16-bit PCM WAV file.
pub fn write_wav_stereo_16(
    path: &Path,
    left: &[f32],
    right: &[f32],
    sample_rate: u32,
) -> std::io::Result<()> {
    let n = left.len().min(right.len());
    let data_bytes = (n * 4) as u32;
    let file = File::create(path)?;
    let mut w = BufWriter::new(file);

    w.write_all(b"RIFF")?;
    w.write_all(&(36 + data_bytes).to_le_bytes())?;
    w.write_all(b"WAVE")?;
    w.write_all(b"fmt ")?;
    w.write_all(&16u32.to_le_bytes())?;
    w.write_all(&1u16.to_le_bytes())?; // PCM
    w.write_all(&2u16.to_le_bytes())?; // Stereo
    w.write_all(&sample_rate.to_le_bytes())?;
    w.write_all(&(sample_rate * 4).to_le_bytes())?;
    w.write_all(&4u16.to_le_bytes())?;
    w.write_all(&16u16.to_le_bytes())?;
    w.write_all(b"data")?;
    w.write_all(&data_bytes.to_le_bytes())?;

    for i in 0..n {
        let l = (left[i].clamp(-1.0, 1.0) * 32767.0).round() as i16;
        let r = (right[i].clamp(-1.0, 1.0) * 32767.0).round() as i16;
        w.write_all(&l.to_le_bytes())?;
        w.write_all(&r.to_le_bytes())?;
    }
    w.flush()?;
    Ok(())
}

fn flac_crc8(data: &[u8]) -> u8 {
    let mut crc: u8 = 0;
    for &b in data {
        crc ^= b;
        for _ in 0..8 {
            if (crc & 0x80) != 0 {
                crc = (crc << 1) ^ 0x07;
            } else {
                crc <<= 1;
            }
        }
    }
    crc
}

fn flac_crc16(data: &[u8]) -> u16 {
    let mut crc: u16 = 0;
    for &b in data {
        crc ^= (b as u16) << 8;
        for _ in 0..8 {
            if (crc & 0x8000) != 0 {
                crc = (crc << 1) ^ 0x8005;
            } else {
                crc <<= 1;
            }
        }
    }
    crc
}

fn encode_flac_utf8(v: u64, out: &mut Vec<u8>) {
    if v <= 0x7F {
        out.push(v as u8);
    } else if v <= 0x7FF {
        out.push(0xC0 | ((v >> 6) as u8));
        out.push(0x80 | ((v & 0x3F) as u8));
    } else if v <= 0xFFFF {
        out.push(0xE0 | ((v >> 12) as u8));
        out.push(0x80 | (((v >> 6) & 0x3F) as u8));
        out.push(0x80 | ((v & 0x3F) as u8));
    } else if v <= 0x1F_FFFF {
        out.push(0xF0 | ((v >> 18) as u8));
        out.push(0x80 | (((v >> 12) & 0x3F) as u8));
        out.push(0x80 | (((v >> 6) & 0x3F) as u8));
        out.push(0x80 | ((v & 0x3F) as u8));
    } else if v <= 0x3FF_FFFF {
        out.push(0xF8 | ((v >> 24) as u8));
        out.push(0x80 | (((v >> 18) & 0x3F) as u8));
        out.push(0x80 | (((v >> 12) & 0x3F) as u8));
        out.push(0x80 | (((v >> 6) & 0x3F) as u8));
        out.push(0x80 | ((v & 0x3F) as u8));
    } else {
        out.push(0xFC | ((v >> 30) as u8));
        out.push(0x80 | (((v >> 24) & 0x3F) as u8));
        out.push(0x80 | (((v >> 18) & 0x3F) as u8));
        out.push(0x80 | (((v >> 12) & 0x3F) as u8));
        out.push(0x80 | (((v >> 6) & 0x3F) as u8));
        out.push(0x80 | ((v & 0x3F) as u8));
    }
}

/// Write stereo 16-bit PCM lossless FLAC (RFC 9639) with VorbisComment metadata.
#[allow(clippy::too_many_arguments)]
pub fn write_flac_stereo_16(
    path: &Path,
    samples_lr: &[f32],
    sample_rate: u32,
    title: &str,
    artist: &str,
    album: &str,
    track_num: u32,
    comment: &str,
) -> std::io::Result<()> {
    const BLOCK_SIZE: usize = 4096;
    let total_samples = samples_lr.len() / 2;

    let file = File::create(path)?;
    let mut w = BufWriter::new(file);

    // 1. Magic
    w.write_all(b"fLaC")?;

    // 2. STREAMINFO (type 0, not last, 34 bytes)
    w.write_all(&[0x00, 0x00, 0x00, 34])?;
    w.write_all(&(BLOCK_SIZE as u16).to_be_bytes())?; // min block size
    w.write_all(&(BLOCK_SIZE as u16).to_be_bytes())?; // max block size
    w.write_all(&[0u8; 3])?; // min frame size (unknown)
    w.write_all(&[0u8; 3])?; // max frame size (unknown)
    let packed: u64 = ((sample_rate as u64 & 0xF_FFFF) << 44)
        | ((1u64 & 0x7) << 41)
        | ((15u64 & 0x1F) << 36)
        | (total_samples as u64 & 0xF_FFFF_FFFF);
    w.write_all(&packed.to_be_bytes())?;
    w.write_all(&[0u8; 16])?; // unset MD5 (RFC 9639 permitted)

    // 3. VORBIS_COMMENT (type 4 | 0x80 = 0x84, last metadata block)
    let vendor = b"Canon_LET_FLAC_0.5.1";
    let tags = [
        format!("TITLE={}", title),
        format!("ARTIST={}", artist),
        format!("ALBUM={}", album),
        format!("TRACKNUMBER={}", track_num),
        format!("COMMENT={}", comment),
    ];
    let mut vc_payload = Vec::new();
    vc_payload.extend_from_slice(&(vendor.len() as u32).to_le_bytes());
    vc_payload.extend_from_slice(vendor);
    vc_payload.extend_from_slice(&(tags.len() as u32).to_le_bytes());
    for tag in &tags {
        let b = tag.as_bytes();
        vc_payload.extend_from_slice(&(b.len() as u32).to_le_bytes());
        vc_payload.extend_from_slice(b);
    }
    let vc_len = vc_payload.len() as u32;
    w.write_all(&[
        0x84,
        ((vc_len >> 16) & 0xFF) as u8,
        ((vc_len >> 8) & 0xFF) as u8,
        (vc_len & 0xFF) as u8,
    ])?;
    w.write_all(&vc_payload)?;

    // 4. Audio Frames
    let sr_code: u8 = match sample_rate {
        44100 => 0b1001,
        48000 => 0b1010,
        _ => 0b0000,
    };
    let mut frame_buf = Vec::with_capacity(BLOCK_SIZE * 4 + 32);
    let mut frame_idx: u64 = 0;
    let mut offset = 0;

    while offset < total_samples {
        let bs = (total_samples - offset).min(BLOCK_SIZE);
        frame_buf.clear();

        // Frame header
        frame_buf.push(0xFF);
        frame_buf.push(0xF8);
        let bs_code: u8 = if bs == BLOCK_SIZE { 0b1100 } else { 0b0111 };
        frame_buf.push((bs_code << 4) | sr_code);
        frame_buf.push(0x18); // 2ch independent (1 << 4) | 16-bit (4 << 1) | 0
        encode_flac_utf8(frame_idx, &mut frame_buf);
        if bs_code == 0b0111 {
            frame_buf.extend_from_slice(&((bs - 1) as u16).to_be_bytes());
        }
        let crc8 = flac_crc8(&frame_buf);
        frame_buf.push(crc8);

        // Left subframe (RAW_PCM = 0x02)
        frame_buf.push(0x02);
        for i in 0..bs {
            let l = (samples_lr[(offset + i) * 2].clamp(-1.0, 1.0) * 32767.0).round() as i16;
            frame_buf.extend_from_slice(&l.to_be_bytes());
        }

        // Right subframe (RAW_PCM = 0x02)
        frame_buf.push(0x02);
        for i in 0..bs {
            let r = (samples_lr[(offset + i) * 2 + 1].clamp(-1.0, 1.0) * 32767.0).round() as i16;
            frame_buf.extend_from_slice(&r.to_be_bytes());
        }

        let crc16 = flac_crc16(&frame_buf);
        frame_buf.extend_from_slice(&crc16.to_be_bytes());

        w.write_all(&frame_buf)?;
        offset += bs;
        frame_idx += 1;
    }

    w.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pun_strength_pivot_beats_stagnant_and_chaotic() {
        let pivot_a = BarState4D {
            rhythm_mask: 0b1010_1010_1100_1010,
            energy: 0.55,
            motif: [0, 2, 7, 9, 7, 4, 2, -128],
            root_pc: 2,
            quality: ChordQuality::Major7,
            bass_pc: 2,
            layer_mask: LayerFlag::SakamotoBell as u8 | LayerFlag::VelvetPad as u8,
            counter_polarity: 0,
        };
        let pivot_b = BarState4D {
            rhythm_mask: 0b1010_1010_1100_1010,
            energy: 0.72,
            motif: [0, 2, 7, 9, 7, 4, 2, -128], // invariant quotient motif
            root_pc: 11,                         // Neo-Riemannian R relative shift
            quality: ChordQuality::Minor7,
            bass_pc: 11,
            layer_mask: LayerFlag::SakamotoBell as u8
                | LayerFlag::VelvetPad as u8
                | LayerFlag::FormantChoir as u8,
            counter_polarity: 1,
        };
        let stagnant = pivot_a;
        let chaotic = BarState4D {
            rhythm_mask: 0b0101_0101_0011_0101,
            energy: 0.90,
            motif: [19, -11, 22, -9, 17, -12, 24, -7],
            root_pc: 8,
            quality: ChordQuality::HalfDim7,
            bass_pc: 3,
            layer_mask: LayerFlag::DrumKit as u8,
            counter_polarity: -1,
        };

        let p_pivot = pun_step(&pivot_a, &pivot_b);
        let p_stagnant = pun_step(&pivot_a, &stagnant);
        let p_chaotic = pun_step(&pivot_a, &chaotic);

        assert!(
            p_pivot >= 5.0 * p_stagnant,
            "pivot ({p_pivot}) must be >= 5x stagnant ({p_stagnant})"
        );
        assert!(
            p_pivot >= 3.0 * p_chaotic,
            "pivot ({p_pivot}) must be >= 3x chaotic ({p_chaotic})"
        );
    }

    #[test]
    fn test_render_trajectory_stereo_quality_and_rms_lift() {
        let res = search_archetype(Archetype::AshToGloryCathedral, 5760, 42);
        assert!(
            res.gen12_best_fit > res.gen0_best_fit,
            "Gen 12 ({:.4}) must strictly beat Gen 0 ({:.4})",
            res.gen12_best_fit,
            res.gen0_best_fit
        );
        assert!(
            res.best_metrics.su2_wobble >= 0.03,
            "SU(2) wobble ({:.4}) must be >= 0.03",
            res.best_metrics.su2_wobble
        );

        let (left, right) = render_trajectory_stereo(&res.best, SAMPLE_RATE);

        assert!(!left.is_empty());
        assert_eq!(left.len(), right.len());

        let mut peak = 0.0_f32;
        let mut stereo_diff = 0.0_f32;
        let mut max_delta_pcm = 0_i32;
        let mut prev_l_pcm = 0_i32;
        let mut prev_r_pcm = 0_i32;

        for i in 0..left.len() {
            assert!(left[i].is_finite() && right[i].is_finite(), "NaN/Inf in audio");
            peak = peak.max(left[i].abs()).max(right[i].abs());
            stereo_diff += (left[i] - right[i]).abs();

            let l_pcm = (left[i].clamp(-1.0, 1.0) * 32767.0).round() as i32;
            let r_pcm = (right[i].clamp(-1.0, 1.0) * 32767.0).round() as i32;
            if i > 0 {
                max_delta_pcm = max_delta_pcm
                    .max((l_pcm - prev_l_pcm).abs())
                    .max((r_pcm - prev_r_pcm).abs());
            }
            prev_l_pcm = l_pcm;
            prev_r_pcm = r_pcm;
        }
        assert!(
            max_delta_pcm <= 3800,
            "Click detected: max |x[n] - x[n-1]| = {max_delta_pcm} > 3800"
        );
        assert!(
            (0.20..=0.98).contains(&peak),
            "peak {peak} out of expected range"
        );
        assert!(stereo_diff > 1.0, "expected non-zero L/R stereo difference");

        // Intro (first 2 bars) vs Climax (bars 18..22) RMS lift
        let spb = left.len() / res.best.bars.len();
        let intro_rms = (left[..2 * spb].iter().map(|x| x * x).sum::<f32>() / (2 * spb) as f32).sqrt();
        let climax_rms = (left[18 * spb..22 * spb].iter().map(|x| x * x).sum::<f32>()
            / (4 * spb) as f32)
            .sqrt();
        let lift_db = 20.0 * (climax_rms.max(1e-6) / intro_rms.max(1e-6)).log10();
        assert!(
            lift_db >= 12.0,
            "Intro->Climax RMS lift {lift_db:.2} dB < 12.0 dB"
        );
    }

    #[test]
    fn test_write_flac_stereo_16() {
        let mut samples_lr = Vec::with_capacity(5000 * 2);
        for i in 0..5000 {
            let t = i as f32 / 44100.0;
            samples_lr.push((2.0 * std::f32::consts::PI * 440.0 * t).sin() * 0.5);
            samples_lr.push((2.0 * std::f32::consts::PI * 880.0 * t).sin() * 0.5);
        }
        let tmp = std::env::temp_dir().join("canon_let_test_flac.flac");
        write_flac_stereo_16(
            &tmp,
            &samples_lr,
            44100,
            "Test Title",
            "Test Artist",
            "Test Album",
            1,
            "Test Comment",
        )
        .expect("write_flac_stereo_16 failed");
        let bytes = std::fs::read(&tmp).expect("read tmp flac");
        assert_eq!(&bytes[0..4], b"fLaC");
        assert_eq!(bytes[4] & 0x7F, 0); // STREAMINFO
        assert_eq!(bytes[42] & 0x7F, 4); // VORBIS_COMMENT
        assert_eq!(bytes[42] & 0x80, 0x80); // last metadata block
        let _ = std::fs::remove_file(&tmp);
    }
}
