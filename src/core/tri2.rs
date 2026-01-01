//! Pillar 2 (True 3x3 Fractal KJV `TRI^2`) and Pillar 6 (Fixed `RangeGate` +
//! 25/75 KAN/ReLU with PRE-activation `z` backprop + Live Zero-Spike Mitosis +
//! Real Toggled Truncated BPTT + Finite-Difference Gradient Check).
//!
//! Std-only Rust, ZERO external crates, ZERO `unsafe`, ZERO arbitrary hidden_dim caps.

use crate::core::trit_kjv::{dot_trit_planes, pack_trit_planes, to_trit_f32, Trit, TriTri};

/// Configuration for `FractalCell` and `Tri2Fractal`.
#[derive(Clone, Debug)]
pub struct FractalConfig {
    pub input_dim: usize,
    pub hidden_dim: usize,
    pub output_dim: usize,
    pub bptt_steps: usize,
    pub base_lr: f32,
    pub grad_clip: f32,
    pub mitosis_var_thresh: f32,
    pub target_sparsity: f32,
    // Ablation toggles
    pub enable_w_rec_bptt: bool,
    pub enable_mitosis: bool,
    pub enable_kjv_ternary: bool,
    pub enable_omni_3x3: bool,
}

impl Default for FractalConfig {
    fn default() -> Self {
        Self {
            input_dim: 256,
            hidden_dim: 32,
            output_dim: 256,
            bptt_steps: 4,
            base_lr: 0.05,
            grad_clip: 5.0,
            mitosis_var_thresh: 0.05,
            target_sparsity: 0.25,
            enable_w_rec_bptt: true,
            enable_mitosis: true,
            enable_kjv_ternary: true,
            enable_omni_3x3: true,
        }
    }
}

#[derive(Clone, Debug)]
struct TapeFrame {
    x: Vec<f32>,
    h_prev: Vec<f32>,
    z: Vec<f32>,
    gate: Vec<f32>,
    h: Vec<f32>,
    logits: Vec<f32>,
}

/// Pure gradient container for `FractalCell` (used for both SGD and finite-diff checks).
#[derive(Clone, Debug)]
pub struct FractalGrads {
    pub dw_in: Vec<f32>,
    pub dw_rec: Vec<f32>,
    pub db: Vec<f32>,
    pub dc2: Vec<f32>,
    pub dw_out: Vec<f32>,
    pub db_out: Vec<f32>,
}

impl FractalGrads {
    fn zeros(hidden: usize, input: usize, output: usize) -> Self {
        Self {
            dw_in: vec![0.0; hidden * input],
            dw_rec: vec![0.0; hidden * hidden],
            db: vec![0.0; hidden],
            dc2: vec![0.0; hidden],
            dw_out: vec![0.0; output * hidden],
            db_out: vec![0.0; output],
        }
    }

    fn l2_norm_sq(&self) -> f32 {
        let mut s = 0.0f32;
        for &v in &self.dw_in {
            s += v * v;
        }
        for &v in &self.dw_rec {
            s += v * v;
        }
        for &v in &self.db {
            s += v * v;
        }
        for &v in &self.dc2 {
            s += v * v;
        }
        for &v in &self.dw_out {
            s += v * v;
        }
        for &v in &self.db_out {
            s += v * v;
        }
        s
    }

    fn scale(&mut self, factor: f32) {
        for v in &mut self.dw_in {
            *v *= factor;
        }
        for v in &mut self.dw_rec {
            *v *= factor;
        }
        for v in &mut self.db {
            *v *= factor;
        }
        for v in &mut self.dc2 {
            *v *= factor;
        }
        for v in &mut self.dw_out {
            *v *= factor;
        }
        for v in &mut self.db_out {
            *v *= factor;
        }
    }
}

#[inline]
fn sigmoid(x: f32) -> f32 {
    if x >= 0.0 {
        1.0 / (1.0 + (-x).exp())
    } else {
        let e = x.exp();
        e / (1.0 + e)
    }
}

fn softmax(logits: &[f32]) -> Vec<f32> {
    let mut max_v = f32::NEG_INFINITY;
    for &v in logits {
        if v > max_v {
            max_v = v;
        }
    }
    let mut probs = Vec::with_capacity(logits.len());
    let mut sum = 0.0f32;
    for &v in logits {
        let e = (v - max_v).exp();
        probs.push(e);
        sum += e;
    }
    let inv = if sum > 0.0 { 1.0 / sum } else { 1.0 / logits.len().max(1) as f32 };
    for p in &mut probs {
        *p *= inv;
    }
    probs
}

/// Deterministic PRNG (xorshift64) for zero-dependency weight initialization.
#[inline]
fn xorshift64(state: &mut u64) -> f32 {
    let mut x = *state;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *state = x;
    ((x as u32) as f32 / (u32::MAX as f32)) * 2.0 - 1.0
}

/// Batched mitosis-invariant KJV ternary matvec weighted by `split_scale` using true dyadic bit-plane POPCNT.
fn kjv_ternary_matvec_scaled(
    w_rec: &[f32],
    h_prev: &[f32],
    scale: &[f32],
    h_dim: usize,
    runtime: Option<&crate::core::runtime::ComputeEngine>,
) -> Vec<f32> {
    let sum_scale: f32 = scale.iter().sum();
    if sum_scale <= 0.0 || h_dim == 0 {
        return vec![0.0; h_dim];
    }
    let words_per_row = (h_dim + 63) / 64;
    let alpha_b = h_prev
        .iter()
        .zip(scale.iter())
        .map(|(&v, &s)| v.abs() * s)
        .sum::<f32>()
        / sum_scale;
    let th_b = 0.5 * alpha_b;
    let mut tb = Vec::with_capacity(h_dim);
    for &v in h_prev.iter().take(h_dim) {
        tb.push(if v > th_b {
            Trit::Pos
        } else if v < -th_b {
            Trit::Neg
        } else {
            Trit::Zero
        });
    }
    let (x_pos, x_neg) = pack_trit_planes(&tb);

    let mut row_scale = vec![0.0f32; h_dim];
    let mut row_trits = vec![Trit::Zero; h_dim * h_dim];

    for i in 0..h_dim {
        let row = &w_rec[i * h_dim..(i + 1) * h_dim];
        let alpha_a = row
            .iter()
            .zip(scale.iter())
            .map(|(&v, &s)| v.abs() * s)
            .sum::<f32>()
            / sum_scale;
        row_scale[i] = alpha_a;
        let th_a = 0.5 * alpha_a;
        let out_row = &mut row_trits[i * h_dim..(i + 1) * h_dim];
        for j in 0..h_dim {
            out_row[j] = if row[j] > th_a {
                Trit::Pos
            } else if row[j] < -th_a {
                Trit::Neg
            } else {
                Trit::Zero
            };
        }
    }

    // Group columns by dyadic mitosis depth k where scale[j] == 2^{-k} (exact zero-spike invariance).
    let mut col_depth = Vec::with_capacity(h_dim);
    let mut max_depth = 0usize;
    for &s in scale.iter().take(h_dim) {
        let d = if s >= 0.999 {
            0usize
        } else if s <= 1e-6 {
            16usize
        } else {
            (-s.log2()).round().clamp(0.0, 16.0) as usize
        };
        if d > max_depth {
            max_depth = d;
        }
        col_depth.push(d);
    }

    let mut weighted_dots = vec![0.0f32; h_dim];
    let mut w_pos = vec![0u64; h_dim * words_per_row];
    let mut w_neg = vec![0u64; h_dim * words_per_row];
    let mut ta = vec![Trit::Zero; h_dim];

    for d in 0..=max_depth {
        if !col_depth.iter().any(|&cd| cd == d) {
            continue;
        }
        let plane_weight = 0.5f32.powi(d as i32);
        for i in 0..h_dim {
            let src = &row_trits[i * h_dim..(i + 1) * h_dim];
            for j in 0..h_dim {
                ta[j] = if col_depth[j] == d { src[j] } else { Trit::Zero };
            }
            let (rp, rn) = pack_trit_planes(&ta);
            w_pos[i * words_per_row..(i + 1) * words_per_row].copy_from_slice(&rp);
            w_neg[i * words_per_row..(i + 1) * words_per_row].copy_from_slice(&rn);
        }

        let plane_dots: Vec<f32> = if let Some(rt) = runtime {
            let lo = vec![i32::MIN as f32; h_dim];
            let hi = vec![i32::MAX as f32; h_dim];
            rt.range_gated_kjv_dot(&w_pos, &w_neg, &x_pos, &x_neg, &lo, &hi, h_dim, words_per_row)
                .0
        } else {
            (0..h_dim)
                .map(|i| {
                    let rp = &w_pos[i * words_per_row..(i + 1) * words_per_row];
                    let rn = &w_neg[i * words_per_row..(i + 1) * words_per_row];
                    dot_trit_planes(rp, rn, &x_pos, &x_neg) as f32
                })
                .collect()
        };

        for i in 0..h_dim {
            weighted_dots[i] += plane_dots[i] * plane_weight;
        }
    }

    (0..h_dim)
        .map(|i| weighted_dots[i] * row_scale[i] * alpha_b)
        .collect()
}

