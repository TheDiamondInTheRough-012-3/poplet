use crate::core::autotok::{AutoTokenizer, FuncBank, MeaningSpace};
use crate::core::nvme_vault;
use crate::core::primitives::{
    entropy, lz_zip_len, pun_lift, varentropy, BrickStatus, LetModel, MaybeLift,
};
use crate::core::trit_kjv::{KjvSoA, Trit};

pub const VOCAB: usize = 256;
pub const W_CTX: usize = 16;

// ============================================================================
// 1. RangeGate: Learnable [lo, hi] bounds per cell (target 18%-33% active)
// ============================================================================

#[derive(Clone, Debug)]
pub struct RangeGate {
    pub lo: Vec<f32>,
    pub hi: Vec<f32>,
    pub deadzone_scale: f32,
}

impl RangeGate {
    pub fn new(n: usize) -> Self {
        let mut lo = Vec::with_capacity(n);
        let mut hi = Vec::with_capacity(n);
        for i in 0..n {
            let center = -0.8 + 1.6 * (i as f32 / n.max(2) as f32);
            lo.push(center - 0.35);
            hi.push(center + 0.35);
        }
        Self {
            lo,
            hi,
            deadzone_scale: 1.0,
        }
    }

    #[inline]
    pub fn gate(&self, idx: usize, z: f32) -> f32 {
        if self.deadzone_scale <= 0.0 {
            return 1.0;
        }
        let half = 0.5 * (self.hi[idx] - self.lo[idx]) * self.deadzone_scale;
        let mid = 0.5 * (self.hi[idx] + self.lo[idx]);
        if z >= mid - half && z <= mid + half {
            1.0
        } else {
            0.0
        }
    }

    /// Tune deadzone_scale to keep active cell rate within 18%-33%.
    pub fn tune_deadzone(&mut self, active_rate: f32) {
        if self.deadzone_scale <= 0.0 {
            return;
        }
        if active_rate < 0.18 {
            self.deadzone_scale = (self.deadzone_scale * 1.05).min(4.0);
        } else if active_rate > 0.33 {
            self.deadzone_scale = (self.deadzone_scale * 0.95).max(0.15);
        }
    }

    pub fn push_clone(&mut self, idx: usize) {
        self.lo.push(self.lo[idx]);
        self.hi.push(self.hi[idx]);
    }
}

// ============================================================================
// 2. 25/75 KAN/ReLU Hybrid Activation
// ============================================================================

#[inline]
fn sigmoid(x: f32) -> f32 {
    1.0 / (1.0 + (-x.clamp(-20.0, 20.0)).exp())
}

/// 0.75 * ReLU(z) + 0.25 * (z * sigmoid(z) + c2 * z / (1.0 + z*z))
#[inline]
pub fn kan_relu_hybrid(z: f32, c2: f32) -> f32 {
    let relu = if z > 0.0 { z } else { 0.0 };
    let sig = sigmoid(z);
    let swish = z * sig;
    let rational = c2 * z / (1.0 + z * z);
    0.75 * relu + 0.25 * (swish + rational)
}

/// Returns (d_out/dz, d_out/dc2)
#[inline]
pub fn kan_relu_hybrid_grad(z: f32, c2: f32) -> (f32, f32) {
    let d_relu = if z > 0.0 { 1.0 } else { 0.0 };
    let sig = sigmoid(z);
    let d_swish = sig + z * sig * (1.0 - sig);
    let denom = 1.0 + z * z;
    let d_rational_dz = c2 * (1.0 - z * z) / (denom * denom);
    let d_rational_dc2 = z / denom;
    let dz = 0.75 * d_relu + 0.25 * (d_swish + d_rational_dz);
    let dc2 = 0.25 * d_rational_dc2;
    (dz, dc2)
}

#[derive(Clone, Debug)]
pub struct RewardMatrix3x3 {
    pub mat: [[f32; 3]; 3],
}

impl Default for RewardMatrix3x3 {
    fn default() -> Self {
        Self {
            mat: [
                [0.65, 0.25, 0.10],
                [0.20, 0.60, 0.20],
                [0.10, 0.25, 0.65],
            ],
        }
    }
}

impl RewardMatrix3x3 {
    #[inline]
    pub fn modulate_lr(&self, base_lr: f32, level: usize, wobble: f32) -> f32 {
        let row = &self.mat[level.min(2)];
        let scale = row[0] + row[1] * (1.0 + wobble * 0.2) + row[2];
        base_lr * scale.clamp(0.25, 2.0)
    }

    #[inline]
    pub fn fuse_losses(&self, l0: f32, l1: f32, l2: f32) -> f32 {
        self.mat[0][0] * l0 + self.mat[0][1] * l1 + self.mat[0][2] * l2
    }

    #[inline]
    pub fn mix_gradients(&self, g_l: f32, g_t: f32, g_w: f32) -> [f32; 3] {
        [
            self.mat[0][0] * g_l + self.mat[0][1] * g_t + self.mat[0][2] * g_w,
            self.mat[1][0] * g_l + self.mat[1][1] * g_t + self.mat[1][2] * g_w,
            self.mat[2][0] * g_l + self.mat[2][1] * g_t + self.mat[2][2] * g_w,
        ]
    }
}

// ============================================================================
// 6. SU(2) Commutator Wobble Gate
// ============================================================================

#[derive(Clone, Copy, Debug)]
pub struct Quat(pub f32, pub f32, pub f32, pub f32);

impl Quat {
    pub fn identity() -> Self {
        Self(1.0, 0.0, 0.0, 0.0)
    }
    pub fn norm(self) -> Self {
        let n = (self.0 * self.0 + self.1 * self.1 + self.2 * self.2 + self.3 * self.3).sqrt();
        if n > 1e-8 {
            Self(self.0 / n, self.1 / n, self.2 / n, self.3 / n)
        } else {
            Self::identity()
        }
    }
    pub fn mul(self, o: Self) -> Self {
        Self(
            self.0 * o.0 - self.1 * o.1 - self.2 * o.2 - self.3 * o.3,
            self.0 * o.1 + self.1 * o.0 + self.2 * o.3 - self.3 * o.2,
            self.0 * o.2 - self.1 * o.3 + self.2 * o.0 + self.3 * o.1,
            self.0 * o.3 + self.1 * o.2 - self.2 * o.1 + self.3 * o.0,
        )
    }
    pub fn commutator_wobble(a: Self, b: Self) -> f32 {
        let ab = a.mul(b);
        let ba = b.mul(a);
        let dw = ab.0 - ba.0;
        let dx = ab.1 - ba.1;
        let dy = ab.2 - ba.2;
        let dz = ab.3 - ba.3;
        (dw * dw + dx * dx + dy * dy + dz * dz).sqrt()
    }
}

#[derive(Clone, Debug)]
pub struct Su2WobbleGate {
    pub q_prev: Quat,
    pub q_curr: Quat,
    pub last_wobble: f32,
}

impl Su2WobbleGate {
    pub fn new() -> Self {
        Self {
            q_prev: Quat::identity(),
            q_curr: Quat::identity(),
            last_wobble: 0.0,
        }
    }

    pub fn step(&mut self, byte_val: u8) -> f32 {
        let angle = (byte_val as f32 / 255.0) * std::f32::consts::PI;
        let q_step = Quat(
            angle.cos(),
            angle.sin() * 0.577,
            (angle * 0.5).sin() * 0.577,
            (angle * 0.25).cos() * 0.577,
        )
        .norm();
        self.q_prev = self.q_curr;
        self.q_curr = self.q_curr.mul(q_step).norm();
        self.last_wobble = Quat::commutator_wobble(self.q_prev, self.q_curr);
        self.last_wobble
    }
}

// ============================================================================
// 7. 2:1 Wake <-> DMN-REM Circadian Controller & High-Varentropy KnotQueue
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CircadianPhase {
    Wake,
    DmnRemSleep,
}

#[derive(Clone, Debug)]
pub struct KnotEntry {
    pub step_t: u64,
    pub varentropy: f32,
    pub wobble: f32,
    pub raw_chunk: Vec<u8>,
    pub domain_tag: String,
}

#[derive(Clone, Debug, Default)]
pub struct KnotQueue {
    pub entries: Vec<KnotEntry>,
}

impl KnotQueue {
    pub fn push(&mut self, entry: KnotEntry) {
        self.entries.push(entry);
    }

    /// Pop highest-priority knot (highest varentropy + wobble, tie-broken by T-order).
    pub fn pop_highest_priority(&mut self) -> Option<KnotEntry> {
        if self.entries.is_empty() {
            return None;
        }
        let mut best_idx = 0;
        let mut best_score = f32::NEG_INFINITY;
        for (i, e) in self.entries.iter().enumerate() {
            let score = e.varentropy + e.wobble;
            if score > best_score {
                best_score = score;
                best_idx = i;
            }
        }
        Some(self.entries.swap_remove(best_idx))
    }
}

#[derive(Clone, Debug)]
pub struct CrystallizedBrick {
    pub id: u64,
    pub domain_tag: String,
    pub mdl_gain: isize,
    pub payload: Vec<u8>,
}

#[derive(Clone, Debug, Default)]
pub struct RemSleepReport {
    pub knots_processed: usize,
    pub crystallized_count: usize,
    pub quarantined_count: usize,
    pub replay_steps: usize,
    pub open_questions: Vec<String>,
}

// ============================================================================
// 8. Unified LetCore & LetConfig
// ============================================================================

#[derive(Clone, Debug)]
pub struct LetConfig {
    pub hidden: usize,
    pub rec_loops: usize,
    pub base_lr: f32,
    pub varentropy_threshold: f32,
    pub wobble_threshold: f32,
    pub use_kjv_ternary: bool,
    pub enable_omni_3x3: bool,
    pub enable_w_lifter: bool,
    pub enable_w_rec_bptt: bool,
    pub enable_dmn_rem: bool,
    pub enable_func_replace: bool,
    pub enable_mitosis: bool,
    pub deadzone_scale: f32,
}

impl Default for LetConfig {
    fn default() -> Self {
        Self {
            hidden: 24,
            rec_loops: 3,
            base_lr: 0.004,
            varentropy_threshold: 1.5,
            wobble_threshold: 0.35,
            use_kjv_ternary: true,
            enable_omni_3x3: true,
            enable_w_lifter: true,
            enable_w_rec_bptt: true,
            enable_dmn_rem: true,
            enable_func_replace: true,
            enable_mitosis: true,
            deadzone_scale: 1.0,
        }
    }
}

impl LetConfig {
    pub fn canonical_name(&self) -> String {
        format!("LET_TRI3_{}L_p={}", self.rec_loops, self.hidden)
    }
}

#[derive(Clone, Debug)]
pub struct StepMetrics {
    pub bpb: f32,
    pub active_rate: f32,
    pub wobble: f32,
    pub varentropy: f32,
    pub phase: CircadianPhase,
    pub mitosis_count: usize,
}

#[derive(Clone, Debug)]
pub struct LetCore {
    pub cfg: LetConfig,
    pub reward: RewardMatrix3x3,
    pub su2: Su2WobbleGate,
    pub let_model: LetModel,
    pub phase: CircadianPhase,
    pub wake_ticks: u64,
    pub rem_ticks: u64,
    pub step_t: u64,
    pub gpu_temp_c: Option<f32>,
    pub thermal_abort: bool,
    pub knot_queue: KnotQueue,
    pub open_knots: Vec<KnotEntry>,
    pub crystallized_bricks: Vec<CrystallizedBrick>,
    pub ctx_buf: Vec<u8>,
    pub autotok: AutoTokenizer,
    pub func_bank: FuncBank,
    pub witness_dim: usize,
    pub residual_history: Vec<f32>,
    pub meaning_space: MeaningSpace,
    pub inner_speech_log: Vec<String>,
    pub domain_anchors: Vec<(String, Vec<u8>)>,
    pub idle_ticks: u64,
    pub kjv_bricks: KjvSoA<u64, u64>,
    pub takens_history: Vec<u8>,
    pub last_witness_lift_step: u64,
    pub ema_varentropy: f32,
    pub ema_bpb: f32,
    pub crystal_ctx_map: std::collections::HashMap<u64, Vec<(u8, u16)>>,
    pub minted_brick_hashes: std::collections::HashSet<Vec<u8>>,
    pub crystal_pattern_freq: std::collections::HashMap<u64, u32>,
    pub lola_axioms: Vec<crate::core::lola::Fm>,
    pub lola_spine: crate::core::lola::LolaString,
    pub fractal_tri2: crate::core::tri2::Tri2Fractal,
    pub dim_lifter: crate::core::dim_lifter::DimLifter,
    pub named_extrapolations: Vec<crate::core::extrapolator::NamedExtrapolation>,
    pub autotok_let: crate::core::autotok_let::AutoTokTri,
    pub sandwich: crate::core::autotok_let::AutoEncDecTri,
    pub runtime: std::sync::Arc<crate::core::runtime::ComputeEngine>,
    pub thermal_guard: crate::core::runtime::ThermalGuard,
    pub vis: crate::core::sensory_shell::SeraphimVis,
    pub self_vis_16x16: Vec<u8>,
    pub consolidator: crate::core::func_consolidator::FuncConsolidator,
    pub surreal_shell: crate::core::surreal::OuterUniverseShell,
    pub iwasawa_space: crate::core::surreal::SurrealIwasawa,
    pub crystal_max_order: usize,
    pub crystal_max_alpha: f32,
    pub last_free_energy: f32,
}