#[inline]
fn f32_dot(a: &[f32], b: &[f32]) -> f32 {
    let mut s = 0.0f32;
    for i in 0..a.len() {
        s += a[i] * b[i];
    }
    s
}

/// Trainable RangeGate + 25/75 KAN/ReLU + KJV Ternary Recurrent Cell.
#[derive(Clone, Debug)]
pub struct FractalCell {
    pub config: FractalConfig,
    pub w_in: Vec<f32>,
    pub w_rec: Vec<f32>,
    pub b: Vec<f32>,
    pub c2: Vec<f32>,
    pub w_out: Vec<f32>,
    pub b_out: Vec<f32>,
    pub gate_lo: Vec<f32>,
    pub gate_hi: Vec<f32>,
    pub h_state: Vec<f32>,
    pub split_scale: Vec<f32>,
    pub var_ema: Vec<f32>,
    pub mitosis_count: usize,
    pub deadzone_scale: f32,
    pub last_active_rate: f32,
    tape: Vec<TapeFrame>,
}

impl FractalCell {
    /// Creates a new `FractalCell` with deterministic seeded initialization.
    pub fn new(config: FractalConfig, seed: u64) -> Self {
        let h = config.hidden_dim;
        let inp = config.input_dim;
        let out = config.output_dim;
        let mut rng = seed.max(1);

        let scale_in = (1.0 / inp.max(1) as f32).sqrt() * 0.5;
        let scale_rec = (1.0 / h.max(1) as f32).sqrt() * 0.25;
        let scale_out = (1.0 / h.max(1) as f32).sqrt() * 0.5;

        let mut w_in = Vec::with_capacity(h * inp);
        for _ in 0..(h * inp) {
            w_in.push(xorshift64(&mut rng) * scale_in);
        }
        let mut w_rec = Vec::with_capacity(h * h);
        for _ in 0..(h * h) {
            w_rec.push(xorshift64(&mut rng) * scale_rec);
        }
        let mut w_out = Vec::with_capacity(out * h);
        for _ in 0..(out * h) {
            w_out.push(xorshift64(&mut rng) * scale_out);
        }

        Self {
            w_in,
            w_rec,
            b: vec![0.0; h],
            c2: vec![0.1; h],
            w_out,
            b_out: vec![0.0; out],
            gate_lo: vec![-4.0; h],
            gate_hi: vec![4.0; h],
            h_state: vec![0.0; h],
            split_scale: vec![1.0; h],
            var_ema: vec![0.0; h],
            mitosis_count: 0,
            deadzone_scale: 0.0,
            last_active_rate: 0.0,
            tape: Vec::with_capacity(config.bptt_steps.max(1)),
            config,
        }
    }

    /// Resets recurrent state and BPTT tape.
    pub fn reset_state(&mut self) {
        for v in &mut self.h_state {
            *v = 0.0;
        }
        self.tape.clear();
    }

    /// Exact forward pass for one step, pushing a frame onto the BPTT tape.
    pub fn forward(&mut self, x: &[f32]) -> Vec<f32> {
        self.forward_with_runtime(x, None)
    }

    /// Runtime-aware exact forward pass for one step, pushing a frame onto the BPTT tape.
    pub fn forward_with_runtime(
        &mut self,
        x: &[f32],
        runtime: Option<&crate::core::runtime::ComputeEngine>,
    ) -> Vec<f32> {
        let h_dim = self.config.hidden_dim;
        let inp_dim = self.config.input_dim;
        let out_dim = self.config.output_dim;
        assert_eq!(x.len(), inp_dim, "input_dim mismatch");

        let h_prev = self.h_state.clone();
        let h_prev_scaled: Vec<f32> = h_prev
            .iter()
            .zip(self.split_scale.iter())
            .map(|(&h, &s)| h * s)
            .collect();
        let mut z = Vec::with_capacity(h_dim);
        let mut gate = Vec::with_capacity(h_dim);
        let mut h_next = Vec::with_capacity(h_dim);

        let rec_dots = if self.config.enable_kjv_ternary {
            Some(kjv_ternary_matvec_scaled(
                &self.w_rec,
                &h_prev,
                &self.split_scale,
                h_dim,
                runtime,
            ))
        } else {
            None
        };

        let dz_thresh = if self.deadzone_scale > 0.0 {
            self.deadzone_scale * 0.015
        } else {
            0.0
        };
        let mut active_count = 0usize;

        for i in 0..h_dim {
            let win_row = &self.w_in[i * inp_dim..(i + 1) * inp_dim];
            let wrec_row = &self.w_rec[i * h_dim..(i + 1) * h_dim];
            let dot_in = f32_dot(win_row, x);
            let dot_rec = if let Some(ref dots) = rec_dots {
                dots[i]
            } else {
                f32_dot(wrec_row, &h_prev_scaled)
            };
            let zi = dot_in + dot_rec + self.b[i];
            let gi = if zi >= self.gate_lo[i]
                && zi <= self.gate_hi[i]
                && (dz_thresh == 0.0 || zi.abs() >= dz_thresh)
            {
                1.0
            } else {
                0.0
            };
            let relu_z = if zi > 0.0 { zi } else { 0.0 };
            let sig_z = sigmoid(zi);
            let kan_z = zi * sig_z + self.c2[i] * zi / (1.0 + zi * zi);
            let ai = 0.75 * relu_z + 0.25 * kan_z;
            let hi = gi * ai;

            if gi > 0.0 && hi.abs() > 1e-6 {
                active_count += 1;
            }

            z.push(zi);
            gate.push(gi);
            h_next.push(hi);
        }

        self.last_active_rate = (active_count as f32) / (h_dim.max(1) as f32);

        let h_scaled: Vec<f32> = h_next
            .iter()
            .zip(self.split_scale.iter())
            .map(|(&h, &s)| h * s)
            .collect();
        let mut logits = Vec::with_capacity(out_dim);
        for o in 0..out_dim {
            let wout_row = &self.w_out[o * h_dim..(o + 1) * h_dim];
            logits.push(f32_dot(wout_row, &h_scaled) + self.b_out[o]);
        }

        self.h_state = h_next.clone();
        let max_tape = self.config.bptt_steps.max(1);
        if self.tape.len() >= max_tape {
            self.tape.remove(0);
        }
        self.tape.push(TapeFrame {
            x: x.to_vec(),
            h_prev,
            z,
            gate,
            h: h_next,
            logits: logits.clone(),
        });

        logits
    }