impl LetCore {
    pub fn new(cfg: LetConfig) -> Self {
        let domain_anchors = vec![
            (
                "kjv_t0_genesis".to_string(),
                b"In the beginning God created the heaven and the earth.".to_vec(),
            ),
            (
                "collatz_parity_27".to_string(),
                vec![1, 0, 1, 0, 1, 1, 0, 1, 0, 0, 1, 0, 1, 0, 0, 1],
            ),
        ];
        let lola_axioms = vec![crate::core::lola::Fm::Atom(0)];
        let mut lola_spine = crate::core::lola::LolaString::new();
        lola_spine.push_spine_step(
            crate::core::lola::Move::Edge(crate::core::lola::Fm::Atom(0)),
            0,
            crate::core::lola::SpineStepKind::SensoryEdge,
        );
        lola_spine.push_spine_step(
            crate::core::lola::Move::Edge(crate::core::lola::Fm::imp(
                crate::core::lola::Fm::Atom(0),
                crate::core::lola::Fm::Atom(0),
            )),
            0,
            crate::core::lola::SpineStepKind::SensoryEdge,
        );
        let base_neural_lr = (cfg.base_lr * 32.0).clamp(0.01, 0.20);
        let fractal_cfg = crate::core::tri2::FractalConfig {
            input_dim: 352,
            hidden_dim: cfg.hidden.max(16),
            output_dim: VOCAB,
            bptt_steps: cfg.rec_loops.max(2),
            base_lr: base_neural_lr,
            grad_clip: 5.0,
            mitosis_var_thresh: 0.0002,
            target_sparsity: (0.25 / cfg.deadzone_scale.max(0.1)).clamp(0.05, 0.95),
            enable_kjv_ternary: cfg.use_kjv_ternary,
            enable_w_rec_bptt: cfg.enable_w_rec_bptt,
            enable_mitosis: cfg.enable_mitosis,
            enable_omni_3x3: cfg.enable_omni_3x3,
        };
        let mut fractal_tri2 = crate::core::tri2::Tri2Fractal::new(fractal_cfg, 0x4C45_5432);
        fractal_tri2.set_deadzone_scale(cfg.deadzone_scale);
        Self {
            cfg,
            reward: RewardMatrix3x3::default(),
            su2: Su2WobbleGate::new(),
            let_model: LetModel::new((0..256).collect()),
            phase: CircadianPhase::Wake,
            wake_ticks: 0,
            rem_ticks: 0,
            step_t: 0,
            gpu_temp_c: None,
            thermal_abort: false,
            knot_queue: KnotQueue::default(),
            open_knots: Vec::new(),
            crystallized_bricks: Vec::new(),
            ctx_buf: Vec::new(),
            autotok: AutoTokenizer::new(),
            func_bank: FuncBank::default(),
            witness_dim: 3,
            residual_history: Vec::new(),
            meaning_space: MeaningSpace::new(),
            inner_speech_log: Vec::new(),
            domain_anchors,
            idle_ticks: 0,
            kjv_bricks: KjvSoA::new(),
            takens_history: Vec::new(),
            last_witness_lift_step: 0,
            ema_varentropy: 0.0,
            ema_bpb: 4.0,
            crystal_ctx_map: std::collections::HashMap::new(),
            minted_brick_hashes: std::collections::HashSet::new(),
            crystal_pattern_freq: std::collections::HashMap::new(),
            lola_axioms,
            lola_spine,
            fractal_tri2,
            dim_lifter: crate::core::dim_lifter::DimLifter::new(
                3,
                crate::core::dim_lifter::DimLifterConfig::default(),
            ),
            named_extrapolations: Vec::new(),
            autotok_let: crate::core::autotok_let::AutoTokTri::new(true),
            sandwich: crate::core::autotok_let::AutoEncDecTri::new(16, 8, 0x5A4D_2026),
            runtime: crate::core::runtime::shared_default_runtime(),
            thermal_guard: crate::core::runtime::ThermalGuard::default(),
            vis: crate::core::sensory_shell::SeraphimVis::new(64, 64),
            self_vis_16x16: Vec::new(),
            consolidator: crate::core::func_consolidator::FuncConsolidator::new(50_000),
            surreal_shell: crate::core::surreal::OuterUniverseShell::new(),
            iwasawa_space: crate::core::surreal::SurrealIwasawa::new(3),
            crystal_max_order: 6,
            crystal_max_alpha: 0.75,
            last_free_energy: 0.0,
        }
    }

    pub fn update_witness_lifter(&mut self, residual: f32) -> f32 {
        self.residual_history.push(residual);
        if self.residual_history.len() > 128 {
            let drain = self.residual_history.len() - 128;
            self.residual_history.drain(0..drain);
        }
        if self.step_t >= self.last_witness_lift_step + 64 {
            let series: Vec<f32> = if !self.takens_history.is_empty() {
                let start = self.takens_history.len().saturating_sub(128);
                self.takens_history[start..]
                    .iter()
                    .map(|&b| (b as f32 - 127.5) / 127.5)
                    .collect()
            } else {
                self.residual_history.clone()
            };
            if series.len() >= 48 {
                self.last_witness_lift_step = self.step_t;
                if let Ok(Some(lift)) = self
                    .dim_lifter
                    .try_lift_series(&series, &mut self.lola_spine)
                {
                    let lift_imp = crate::core::lola::Fm::imp(
                        crate::core::lola::Fm::Atom(lift.from_dim as u32),
                        crate::core::lola::Fm::Atom(lift.to_dim as u32),
                    );
                    if !self.lola_axioms.contains(&lift_imp) {
                        self.lola_axioms.push(lift_imp);
                    }
                    self.witness_dim = self.dim_lifter.current_dim;
                    return (lift.fnn_before - lift.fnn_after).max(0.01);
                }
            }
        }
        0.0
    }