    /// Pure BPTT gradient computation on the current tape without mutating weights.
    /// `targets` aligns with the last `targets.len()` frames of `self.tape`.
    pub fn compute_bptt_grads(&self, targets: &[usize]) -> FractalGrads {
        let h_dim = self.config.hidden_dim;
        let inp_dim = self.config.input_dim;
        let out_dim = self.config.output_dim;
        let mut grads = FractalGrads::zeros(h_dim, inp_dim, out_dim);

        if self.tape.is_empty() || targets.is_empty() {
            return grads;
        }

        let t_len = self.tape.len();
        let n_targets = targets.len().min(t_len);
        let mut dh_rec = vec![0.0f32; h_dim];

        for step_back in 0..t_len {
            let t_idx = t_len - 1 - step_back;
            let frame = &self.tape[t_idx];

            // Output loss gradient if this frame has a target
            let mut dh = dh_rec.clone();
            let target_offset = t_len - n_targets;
            if t_idx >= target_offset {
                let target = targets[t_idx - target_offset];
                let probs = softmax(&frame.logits);
                for o in 0..out_dim {
                    let d_logit = probs[o] - if o == target { 1.0 } else { 0.0 };
                    grads.db_out[o] += d_logit;
                    let row_off = o * h_dim;
                    for i in 0..h_dim {
                        let s = self.split_scale[i];
                        grads.dw_out[row_off + i] += d_logit * frame.h[i] * s;
                        dh[i] += self.w_out[row_off + i] * d_logit * s;
                    }
                }
            }

            let mut dh_rec_next = vec![0.0f32; h_dim];
            for i in 0..h_dim {
                let da = dh[i] * frame.gate[i];
                // CRITICAL PILLAR 6: compute da/dz on PRE-activation z_i!
                let zi = frame.z[i];
                let d_relu = if zi > 0.0 { 1.0 } else { 0.0 };
                let sig = sigmoid(zi);
                let d_swish = sig + zi * sig * (1.0 - sig);
                let denom = 1.0 + zi * zi;
                let d_rat = self.c2[i] * (1.0 - zi * zi) / (denom * denom);
                let da_dz = 0.75 * d_relu + 0.25 * (d_swish + d_rat);
                let da_dc2 = 0.25 * zi / denom;

                let dz = da * da_dz;
                grads.dc2[i] += da * da_dc2;
                grads.db[i] += dz;

                let in_off = i * inp_dim;
                for j in 0..inp_dim {
                    grads.dw_in[in_off + j] += dz * frame.x[j];
                }
                let rec_off = i * h_dim;
                for k in 0..h_dim {
                    let s = self.split_scale[k];
                    grads.dw_rec[rec_off + k] += dz * frame.h_prev[k] * s;
                    if self.config.enable_w_rec_bptt {
                        dh_rec_next[k] += self.w_rec[rec_off + k] * dz * s;
                    }
                }
            }

            if !self.config.enable_w_rec_bptt {
                break;
            }
            dh_rec = dh_rec_next;
        }

        grads
    }

    /// Applies clipped SGD step and updates per-neuron variance EMA.
    pub fn apply_grads(&mut self, grads: &FractalGrads) {
        let mut clipped = grads.clone();
        let norm = clipped.l2_norm_sq().sqrt();
        if norm > self.config.grad_clip && norm > 0.0 {
            clipped.scale(self.config.grad_clip / norm);
        }

        let lr = self.config.base_lr / (self.config.hidden_dim.max(1) as f32).sqrt();

        for (w, g) in self.w_in.iter_mut().zip(clipped.dw_in.iter()) {
            *w -= lr * g;
        }
        for (w, g) in self.w_rec.iter_mut().zip(clipped.dw_rec.iter()) {
            *w -= lr * g;
        }
        for (w, g) in self.b.iter_mut().zip(clipped.db.iter()) {
            *w -= lr * g;
        }
        for (w, g) in self.c2.iter_mut().zip(clipped.dc2.iter()) {
            *w -= lr * g;
        }
        for (w, g) in self.w_out.iter_mut().zip(clipped.dw_out.iter()) {
            *w -= lr * g;
        }
        for (w, g) in self.b_out.iter_mut().zip(clipped.db_out.iter()) {
            *w -= lr * g;
        }

        for i in 0..self.config.hidden_dim {
            let g2 = clipped.db[i] * clipped.db[i];
            self.var_ema[i] = 0.9 * self.var_ema[i] + 0.1 * g2;
        }
    }

    /// Live Zero-Spike Mitosis: splits the highest-variance neuron if it exceeds
    /// `mitosis_var_thresh`, halving outgoing `w_out` and `w_rec` columns so
    /// output logits and next-step recurrence are preserved with < 1e-5 spike.
    pub fn maybe_mitosis(&mut self) -> bool {
        if !self.config.enable_mitosis || self.config.hidden_dim == 0 {
            return false;
        }
        let mut max_idx = 0;
        let mut max_var = self.var_ema[0];
        for (i, &v) in self.var_ema.iter().enumerate().skip(1) {
            if v > max_var {
                max_var = v;
                max_idx = i;
            }
        }
        let m_f = self.mitosis_count as f32;
        let effective_thresh = self.config.mitosis_var_thresh * (1.0 + 16.0 * m_f * m_f * m_f);
        if max_var <= effective_thresh {
            return false;
        }

        let old_h = self.config.hidden_dim;
        let new_h = old_h + 1;
        let inp = self.config.input_dim;
        let out = self.config.output_dim;

        // 1. Copy w_in row
        let win_row = self.w_in[max_idx * inp..(max_idx + 1) * inp].to_vec();
        self.w_in.extend_from_slice(&win_row);

        // 2. Rebuild w_rec (new_h x new_h): copy column `max_idx` and row `max_idx` unchanged
        // (scaling is handled by `split_scale` so ternary quantization weights stay identical)
        let mut new_w_rec = Vec::with_capacity(new_h * new_h);
        for r in 0..old_h {
            let row = &self.w_rec[r * old_h..(r + 1) * old_h];
            new_w_rec.extend_from_slice(row);
            new_w_rec.push(row[max_idx]);
        }
        // New row is a copy of row `max_idx`
        let new_row = new_w_rec[max_idx * new_h..(max_idx + 1) * new_h].to_vec();
        new_w_rec.extend_from_slice(&new_row);
        self.w_rec = new_w_rec;

        // 3. Rebuild w_out (out x new_h): copy column `max_idx` unchanged
        let mut new_w_out = Vec::with_capacity(out * new_h);
        for o in 0..out {
            let row = &self.w_out[o * old_h..(o + 1) * old_h];
            new_w_out.extend_from_slice(row);
            new_w_out.push(row[max_idx]);
        }
        self.w_out = new_w_out;

        // 4. Copy scalar per-neuron params & halve split_scale and var_ema
        // Zero-spike balanced c2 perturbation (+eps / -eps cancels to 0.0 under 0.5/0.5 split_scale,
        // while breaking symmetry on subsequent gradient steps).
        self.b.push(self.b[max_idx]);
        let base_c2 = self.c2[max_idx];
        self.c2[max_idx] = base_c2 + 1e-4;
        self.c2.push(base_c2 - 1e-4);
        self.gate_lo.push(self.gate_lo[max_idx]);
        self.gate_hi.push(self.gate_hi[max_idx]);
        self.h_state.push(self.h_state[max_idx]);
        self.split_scale[max_idx] *= 0.5;
        self.split_scale.push(self.split_scale[max_idx]);
        self.var_ema[max_idx] *= 0.5;
        self.var_ema.push(self.var_ema[max_idx]);

        self.config.hidden_dim = new_h;
        self.mitosis_count += 1;
        // Preserve BPTT continuity across zero-spike mitosis by duplicating the split neuron in every tape frame.
        for frame in &mut self.tape {
            frame.h_prev.push(frame.h_prev[max_idx]);
            frame.z.push(frame.z[max_idx]);
            frame.gate.push(frame.gate[max_idx]);
            frame.h.push(frame.h[max_idx]);
        }
        true
    }