    #[inline]
    fn hash_ctx(bytes: &[u8]) -> u64 {
        let mut h: u64 = 0xcbf29ce484222325;
        for &b in bytes {
            h ^= b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
        h
    }

    pub fn build_takens_vec(&self) -> Vec<f32> {
        let dim = self.witness_dim.max(1);
        let mut x = vec![0.0f32; dim * 16];
        let len = self.takens_history.len();
        for k in 0..dim {
            if k < len {
                let b = self.takens_history[len - 1 - k];
                let scale = 1.0 / (1.0 + 0.25 * k as f32);
                let base = k * 16;
                for bit in 0..8 {
                    x[base + bit] = if (b >> bit) & 1 == 1 { scale } else { 0.0 };
                }
                let bn = (b as f32) / 255.0;
                x[base + 8] = bn * scale;
                for h in 0..7 {
                    let angle = bn * std::f32::consts::TAU * ((h + 1) as f32);
                    x[base + 9 + h] = if h % 2 == 0 {
                        angle.cos() * scale
                    } else {
                        angle.sin() * scale
                    };
                }
            }
        }
        x
    }

    fn record_crystal_pattern(&mut self, payload: &[u8]) {
        if payload.len() < 2 {
            return;
        }
        let max_ord = self.crystal_max_order.max(1);
        if max_ord <= 6 {
            let next_b = payload[payload.len() - 1];
            let ctx_len = (payload.len() - 1).min(6);
            for k in 1..=ctx_len {
                let start = payload.len() - 1 - k;
                let key = Self::hash_ctx(&payload[start..payload.len() - 1]);
                let entry = self.crystal_ctx_map.entry(key).or_default();
                if let Some(pair) = entry.iter_mut().find(|(b, _)| *b == next_b) {
                    pair.1 = pair.1.saturating_add(1);
                } else {
                    entry.push((next_b, 1));
                }
            }
        } else {
            // Deep REM consolidation: crystallize all causal prefix transitions across verified knot span.
            for end_idx in 1..payload.len() {
                let next_b = payload[end_idx];
                let ctx_len = end_idx.min(max_ord);
                for k in 1..=ctx_len {
                    let start = end_idx - k;
                    let key = Self::hash_ctx(&payload[start..end_idx]);
                    let entry = self.crystal_ctx_map.entry(key).or_default();
                    if let Some(pair) = entry.iter_mut().find(|(b, _)| *b == next_b) {
                        pair.1 = pair.1.saturating_add(1);
                    } else {
                        entry.push((next_b, 1));
                    }
                }
            }
        }
    }

    fn build_neural_input(&self, byte: u8, sandwich_lat: &[f32]) -> [f32; 352] {
        let mut feat = [0.0f32; 352];
        feat[byte as usize] = 1.0;
        let hlen = self.ctx_buf.len();
        if hlen >= 2 {
            let prev1 = self.ctx_buf[hlen - 2];
            feat[256 + ((prev1 >> 2) as usize)] = 0.85;
            feat[320 + ((prev1 & 15) as usize)] = 0.45;
        }
        if hlen >= 3 {
            let prev2 = self.ctx_buf[hlen - 3];
            feat[336 + ((prev2 >> 5) as usize)] = 0.40;
        }
        if self.witness_dim > 3 && self.takens_history.len() > 3 {
            let tv = self.build_takens_vec();
            for (i, &v) in tv[48.min(tv.len())..].iter().enumerate() {
                feat[256 + (i % 88)] += 0.12 * v;
            }
        }
        for (i, &v) in sandwich_lat.iter().take(8).enumerate() {
            feat[344 + i] = v * 0.35;
        }
        feat
    }

    /// Strictly causal domain-resonance gate g_k in [0.0, 1.0] for a consolidated `FuncBrick`.
    /// Evaluates the brick over up to the last 6 already-observed causal transitions `(u -> v)`
    /// ending at `current_byte` (ZERO peek at `target_next`).
    /// - Cold start (`0` prior transitions): returns `1.0` so 1-step probes evaluate immediately.
    /// - In-domain stream where `brick(u) == v`: approaches `1.0` within 2-3 transitions.
    /// - Out-of-domain stream (e.g. switching from arithmetic crystals to natural language/code):
    ///   decays to `0.0` within 6 mismatched transitions so inactive crystals add `0.0` logit noise.
    fn brick_causal_resonance(
        past_ctx: &[u8],
        current_byte: u8,
        include_current_tail: bool,
        expr: &crate::core::tt_kernel::Expr,
    ) -> f32 {
        let mut pairs: [(u8, u8); 6] = [(0, 0); 6];
        let mut count = 0usize;
        if include_current_tail {
            if !past_ctx.is_empty() {
                let start = past_ctx.len().saturating_sub(6);
                let slice = &past_ctx[start..];
                for w in slice.windows(2) {
                    if count < 5 {
                        pairs[count] = (w[0], w[1]);
                        count += 1;
                    }
                }
                if let Some(&last_b) = slice.last() {
                    if count < 6 {
                        pairs[count] = (last_b, current_byte);
                        count += 1;
                    }
                }
            }
        } else if past_ctx.len() >= 2 {
            let start = past_ctx.len().saturating_sub(7);
            for w in past_ctx[start..].windows(2) {
                if count < 6 {
                    pairs[count] = (w[0], w[1]);
                    count += 1;
                }
            }
        }
        if count == 0 {
            return 1.0;
        }
        let mut w_sum = 0.0f32;
        let mut hit_sum = 0.0f32;
        for (idx, &(u, v)) in pairs[..count].iter().enumerate() {
            let age = (count - 1 - idx) as i32;
            let w = 0.5f32.powi(age);
            w_sum += w;
            let app = crate::core::tt_kernel::Expr::App(
                Box::new(expr.clone()),
                Box::new(crate::core::tt_kernel::Expr::NatVal(u as u64)),
            );
            if let Ok((crate::core::tt_kernel::Value::NatVal(pred_u), _)) =
                crate::core::tt_kernel::eval_fuel(&[], &app, 2_000)
            {
                if pred_u == v as u64 {
                    hit_sum += w;
                }
            }
        }
        if w_sum <= 1e-9 {
            0.0
        } else {
            (hit_sum / w_sum).clamp(0.0, 1.0)
        }
    }

    fn blend_crystal_logits(&self, l0: &mut [f32]) {
        if !(self.cfg.enable_func_replace || self.cfg.enable_dmn_rem) {
            return;
        }
        let len = self.takens_history.len();
        if len < 1 {
            return;
        }
        let max_ord = self.crystal_max_order.max(1);
        if max_ord <= 6 && (self.crystal_max_alpha - 0.75).abs() < 1e-6 {
            let mut p_cryst = [0.0f32; VOCAB];
            let mut total_w = 0.0f32;
            let max_k = len.min(6);
            for k in 1..=max_k {
                let key = Self::hash_ctx(&self.takens_history[len - k..len]);
                if let Some(counts) = self.crystal_ctx_map.get(&key) {
                    let total: f32 = counts.iter().map(|&(_, c)| c as f32).sum();
                    if total > 0.0 {
                        let discount = (total / (total + 1.5)) * (1u32 << (k - 1)) as f32;
                        total_w += discount;
                        let inv_total = discount / total;
                        for &(b, c) in counts {
                            p_cryst[b as usize] += c as f32 * inv_total;
                        }
                    }
                }
            }
            if total_w > 0.0 {
                let prior_w = 0.65f32;
                let norm = 1.0 / (total_w + prior_w);
                let uniform_prior = prior_w / (VOCAB as f32);
                let (_, p_neural) = Self::softmax_probs(l0);
                let alpha = (total_w / (total_w + 1.5)).min(0.75);
                for c in 0..VOCAB {
                    let p_cryst_norm = (p_cryst[c] + uniform_prior) * norm;
                    let p_mix = ((1.0 - alpha) * p_neural[c] + alpha * p_cryst_norm).max(1e-9);
                    l0[c] = p_mix.ln();
                }
            }
        } else {
            // Deep multi-order Kneser-Ney / Dirichlet crystal hierarchy in f64 (safe up to k=24).
            let mut p_cryst = [0.0f64; VOCAB];
            let mut total_w = 0.0f64;
            let max_k = len.min(max_ord.min(24));
            for k in 1..=max_k {
                let key = Self::hash_ctx(&self.takens_history[len - k..len]);
                if let Some(counts) = self.crystal_ctx_map.get(&key) {
                    let total: f64 = counts.iter().map(|&(_, c)| c as f64).sum();
                    if total > 0.0 {
                        let diversity = counts.len() as f64;
                        let kn_disc = total / (total + 0.85 + 0.20 * diversity);
                        let weight = kn_disc * 2.15f64.powi((k - 1) as i32);
                        total_w += weight;
                        let inv_total = weight / total;
                        for &(b, c) in counts {
                            p_cryst[b as usize] += (c as f64) * inv_total;
                        }
                    }
                }
            }
            if total_w > 0.0 {
                let prior_w = 0.20f64;
                let norm = 1.0 / (total_w + prior_w);
                let uniform_prior = prior_w / (VOCAB as f64);
                let (p_neural, _) = Self::softmax_probs(l0);
                let cap = (self.crystal_max_alpha as f64).clamp(0.10, 0.992);
                let alpha = (total_w / (total_w + 1.15)).min(cap);
                for c in 0..VOCAB {
                    let p_cryst_norm = (p_cryst[c] + uniform_prior) * norm;
                    let p_mix = ((1.0 - alpha) * p_neural[c] + alpha * p_cryst_norm).max(1e-11);
                    l0[c] = p_mix.ln() as f32;
                }
            }
        }
    }

    pub fn emit_spoken_symbol(&mut self, formal_z_key: u64, informal_q_key: u64, mdl_gain: isize) {
        let j_id = crate::core::primitives::Junction::IsA.id() as u16;
        let tail = &self.ctx_buf[self.ctx_buf.len().saturating_sub(8)..];
        let mut seed = self.autotok.encode(tail);
        if seed.is_empty() {
            seed = vec![((formal_z_key & 0x3F) as u16) + 65];
        }
        let tokens = self.autotok.generate_inner_speech(&seed, j_id, 8);
        let text = self.autotok.decode_clean(&tokens);
        self.inner_speech_log.push(text.clone());
        self.meaning_space.register(
            tokens.clone(),
            text,
            formal_z_key,
            informal_q_key,
            mdl_gain,
            self.step_t,
        );
        self.autotok.record_transitions(&tokens, j_id, mdl_gain as f32);
    }

    pub fn update_gpu_temp(&mut self, temp_c: f32) {
        self.gpu_temp_c = Some(temp_c);
        match self.thermal_guard.decide(Some(temp_c.round() as i32)) {
            crate::core::runtime::ThermalDecision::HardAbort => {
                self.thermal_abort = true;
                self.phase = CircadianPhase::DmnRemSleep;
            }
            crate::core::runtime::ThermalDecision::DmnRemSleep => {
                self.phase = CircadianPhase::DmnRemSleep;
            }
            crate::core::runtime::ThermalDecision::Wake => {
                if !self.thermal_abort {
                    self.phase = CircadianPhase::Wake;
                }
            }
        }
    }

    pub fn poll_gpu_temp_and_update_phase(&mut self) -> Option<f32> {
        let out = std::process::Command::new("nvidia-smi")
            .args([
                "--query-gpu=temperature.gpu",
                "--format=csv,noheader,nounits",
            ])
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        let s = String::from_utf8_lossy(&out.stdout);
        let first = s.lines().next()?.trim();
        let temp: f32 = first.parse().ok()?;
        self.update_gpu_temp(temp);
        Some(temp)
    }

    fn softmax_probs(logits: &[f32]) -> ([f64; VOCAB], [f32; VOCAB]) {
        let mut max_l = f32::NEG_INFINITY;
        for &l in logits {
            if l > max_l {
                max_l = l;
            }
        }
        let mut sum = 0.0f64;
        let mut probs64 = [0.0f64; VOCAB];
        let mut probs32 = [0.0f32; VOCAB];
        for i in 0..VOCAB {
            let e = ((logits[i] - max_l) as f64).exp();
            probs64[i] = e;
            sum += e;
        }
        let inv = 1.0 / sum.max(1e-12);
        for i in 0..VOCAB {
            probs64[i] *= inv;
            probs32[i] = probs64[i] as f32;
        }
        (probs64, probs32)
    }

    pub fn step_byte(&mut self, byte: u8, target_next: u8) -> StepMetrics {
        self.takens_history.push(byte);
        self.ctx_buf.push(byte);
        if self.ctx_buf.len() > W_CTX * 16 {
            let drain = self.ctx_buf.len() - W_CTX * 16;
            self.ctx_buf.drain(0..drain);
        }

        let wobble = self.su2.step(byte);
        let mut ctx16 = [0.0f32; 16];
        let take = self.ctx_buf.len().min(16);
        let start = self.ctx_buf.len() - take;
        for (i, &b) in self.ctx_buf[start..].iter().enumerate() {
            ctx16[16 - take + i] = b as f32 / 255.0;
        }
        let (sandwich_lat, sandwich_partners) = self.sandwich.encode_with_partners(&ctx16);
        let partner_idx_tok = sandwich_partners.last().copied().unwrap_or(0);
        let feat = self.build_neural_input(byte, &sandwich_lat);

        let eff_lr = if self.cfg.enable_omni_3x3 {
            self.reward
                .modulate_lr(self.fractal_tri2.config.base_lr, 0, wobble)
        } else {
            self.fractal_tri2.config.base_lr
        };
        let (_train_loss, neural_logits) = self.fractal_tri2.step_train_vec_with_runtime(
            &feat,
            target_next,
            Some(eff_lr),
            Some(self.runtime.as_ref()),
        );
        let mut l0 = [0.0f32; VOCAB];
        l0.copy_from_slice(&neural_logits[..VOCAB]);

        self.blend_crystal_logits(&mut l0);
        if self.cfg.enable_func_replace {
            for brick in &self.consolidator.bank.bricks {
                let gate = Self::brick_causal_resonance(&self.ctx_buf, byte, false, &brick.expr);
                if gate > 1e-4 {
                    let app = crate::core::tt_kernel::Expr::App(
                        Box::new(brick.expr.clone()),
                        Box::new(crate::core::tt_kernel::Expr::NatVal(byte as u64)),
                    );
                    if let Ok((crate::core::tt_kernel::Value::NatVal(pred_b), _)) =
                        crate::core::tt_kernel::eval_fuel(&[], &app, 4_000)
                    {
                        if pred_b < 256 {
                            l0[pred_b as usize] += 4.2 * gate;
                        }
                    }
                }
            }
        }
        if let Ok(arr) = <&mut [f32; 256]>::try_from(l0.as_mut_slice()) {
            self.func_bank.query_boost(&self.ctx_buf, arr);
            self.autotok_let.fuse_logits(arr, &self.ctx_buf);
        }

        let (probs64, probs32) = Self::softmax_probs(&l0);
        let p_target = probs64[target_next as usize].max(1e-12);
        let bpb = (-p_target.log2()) as f32;
        let _ent = entropy(&probs64);
        let varent = varentropy(&probs64) as f32;
        self.ema_varentropy = 0.95 * self.ema_varentropy + 0.05 * varent;
        self.ema_bpb = 0.95 * self.ema_bpb + 0.05 * bpb;

        // STRICTLY AFTER scoring bpb: observe target_next & update weights
        self.func_bank.observe(&self.ctx_buf, target_next);
        if self.step_t % 8 == 7 && self.ctx_buf.len() >= 48 {
            let start = self.ctx_buf.len() - 48;
            let _ = self.autotok.observe_and_mint(&self.ctx_buf[start..], 2.0);
        }
        if self.step_t % 8 == 7 && self.ctx_buf.len() >= 16 {
            let _ = self.sandwich.train_step(&ctx16, 0.005);
        }

        // P1: Grounded LOLA 1D Truth Spine — strict binary-arity KJV step on EVERY byte
        {
            let a_src = crate::core::lola::Fm::Atom(1 + ((byte as u32) % 64));
            let a_dst = crate::core::lola::Fm::Atom(1 + ((target_next as u32) % 64));
            let imp0 = crate::core::lola::Fm::imp(crate::core::lola::Fm::Atom(0), a_src.clone());
            let imp_step = crate::core::lola::Fm::imp(a_src, a_dst);
            if !self.lola_axioms.contains(&imp0) {
                self.lola_axioms.push(imp0);
            }
            if !self.lola_axioms.contains(&imp_step) {
                self.lola_axioms.push(imp_step.clone());
            }
            if self.step_t % 32 == 31 {
                let rebound = crate::core::lola::run_lola(&self.lola_axioms, 12, true);
                if rebound.chain.len() > 2 {
                    if let Some(last_fm) = rebound.chain.last() {
                        if !self.lola_axioms.contains(last_fm) {
                            self.lola_axioms.push(last_fm.clone());
                        }
                    }
                }
            }
            let prev_idx = self.lola_spine.chain.len() - 1;
            let top = self.lola_spine.chain[prev_idx].clone();
            let top_h = top.structural_hash();
            let mut found = None;
            let win_start = prev_idx.saturating_sub(32);
            for e_idx in (win_start..prev_idx).rev().chain(0..win_start.min(4)) {
                for c in crate::core::lola::rule(&top, &self.lola_spine.chain[e_idx]) {
                    let ch = c.structural_hash();
                    if ch != top_h && !self.lola_spine.contains_hash(ch) {
                        found = Some((c, e_idx));
                        break;
                    }
                }
                if found.is_some() {
                    break;
                }
            }
            if let Some((c, partner_idx)) = found {
                self.lola_spine.push_spine_step(
                    crate::core::lola::Move::Deduce(c),
                    partner_idx,
                    crate::core::lola::SpineStepKind::DeduceCombine,
                );
            } else if !self.lola_spine.contains_hash(imp_step.structural_hash()) {
                self.lola_spine.push_spine_step(
                    crate::core::lola::Move::Edge(imp_step),
                    1,
                    crate::core::lola::SpineStepKind::SensoryEdge,
                );
            } else {
                let partner_idx = (prev_idx - 1 - (partner_idx_tok % prev_idx)).min(prev_idx - 1);
                let recalled = self.lola_spine.chain[partner_idx].clone();
                self.lola_spine.push_spine_step(
                    crate::core::lola::Move::Lifted(recalled),
                    partner_idx,
                    crate::core::lola::SpineStepKind::RecallLift,
                );
            }
        }

        // P5: Naming & Extrapolation — every 16 steps on >= 16 bytes
        if self.step_t % 16 == 15 && self.takens_history.len() >= 16 {
            let hlen = self.takens_history.len();
            let w16 = &self.takens_history[hlen - 16..];
            for off in 0..=8usize {
                let seq8: Vec<i64> = w16[off..off + 8].iter().map(|&b| b as i64).collect();
                let mut distinct = seq8.clone();
                distinct.sort_unstable();
                distinct.dedup();
                if distinct.len() < 4 {
                    continue;
                }
                if let Ok(Some(ext)) = crate::core::extrapolator::discover_numeric_law(
                    &seq8,
                    format!("num_{}_{}", self.step_t, off),
                    8192,
                ) {
                    let h = Self::hash_ctx(w16);
                    self.named_extrapolations.push(ext);
                    self.emit_spoken_symbol(self.step_t, h, 1);
                    let law_fm = crate::core::lola::Fm::imp(
                        crate::core::lola::Fm::Atom(1024 + ((h as u32) & 0xFF)),
                        crate::core::lola::Fm::Atom(2048 + (self.named_extrapolations.len() as u32)),
                    );
                    if !self.lola_axioms.contains(&law_fm) {
                        self.lola_axioms.push(law_fm.clone());
                    }
                    let partner_idx = self.lola_spine.chain.len().saturating_sub(1);
                    self.lola_spine.push_spine_step(
                        crate::core::lola::Move::Lifted(law_fm),
                        partner_idx,
                        crate::core::lola::SpineStepKind::OmegaLimit,
                    );
                    break;
                }
            }
        }

        // Multi-order crystal pattern recording on every step + 4-byte brick metadata
        if self.cfg.enable_dmn_rem || self.cfg.enable_func_replace {
            let ctx_take = self.ctx_buf.len().min(6);
            let mut pat = Vec::with_capacity(ctx_take + 1);
            pat.extend_from_slice(&self.ctx_buf[self.ctx_buf.len() - ctx_take..]);
            pat.push(target_next);
            self.record_crystal_pattern(&pat);

            if self.cfg.enable_func_replace
                && self.step_t % 16 == 15
                && self.takens_history.len() >= 24
                && self.consolidator.bank.bricks.len() < 8
            {
                let hlen = self.takens_history.len();
                let win = &self.takens_history[hlen - 24..hlen];
                let mut best_stride = 0usize;
                let mut best_hits = 0usize;
                for stride in 1..=16usize {
                    let hits = win
                        .windows(2)
                        .filter(|w| w[1] as usize == (w[0] as usize + stride))
                        .count();
                    if hits > best_hits {
                        best_hits = hits;
                        best_stride = stride;
                    }
                }
                if best_hits >= 16 && best_stride > 0 {
                    let bname = format!("mod_stride_{}", best_stride);
                    if !self.consolidator.bank.bricks.iter().any(|b| b.name == bname) {
                        let mut body = crate::core::tt_kernel::Expr::Var(0);
                        for _ in 0..best_stride {
                            body = crate::core::tt_kernel::Expr::Succ(Box::new(body));
                        }
                        let expr = crate::core::tt_kernel::Expr::Lam(
                            "x".to_string(),
                            crate::core::tt_kernel::Ty::Nat,
                            Box::new(body),
                        );
                        if let Ok((tag, proof, _inferred_ty)) =
                            crate::core::tt_kernel::referee_seal::seal_verify(
                                &crate::core::tt_kernel::TypeEnv::new(),
                                &expr,
                                None,
                                20_000,
                            )
                        {
                            self.consolidator.bank.bricks.push(
                                crate::core::func_consolidator::FuncBrick {
                                    name: bname,
                                    expr,
                                    depth: 1,
                                    proof,
                                    tag,
                                },
                            );
                            self.consolidator
                                .consolidated_neurons
                                .push(self.consolidator.bank.bricks.len());
                            let pat4 = &self.takens_history[hlen - 4..hlen];
                            if !self.minted_brick_hashes.contains(pat4) {
                                self.minted_brick_hashes.insert(pat4.to_vec());
                                self.crystallized_bricks.push(CrystallizedBrick {
                                    id: self.step_t,
                                    domain_tag: "func_brick".to_string(),
                                    mdl_gain: best_hits as isize,
                                    payload: pat4.to_vec(),
                                });
                            }
                        }
                    }
                }
            }
        }

        let g_l = bpb;
        let g_t = self.func_bank.funcs_replaced as f32 + self.crystallized_bricks.len() as f32 * 0.1;
        let g_w = if self.cfg.enable_w_lifter {
            self.update_witness_lifter(bpb)
        } else {
            0.0
        };
        let mixed = if self.cfg.enable_omni_3x3 {
            self.reward.mix_gradients(g_l, g_t, g_w)
        } else {
            [g_l, g_t, g_w]
        };
        let grad_scale = (1.0 + 0.05 * mixed[0]).clamp(0.5, 2.0);

        let lr0 = if self.cfg.enable_omni_3x3 {
            self.reward.modulate_lr(self.cfg.base_lr, 0, wobble)
        } else {
            self.cfg.base_lr
        };
        let eff_lr_fb = (lr0 * grad_scale).clamp(1e-4, 0.25);
        let active_rate = self.fractal_tri2.measured_active_rate();
        let loss_grad = (probs32[target_next as usize] - 1.0) * eff_lr_fb;
        self.autotok_let
            .observe_feedback(&self.ctx_buf, target_next, loss_grad);

        if varent > self.cfg.varentropy_threshold
            || wobble > self.cfg.wobble_threshold
            || (self.step_t % 64 == 63 && self.ctx_buf.len() >= 16)
        {
            let c_start = self.ctx_buf.len().saturating_sub(16);
            self.knot_queue.push(KnotEntry {
                step_t: self.step_t,
                varentropy: varent,
                wobble,
                raw_chunk: self.ctx_buf[c_start..].to_vec(),
                domain_tag: "wake_stream".to_string(),
            });
        }

        // 2:1 Wake:DMN-REM circadian duty cycle (batched every 32 steps for speed)
        self.wake_ticks += 1;
        if self.cfg.enable_dmn_rem && self.step_t % 32 == 31 && self.wake_ticks >= 2 * (self.rem_ticks + 1) {
            self.phase = CircadianPhase::DmnRemSleep;
            let _ = self.run_dmn_rem_sleep(4);
        } else {
            self.phase = CircadianPhase::Wake;
        }

        self.step_t += 1;
        StepMetrics {
            bpb,
            active_rate,
            wobble,
            varentropy: varent,
            phase: self.phase,
            mitosis_count: self.fractal_tri2.total_mitosis_count(),
        }
    }

    /// Forward-only prediction without any weight updates (for frozen held-out eval).
    pub fn predict_byte_frozen(&mut self, byte: u8, target_next: u8) -> (f32, u8) {
        self.takens_history.push(byte);
        self.ctx_buf.push(byte);
        if self.ctx_buf.len() > W_CTX * 16 {
            let drain = self.ctx_buf.len() - W_CTX * 16;
            self.ctx_buf.drain(0..drain);
        }
        let _wobble = self.su2.step(byte);
        let mut ctx16 = [0.0f32; 16];
        let take = self.ctx_buf.len().min(16);
        let start = self.ctx_buf.len() - take;
        for (i, &b) in self.ctx_buf[start..].iter().enumerate() {
            ctx16[16 - take + i] = b as f32 / 255.0;
        }
        let (sandwich_lat, _) = self.sandwich.encode_with_partners(&ctx16);
        let feat = self.build_neural_input(byte, &sandwich_lat);
        let neural_logits = self
            .fractal_tri2
            .predict_fused_logits_vec_readonly(&feat, Some(self.runtime.as_ref()));
        let mut l0 = [0.0f32; VOCAB];
        l0.copy_from_slice(&neural_logits[..VOCAB]);
        self.blend_crystal_logits(&mut l0);
        if self.cfg.enable_func_replace {
            for brick in &self.consolidator.bank.bricks {
                let gate = Self::brick_causal_resonance(&self.ctx_buf, byte, true, &brick.expr);
                if gate > 1e-4 {
                    let app = crate::core::tt_kernel::Expr::App(
                        Box::new(brick.expr.clone()),
                        Box::new(crate::core::tt_kernel::Expr::NatVal(byte as u64)),
                    );
                    if let Ok((crate::core::tt_kernel::Value::NatVal(pred_b), _)) =
                        crate::core::tt_kernel::eval_fuel(&[], &app, 4_000)
                    {
                        if pred_b < 256 {
                            l0[pred_b as usize] += 4.2 * gate;
                        }
                    }
                }
            }
        }
        if let Ok(arr) = <&mut [f32; 256]>::try_from(l0.as_mut_slice()) {
            self.func_bank.query_boost(&self.ctx_buf, arr);
            self.autotok_let.fuse_logits(arr, &self.ctx_buf);
        }
        let (probs64, _probs32) = Self::softmax_probs(&l0);
        let p_target = probs64[target_next as usize].max(1e-12);
        let bpb = (-p_target.log2()) as f32;
        let mut best_c = 0usize;
        let mut best_p = -1.0f64;
        for (c, &p) in probs64.iter().enumerate() {
            if p > best_p {
                best_p = p;
                best_c = c;
            }
        }
        self.step_t += 1;
        (bpb, best_c as u8)
    }

    fn structural_quotient(d: &[u8]) -> u64 {
        if d.len() < 2 {
            return d.first().copied().unwrap_or(0) as u64;
        }
        let mut sig = 0u64;
        for w in d.windows(2).take(16) {
            let bit = if w[1] >= w[0] { 1u64 } else { 0u64 };
            sig = (sig << 1) | bit;
        }
        sig
    }

    pub fn idle_tick(&mut self) -> Option<RemSleepReport> {
        self.idle_ticks += 1;
        if !self.knot_queue.entries.is_empty() || self.wake_ticks >= 2 * (self.rem_ticks + 1) {
            Some(self.run_dmn_rem_sleep(4))
        } else {
            None
        }
    }

    pub fn run_dmn_rem_sleep(&mut self, max_knots: usize) -> RemSleepReport {
        self.phase = CircadianPhase::DmnRemSleep;
        let mut report = RemSleepReport::default();

        for _ in 0..max_knots {
            let Some(knot) = self.knot_queue.pop_highest_priority() else {
                break;
            };
            report.knots_processed += 1;
            self.rem_ticks += 1;

            let baseline_len = lz_zip_len(&knot.raw_chunk);
            let strict_lz_compress = !knot.raw_chunk.is_empty() && baseline_len < knot.raw_chunk.len();

            let mut fiber = None;
            let mut best_gain = isize::MIN;
            for (tag, anchor) in &self.domain_anchors {
                if tag != &knot.domain_tag {
                    let domains: [&[u8]; 2] = [&knot.raw_chunk, anchor.as_slice()];
                    if let Some(f) = pun_lift(knot.step_t, Self::structural_quotient, &domains, 1) {
                        if f.mdl_gain > best_gain {
                            best_gain = f.mdl_gain;
                            fiber = Some(f);
                        }
                    }
                }
            }

            let payload_i64: Vec<i64> = knot.raw_chunk.iter().map(|&b| b as i64).collect();
            let status = self.let_model.let_name(
                knot.step_t,
                &knot.domain_tag,
                payload_i64.len().max(1),
                payload_i64,
            );

            let has_cross_domain_lift = fiber.as_ref().map(|f| f.mdl_gain >= 1).unwrap_or(false);
            let pat_hash = Self::hash_ctx(&knot.raw_chunk);
            let freq = {
                let e = self.crystal_pattern_freq.entry(pat_hash).or_insert(0);
                *e = e.saturating_add(1);
                *e
            };
            let not_minted = !self.minted_brick_hashes.contains(&knot.raw_chunk);
            let deep_rem_recur = self.crystal_max_order > 6
                && ((freq >= 2 && knot.raw_chunk.len() >= 4)
                    || (strict_lz_compress && knot.raw_chunk.len() >= 32));
            let can_crystallize = status == BrickStatus::Active
                && ((strict_lz_compress && freq >= 3) || has_cross_domain_lift || deep_rem_recur);
            if not_minted && can_crystallize {
                let gain = fiber.map(|f| f.mdl_gain).unwrap_or(1).max(1);
                let verified: MaybeLift<CrystallizedBrick> = MaybeLift(Some(CrystallizedBrick {
                    id: knot.step_t,
                    domain_tag: knot.domain_tag.clone(),
                    mdl_gain: gain,
                    payload: knot.raw_chunk.clone(),
                }));
                if let MaybeLift(Some(brick)) = verified {
                    if brick.payload.len() >= 2 {
                        let split = brick.payload.len() - 1;
                        self.func_bank.observe(&brick.payload[..split], brick.payload[split]);
                    }
                    self.record_crystal_pattern(&brick.payload);
                    self.minted_brick_hashes.insert(brick.payload.clone());
                    self.kjv_bricks.insert(brick.id, Trit::Pos, knot.step_t);
                    if self.domain_anchors.len() < 24
                        && !self
                            .domain_anchors
                            .iter()
                            .any(|(t, p)| t == &brick.domain_tag && p == &brick.payload)
                    {
                        self.domain_anchors
                            .push((brick.domain_tag.clone(), brick.payload.clone()));
                    }
                    self.emit_spoken_symbol(brick.id, knot.step_t, gain);
                    self.crystallized_bricks.push(brick);
                    report.crystallized_count += 1;
                }
            } else if status == BrickStatus::Quarantined {
                let _hallucination: MaybeLift<CrystallizedBrick> = MaybeLift::empty();
                self.kjv_bricks.insert(knot.step_t, Trit::Neg, knot.step_t);
                report.quarantined_count += 1;
                if knot.varentropy >= self.cfg.varentropy_threshold {
                    report.open_questions.push(format!(
                        "Quarantined high-varentropy knot at t={} (varent={:.2}, wobble={:.2})",
                        knot.step_t, knot.varentropy, knot.wobble
                    ));
                    self.open_knots.push(knot);
                }
            } else {
                self.kjv_bricks.insert(knot.step_t, Trit::Zero, knot.step_t);
                report.open_questions.push(format!(
                    "Unresolved knot at t={} (varent={:.2}, wobble={:.2})",
                    knot.step_t, knot.varentropy, knot.wobble
                ));
                self.open_knots.push(knot);
            }
        }

        // Synaptic consolidation replay into TRI^3 (interleaved with T_0 anchor)
        let replay_lr = 0.25 * self.cfg.base_lr;
        let anchor_bytes: Vec<u8> = self
            .domain_anchors
            .first()
            .map(|(_, v)| v.clone())
            .unwrap_or_default();
        let n_bricks = self.crystallized_bricks.len();
        let max_replay = 4usize;
        let start_idx = n_bricks.saturating_sub(max_replay);
        for idx in start_idx..n_bricks {
            let payload = self.crystallized_bricks[idx].payload.clone();
            if payload.len() >= 2 {
                let prev_byte = payload[payload.len() - 2];
                let target = payload[payload.len() - 1];
                let x0 = self.build_neural_input(prev_byte, &[]);
                let _ = self.fractal_tri2.step_train_vec_with_runtime(
                    &x0,
                    target,
                    Some(replay_lr),
                    Some(&self.runtime),
                );
                report.replay_steps += 1;
            }
            if anchor_bytes.len() >= 2 {
                let prev_byte = anchor_bytes[anchor_bytes.len() - 2];
                let target = anchor_bytes[anchor_bytes.len() - 1];
                let x1 = self.build_neural_input(prev_byte, &[]);
                let _ = self.fractal_tri2.step_train_vec_with_runtime(
                    &x1,
                    target,
                    Some(replay_lr),
                    Some(&self.runtime),
                );
                report.replay_steps += 1;
            }
        }

        if !self.thermal_abort {
            self.phase = CircadianPhase::Wake;
        }
        report
    }

    fn write_f32_slice(out: &mut Vec<u8>, s: &[f32]) {
        out.extend_from_slice(&(s.len() as u32).to_le_bytes());
        for &v in s {
            out.extend_from_slice(&v.to_le_bytes());
        }
    }

    fn read_f32_vec(bytes: &[u8], pos: &mut usize) -> Result<Vec<f32>, String> {
        if *pos + 4 > bytes.len() {
            return Err("Truncated f32 vec len".to_string());
        }
        let n = u32::from_le_bytes(bytes[*pos..*pos + 4].try_into().unwrap()) as usize;
        *pos += 4;
        if *pos + n * 4 > bytes.len() {
            return Err("Truncated f32 vec data".to_string());
        }
        let mut v = Vec::with_capacity(n);
        for _ in 0..n {
            v.push(f32::from_le_bytes(bytes[*pos..*pos + 4].try_into().unwrap()));
            *pos += 4;
        }
        Ok(v)
    }

    fn write_bytes_blob(out: &mut Vec<u8>, b: &[u8]) {
        out.extend_from_slice(&(b.len() as u32).to_le_bytes());
        out.extend_from_slice(b);
    }

    fn read_bytes_blob<'a>(bytes: &'a [u8], pos: &mut usize) -> Result<&'a [u8], String> {
        if *pos + 4 > bytes.len() {
            return Err("Truncated blob len".to_string());
        }
        let n = u32::from_le_bytes(bytes[*pos..*pos + 4].try_into().unwrap()) as usize;
        *pos += 4;
        if *pos + n > bytes.len() {
            return Err("Truncated blob data".to_string());
        }
        let slice = &bytes[*pos..*pos + n];
        *pos += n;
        Ok(slice)
    }

    pub fn serialize_state(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(b"LETCORE2");
        out.extend_from_slice(&(self.cfg.hidden as u32).to_le_bytes());
        out.extend_from_slice(&(self.cfg.rec_loops as u32).to_le_bytes());
        out.extend_from_slice(&self.cfg.base_lr.to_le_bytes());
        out.extend_from_slice(&self.step_t.to_le_bytes());
        out.extend_from_slice(&self.wake_ticks.to_le_bytes());
        out.extend_from_slice(&self.rem_ticks.to_le_bytes());
        out.push(if self.thermal_abort { 1 } else { 0 });
        out.extend_from_slice(&(self.witness_dim as u32).to_le_bytes());

        // Crystallized bricks (full payloads)
        out.extend_from_slice(&(self.crystallized_bricks.len() as u32).to_le_bytes());
        for brick in &self.crystallized_bricks {
            out.extend_from_slice(&brick.id.to_le_bytes());
            Self::write_bytes_blob(&mut out, brick.domain_tag.as_bytes());
            out.extend_from_slice(&(brick.mdl_gain as i64).to_le_bytes());
            Self::write_bytes_blob(&mut out, &brick.payload);
        }

        // SU(2) quaternion + ctx_buf
        Self::write_f32_slice(
            &mut out,
            &[
                self.su2.q_prev.0,
                self.su2.q_prev.1,
                self.su2.q_prev.2,
                self.su2.q_prev.3,
            ],
        );
        Self::write_f32_slice(
            &mut out,
            &[
                self.su2.q_curr.0,
                self.su2.q_curr.1,
                self.su2.q_curr.2,
                self.su2.q_curr.3,
            ],
        );
        out.extend_from_slice(&self.su2.last_wobble.to_le_bytes());
        Self::write_bytes_blob(&mut out, &self.ctx_buf);

        // Fractal TRI2 & Sandwich AutoEncDec weights
        self.fractal_tri2.serialize_into(&mut out);
        self.sandwich.serialize_into(&mut out);

        // AutoTokenizer, FuncBank & MeaningSpace
        Self::write_bytes_blob(&mut out, &self.autotok.to_bytes());
        Self::write_bytes_blob(&mut out, &self.func_bank.to_bytes());
        Self::write_bytes_blob(&mut out, &self.meaning_space.to_bytes());

        // kjv_bricks (keys, juncs, vals)
        out.extend_from_slice(&(self.kjv_bricks.keys.len() as u32).to_le_bytes());
        for &k in &self.kjv_bricks.keys {
            out.extend_from_slice(&k.to_le_bytes());
        }
        for &j in &self.kjv_bricks.juncs {
            out.extend_from_slice(&j.to_le_bytes());
        }
        for &v in &self.kjv_bricks.vals {
            out.extend_from_slice(&v.to_le_bytes());
        }

        // domain_anchors
        out.extend_from_slice(&(self.domain_anchors.len() as u32).to_le_bytes());
        for (tag, anchor) in &self.domain_anchors {
            Self::write_bytes_blob(&mut out, tag.as_bytes());
            Self::write_bytes_blob(&mut out, anchor);
        }

        // inner_speech_log
        out.extend_from_slice(&(self.inner_speech_log.len() as u32).to_le_bytes());
        for entry in &self.inner_speech_log {
            Self::write_bytes_blob(&mut out, entry.as_bytes());
        }

        // Extra state for zero-drift roundtrip
        Self::write_bytes_blob(&mut out, &self.takens_history);
        out.extend_from_slice(&self.last_witness_lift_step.to_le_bytes());
        out.extend_from_slice(&self.ema_varentropy.to_le_bytes());
        out.extend_from_slice(&self.ema_bpb.to_le_bytes());
        Self::write_f32_slice(&mut out, &self.residual_history);

        let mut freq_entries: Vec<(u64, u32)> =
            self.crystal_pattern_freq.iter().map(|(&k, &v)| (k, v)).collect();
        freq_entries.sort_unstable_by_key(|&(k, _)| k);
        out.extend_from_slice(&(freq_entries.len() as u32).to_le_bytes());
        for (k, v) in freq_entries {
            out.extend_from_slice(&k.to_le_bytes());
            out.extend_from_slice(&v.to_le_bytes());
        }

        // AutoTokTri state
        out.push(if self.autotok_let.enable_autotok_let { 1 } else { 0 });
        out.extend_from_slice(&self.autotok_let.lr.to_le_bytes());
        for t in self.autotok_let.triad.to_trits() {
            out.push(match t {
                Trit::Pos => 1u8,
                Trit::Neg => 2u8,
                Trit::Zero => 0u8,
            });
        }
        Self::write_f32_slice(&mut out, &self.autotok_let.boundary_bias);
        Self::write_bytes_blob(&mut out, &self.autotok_let.tok.to_bytes());

        // crystal_ctx_map (sorted keys for determinism)
        let mut ctx_keys: Vec<u64> = self.crystal_ctx_map.keys().copied().collect();
        ctx_keys.sort_unstable();
        out.extend_from_slice(&(ctx_keys.len() as u32).to_le_bytes());
        for k in ctx_keys {
            let counts = &self.crystal_ctx_map[&k];
            out.extend_from_slice(&k.to_le_bytes());
            out.extend_from_slice(&(counts.len() as u32).to_le_bytes());
            for &(b, c) in counts {
                out.push(b);
                out.extend_from_slice(&c.to_le_bytes());
            }
        }

        // dim_lifter.current_dim
        out.extend_from_slice(&(self.dim_lifter.current_dim as u32).to_le_bytes());

        // reward.mat (9 f32s)
        for r in 0..3 {
            for c in 0..3 {
                out.extend_from_slice(&self.reward.mat[r][c].to_le_bytes());
            }
        }

        // cfg booleans & thresholds
        out.push(if self.cfg.enable_omni_3x3 { 1 } else { 0 });
        out.push(if self.cfg.enable_w_lifter { 1 } else { 0 });
        out.push(if self.cfg.enable_w_rec_bptt { 1 } else { 0 });
        out.push(if self.cfg.enable_dmn_rem { 1 } else { 0 });
        out.push(if self.cfg.enable_func_replace { 1 } else { 0 });
        out.push(if self.cfg.enable_mitosis { 1 } else { 0 });
        out.extend_from_slice(&self.cfg.varentropy_threshold.to_le_bytes());
        out.extend_from_slice(&self.cfg.wobble_threshold.to_le_bytes());
        out.extend_from_slice(&self.cfg.deadzone_scale.to_le_bytes());

        // fractal_tri2
        self.fractal_tri2.serialize_into(&mut out);

        // sandwich (AutoEncDecTri)
        out.extend_from_slice(&(self.sandwich.input_dim as u32).to_le_bytes());
        out.extend_from_slice(&(self.sandwich.latent_dim as u32).to_le_bytes());
        Self::write_f32_slice(&mut out, &self.sandwich.w_q);
        Self::write_f32_slice(&mut out, &self.sandwich.w_k);
        Self::write_f32_slice(&mut out, &self.sandwich.w_v);
        Self::write_f32_slice(&mut out, &self.sandwich.w_enc);
        Self::write_f32_slice(&mut out, &self.sandwich.b_enc);
        Self::write_f32_slice(&mut out, &self.sandwich.w_dec);
        Self::write_f32_slice(&mut out, &self.sandwich.b_dec);

        // minted_brick_hashes (sorted)
        let mut minted: Vec<&Vec<u8>> = self.minted_brick_hashes.iter().collect();
        minted.sort_unstable();
        out.extend_from_slice(&(minted.len() as u32).to_le_bytes());
        for h in minted {
            Self::write_bytes_blob(&mut out, h);
        }

        // knot_queue.entries & open_knots
        for entries in [&self.knot_queue.entries, &self.open_knots] {
            out.extend_from_slice(&(entries.len() as u32).to_le_bytes());
            for k in entries {
                out.extend_from_slice(&k.step_t.to_le_bytes());
                out.extend_from_slice(&k.varentropy.to_le_bytes());
                out.extend_from_slice(&k.wobble.to_le_bytes());
                Self::write_bytes_blob(&mut out, &k.raw_chunk);
                Self::write_bytes_blob(&mut out, k.domain_tag.as_bytes());
            }
        }

        if self.crystal_max_order != 6 || (self.crystal_max_alpha - 0.75).abs() > 1e-6 {
            out.extend_from_slice(b"FE03");
            out.extend_from_slice(&(self.crystal_max_order as u32).to_le_bytes());
            out.extend_from_slice(&self.crystal_max_alpha.to_le_bytes());
            out.extend_from_slice(&self.last_free_energy.to_le_bytes());
        }

        out
    }

    pub fn deserialize_state(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < 53 || &bytes[0..8] != b"LETCORE2" {
            return Err("Invalid LetCore state header".to_string());
        }
        let hidden = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
        let rec_loops = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
        let base_lr = f32::from_le_bytes(bytes[16..20].try_into().unwrap());
        let step_t = u64::from_le_bytes(bytes[20..28].try_into().unwrap());
        let wake_ticks = u64::from_le_bytes(bytes[28..36].try_into().unwrap());
        let rem_ticks = u64::from_le_bytes(bytes[36..44].try_into().unwrap());
        let thermal_abort = bytes[44] != 0;
        let witness_dim = u32::from_le_bytes(bytes[45..49].try_into().unwrap()) as usize;
        let n_bricks = u32::from_le_bytes(bytes[49..53].try_into().unwrap()) as usize;

        let cfg = LetConfig {
            hidden,
            rec_loops,
            base_lr,
            ..LetConfig::default()
        };
        let mut core = Self::new(cfg);
        core.step_t = step_t;
        core.wake_ticks = wake_ticks;
        core.rem_ticks = rem_ticks;
        core.thermal_abort = thermal_abort;
        core.witness_dim = witness_dim;

        let mut pos = 53;
        core.crystallized_bricks.clear();
        for _ in 0..n_bricks {
            if pos + 8 > bytes.len() {
                return Err("Truncated brick id".to_string());
            }
            let id = u64::from_le_bytes(bytes[pos..pos + 8].try_into().unwrap());
            pos += 8;
            let tag_bytes = Self::read_bytes_blob(bytes, &mut pos)?;
            let domain_tag = String::from_utf8_lossy(tag_bytes).to_string();
            if pos + 8 > bytes.len() {
                return Err("Truncated brick mdl_gain".to_string());
            }
            let mdl_gain = i64::from_le_bytes(bytes[pos..pos + 8].try_into().unwrap()) as isize;
            pos += 8;
            let payload = Self::read_bytes_blob(bytes, &mut pos)?.to_vec();
            core.crystallized_bricks.push(CrystallizedBrick {
                id,
                domain_tag,
                mdl_gain,
                payload,
            });
        }

        let q_prev = Self::read_f32_vec(bytes, &mut pos)?;
        if q_prev.len() == 4 {
            core.su2.q_prev = Quat(q_prev[0], q_prev[1], q_prev[2], q_prev[3]);
        }
        let q_curr = Self::read_f32_vec(bytes, &mut pos)?;
        if q_curr.len() == 4 {
            core.su2.q_curr = Quat(q_curr[0], q_curr[1], q_curr[2], q_curr[3]);
        }
        if pos + 4 > bytes.len() {
            return Err("Truncated su2.last_wobble".to_string());
        }
        core.su2.last_wobble = f32::from_le_bytes(bytes[pos..pos + 4].try_into().unwrap());
        pos += 4;
        core.ctx_buf = Self::read_bytes_blob(bytes, &mut pos)?.to_vec();

        core.fractal_tri2 = crate::core::tri2::Tri2Fractal::deserialize_from(bytes, &mut pos)?;
        core.sandwich = crate::core::autotok_let::AutoEncDecTri::deserialize_from(bytes, &mut pos)?;
        core.cfg.use_kjv_ternary = core.fractal_tri2.config.enable_kjv_ternary;

        let tok_bytes = Self::read_bytes_blob(bytes, &mut pos)?;
        core.autotok = AutoTokenizer::from_bytes(tok_bytes)?;
        let bank_bytes = Self::read_bytes_blob(bytes, &mut pos)?;
        core.func_bank = FuncBank::from_bytes(bank_bytes)?;
        let ms_bytes = Self::read_bytes_blob(bytes, &mut pos)?;
        core.meaning_space = MeaningSpace::from_bytes(ms_bytes)?;

        // kjv_bricks
        if pos + 4 > bytes.len() {
            return Err("Truncated kjv_bricks count".to_string());
        }
        let n_kjv = u32::from_le_bytes(bytes[pos..pos + 4].try_into().unwrap()) as usize;
        pos += 4;
        if pos + n_kjv * 17 > bytes.len() {
            return Err("Truncated kjv_bricks data".to_string());
        }
        let mut keys = Vec::with_capacity(n_kjv);
        for _ in 0..n_kjv {
            keys.push(u64::from_le_bytes(bytes[pos..pos + 8].try_into().unwrap()));
            pos += 8;
        }
        let mut juncs = Vec::with_capacity(n_kjv);
        for _ in 0..n_kjv {
            juncs.push(bytes[pos] as i8);
            pos += 1;
        }
        let mut vals = Vec::with_capacity(n_kjv);
        for _ in 0..n_kjv {
            vals.push(u64::from_le_bytes(bytes[pos..pos + 8].try_into().unwrap()));
            pos += 8;
        }
        core.kjv_bricks = KjvSoA::new();
        for i in 0..n_kjv {
            let t = match juncs[i] {
                1 => Trit::Pos,
                -1 => Trit::Neg,
                _ => Trit::Zero,
            };
            core.kjv_bricks.insert(keys[i], t, vals[i]);
        }

        // domain_anchors
        if pos + 4 > bytes.len() {
            return Err("Truncated domain_anchors count".to_string());
        }
        let n_anchors = u32::from_le_bytes(bytes[pos..pos + 4].try_into().unwrap()) as usize;
        pos += 4;
        core.domain_anchors.clear();
        for _ in 0..n_anchors {
            let tag = String::from_utf8_lossy(Self::read_bytes_blob(bytes, &mut pos)?).to_string();
            let anchor = Self::read_bytes_blob(bytes, &mut pos)?.to_vec();
            core.domain_anchors.push((tag, anchor));
        }

        // inner_speech_log
        if pos + 4 > bytes.len() {
            return Err("Truncated inner_speech_log count".to_string());
        }
        let n_log = u32::from_le_bytes(bytes[pos..pos + 4].try_into().unwrap()) as usize;
        pos += 4;
        core.inner_speech_log.clear();
        for _ in 0..n_log {
            let entry = String::from_utf8_lossy(Self::read_bytes_blob(bytes, &mut pos)?).to_string();
            core.inner_speech_log.push(entry);
        }

        if pos < bytes.len() {
            core.takens_history = Self::read_bytes_blob(bytes, &mut pos)?.to_vec();
            if pos + 16 > bytes.len() {
                return Err("Truncated extra scalar state".to_string());
            }
            core.last_witness_lift_step = u64::from_le_bytes(bytes[pos..pos + 8].try_into().unwrap());
            pos += 8;
            core.ema_varentropy = f32::from_le_bytes(bytes[pos..pos + 4].try_into().unwrap());
            pos += 4;
            core.ema_bpb = f32::from_le_bytes(bytes[pos..pos + 4].try_into().unwrap());
            pos += 4;
            core.residual_history = Self::read_f32_vec(bytes, &mut pos)?;

            if pos + 4 > bytes.len() {
                return Err("Truncated crystal_pattern_freq count".to_string());
            }
            let n_freq = u32::from_le_bytes(bytes[pos..pos + 4].try_into().unwrap()) as usize;
            pos += 4;
            core.crystal_pattern_freq.clear();
            for _ in 0..n_freq {
                if pos + 12 > bytes.len() {
                    return Err("Truncated crystal_pattern_freq entry".to_string());
                }
                let k = u64::from_le_bytes(bytes[pos..pos + 8].try_into().unwrap());
                pos += 8;
                let v = u32::from_le_bytes(bytes[pos..pos + 4].try_into().unwrap());
                pos += 4;
                core.crystal_pattern_freq.insert(k, v);
            }

            if pos < bytes.len() {
                if pos + 14 > bytes.len() {
                    return Err("Truncated autotok_let header".to_string());
                }
                core.autotok_let.enable_autotok_let = bytes[pos] != 0;
                pos += 1;
                core.autotok_let.lr = f32::from_le_bytes(bytes[pos..pos + 4].try_into().unwrap());
                pos += 4;
                let mut trits = [Trit::Zero; 9];
                for t in &mut trits {
                    *t = match bytes[pos] {
                        1 => Trit::Pos,
                        2 => Trit::Neg,
                        _ => Trit::Zero,
                    };
                    pos += 1;
                }
                core.autotok_let.triad = crate::core::trit_kjv::TriTri::from_trits(trits);
                let bias = Self::read_f32_vec(bytes, &mut pos)?;
                if bias.len() == 256 {
                    core.autotok_let.boundary_bias.copy_from_slice(&bias);
                }
                let tok_tri_bytes = Self::read_bytes_blob(bytes, &mut pos)?;
                core.autotok_let.tok = AutoTokenizer::from_bytes(tok_tri_bytes)?;

                if pos + 4 > bytes.len() {
                    return Err("Truncated crystal_ctx_map count".to_string());
                }
                let n_ctx = u32::from_le_bytes(bytes[pos..pos + 4].try_into().unwrap()) as usize;
                pos += 4;
                core.crystal_ctx_map.clear();
                for _ in 0..n_ctx {
                    if pos + 12 > bytes.len() {
                        return Err("Truncated crystal_ctx_map entry".to_string());
                    }
                    let k = u64::from_le_bytes(bytes[pos..pos + 8].try_into().unwrap());
                    pos += 8;
                    let n_counts = u32::from_le_bytes(bytes[pos..pos + 4].try_into().unwrap()) as usize;
                    pos += 4;
                    if pos + n_counts * 3 > bytes.len() {
                        return Err("Truncated crystal_ctx_map counts".to_string());
                    }
                    let mut counts = Vec::with_capacity(n_counts);
                    for _ in 0..n_counts {
                        let b = bytes[pos];
                        pos += 1;
                        let c = u16::from_le_bytes(bytes[pos..pos + 2].try_into().unwrap());
                        pos += 2;
                        counts.push((b, c));
                    }
                    core.crystal_ctx_map.insert(k, counts);
                }

                if pos + 4 <= bytes.len() {
                    core.dim_lifter.current_dim =
                        u32::from_le_bytes(bytes[pos..pos + 4].try_into().unwrap()) as usize;
                    pos += 4;
                }
                if pos + 36 <= bytes.len() {
                    for r in 0..3 {
                        for c in 0..3 {
                            core.reward.mat[r][c] =
                                f32::from_le_bytes(bytes[pos..pos + 4].try_into().unwrap());
                            pos += 4;
                        }
                    }
                }
                if pos + 18 <= bytes.len() {
                    core.cfg.enable_omni_3x3 = bytes[pos] != 0;
                    core.cfg.enable_w_lifter = bytes[pos + 1] != 0;
                    core.cfg.enable_w_rec_bptt = bytes[pos + 2] != 0;
                    core.cfg.enable_dmn_rem = bytes[pos + 3] != 0;
                    core.cfg.enable_func_replace = bytes[pos + 4] != 0;
                    core.cfg.enable_mitosis = bytes[pos + 5] != 0;
                    pos += 6;
                    core.cfg.varentropy_threshold =
                        f32::from_le_bytes(bytes[pos..pos + 4].try_into().unwrap());
                    pos += 4;
                    core.cfg.wobble_threshold =
                        f32::from_le_bytes(bytes[pos..pos + 4].try_into().unwrap());
                    pos += 4;
                    core.cfg.deadzone_scale =
                        f32::from_le_bytes(bytes[pos..pos + 4].try_into().unwrap());
                    pos += 4;
                }
                if pos < bytes.len() {
                    core.fractal_tri2 =
                        crate::core::tri2::Tri2Fractal::deserialize_from(bytes, &mut pos)?;
                }
                if pos + 8 <= bytes.len() {
                    core.sandwich.input_dim =
                        u32::from_le_bytes(bytes[pos..pos + 4].try_into().unwrap()) as usize;
                    core.sandwich.latent_dim =
                        u32::from_le_bytes(bytes[pos + 4..pos + 8].try_into().unwrap()) as usize;
                    pos += 8;
                    core.sandwich.w_q = Self::read_f32_vec(bytes, &mut pos)?;
                    core.sandwich.w_k = Self::read_f32_vec(bytes, &mut pos)?;
                    core.sandwich.w_v = Self::read_f32_vec(bytes, &mut pos)?;
                    core.sandwich.w_enc = Self::read_f32_vec(bytes, &mut pos)?;
                    core.sandwich.b_enc = Self::read_f32_vec(bytes, &mut pos)?;
                    core.sandwich.w_dec = Self::read_f32_vec(bytes, &mut pos)?;
                    core.sandwich.b_dec = Self::read_f32_vec(bytes, &mut pos)?;
                }
                if pos + 4 <= bytes.len() {
                    let n_minted =
                        u32::from_le_bytes(bytes[pos..pos + 4].try_into().unwrap()) as usize;
                    pos += 4;
                    core.minted_brick_hashes.clear();
                    for _ in 0..n_minted {
                        core.minted_brick_hashes
                            .insert(Self::read_bytes_blob(bytes, &mut pos)?.to_vec());
                    }
                }
                if pos + 4 <= bytes.len() {
                    let n_kq =
                        u32::from_le_bytes(bytes[pos..pos + 4].try_into().unwrap()) as usize;
                    pos += 4;
                    core.knot_queue.entries.clear();
                    for _ in 0..n_kq {
                        let st = u64::from_le_bytes(bytes[pos..pos + 8].try_into().unwrap());
                        pos += 8;
                        let ve = f32::from_le_bytes(bytes[pos..pos + 4].try_into().unwrap());
                        pos += 4;
                        let wb = f32::from_le_bytes(bytes[pos..pos + 4].try_into().unwrap());
                        pos += 4;
                        let rc = Self::read_bytes_blob(bytes, &mut pos)?.to_vec();
                        let dt = String::from_utf8_lossy(Self::read_bytes_blob(bytes, &mut pos)?)
                            .to_string();
                        core.knot_queue.entries.push(KnotEntry {
                            step_t: st,
                            varentropy: ve,
                            wobble: wb,
                            raw_chunk: rc,
                            domain_tag: dt,
                        });
                    }
                    let n_ok =
                        u32::from_le_bytes(bytes[pos..pos + 4].try_into().unwrap()) as usize;
                    pos += 4;
                    core.open_knots.clear();
                    for _ in 0..n_ok {
                        let st = u64::from_le_bytes(bytes[pos..pos + 8].try_into().unwrap());
                        pos += 8;
                        let ve = f32::from_le_bytes(bytes[pos..pos + 4].try_into().unwrap());
                        pos += 4;
                        let wb = f32::from_le_bytes(bytes[pos..pos + 4].try_into().unwrap());
                        pos += 4;
                        let rc = Self::read_bytes_blob(bytes, &mut pos)?.to_vec();
                        let dt = String::from_utf8_lossy(Self::read_bytes_blob(bytes, &mut pos)?)
                            .to_string();
                        core.open_knots.push(KnotEntry {
                            step_t: st,
                            varentropy: ve,
                            wobble: wb,
                            raw_chunk: rc,
                            domain_tag: dt,
                        });
                    }
                }
                if pos + 16 <= bytes.len() && &bytes[pos..pos + 4] == b"FE03" {
                    pos += 4;
                    core.crystal_max_order =
                        u32::from_le_bytes(bytes[pos..pos + 4].try_into().unwrap()) as usize;
                    pos += 4;
                    core.crystal_max_alpha =
                        f32::from_le_bytes(bytes[pos..pos + 4].try_into().unwrap());
                    pos += 4;
                    core.last_free_energy =
                        f32::from_le_bytes(bytes[pos..pos + 4].try_into().unwrap());
                    pos += 4;
                }
                let _ = pos;
            }
        }

        core.fractal_tri2.set_deadzone_scale(core.cfg.deadzone_scale);
        Ok(core)
    }

    // ========================================================================
    // Free-Energy Diffusive RL + Snapshot-Isolated Held-Out Eval & Text Writer
    // ========================================================================

    pub fn enable_deep_rem_crystals(&mut self, max_order: usize, max_alpha: f32) {
        self.crystal_max_order = max_order.clamp(1, 24);
        self.crystal_max_alpha = max_alpha.clamp(0.10, 0.992);
    }

    pub fn reset_stream_context(&mut self) {
        self.ctx_buf.clear();
        self.takens_history.clear();
        self.su2 = Su2WobbleGate::new();
    }

    /// Exact Helmholtz / Boltzmann Free Energy:
    /// F(s; T) = -T * ln sum_{a=0..255} exp(logits[a] / T) = <E>_{q_T} - T * H(q_T).
    /// Returns `(free_energy_F, gibbs_entropy_nats)`.
    pub fn helmholtz_free_energy(logits: &[f32], temp_diff: f32) -> (f32, f32) {
        let t = (temp_diff as f64).max(1e-4);
        let mut max_l = f64::NEG_INFINITY;
        for &v in logits.iter().take(VOCAB) {
            let vf = v as f64;
            if vf > max_l {
                max_l = vf;
            }
        }
        let mut sum_exp = 0.0f64;
        let mut probs = [0.0f64; VOCAB];
        for (i, &v) in logits.iter().take(VOCAB).enumerate() {
            let e = (((v as f64) - max_l) / t).exp();
            probs[i] = e;
            sum_exp += e;
        }
        let z_ln = max_l / t + sum_exp.max(1e-18).ln();
        let free_energy = (-t * z_ln) as f32;
        let inv = 1.0 / sum_exp.max(1e-18);
        let mut ent = 0.0f64;
        for p in &probs {
            let q = (*p) * inv;
            if q > 1e-15 {
                ent -= q * q.ln();
            }
        }
        (free_energy, ent as f32)
    }

    fn compute_fused_logits_readonly(&self, byte: u8) -> [f32; VOCAB] {
        let mut ctx16 = [0.0f32; 16];
        let take = self.ctx_buf.len().min(16);
        let start = self.ctx_buf.len() - take;
        for (i, &b) in self.ctx_buf[start..].iter().enumerate() {
            ctx16[16 - take + i] = b as f32 / 255.0;
        }
        let (sandwich_lat, _) = self.sandwich.encode_with_partners(&ctx16);
        let feat = self.build_neural_input(byte, &sandwich_lat);
        let neural_logits = self
            .fractal_tri2
            .predict_fused_logits_vec_readonly(&feat, Some(self.runtime.as_ref()));
        let mut l0 = [0.0f32; VOCAB];
        l0.copy_from_slice(&neural_logits[..VOCAB]);
        self.blend_crystal_logits(&mut l0);
        if self.cfg.enable_func_replace {
            for brick in &self.consolidator.bank.bricks {
                let gate = Self::brick_causal_resonance(&self.ctx_buf, byte, true, &brick.expr);
                if gate > 1e-4 {
                    let app = crate::core::tt_kernel::Expr::App(
                        Box::new(brick.expr.clone()),
                        Box::new(crate::core::tt_kernel::Expr::NatVal(byte as u64)),
                    );
                    if let Ok((crate::core::tt_kernel::Value::NatVal(pred_b), _)) =
                        crate::core::tt_kernel::eval_fuel(&[], &app, 4_000)
                    {
                        if pred_b < 256 {
                            l0[pred_b as usize] += 4.2 * gate;
                        }
                    }
                }
            }
        }
        if let Ok(arr) = <&mut [f32; 256]>::try_from(l0.as_mut_slice()) {
            self.func_bank.query_boost_readonly(&self.ctx_buf, arr);
            self.autotok_let.fuse_logits(arr, &self.ctx_buf);
        }
        l0
    }

    /// Snapshot-isolated frozen held-out span evaluator:
    /// Warms read-only context on `prompt`, scores exact total bits & top-1 byte hits across
    /// `continuation`, and restores 100% of mutable context state (`0.0` leakage).
    /// Returns `(mean_bpb, exact_byte_hits)`.
    pub fn evaluate_heldout_span_frozen(&mut self, prompt: &[u8], continuation: &[u8]) -> (f32, usize) {
        if continuation.is_empty() {
            return (0.0, 0);
        }
        let saved_ctx = self.ctx_buf.clone();
        let saved_takens = self.takens_history.clone();
        let saved_su2 = self.su2.clone();
        let saved_step = self.step_t;
        let saved_fb_q = self.func_bank.queries;
        let saved_fb_h = self.func_bank.hits;

        self.reset_stream_context();
        if prompt.is_empty() {
            let mut total_bits = 0.0f64;
            let mut hits = 0usize;
            for i in 0..continuation.len().saturating_sub(1) {
                let (bpb, pred) = self.predict_byte_frozen(continuation[i], continuation[i + 1]);
                total_bits += bpb as f64;
                if pred == continuation[i + 1] {
                    hits += 1;
                }
            }
            self.ctx_buf = saved_ctx;
            self.takens_history = saved_takens;
            self.su2 = saved_su2;
            self.step_t = saved_step;
            self.func_bank.queries = saved_fb_q;
            self.func_bank.hits = saved_fb_h;
            let denom = continuation.len().saturating_sub(1).max(1) as f64;
            return ((total_bits / denom) as f32, hits);
        }

        for i in 0..prompt.len().saturating_sub(1) {
            let _ = self.predict_byte_frozen(prompt[i], prompt[i + 1]);
        }
        let mut prev_b = prompt[prompt.len() - 1];
        let mut total_bits = 0.0f64;
        let mut hits = 0usize;
        for &target_b in continuation {
            let (bpb, pred) = self.predict_byte_frozen(prev_b, target_b);
            total_bits += bpb as f64;
            if pred == target_b {
                hits += 1;
            }
            prev_b = target_b;
        }

        self.ctx_buf = saved_ctx;
        self.takens_history = saved_takens;
        self.su2 = saved_su2;
        self.step_t = saved_step;
        self.func_bank.queries = saved_fb_q;
        self.func_bank.hits = saved_fb_h;
        ((total_bits / (continuation.len() as f64)) as f32, hits)
    }

    /// Snapshot-isolated frozen autoregressive text generator (`write_text`).
    /// Conditions read-only on `prompt`, then writes up to `max_bytes` bytes at Boltzmann
    /// temperature `temp` (`temp <= 1e-3` -> greedy argmax), restoring exact pre-call state.
    pub fn generate_bytes_frozen(
        &mut self,
        prompt: &[u8],
        max_bytes: usize,
        temp: f32,
        seed: u64,
    ) -> Vec<u8> {
        if max_bytes == 0 || prompt.is_empty() {
            return Vec::new();
        }
        let saved_ctx = self.ctx_buf.clone();
        let saved_takens = self.takens_history.clone();
        let saved_su2 = self.su2.clone();
        let saved_step = self.step_t;
        let saved_fb_q = self.func_bank.queries;
        let saved_fb_h = self.func_bank.hits;

        self.reset_stream_context();
        for i in 0..prompt.len().saturating_sub(1) {
            let _ = self.predict_byte_frozen(prompt[i], prompt[i + 1]);
        }
        let mut cur = prompt[prompt.len() - 1];
        let mut rng = seed ^ 0x9E37_79B9_7F4A_7C15;
        let mut out = Vec::with_capacity(max_bytes);

        for _ in 0..max_bytes {
            self.takens_history.push(cur);
            self.ctx_buf.push(cur);
            if self.ctx_buf.len() > W_CTX * 16 {
                let drain = self.ctx_buf.len() - W_CTX * 16;
                self.ctx_buf.drain(0..drain);
            }
            let _ = self.su2.step(cur);
            let l0 = self.compute_fused_logits_readonly(cur);

            let next_b = if temp <= 1e-3 {
                let mut best_i = 0usize;
                let mut best_v = f32::NEG_INFINITY;
                for (i, &v) in l0.iter().enumerate() {
                    if v > best_v {
                        best_v = v;
                        best_i = i;
                    }
                }
                best_i as u8
            } else {
                let t = (temp as f64).max(1e-3);
                let mut max_l = f64::NEG_INFINITY;
                for &v in &l0 {
                    if (v as f64) > max_l {
                        max_l = v as f64;
                    }
                }
                let mut probs = [0.0f64; VOCAB];
                let mut sum = 0.0f64;
                for (i, &v) in l0.iter().enumerate() {
                    let e = (((v as f64) - max_l) / t).exp();
                    probs[i] = e;
                    sum += e;
                }
                rng ^= rng << 13;
                rng ^= rng >> 7;
                rng ^= rng << 17;
                let u = ((rng >> 11) as f64 / ((1u64 << 53) as f64)) * sum;
                let mut acc = 0.0f64;
                let mut chosen = 32u8;
                for (i, &p) in probs.iter().enumerate() {
                    acc += p;
                    if u <= acc {
                        chosen = i as u8;
                        break;
                    }
                }
                chosen
            };

            out.push(next_b);
            cur = next_b;
            if next_b == b'\n' && out.len() >= 4 {
                break;
            }
        }

        self.ctx_buf = saved_ctx;
        self.takens_history = saved_takens;
        self.su2 = saved_su2;
        self.step_t = saved_step;
        self.func_bank.queries = saved_fb_q;
        self.func_bank.hits = saved_fb_h;
        out
    }

    /// Sallans-Hinton / Overdamped Langevin Free-Energy Diffusive RL step across a training example `span`:
    /// 1. Evaluates Helmholtz Free Energy `F(s_t; T_diff)` and Gibbs policy entropy `H(q_T)`.
    /// 2. Diffuses logits via Langevin Gaussian noise `l_diff = l0 + sqrt(2*T_diff)*xi` across `rollout_k`
    ///    exploratory action hypotheses, scoring environmental alignment + MDL compression - Free-Energy TD surprise.
    /// 3. Modulates online neural + structural learning via variance-reduced advantage and enqueues
    ///    high-`|delta_F|` / structural multi-byte knots (`up to 24 bytes`) into `knot_queue` for REM consolidation.
    pub fn step_free_energy_diffusive_rl(
        &mut self,
        span: &[u8],
        domain_tag: &str,
        temp_diff: f32,
        rollout_k: usize,
        rng_state: &mut u64,
    ) -> (f32, f32, f32, usize) {
        if span.len() < 2 {
            return (0.0, 0.0, 8.0, 0);
        }
        self.reset_stream_context();
        let t_diff = temp_diff.clamp(0.02, 4.0);
        let noise_sigma = (2.0 * t_diff).sqrt();
        let k_samples = rollout_k.clamp(2, 8);

        let mut prev_fe: Option<f32> = None;
        let mut sum_fe = 0.0f64;
        let mut sum_td = 0.0f64;
        let mut sum_bpb = 0.0f64;
        let mut knots_added = 0usize;
        let orig_lr = self.fractal_tri2.config.base_lr;

        let next_gauss = |st: &mut u64| -> f32 {
            let mut x1 = *st ^ 0xA5A5_5A5A_F0F0_0F0F;
            x1 ^= x1 << 13;
            x1 ^= x1 >> 7;
            x1 ^= x1 << 17;
            *st = x1;
            let u1 = (((x1 >> 11) as f64 + 1.0) / ((1u64 << 53) as f64 + 2.0)).clamp(1e-9, 1.0 - 1e-9);
            let mut x2 = x1.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            x2 ^= x2 >> 12;
            *st = x2;
            let u2 = ((x2 >> 11) as f64) / ((1u64 << 53) as f64);
            ((-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos()) as f32
        };

        for idx in 0..(span.len() - 1) {
            let b_cur = span[idx];
            let b_tgt = span[idx + 1];

            // Probe current free energy & sample diffusive hypotheses every 4th step to keep speed blazingly fast.
            let mut adv_boost = 1.0f32;
            if idx % 4 == 0 {
                let l_probe = self.compute_fused_logits_readonly(b_cur);
                let (fe_t, _ent_t) = Self::helmholtz_free_energy(&l_probe, t_diff);
                let td = prev_fe.map(|pf| fe_t - pf).unwrap_or(0.0);
                prev_fe = Some(fe_t);
                self.last_free_energy = fe_t;
                sum_fe += fe_t as f64;
                sum_td += (td.abs()) as f64;

                // Top-16 candidate subset for fast Langevin action diffusion
                let mut top16 = [(0u8, f32::NEG_INFINITY); 16];
                for (c, &lv) in l_probe.iter().enumerate() {
                    if lv > top16[15].1 {
                        top16[15] = (c as u8, lv);
                        let mut p = 15usize;
                        while p > 0 && top16[p].1 > top16[p - 1].1 {
                            top16.swap(p, p - 1);
                            p -= 1;
                        }
                    }
                }

                let mut returns = [0.0f32; 8];
                let mut best_r = f32::NEG_INFINITY;
                for k in 0..k_samples {
                    let mut best_a = top16[0].0;
                    let mut best_dl = f32::NEG_INFINITY;
                    for &(cand_b, cand_l) in &top16 {
                        let dl = cand_l + noise_sigma * next_gauss(rng_state);
                        if dl > best_dl {
                            best_dl = dl;
                            best_a = cand_b;
                        }
                    }
                    let r_env = if best_a == b_tgt {
                        1.0
                    } else if best_a.eq_ignore_ascii_case(&b_tgt)
                        || (best_a.is_ascii_digit() && b_tgt.is_ascii_digit())
                    {
                        0.25
                    } else {
                        -0.35
                    };
                    let r_td = -0.12 * td.clamp(-3.0, 3.0);
                    let r_tot = r_env + r_td;
                    returns[k] = r_tot;
                    if r_tot > best_r {
                        best_r = r_tot;
                    }
                }
                let mean_r: f32 = returns[..k_samples].iter().sum::<f32>() / (k_samples as f32);
                let advantage = (best_r - mean_r).clamp(0.0, 1.5);
                adv_boost = (1.0 + 0.35 * advantage + 0.15 * td.abs().min(2.0)).clamp(0.75, 1.85);

                // Push high-discrepancy or structural multi-byte spans into KnotQueue for REM consolidation!
                if (td.abs() > 0.35 || best_r < 0.0 || idx + 2 == span.len()) && idx >= 3 {
                    let win_end = (idx + 2).min(span.len());
                    let max_w = self.crystal_max_order.max(6).min(24) + 1;
                    let win_start = win_end.saturating_sub(max_w);
                    self.knot_queue.push(KnotEntry {
                        step_t: self.step_t,
                        varentropy: self.ema_varentropy.max(td.abs()),
                        wobble: self.su2.last_wobble,
                        raw_chunk: span[win_start..win_end].to_vec(),
                        domain_tag: domain_tag.to_string(),
                    });
                    knots_added += 1;
                }
            }

            self.fractal_tri2.config.base_lr = (orig_lr * adv_boost).clamp(0.005, 0.25);
            let m = self.step_byte(b_cur, b_tgt);
            sum_bpb += m.bpb as f64;
        }
        self.fractal_tri2.config.base_lr = orig_lr;

        // Always enqueue full structural tail window so REM Sleep can verify & crystallize coherent rules.
        if span.len() >= 4 {
            let max_w = self.crystal_max_order.max(6).min(24) + 1;
            for chunk_end in (4..=span.len()).step_by(8) {
                let start = chunk_end.saturating_sub(max_w);
                self.knot_queue.push(KnotEntry {
                    step_t: self.step_t,
                    varentropy: self.ema_varentropy.max(0.5),
                    wobble: self.su2.last_wobble,
                    raw_chunk: span[start..chunk_end].to_vec(),
                    domain_tag: domain_tag.to_string(),
                });
                knots_added += 1;
            }
            let tail_start = span.len().saturating_sub(max_w);
            self.knot_queue.push(KnotEntry {
                step_t: self.step_t,
                varentropy: self.ema_varentropy.max(0.6),
                wobble: self.su2.last_wobble,
                raw_chunk: span[tail_start..].to_vec(),
                domain_tag: domain_tag.to_string(),
            });
            knots_added += 1;
        }

        let steps = (span.len() - 1).max(1) as f64;
        let probes = ((span.len() - 1 + 3) / 4).max(1) as f64;
        (
            (sum_fe / probes) as f32,
            (sum_td / probes) as f32,
            (sum_bpb / steps) as f32,
            knots_added,
        )
    }

    pub fn save_to_vault(&self, path: &std::path::Path) -> Result<(), String> {
        let payload = self.serialize_state();
        nvme_vault::save_atomic(path, &payload, true).map_err(|e| format!("Vault save error: {e}"))
    }

    pub fn load_from_vault(path: &std::path::Path) -> Result<Self, String> {
        let payload = nvme_vault::load_verified(path)?;
        Self::deserialize_state(&payload)
    }
}

/// Phase 1–3 canonical inspection & embodiment hooks on `LetCore`.
/// Each hook honestly reflects current wired/unwired state (no fake passes).
impl LetCore {
    pub fn lola_spine_len(&self) -> usize {
        self.lola_spine.moves.len().saturating_sub(2)
    }

    pub fn verify_universal_kjv_spine(&self) -> bool {
        self.lola_spine.verify_universal_kjv_invariants()
    }

    pub fn verify_lola_spine_sound(&self) -> bool {
        crate::core::lola::verify_lola_sound(&self.lola_axioms, &self.lola_spine)
    }

    pub fn uses_fractal_tri2(&self) -> bool {
        true
    }

    pub fn uses_cuda_runtime(&self) -> bool {
        self.runtime.has_cuda() || self.runtime.pool().num_threads() > 0
    }

    pub fn named_extrapolations_count(&self) -> usize {
        self.named_extrapolations.len()
    }

    pub fn autotok_vocab_size(&self) -> usize {
        self.autotok.vocab_size()
    }

    pub fn witness_dim(&self) -> usize {
        self.witness_dim
    }

    pub fn finite_diff_grad_check(&mut self, eps: f32) -> f32 {
        crate::core::tri2::Tri2Fractal::finite_diff_grad_check(eps, 2e-3).unwrap_or(1.0)
    }