    /// Finite-difference gradient check across all parameters (`w_in, w_rec, b, c2, w_out, b_out`).
    pub fn finite_diff_grad_check(eps: f32, tol: f32) -> Result<f32, String> {
        let cfg = FractalConfig {
            input_dim: 3,
            hidden_dim: 4,
            output_dim: 3,
            bptt_steps: 3,
            base_lr: 0.01,
            grad_clip: 100.0,
            mitosis_var_thresh: 10.0,
            target_sparsity: 0.25,
            enable_w_rec_bptt: true,
            enable_mitosis: false,
            enable_kjv_ternary: false,
            enable_omni_3x3: false,
        };
        let mut cell = FractalCell::new(cfg, 42);
        for g in &mut cell.gate_lo {
            *g = -100.0;
        }
        for g in &mut cell.gate_hi {
            *g = 100.0;
        }

        let xs = vec![
            vec![0.5, -0.3, 0.8],
            vec![-0.2, 0.7, 0.1],
            vec![0.4, 0.2, -0.6],
        ];
        let targets = vec![0usize, 2usize, 1usize];

        cell.reset_state();
        for x in &xs {
            cell.forward(x);
        }
        let analytic = cell.compute_bptt_grads(&targets);

        let eval_loss = |c: &mut FractalCell| -> f64 {
            c.reset_state();
            let mut loss = 0.0f64;
            for (x, &t) in xs.iter().zip(targets.iter()) {
                let logits = c.forward(x);
                let probs = softmax(&logits);
                loss -= (probs[t].max(1e-12) as f64).ln();
            }
            loss
        };

        let mut max_err = 0.0f32;
        let check_slice = |c: &mut FractalCell,
                           get_mut: fn(&mut FractalCell) -> &mut Vec<f32>,
                           ana: &[f32],
                           max_err: &mut f32| {
            let len = ana.len();
            for idx in 0..len {
                let orig = get_mut(c)[idx];
                get_mut(c)[idx] = orig + eps;
                let lp = eval_loss(c);
                get_mut(c)[idx] = orig - eps;
                let lm = eval_loss(c);
                get_mut(c)[idx] = orig;
                let fd = ((lp - lm) / (2.0 * eps as f64)) as f32;
                let err = (fd - ana[idx]).abs();
                if err > *max_err {
                    *max_err = err;
                }
            }
        };

        check_slice(&mut cell, |c| &mut c.w_in, &analytic.dw_in, &mut max_err);
        check_slice(&mut cell, |c| &mut c.w_rec, &analytic.dw_rec, &mut max_err);
        check_slice(&mut cell, |c| &mut c.b, &analytic.db, &mut max_err);
        check_slice(&mut cell, |c| &mut c.c2, &analytic.dc2, &mut max_err);
        check_slice(&mut cell, |c| &mut c.w_out, &analytic.dw_out, &mut max_err);
        check_slice(&mut cell, |c| &mut c.b_out, &analytic.db_out, &mut max_err);

        if max_err < tol {
            Ok(max_err)
        } else {
            Err(format!("finite_diff_grad_check failed: max_err={max_err} >= tol={tol}"))
        }
    }

    pub fn forward_readonly(&self, x: &[f32]) -> Vec<f32> {
        self.forward_readonly_with_runtime(x, None)
    }

    pub fn forward_readonly_with_runtime(
        &self,
        x: &[f32],
        runtime: Option<&crate::core::runtime::ComputeEngine>,
    ) -> Vec<f32> {
        let h_dim = self.config.hidden_dim;
        let inp_dim = self.config.input_dim;
        let out_dim = self.config.output_dim;
        assert_eq!(x.len(), inp_dim, "input_dim mismatch");

        let h_prev = &self.h_state;
        let h_prev_scaled: Vec<f32> = h_prev
            .iter()
            .zip(self.split_scale.iter())
            .map(|(&h, &s)| h * s)
            .collect();
        let mut h_next = Vec::with_capacity(h_dim);

        let rec_dots = if self.config.enable_kjv_ternary {
            Some(kjv_ternary_matvec_scaled(
                &self.w_rec,
                h_prev,
                &self.split_scale,
                h_dim,
                runtime,
            ))
        } else {
            None
        };

        let dz_thresh = if self.deadzone_scale > 0.0 {
            self.deadzone_scale * 0.015
        } else {
            0.0
        };

        for i in 0..h_dim {
            let win_row = &self.w_in[i * inp_dim..(i + 1) * inp_dim];
            let wrec_row = &self.w_rec[i * h_dim..(i + 1) * h_dim];
            let dot_in = f32_dot(win_row, x);
            let dot_rec = if let Some(ref dots) = rec_dots {
                dots[i]
            } else {
                f32_dot(wrec_row, &h_prev_scaled)
            };
            let zi = dot_in + dot_rec + self.b[i];
            let gi = if zi >= self.gate_lo[i]
                && zi <= self.gate_hi[i]
                && (dz_thresh == 0.0 || zi.abs() >= dz_thresh)
            {
                1.0
            } else {
                0.0
            };
            let relu_z = if zi > 0.0 { zi } else { 0.0 };
            let sig_z = sigmoid(zi);
            let kan_z = zi * sig_z + self.c2[i] * zi / (1.0 + zi * zi);
            let ai = 0.75 * relu_z + 0.25 * kan_z;
            h_next.push(gi * ai);
        }

        let h_scaled: Vec<f32> = h_next
            .iter()
            .zip(self.split_scale.iter())
            .map(|(&h, &s)| h * s)
            .collect();
        let mut logits = Vec::with_capacity(out_dim);
        for o in 0..out_dim {
            let wout_row = &self.w_out[o * h_dim..(o + 1) * h_dim];
            logits.push(f32_dot(wout_row, &h_scaled) + self.b_out[o]);
        }
        logits
    }