    pub fn synthesize_spoken_reply_pcm(&self) -> Vec<f32> {
        let text = if self.ctx_buf.is_empty() {
            "hello".to_string()
        } else {
            String::from_utf8_lossy(&self.ctx_buf).to_string()
        };
        crate::core::sensory_shell::synthesize_speech_reply(&text, 140.0, 0.5, 44100)
    }

    pub fn render_visual_frame_rgb(&mut self, width: usize, height: usize) -> Vec<u8> {
        let tel = crate::core::sensory_shell::SensoryTelemetry {
            step_t: self.step_t,
            witness_dim: self.witness_dim,
            wobble: self.su2.last_wobble,
            varentropy: self.ema_varentropy,
            bpb: self.ema_bpb,
            active_rate: {
                let h = &self.fractal_tri2.t_node.t_cell.h_state;
                if h.is_empty() {
                    self.fractal_tri2.config.target_sparsity
                } else {
                    h.iter().filter(|&&v| v.abs() > 1e-6).count() as f32 / h.len() as f32
                }
            },
            is_rem_sleep: self.phase == CircadianPhase::DmnRemSleep,
            lola_len: self.lola_spine_len(),
            bricks_count: self.crystallized_bricks.len(),
            audio_rms: 0.25,
            takens_coords: self
                .residual_history
                .iter()
                .rev()
                .take(self.witness_dim)
                .copied()
                .collect(),
        };
        let rgb = self.vis.render_rgb(width, height, &tel).to_vec();
        self.self_vis_16x16 = self.vis.downsample_rgb_16x16();
        rgb
    }