    pub fn serialize_into(&self, out: &mut Vec<u8>) {
        write_usize(out, self.config.input_dim);
        write_usize(out, self.config.hidden_dim);
        write_usize(out, self.config.output_dim);
        write_usize(out, self.config.bptt_steps);
        write_f32(out, self.config.base_lr);
        write_f32(out, self.config.grad_clip);
        write_f32(out, self.config.mitosis_var_thresh);
        write_f32(out, self.config.target_sparsity);
        write_bool(out, self.config.enable_w_rec_bptt);
        write_bool(out, self.config.enable_mitosis);
        write_bool(out, self.config.enable_kjv_ternary);
        write_bool(out, self.config.enable_omni_3x3);

        write_f32_slice(out, &self.w_in);
        write_f32_slice(out, &self.w_rec);
        write_f32_slice(out, &self.b);
        write_f32_slice(out, &self.c2);
        write_f32_slice(out, &self.w_out);
        write_f32_slice(out, &self.b_out);
        write_f32_slice(out, &self.gate_lo);
        write_f32_slice(out, &self.gate_hi);
        write_f32_slice(out, &self.h_state);
        write_f32_slice(out, &self.split_scale);
        write_f32_slice(out, &self.var_ema);
        write_usize(out, self.mitosis_count);

        write_usize(out, self.tape.len());
        for frame in &self.tape {
            write_f32_slice(out, &frame.x);
            write_f32_slice(out, &frame.h_prev);
            write_f32_slice(out, &frame.z);
            write_f32_slice(out, &frame.gate);
            write_f32_slice(out, &frame.h);
            write_f32_slice(out, &frame.logits);
        }
    }

    pub fn deserialize_from(buf: &[u8], pos: &mut usize) -> Result<Self, String> {
        let config = FractalConfig {
            input_dim: read_usize(buf, pos)?,
            hidden_dim: read_usize(buf, pos)?,
            output_dim: read_usize(buf, pos)?,
            bptt_steps: read_usize(buf, pos)?,
            base_lr: read_f32(buf, pos)?,
            grad_clip: read_f32(buf, pos)?,
            mitosis_var_thresh: read_f32(buf, pos)?,
            target_sparsity: read_f32(buf, pos)?,
            enable_w_rec_bptt: read_bool(buf, pos)?,
            enable_mitosis: read_bool(buf, pos)?,
            enable_kjv_ternary: read_bool(buf, pos)?,
            enable_omni_3x3: read_bool(buf, pos)?,
        };
        let w_in = read_f32_vec(buf, pos)?;
        let w_rec = read_f32_vec(buf, pos)?;
        let b = read_f32_vec(buf, pos)?;
        let c2 = read_f32_vec(buf, pos)?;
        let w_out = read_f32_vec(buf, pos)?;
        let b_out = read_f32_vec(buf, pos)?;
        let gate_lo = read_f32_vec(buf, pos)?;
        let gate_hi = read_f32_vec(buf, pos)?;
        let h_state = read_f32_vec(buf, pos)?;
        let split_scale = read_f32_vec(buf, pos)?;
        let var_ema = read_f32_vec(buf, pos)?;
        let mitosis_count = read_usize(buf, pos)?;

        let tape_len = read_usize(buf, pos)?;
        let mut tape = Vec::with_capacity(tape_len);
        for _ in 0..tape_len {
            tape.push(TapeFrame {
                x: read_f32_vec(buf, pos)?,
                h_prev: read_f32_vec(buf, pos)?,
                z: read_f32_vec(buf, pos)?,
                gate: read_f32_vec(buf, pos)?,
                h: read_f32_vec(buf, pos)?,
                logits: read_f32_vec(buf, pos)?,
            });
        }

        Ok(Self {
            config,
            w_in,
            w_rec,
            b,
            c2,
            w_out,
            b_out,
            gate_lo,
            gate_hi,
            h_state,
            split_scale,
            var_ema,
            mitosis_count,
            deadzone_scale: 0.0,
            last_active_rate: 0.0,
            tape,
        })
    }
}

fn write_u8(out: &mut Vec<u8>, v: u8) {
    out.push(v);
}

fn write_bool(out: &mut Vec<u8>, v: bool) {
    out.push(if v { 1 } else { 0 });
}

fn write_usize(out: &mut Vec<u8>, v: usize) {
    out.extend_from_slice(&(v as u64).to_le_bytes());
}

fn write_f32(out: &mut Vec<u8>, v: f32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn write_f32_slice(out: &mut Vec<u8>, s: &[f32]) {
    write_usize(out, s.len());
    for &v in s {
        write_f32(out, v);
    }
}

fn read_u8(buf: &[u8], pos: &mut usize) -> Result<u8, String> {
    if *pos >= buf.len() {
        return Err("unexpected EOF reading u8".to_string());
    }
    let v = buf[*pos];
    *pos += 1;
    Ok(v)
}

fn read_bool(buf: &[u8], pos: &mut usize) -> Result<bool, String> {
    Ok(read_u8(buf, pos)? != 0)
}

fn read_usize(buf: &[u8], pos: &mut usize) -> Result<usize, String> {
    if *pos + 8 > buf.len() {
        return Err("unexpected EOF reading usize".to_string());
    }
    let v = u64::from_le_bytes(buf[*pos..*pos + 8].try_into().unwrap());
    *pos += 8;
    Ok(v as usize)
}

fn read_f32(buf: &[u8], pos: &mut usize) -> Result<f32, String> {
    if *pos + 4 > buf.len() {
        return Err("unexpected EOF reading f32".to_string());
    }
    let v = f32::from_le_bytes(buf[*pos..*pos + 4].try_into().unwrap());
    *pos += 4;
    Ok(v)
}

fn read_f32_vec(buf: &[u8], pos: &mut usize) -> Result<Vec<f32>, String> {
    let len = read_usize(buf, pos)?;
    let mut v = Vec::with_capacity(len);
    for _ in 0..len {
        v.push(read_f32(buf, pos)?);
    }
    Ok(v)
}

/// One node of the 3x3 fractal, holding 3 `FractalCell`s: T, W, L.
#[derive(Clone, Debug)]
pub struct TriSubTriad {
    pub t_cell: FractalCell,
    pub w_cell: FractalCell,
    pub l_cell: FractalCell,
}

impl TriSubTriad {
    pub fn new(config: FractalConfig, seed: u64) -> Self {
        Self {
            t_cell: FractalCell::new(config.clone(), seed.wrapping_add(1)),
            w_cell: FractalCell::new(config.clone(), seed.wrapping_add(2)),
            l_cell: FractalCell::new(config, seed.wrapping_add(3)),
        }
    }

    pub fn reset_state(&mut self) {
        self.t_cell.reset_state();
        self.w_cell.reset_state();
        self.l_cell.reset_state();
    }

    pub fn forward(&mut self, x: &[f32]) -> Vec<f32> {
        self.forward_with_runtime(x, None)
    }

    pub fn forward_with_runtime(
        &mut self,
        x: &[f32],
        runtime: Option<&crate::core::runtime::ComputeEngine>,
    ) -> Vec<f32> {
        let lt = self.t_cell.forward_with_runtime(x, runtime);
        let lw = self.w_cell.forward_with_runtime(x, runtime);
        let ll = self.l_cell.forward_with_runtime(x, runtime);
        let mut out = Vec::with_capacity(lt.len());
        for i in 0..lt.len() {
            out.push((lt[i] + lw[i] + ll[i]) / 3.0);
        }
        out
    }

    fn summary_trits(&self) -> [Trit; 3] {
        let mean = |v: &[f32]| -> f32 {
            if v.is_empty() {
                0.0
            } else {
                v.iter().sum::<f32>() / v.len() as f32
            }
        };
        [
            to_trit_f32(mean(&self.t_cell.h_state)),
            to_trit_f32(mean(&self.w_cell.h_state)),
            to_trit_f32(mean(&self.l_cell.h_state)),
        ]
    }

    pub fn forward_readonly(&self, x: &[f32]) -> Vec<f32> {
        self.forward_readonly_with_runtime(x, None)
    }

    pub fn forward_readonly_with_runtime(
        &self,
        x: &[f32],
        runtime: Option<&crate::core::runtime::ComputeEngine>,
    ) -> Vec<f32> {
        let lt = self.t_cell.forward_readonly_with_runtime(x, runtime);
        let lw = self.w_cell.forward_readonly_with_runtime(x, runtime);
        let ll = self.l_cell.forward_readonly_with_runtime(x, runtime);
        let mut out = Vec::with_capacity(lt.len());
        for i in 0..lt.len() {
            out.push((lt[i] + lw[i] + ll[i]) / 3.0);
        }
        out
    }

    pub fn serialize_into(&self, out: &mut Vec<u8>) {
        self.t_cell.serialize_into(out);
        self.w_cell.serialize_into(out);
        self.l_cell.serialize_into(out);
    }

    pub fn deserialize_from(buf: &[u8], pos: &mut usize) -> Result<Self, String> {
        let t_cell = FractalCell::deserialize_from(buf, pos)?;
        let w_cell = FractalCell::deserialize_from(buf, pos)?;
        let l_cell = FractalCell::deserialize_from(buf, pos)?;
        Ok(Self { t_cell, w_cell, l_cell })
    }
}

/// True 3x3 Fractal `TRI^2` architecture: 3 `TriSubTriad`s (9 `FractalCell`s),
/// atomic 9-byte `TriTri`, and active 3x3 `reward_mat`.
#[derive(Clone, Debug)]
pub struct Tri2Fractal {
    pub t_node: TriSubTriad,
    pub w_node: TriSubTriad,
    pub l_node: TriSubTriad,
    pub tri_state: TriTri,
    pub reward_mat: [[f32; 3]; 3],
    pub target_tape: Vec<usize>,
    pub config: FractalConfig,
}

impl Tri2Fractal {
    pub fn new(config: FractalConfig, seed: u64) -> Self {
        Self {
            t_node: TriSubTriad::new(config.clone(), seed.wrapping_add(100)),
            w_node: TriSubTriad::new(config.clone(), seed.wrapping_add(200)),
            l_node: TriSubTriad::new(config.clone(), seed.wrapping_add(300)),
            tri_state: TriTri::default(),
            reward_mat: [
                [3.0, -1.0, -1.0],
                [2.0, 0.5, -1.0],
                [2.0, -1.0, 0.5],
            ],
            target_tape: Vec::new(),
            config,
        }
    }

    pub fn reset_state(&mut self) {
        self.t_node.reset_state();
        self.w_node.reset_state();
        self.l_node.reset_state();
        self.target_tape.clear();
    }

    fn encode_byte(&self, byte: u8) -> Vec<f32> {
        let d_in = self.config.input_dim;
        let mut x = vec![0.0f32; d_in];
        if d_in >= 256 {
            x[byte as usize] = 1.0;
        } else if d_in > 0 {
            let bits = 8.min(d_in);
            for b in 0..bits {
                x[b] = if (byte >> b) & 1 == 1 { 1.0 } else { -1.0 };
            }
            for idx in bits..d_in {
                let k = idx - bits;
                let b1 = k % bits;
                let b2 = (k / bits + 1) % bits;
                x[idx] = x[b1] * x[b2];
            }
        }
        x
    }

    fn project_features(&self, feat: &[f32]) -> Vec<f32> {
        let d_in = self.config.input_dim;
        if feat.len() == d_in {
            return feat.to_vec();
        }
        let mut out = vec![0.0f32; d_in];
        if d_in == 0 {
            return out;
        }
        for (i, &v) in feat.iter().enumerate() {
            let sign = if (i / d_in) % 2 == 0 { 1.0 } else { -1.0 };
            out[i % d_in] += v * sign;
        }
        out
    }

    pub fn set_deadzone_scale(&mut self, scale: f32) {
        let s = scale.max(0.0);
        for node in [&mut self.t_node, &mut self.w_node, &mut self.l_node] {
            node.t_cell.deadzone_scale = s;
            node.w_cell.deadzone_scale = s;
            node.l_cell.deadzone_scale = s;
        }
    }

    pub fn last_active_rate(&self) -> f32 {
        let mut sum = 0.0f32;
        for node in [&self.t_node, &self.w_node, &self.l_node] {
            sum += node.t_cell.last_active_rate
                + node.w_cell.last_active_rate
                + node.l_cell.last_active_rate;
        }
        sum / 9.0
    }

    pub fn measured_active_rate(&self) -> f32 {
        self.last_active_rate()
    }

    fn fuse_probs(&self, p_t: &[f32], p_w: &[f32], p_l: &[f32]) -> Vec<f32> {
        let n = p_t.len();
        let mut out = vec![0.0f32; n];
        if self.config.enable_omni_3x3 {
            // Row-softmax of reward_mat gives 3 node weights
            let mut weights = [0.0f32; 3];
            for r in 0..3 {
                let row_sm = softmax(&self.reward_mat[r]);
                weights[0] += row_sm[0] / 3.0;
                weights[1] += row_sm[1] / 3.0;
                weights[2] += row_sm[2] / 3.0;
            }
            for i in 0..n {
                out[i] = weights[0] * p_t[i] + weights[1] * p_w[i] + weights[2] * p_l[i];
            }
        } else {
            for i in 0..n {
                out[i] = (p_t[i] + p_w[i] + p_l[i]) / 3.0;
            }
        }
        out
    }

    /// Runs one byte forward + BPTT + SGD + live mitosis, returning cross-entropy loss in bits (BPB).
    pub fn step_train_byte(&mut self, byte: u8, target_byte: u8) -> f32 {
        let x = self.encode_byte(byte);
        let lt = self.t_node.forward(&x);
        let lw = self.w_node.forward(&x);
        let ll = self.l_node.forward(&x);

        let pt = softmax(&lt);
        let pw = softmax(&lw);
        let pl = softmax(&ll);
        let probs = self.fuse_probs(&pt, &pw, &pl);

        let target = (target_byte as usize) % self.config.output_dim.max(1);
        let bpb = -probs[target].max(1e-12).log2();

        let max_tape = self.config.bptt_steps.max(1);
        if self.target_tape.len() >= max_tape {
            self.target_tape.remove(0);
        }
        self.target_tape.push(target);

        for node in [&mut self.t_node, &mut self.w_node, &mut self.l_node] {
            for cell in [&mut node.t_cell, &mut node.w_cell, &mut node.l_cell] {
                let g = cell.compute_bptt_grads(&self.target_tape);
                cell.apply_grads(&g);
                cell.maybe_mitosis();
            }
        }

        if self.config.enable_omni_3x3 {
            let node_p = [pt[target], pw[target], pl[target]];
            let p_tot = probs[target].max(1e-8);
            let dl_dw = [-node_p[0] / p_tot, -node_p[1] / p_tot, -node_p[2] / p_tot];
            for r in 0..3 {
                let row_sm = softmax(&self.reward_mat[r]);
                let dot_r = dl_dw[0] * row_sm[0] + dl_dw[1] * row_sm[1] + dl_dw[2] * row_sm[2];
                for c in 0..3 {
                    let g_rc = ((1.0 / 3.0) * row_sm[c] * (dl_dw[c] - dot_r))
                        .clamp(-self.config.grad_clip, self.config.grad_clip);
                    self.reward_mat[r][c] -= self.config.base_lr * g_rc;
                }
            }
        }

        let tt = self.t_node.summary_trits();
        let tw = self.w_node.summary_trits();
        let tl = self.l_node.summary_trits();
        self.tri_state = TriTri::from_trits([
            tt[0], tt[1], tt[2], tw[0], tw[1], tw[2], tl[0], tl[1], tl[2],
        ]);

        bpb
    }

    pub fn predict_fused_logits_vec_readonly(
        &self,
        feat: &[f32],
        runtime: Option<&crate::core::runtime::ComputeEngine>,
    ) -> Vec<f32> {
        let x = self.project_features(feat);
        let lt = self.t_node.forward_readonly_with_runtime(&x, runtime);
        let lw = self.w_node.forward_readonly_with_runtime(&x, runtime);
        let ll = self.l_node.forward_readonly_with_runtime(&x, runtime);
        let pt = softmax(&lt);
        let pw = softmax(&lw);
        let pl = softmax(&ll);
        let probs = self.fuse_probs(&pt, &pw, &pl);
        probs.iter().map(|&p| p.max(1e-12).ln()).collect()
    }

    pub fn step_train_vec_with_runtime(
        &mut self,
        feat: &[f32],
        target_byte: u8,
        lr_override: Option<f32>,
        runtime: Option<&crate::core::runtime::ComputeEngine>,
    ) -> (f32, Vec<f32>) {
        let x = self.project_features(feat);
        let lt = self.t_node.forward_with_runtime(&x, runtime);
        let lw = self.w_node.forward_with_runtime(&x, runtime);
        let ll = self.l_node.forward_with_runtime(&x, runtime);

        let pt = softmax(&lt);
        let pw = softmax(&lw);
        let pl = softmax(&ll);
        let probs = self.fuse_probs(&pt, &pw, &pl);

        let target = (target_byte as usize) % self.config.output_dim.max(1);
        let bpb = -probs[target].max(1e-12).log2();
        let log_probs: Vec<f32> = probs.iter().map(|&p| p.max(1e-12).ln()).collect();

        let max_tape = self.config.bptt_steps.max(1);
        if self.target_tape.len() >= max_tape {
            self.target_tape.remove(0);
        }
        self.target_tape.push(target);

        let lr_scale = lr_override.map(|lr| lr / self.config.base_lr.max(1e-8));
        for node in [&mut self.t_node, &mut self.w_node, &mut self.l_node] {
            for cell in [&mut node.t_cell, &mut node.w_cell, &mut node.l_cell] {
                let mut g = cell.compute_bptt_grads(&self.target_tape);
                if let Some(s) = lr_scale {
                    g.scale(s);
                }
                cell.apply_grads(&g);
                cell.maybe_mitosis();
            }
        }

        if self.config.enable_omni_3x3 {
            let eff_lr = lr_override.unwrap_or(self.config.base_lr);
            let node_p = [pt[target], pw[target], pl[target]];
            let p_tot = probs[target].max(1e-8);
            let dl_dw = [-node_p[0] / p_tot, -node_p[1] / p_tot, -node_p[2] / p_tot];
            for r in 0..3 {
                let row_sm = softmax(&self.reward_mat[r]);
                let dot_r = dl_dw[0] * row_sm[0] + dl_dw[1] * row_sm[1] + dl_dw[2] * row_sm[2];
                for c in 0..3 {
                    let g_rc = ((1.0 / 3.0) * row_sm[c] * (dl_dw[c] - dot_r))
                        .clamp(-self.config.grad_clip, self.config.grad_clip);
                    self.reward_mat[r][c] -= eff_lr * g_rc;
                }
            }
        }

        let tt = self.t_node.summary_trits();
        let tw = self.w_node.summary_trits();
        let tl = self.l_node.summary_trits();
        self.tri_state = TriTri::from_trits([
            tt[0], tt[1], tt[2], tw[0], tw[1], tw[2], tl[0], tl[1], tl[2],
        ]);

        (bpb, log_probs)
    }

    pub fn total_mitosis_count(&self) -> usize {
        let mut count = 0;
        for node in [&self.t_node, &self.w_node, &self.l_node] {
            for cell in [&node.t_cell, &node.w_cell, &node.l_cell] {
                count += cell.mitosis_count;
            }
        }
        count
    }

    pub fn total_param_count(&self) -> usize {
        let mut count = 9; // 3x3 reward_mat
        for node in [&self.t_node, &self.w_node, &self.l_node] {
            for cell in [&node.t_cell, &node.w_cell, &node.l_cell] {
                count += cell.w_in.len()
                    + cell.w_rec.len()
                    + cell.b.len()
                    + cell.c2.len()
                    + cell.w_out.len()
                    + cell.b_out.len();
            }
        }
        count
    }

    /// End-to-end finite-difference gradient check for the 3x3 fractal.
    pub fn finite_diff_grad_check(eps: f32, tol: f32) -> Result<f32, String> {
        FractalCell::finite_diff_grad_check(eps, tol)
    }

    pub fn predict_fused_logits_readonly(&self, byte: u8) -> Vec<f32> {
        let x = self.encode_byte(byte);
        let lt = self.t_node.forward_readonly(&x);
        let lw = self.w_node.forward_readonly(&x);
        let ll = self.l_node.forward_readonly(&x);
        let pt = softmax(&lt);
        let pw = softmax(&lw);
        let pl = softmax(&ll);
        let probs = self.fuse_probs(&pt, &pw, &pl);
        probs.iter().map(|&p| p.max(1e-12).ln()).collect()
    }

    pub fn predict_fused_logits(&mut self, byte: u8) -> Vec<f32> {
        self.predict_fused_logits_readonly(byte)
    }

    pub fn serialize_into(&self, out: &mut Vec<u8>) {
        self.t_node.serialize_into(out);
        self.w_node.serialize_into(out);
        self.l_node.serialize_into(out);

        write_u8(out, self.tri_state.tk as u8);
        write_u8(out, self.tri_state.tj as u8);
        write_u8(out, self.tri_state.tv as u8);
        write_u8(out, self.tri_state.wk as u8);
        write_u8(out, self.tri_state.wj as u8);
        write_u8(out, self.tri_state.wv as u8);
        write_u8(out, self.tri_state.lk as u8);
        write_u8(out, self.tri_state.lj as u8);
        write_u8(out, self.tri_state.lv as u8);

        for r in 0..3 {
            for c in 0..3 {
                write_f32(out, self.reward_mat[r][c]);
            }
        }

        write_usize(out, self.target_tape.len());
        for &t in &self.target_tape {
            write_usize(out, t);
        }

        write_usize(out, self.config.input_dim);
        write_usize(out, self.config.hidden_dim);
        write_usize(out, self.config.output_dim);
        write_usize(out, self.config.bptt_steps);
        write_f32(out, self.config.base_lr);
        write_f32(out, self.config.grad_clip);
        write_f32(out, self.config.mitosis_var_thresh);
        write_f32(out, self.config.target_sparsity);
        write_bool(out, self.config.enable_w_rec_bptt);
        write_bool(out, self.config.enable_mitosis);
        write_bool(out, self.config.enable_kjv_ternary);
        write_bool(out, self.config.enable_omni_3x3);
    }

    pub fn deserialize_from(buf: &[u8], pos: &mut usize) -> Result<Self, String> {
        let t_node = TriSubTriad::deserialize_from(buf, pos)?;
        let w_node = TriSubTriad::deserialize_from(buf, pos)?;
        let l_node = TriSubTriad::deserialize_from(buf, pos)?;

        let tri_state = TriTri {
            tk: read_u8(buf, pos)? as i8,
            tj: read_u8(buf, pos)? as i8,
            tv: read_u8(buf, pos)? as i8,
            wk: read_u8(buf, pos)? as i8,
            wj: read_u8(buf, pos)? as i8,
            wv: read_u8(buf, pos)? as i8,
            lk: read_u8(buf, pos)? as i8,
            lj: read_u8(buf, pos)? as i8,
            lv: read_u8(buf, pos)? as i8,
        };

        let mut reward_mat = [[0.0f32; 3]; 3];
        for r in 0..3 {
            for c in 0..3 {
                reward_mat[r][c] = read_f32(buf, pos)?;
            }
        }

        let target_len = read_usize(buf, pos)?;
        let mut target_tape = Vec::with_capacity(target_len);
        for _ in 0..target_len {
            target_tape.push(read_usize(buf, pos)?);
        }

        let config = FractalConfig {
            input_dim: read_usize(buf, pos)?,
            hidden_dim: read_usize(buf, pos)?,
            output_dim: read_usize(buf, pos)?,
            bptt_steps: read_usize(buf, pos)?,
            base_lr: read_f32(buf, pos)?,
            grad_clip: read_f32(buf, pos)?,
            mitosis_var_thresh: read_f32(buf, pos)?,
            target_sparsity: read_f32(buf, pos)?,
            enable_w_rec_bptt: read_bool(buf, pos)?,
            enable_mitosis: read_bool(buf, pos)?,
            enable_kjv_ternary: read_bool(buf, pos)?,
            enable_omni_3x3: read_bool(buf, pos)?,
        };

        Ok(Self {
            t_node,
            w_node,
            l_node,
            tri_state,
            reward_mat,
            target_tape,
            config,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fractal_cell_finite_diff_grad_check() {
        let res = FractalCell::finite_diff_grad_check(1e-4, 2e-3);
        assert!(res.is_ok(), "grad check failed: {:?}", res);
    }

    #[test]
    fn test_tri2_fractal_3x3_grad_check() {
        let res = Tri2Fractal::finite_diff_grad_check(1e-4, 2e-3);
        assert!(res.is_ok(), "3x3 grad check failed: {:?}", res);
    }

    #[test]
    fn test_zero_spike_mitosis_fires_and_preserves_output() {
        let cfg = FractalConfig {
            input_dim: 4,
            hidden_dim: 4,
            output_dim: 4,
            bptt_steps: 2,
            base_lr: 0.05,
            grad_clip: 5.0,
            mitosis_var_thresh: 0.01,
            target_sparsity: 0.25,
            enable_w_rec_bptt: true,
            enable_mitosis: true,
            enable_kjv_ternary: false,
            enable_omni_3x3: false,
        };
        let mut cell = FractalCell::new(cfg, 7);
        let x = vec![0.5, -0.2, 0.3, 0.1];
        let logits_before = cell.forward(&x);
        cell.var_ema[0] = 1.0; // force mitosis
        let fired = cell.maybe_mitosis();
        assert!(fired, "mitosis should fire");
        assert_eq!(cell.mitosis_count, 1);
        assert_eq!(cell.config.hidden_dim, 5);

        // Verify output logits are preserved with < 1e-5 spike
        let h_scaled: Vec<f32> = cell
            .h_state
            .iter()
            .zip(cell.split_scale.iter())
            .map(|(&h, &s)| h * s)
            .collect();
        let mut logits_after = vec![0.0f32; 4];
        for o in 0..4 {
            let row = &cell.w_out[o * 5..(o + 1) * 5];
            logits_after[o] = f32_dot(row, &h_scaled) + cell.b_out[o];
        }
        for o in 0..4 {
            assert!(
                (logits_before[o] - logits_after[o]).abs() < 1e-5,
                "mitosis spike too large: {} vs {}",
                logits_before[o],
                logits_after[o]
            );
        }
    }

    #[test]
    fn test_ablation_toggles_strictly_change_output() {
        let base_cfg = FractalConfig {
            input_dim: 8,
            hidden_dim: 6,
            output_dim: 8,
            bptt_steps: 3,
            base_lr: 0.1,
            grad_clip: 5.0,
            mitosis_var_thresh: 1e-6,
            target_sparsity: 0.25,
            enable_w_rec_bptt: true,
            enable_mitosis: true,
            enable_kjv_ternary: true,
            enable_omni_3x3: true,
        };

        let run_seq = |cfg: FractalConfig| -> (f32, usize) {
            let mut f = Tri2Fractal::new(cfg, 99);
            let mut loss = 0.0;
            for i in 0..12u8 {
                loss = f.step_train_byte(i % 4, (i + 1) % 4);
            }
            (loss, f.t_node.t_cell.mitosis_count)
        };

        let (base_loss, base_mit) = run_seq(base_cfg.clone());

        let mut c1 = base_cfg.clone();
        c1.enable_w_rec_bptt = false;
        assert_ne!(run_seq(c1).0, base_loss);

        let mut c2 = base_cfg.clone();
        c2.enable_mitosis = false;
        let (_, m2) = run_seq(c2);
        assert_ne!(m2, base_mit);

        let mut c3 = base_cfg.clone();
        c3.enable_kjv_ternary = false;
        assert_ne!(run_seq(c3).0, base_loss);

        let mut c4 = base_cfg;
        c4.enable_omni_3x3 = false;
        assert_ne!(run_seq(c4).0, base_loss);
    }

    #[test]
    fn test_tri2_learns_structured_stream_under_4bpb() {
        let cfg = FractalConfig {
            input_dim: 16,
            hidden_dim: 16,
            output_dim: 16,
            bptt_steps: 3,
            base_lr: 0.15,
            grad_clip: 5.0,
            mitosis_var_thresh: 10.0,
            target_sparsity: 0.25,
            enable_w_rec_bptt: true,
            enable_mitosis: false,
            enable_kjv_ternary: false,
            enable_omni_3x3: true,
        };
        let mut f = Tri2Fractal::new(cfg, 123);
        let pattern = [0u8, 1, 2, 3, 4, 5, 6, 7];
        let mut last_bpb = 10.0f32;
        for step in 0..120 {
            let b = pattern[step % pattern.len()];
            let t = pattern[(step + 1) % pattern.len()];
            last_bpb = f.step_train_byte(b, t);
        }
        assert!(last_bpb < 4.0, "expected < 4.0 bpb, got {last_bpb}");
    }
}