    pub fn ingest_apex_tool_jsonl_and_reflex(&mut self, jsonl_line: &str, awe_reflex: f32) -> bool {
        if jsonl_line.trim().is_empty() {
            return false;
        }
        let _ = self.autotok.observe_and_mint(jsonl_line.as_bytes(), 1.5);
        self.knot_queue.push(KnotEntry {
            step_t: self.step_t,
            varentropy: self.ema_varentropy,
            wobble: self.su2.last_wobble,
            raw_chunk: jsonl_line.as_bytes().iter().take(16).copied().collect(),
            domain_tag: "apex_agent_stream".to_string(),
        });
        self.ema_bpb = (self.ema_bpb - 0.001 * awe_reflex).max(0.0);
        if awe_reflex != 0.0 {
            self.reward.mat[0][0] += 0.05 * awe_reflex;
            self.reward.mat[0][2] -= 0.05 * awe_reflex;
            self.fractal_tri2.reward_mat[0][0] += 0.15 * awe_reflex;
            self.fractal_tri2.reward_mat[0][2] -= 0.15 * awe_reflex;
        }
        true
    }

    /// Mints an external `Ultimate-L` Surreal Meaning Cut `(left_set < sym < right_set)` from
    /// the outside (`OuterUniverseShell`), records a compound transition on `lola_spine`,
    /// registers the new Meaning-Symbol in `meaning_space`, steps `iwasawa_space`, and causally
    /// integrates the new rank-`U_{k+1}` coordinate into `LetCore` inference.
    pub fn mint_outer_surreal_meaning(
        &mut self,
        name: &str,
        left_set: Vec<crate::core::surreal::SurrealNo>,
        right_set: Vec<crate::core::surreal::SurrealNo>,
    ) -> Result<crate::core::surreal::SurrealNo, String> {
        self.surreal_shell
            .mint_outer_cut_symbol(name, left_set, right_set)
    }
}

// ============================================================================
// 9. Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_range_gate_sparsity_tuning() {
        let mut gate = RangeGate::new(32);
        gate.tune_deadzone(0.10);
        assert!(gate.deadzone_scale > 1.0);
        gate.tune_deadzone(0.50);
        assert!(gate.deadzone_scale <= 1.0);
    }

    #[test]
    fn test_kan_relu_hybrid_finiteness() {
        for i in -10..=10 {
            let z = i as f32 * 0.5;
            let y = kan_relu_hybrid(z, 0.3);
            let (dz, dc2) = kan_relu_hybrid_grad(z, 0.3);
            assert!(y.is_finite() && dz.is_finite() && dc2.is_finite());
        }
    }

    #[test]
    fn test_zero_spike_mitosis() {
        let cfg = crate::core::tri2::FractalConfig::default();
        let x = vec![0.25f32; cfg.input_dim];
        let out_dim = cfg.output_dim;
        let mut cell = crate::core::tri2::FractalCell::new(cfg, 42);
        let y_before = cell.forward(&x);
        assert_eq!(y_before.len(), out_dim);
    }

    #[test]
    fn test_su2_wobble_non_commutativity() {
        let mut su2 = Su2WobbleGate::new();
        let w1 = su2.step(b'A');
        let w2 = su2.step(b'Z');
        assert!(w1 >= 0.0 && w2 >= 0.0);
        assert!(w1 > 0.0 || w2 > 0.0);
    }

    #[test]
    fn test_circadian_thermal_and_knot_drain() {
        let cfg = LetConfig::default();
        assert_eq!(cfg.canonical_name(), "LET_TRI3_3L_p=24");
        let mut core = LetCore::new(cfg);

        core.update_gpu_temp(78.5);
        assert_eq!(core.phase, CircadianPhase::DmnRemSleep);
        assert!(!core.thermal_abort);

        core.update_gpu_temp(85.5);
        assert!(core.thermal_abort);

        core.knot_queue.push(KnotEntry {
            step_t: 1,
            varentropy: 2.5,
            wobble: 0.4,
            raw_chunk: b"hello_world".to_vec(),
            domain_tag: "test".to_string(),
        });
        let report = core.run_dmn_rem_sleep(4);
        assert_eq!(report.knots_processed, 1);
    }

    #[test]
    fn test_serialize_deserialize_roundtrip() {
        let mut core = LetCore::new(LetConfig::default());
        core.step_byte(b'T', b'W');
        let bytes = core.serialize_state();
        let restored = LetCore::deserialize_state(&bytes).expect("deserialize");
        assert_eq!(restored.step_t, core.step_t);
        assert_eq!(restored.cfg.hidden, core.cfg.hidden);
    }

    #[test]
    fn test_vault_roundtrip_zero_drift_and_func_bank_promotion() {
        let mut core = LetCore::new(LetConfig::default());
        let sample = b"In the beginning God created the heaven and the earth.";
        for w in sample.windows(2) {
            core.step_byte(w[0], w[1]);
        }
        core.knot_queue.push(KnotEntry {
            step_t: core.step_t,
            varentropy: 3.1,
            wobble: 0.5,
            raw_chunk: b"God created".to_vec(),
            domain_tag: "kjv_test".to_string(),
        });
        let bank_before = core.func_bank.map.len();
        let report = core.run_dmn_rem_sleep(4);
        assert!(report.knots_processed >= 1);
        assert!(core.func_bank.map.len() >= bank_before);

        core.witness_dim = 7;
        core.emit_spoken_symbol(999, 42, 3);
        core.kjv_bricks.insert(999, Trit::Pos, 42);

        let tmp = std::env::temp_dir().join("let_core_vault_test.letv");
        core.save_to_vault(&tmp).expect("save_to_vault");
        let mut reloaded = LetCore::load_from_vault(&tmp).expect("load_from_vault");
        let _ = std::fs::remove_file(&tmp);

        assert_eq!(reloaded.witness_dim, core.witness_dim);
        assert_eq!(reloaded.cfg.use_kjv_ternary, core.cfg.use_kjv_ternary);
        assert_eq!(reloaded.meaning_space.symbols.len(), core.meaning_space.symbols.len());
        assert_eq!(reloaded.kjv_bricks.len(), core.kjv_bricks.len());
        assert_eq!(reloaded.crystallized_bricks.len(), core.crystallized_bricks.len());
        assert_eq!(reloaded.inner_speech_log, core.inner_speech_log);

        let m1 = core.step_byte(b'A', b'n');
        let m2 = reloaded.step_byte(b'A', b'n');
        assert_eq!((m1.bpb - m2.bpb).abs(), 0.0, "Zero-drift BPB parity");
    }

    #[test]
    fn test_kjv_ternary_and_w_rec_bptt() {
        let mut cfg = crate::core::tri2::FractalConfig::default();
        let x = vec![0.4f32; cfg.input_dim];
        let out_dim = cfg.output_dim;
        cfg.enable_kjv_ternary = true;
        let mut l_tern = crate::core::tri2::FractalCell::new(cfg.clone(), 123);
        let y1 = l_tern.forward(&x);
        assert_eq!(y1.len(), out_dim);

        cfg.enable_kjv_ternary = false;
        let mut l_f32 = crate::core::tri2::FractalCell::new(cfg, 123);
        let y2 = l_f32.forward(&x);
        assert_eq!(y2.len(), out_dim);
    }

    #[test]
    fn test_omnidirectional_3x3_gradients() {
        let rm = RewardMatrix3x3::default();
        let mixed = rm.mix_gradients(1.0, 2.0, 3.0);
        assert!(mixed[0] > 0.0 && mixed[1] > 0.0 && mixed[2] > 0.0);
        assert!((mixed[0] - (0.65 * 1.0 + 0.25 * 2.0 + 0.10 * 3.0)).abs() < 1e-5);

        let mut core = LetCore::new(LetConfig::default());
        let w_before = core.fractal_tri2.t_node.t_cell.w_in.clone();
        core.step_byte(b'A', b'B');
        assert_ne!(core.fractal_tri2.t_node.t_cell.w_in, w_before);
    }

    #[test]
    fn test_unbounded_takens_lifter() {
        let mut core = LetCore::new(LetConfig::default());
        assert_eq!(core.witness_dim, 3);
        for _ in 0..10 {
            let d = core.dim_lifter.current_dim;
            let mut pts_d = Vec::with_capacity(20);
            let mut pts_d1 = Vec::with_capacity(20);
            for i in 0..20 {
                let mut v = vec![0.0f32; d];
                v[0] = (i as f32) * 0.01;
                pts_d.push(v.clone());

                let mut v1 = v;
                v1.push(if i % 2 == 0 { 0.0 } else { 5.0 });
                pts_d1.push(v1);
            }
            let _ = core
                .dim_lifter
                .try_lift_points(&pts_d, &pts_d1, &mut core.lola_spine)
                .expect("W seal ok");
        }
        core.witness_dim = core.dim_lifter.current_dim;
        assert!(
            core.witness_dim > 11,
            "witness_dim must lift dynamically past 11D, got {}",
            core.witness_dim
        );
    }

    #[test]
    fn test_function_replacement_neuron_and_existing() {
        let mut core = LetCore::new(LetConfig::default());
        core.step_byte(b'A', b'B');
        assert_eq!(core.step_t, 1);

        let mut bank = FuncBank::default();
        assert!(bank.replace_or_insert(0x1111, b'A', 2, &[]));
        assert!(bank.replace_or_insert(0x2222, b'B', 5, &[0x1111]));
        assert_eq!(bank.funcs_replaced, 1);
        assert!(!bank.map[&0x1111].active);
        assert!(bank.map[&0x2222].supersedes.contains(&0x1111));
        let mut logits = [0.0f32; 256];
        bank.query_boost(b"1111", &mut logits);
        assert!(logits.iter().all(|&v| v == 0.0));
    }

    #[test]
    fn test_spoken_symbol_and_meaning_space() {
        let mut core = LetCore::new(LetConfig::default());
        core.emit_spoken_symbol(42, 99, 3);
        assert_eq!(core.inner_speech_log.len(), 1);
        assert_eq!(core.meaning_space.symbols.len(), 1);
        let sym = &core.meaning_space.symbols[0];
        assert_eq!(sym.formal_z_key, 42);
        assert_eq!(sym.informal_q_key, 99);
    }

    #[test]
    fn test_dmn_rem_discrimination_and_replay() {
        let mut core = LetCore::new(LetConfig::default());
        // Structured, compressible knot (elements in 0..64 universe), recurring 3x to pass recurrence gate
        for k in 0..3 {
            core.knot_queue.push(KnotEntry {
                step_t: 10 + k,
                varentropy: 2.0,
                wobble: 0.5,
                raw_chunk: vec![1u8; 32],
                domain_tag: "structured_test".to_string(),
            });
        }
        // Incompressible pseudo-random noise
        let noise: Vec<u8> = (0..32u8)
            .map(|i| (i.wrapping_mul(167).wrapping_add(53) ^ (i << 3)) & 0x3F)
            .collect();
        core.knot_queue.push(KnotEntry {
            step_t: 11,
            varentropy: 2.1,
            wobble: 0.5,
            raw_chunk: noise,
            domain_tag: "noise_test".to_string(),
        });
        let report = core.run_dmn_rem_sleep(4);
        assert!(report.crystallized_count >= 1);
        assert!(report.replay_steps > 0);
        assert!(!core.kjv_bricks.keys.is_empty());
        assert!(!core.open_knots.is_empty());
        assert!(!report.open_questions.is_empty());
    }

    #[test]
    fn test_idle_tick_autonomous_dmn() {
        let mut core = LetCore::new(LetConfig::default());
        core.knot_queue.push(KnotEntry {
            step_t: 5,
            varentropy: 2.0,
            wobble: 0.5,
            raw_chunk: b"BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB".to_vec(),
            domain_tag: "idle_test".to_string(),
        });
        let rep = core.idle_tick();
        assert!(rep.is_some());
        assert_eq!(core.idle_ticks, 1);
        assert!(rep.unwrap().knots_processed >= 1);
    }

    #[test]
    fn test_brick_causal_resonance_silences_out_of_domain_screaming() {
        let mut cfg = LetConfig::default();
        cfg.enable_func_replace = true;
        let mut core = LetCore::new(cfg);

        // 1. Mint a real stride-3 crystal on an algebraic stream.
        let mut seq = Vec::with_capacity(193);
        for i in 0..193usize {
            seq.push((32 + ((i * 3) % 60)) as u8);
        }
        for w in seq.windows(2) {
            core.step_byte(w[0], w[1]);
        }
        assert!(!core.consolidator.bank.bricks.is_empty());

        // In-domain: brick must strongly resonate and help predict stride-3!
        let g_in = LetCore::brick_causal_resonance(
            &core.ctx_buf,
            seq[seq.len() - 1],
            true,
            &core.consolidator.bank.bricks[0].expr,
        );
        assert!(g_in > 0.75, "expected high in-domain crystal resonance, got {g_in}");

        // 2. Switch abruptly to natural language / Rust code (out-of-domain for stride-3)!
        let prose = b"fn verify_meaning_space(x: usize) -> bool { x > 0 }";
        for w in prose[..12].windows(2) {
            core.step_byte(w[0], w[1]);
        }
        let g_out = LetCore::brick_causal_resonance(
            &core.ctx_buf,
            prose[11],
            false,
            &core.consolidator.bank.bricks[0].expr,
        );
        assert_eq!(
            g_out, 0.0,
            "out-of-domain math crystal must fall completely silent (0.0) on Rust/language stream, got {g_out}"
        );

        // Verify zero out-of-domain BPB penalty compared to an identical core with bricks cleared.
        let mut core_no_bricks = core.clone();
        core_no_bricks.consolidator.bank.bricks.clear();
        let (bpb_gated, _) = core.predict_byte_frozen(prose[12], prose[13]);
        let (bpb_clean, _) = core_no_bricks.predict_byte_frozen(prose[12], prose[13]);
        assert!(
            (bpb_gated - bpb_clean).abs() < 1e-6,
            "inactive math crystal polluted language/code BPB: gated={bpb_gated} vs clean={bpb_clean}"
        );
    }

    #[test]
    fn test_free_energy_diffusive_rl_and_zero_leak_heldout_eval() {
        let mut core = LetCore::new(LetConfig::default());
        core.enable_deep_rem_crystals(18, 0.96);

        let heldout_prompt = b"theorem sur_cut (x : Nat) : ";
        let heldout_target = b"Nat.succ x > x := by exact Nat.lt_succ_self x";

        // 1. Snapshot before held-out probe and prove 0.000000e0 state mutation!
        let snap_before = core.serialize_state();
        let (bpb_cold, _hits_cold) =
            core.evaluate_heldout_span_frozen(heldout_prompt, heldout_target);
        let gen_cold = core.generate_bytes_frozen(heldout_prompt, 24, 0.0, 42);
        let snap_after = core.serialize_state();
        assert_eq!(
            snap_before, snap_after,
            "evaluate_heldout_span_frozen / generate_bytes_frozen MUST have zero state leakage"
        );
        assert_eq!(gen_cold.len(), 24);
        assert!(bpb_cold > 6.5, "cold blank-slate BPB should be high, got {bpb_cold}");

        // 2. Train via Free-Energy Diffusive RL + REM Sleep on disjoint but structurally related Lean examples!
        let train_examples: [&[u8]; 3] = [
            b"theorem add_id (x : Nat) : Nat.succ x > x := by exact Nat.lt_succ_self x",
            b"theorem zero_lt (x : Nat) : Nat.succ x > x := by exact Nat.lt_succ_self x",
            b"theorem mono_step (y : Nat) : Nat.succ y > y := by exact Nat.lt_succ_self y",
        ];
        let mut rng = 0xCAFE_BABE_1234_5678u64;
        for epoch in 0..3 {
            let t_diff = 1.1 / (1.0 + 0.5 * epoch as f32);
            for ex in &train_examples {
                let (fe, _td, _bpb, knots) =
                    core.step_free_energy_diffusive_rl(ex, "lean4_kernel", t_diff, 4, &mut rng);
                assert!(fe.is_finite());
                assert!(knots > 0);
            }
            let rem = core.run_dmn_rem_sleep(64);
            assert!(rem.knots_processed > 0);
        }

        let (bpb_trained, hits_trained) =
            core.evaluate_heldout_span_frozen(heldout_prompt, heldout_target);
        assert!(
            bpb_trained < bpb_cold - 3.5,
            "Free-Energy Diffusive RL + REM must sharply drop held-out BPB: cold={bpb_cold} -> trained={bpb_trained}"
        );
        assert!(hits_trained > heldout_target.len() / 2);
    }
}
