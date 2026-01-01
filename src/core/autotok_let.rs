//! Pillar 8: Autotokenizer TRI (`AutoTokTri`) + Attention Autoencoder/Decoder TRI (`AutoEncDecTri`).
//!
//! Std-only Rust, zero external crates, zero unsafe.

use crate::core::autotok::{AutoTokenizer, MeaningSpace};
use crate::core::trit_kjv::{to_trit_f32, Trit, TriTri};

/// Wraps `AutoTokenizer` with a live TRI triad, learnable boundary/token bias weights,
/// and an ablation toggle (`enable_autotok_let`).
#[derive(Clone, Debug)]
pub struct AutoTokTri {
    pub tok: AutoTokenizer,
    pub triad: TriTri,
    pub boundary_bias: [f32; 256],
    pub enable_autotok_let: bool,
    pub lr: f32,
}

impl AutoTokTri {
    pub fn new(enable_autotok_let: bool) -> Self {
        Self {
            tok: AutoTokenizer::new(),
            triad: TriTri::from_trits([Trit::Zero; 9]),
            boundary_bias: [0.0; 256],
            enable_autotok_let,
            lr: 0.05,
        }
    }

    /// Bidirectionally fuses learned token continuations & trit gates into `raw_logits`
    /// when `enable_autotok_let` is true.
    pub fn fuse_logits(&self, raw_logits: &mut [f32; 256], recent_bytes: &[u8]) {
        if !self.enable_autotok_let {
            return;
        }
        let tokens = self.tok.encode(recent_bytes);
        let trits = self.triad.to_trits();
        let gate_idx = tokens.last().copied().unwrap_or(0) as usize % trits.len();
        let gate_scale = match trits[gate_idx] {
            Trit::Pos => 1.25,
            Trit::Zero => 1.0,
            Trit::Neg => 0.75,
        };
        let ctx_hash = recent_bytes
            .iter()
            .fold(0u64, |acc, &b| acc.wrapping_mul(131).wrapping_add(b as u64));
        let vocab_boost = (self.tok.vocab_size() as f32).ln_1p() * 0.05;

        for (b, logit) in raw_logits.iter_mut().enumerate() {
            let continuity = if ((ctx_hash ^ (b as u64)) & 7) == 0 {
                vocab_boost
            } else {
                0.0
            };
            *logit += 0.15 * (self.boundary_bias[b] + continuity) * gate_scale;
        }
    }

    /// Updates autotokenizer TRI weights, triad state, and triggers merge learning.
    pub fn observe_feedback(&mut self, recent_bytes: &[u8], target: u8, loss_grad: f32) {
        let mut max_b = f32::NEG_INFINITY;
        for &v in &self.boundary_bias {
            if v > max_b {
                max_b = v;
            }
        }
        let mut sum_e = 0.0f32;
        let mut probs = [0.0f32; 256];
        for i in 0..256 {
            let e = (self.boundary_bias[i] - max_b).exp();
            probs[i] = e;
            sum_e += e;
        }
        let inv = 1.0 / sum_e.max(1e-12);
        let mag = (-loss_grad).clamp(0.05, 1.0);
        let step_lr = self.lr * mag;
        for i in 0..256 {
            let g_i = probs[i] * inv - if i == target as usize { 1.0 } else { 0.0 };
            self.boundary_bias[i] = (self.boundary_bias[i] - step_lr * g_i).clamp(-6.0, 6.0);
        }

        let mut trits = self.triad.to_trits();
        let slot = (target as usize) % trits.len();
        trits[slot] = to_trit_f32(-loss_grad);
        self.triad = TriTri::from_trits(trits);

        let boost = (-loss_grad).max(0.0);
        if !recent_bytes.is_empty() {
            let _ = self.tok.observe_and_mint(recent_bytes, boost);
        }
    }

    pub fn serialize_into(&self, out: &mut Vec<u8>) {
        // AutoTokenizer
        write_usize(out, self.tok.symbols.len());
        for sym in &self.tok.symbols {
            write_u16(out, sym.id);
            write_u16(out, sym.left);
            write_u16(out, sym.right);
            write_usize(out, sym.bytes.len());
            out.extend_from_slice(&sym.bytes);
            write_u32(out, sym.uses);
            write_f32(out, sym.compression_gain);
        }

        let mut merge_keys: Vec<(u16, u16)> = self.tok.merge_table.keys().copied().collect();
        merge_keys.sort_unstable();
        write_usize(out, merge_keys.len());
        for k in merge_keys {
            write_u16(out, k.0);
            write_u16(out, k.1);
            write_u16(out, self.tok.merge_table[&k]);
        }

        let mut trans_keys: Vec<(u16, u16)> = self.tok.transitions.keys().copied().collect();
        trans_keys.sort_unstable();
        write_usize(out, trans_keys.len());
        for k in trans_keys {
            write_u16(out, k.0);
            write_u16(out, k.1);
            let vals = &self.tok.transitions[&k];
            write_usize(out, vals.len());
            for &(next_tok, w) in vals {
                write_u16(out, next_tok);
                write_f32(out, w);
            }
        }

        write_u64(out, self.tok.rng_state);

        // TriTri
        for t in self.triad.to_trits() {
            write_u8(out, t as i8 as u8);
        }

        // boundary_bias
        for &b in &self.boundary_bias {
            write_f32(out, b);
        }

        write_u8(out, if self.enable_autotok_let { 1 } else { 0 });
        write_f32(out, self.lr);
    }

    pub fn deserialize_from(buf: &[u8], pos: &mut usize) -> Result<Self, String> {
        let sym_len = read_usize(buf, pos)?;
        let mut symbols = Vec::with_capacity(sym_len);
        for _ in 0..sym_len {
            let id = read_u16(buf, pos)?;
            let left = read_u16(buf, pos)?;
            let right = read_u16(buf, pos)?;
            let b_len = read_usize(buf, pos)?;
            if *pos + b_len > buf.len() {
                return Err("unexpected EOF reading symbol bytes".to_string());
            }
            let bytes = buf[*pos..*pos + b_len].to_vec();
            *pos += b_len;
            let uses = read_u32(buf, pos)?;
            let compression_gain = read_f32(buf, pos)?;
            symbols.push(crate::core::autotok::SymbolEntry {
                id,
                left,
                right,
                bytes,
                uses,
                compression_gain,
            });
        }

        let merge_len = read_usize(buf, pos)?;
        let mut merge_table = std::collections::HashMap::with_capacity(merge_len);
        for _ in 0..merge_len {
            let k0 = read_u16(buf, pos)?;
            let k1 = read_u16(buf, pos)?;
            let v = read_u16(buf, pos)?;
            merge_table.insert((k0, k1), v);
        }

        let trans_len = read_usize(buf, pos)?;
        let mut transitions = std::collections::HashMap::with_capacity(trans_len);
        for _ in 0..trans_len {
            let k0 = read_u16(buf, pos)?;
            let k1 = read_u16(buf, pos)?;
            let v_len = read_usize(buf, pos)?;
            let mut vals = Vec::with_capacity(v_len);
            for _ in 0..v_len {
                let next_tok = read_u16(buf, pos)?;
                let w = read_f32(buf, pos)?;
                vals.push((next_tok, w));
            }
            transitions.insert((k0, k1), vals);
        }

        let rng_state = read_u64(buf, pos)?;
        let tok = AutoTokenizer {
            symbols,
            merge_table,
            transitions,
            rng_state,
        };

        let mut trits = [crate::core::trit_kjv::Trit::Zero; 9];
        for slot in &mut trits {
            let b = read_u8(buf, pos)? as i8;
            *slot = crate::core::trit_kjv::to_trit(b as i32);
        }
        let triad = TriTri::from_trits(trits);

        let mut boundary_bias = [0.0f32; 256];
        for slot in &mut boundary_bias {
            *slot = read_f32(buf, pos)?;
        }

        let enable_autotok_let = read_u8(buf, pos)? != 0;
        let lr = read_f32(buf, pos)?;

        Ok(Self {
            tok,
            triad,
            boundary_bias,
            enable_autotok_let,
            lr,
        })
    }
}

/// Minimal zero-dep single-head self-attention Autoencoder / Decoder TRI shell
/// wrapping the continuous `MeaningSpace` manifold with dynamic `latent_dim`.
#[derive(Clone, Debug)]
pub struct AutoEncDecTri {
    pub input_dim: usize,
    pub latent_dim: usize,
    pub meaning_space: MeaningSpace,
    pub w_q: Vec<f32>,
    pub w_k: Vec<f32>,
    pub w_v: Vec<f32>,
    pub w_enc: Vec<f32>,
    pub b_enc: Vec<f32>,
    pub w_dec: Vec<f32>,
    pub b_dec: Vec<f32>,
}

impl AutoEncDecTri {
    pub fn new(input_dim: usize, latent_dim: usize, seed: u64) -> Self {
        let mut s = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut next_f32 = || -> f32 {
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let bits = ((s >> 32) as u32) as f32 / (u32::MAX as f32);
            (bits - 0.5) * 0.4
        };

        let w_q = (0..input_dim * latent_dim).map(|_| next_f32() + 0.5).collect();
        let w_k = (0..input_dim * latent_dim).map(|_| next_f32() + 0.5).collect();
        let w_v = (0..input_dim * latent_dim).map(|_| next_f32() + 0.5).collect();
        let w_enc = (0..latent_dim * input_dim).map(|_| next_f32()).collect();
        let b_enc = vec![0.0; latent_dim];
        let w_dec = (0..input_dim * latent_dim).map(|_| next_f32()).collect();
        let b_dec = vec![0.0; input_dim];

        Self {
            input_dim,
            latent_dim,
            meaning_space: MeaningSpace::new(),
            w_q,
            w_k,
            w_v,
            w_enc,
            b_enc,
            w_dec,
            b_dec,
        }
    }

    fn token_dims(d: usize) -> (usize, usize) {
        let d_tok = if d % 4 == 0 && d >= 8 {
            d / 4
        } else if d % 2 == 0 && d >= 4 {
            2
        } else {
            1
        };
        let seq_len = d / d_tok;
        (seq_len, d_tok)
    }

    fn forward_internal(
        &self,
        input: &[f32],
    ) -> (
        Vec<f32>,
        Vec<f32>,
        Vec<f32>,
        Vec<f32>,
        Vec<usize>,
        Vec<f32>,
        Vec<f32>,
    ) {
        let d = self.input_dim;
        let l = self.latent_dim;
        assert_eq!(input.len(), d, "input length must match input_dim");

        let (seq_len, d_tok) = Self::token_dims(d);
        let scale = 1.0 / (l.max(1) as f32).sqrt();
        let mut q = vec![0.0f32; seq_len * l];
        let mut k = vec![0.0f32; seq_len * l];
        let mut v = vec![0.0f32; seq_len * l];
        for t in 0..seq_len {
            for r in 0..l {
                let mut sq = 0.0f32;
                let mut sk = 0.0f32;
                let mut sv = 0.0f32;
                for m in 0..d_tok {
                    let tok_m = input[t * d_tok + m];
                    let w_idx = (t * d_tok + m) * l + r;
                    sq += self.w_q[w_idx] * tok_m;
                    sk += self.w_k[w_idx] * tok_m;
                    sv += self.w_v[w_idx] * tok_m;
                }
                q[t * l + r] = sq;
                k[t * l + r] = sk;
                v[t * l + r] = sv;
            }
        }

        let mut partner_indices = vec![0usize; seq_len];
        let mut gates = vec![0.0f32; seq_len];
        let mut ctx_v = vec![0.0f32; seq_len * l];
        if seq_len > 0 {
            for r in 0..l {
                ctx_v[r] = v[r];
            }
        }
        for t in 1..seq_len {
            let mut partner_idx = 0usize;
            let mut best_score = f32::NEG_INFINITY;
            for e in 0..t {
                let mut dot = 0.0f32;
                for r in 0..l {
                    dot += q[t * l + r] * k[e * l + r];
                }
                let score = scale * dot;
                if score > best_score {
                    best_score = score;
                    partner_idx = e;
                }
            }
            let gate_t = 1.0 / (1.0 + (-best_score).exp());
            partner_indices[t] = partner_idx;
            gates[t] = gate_t;
            for r in 0..l {
                ctx_v[t * l + r] = v[t * l + r] + gate_t * v[partner_idx * l + r];
            }
        }

        let mut latent = vec![0.0f32; l];
        for li in 0..l {
            let mut sum = self.b_enc[li];
            for t in 0..seq_len {
                for m in 0..d_tok {
                    sum += self.w_enc[li * d + (t * d_tok + m)] * ctx_v[t * l + ((li + m) % l)];
                }
            }
            latent[li] = sum;
        }

        (q, k, v, ctx_v, partner_indices, gates, latent)
    }

    /// Multi-token causal Top-1 `partner_idx` resonance + projection into `MeaningSpace`.
    pub fn encode(&self, input: &[f32]) -> Vec<f32> {
        let (_, _, _, _, _, _, latent) = self.forward_internal(input);
        latent
    }

    /// Returns `(latent, partner_indices)` so callers can inspect discrete Top-1 `partner_idx` edges.
    pub fn encode_with_partners(&self, input: &[f32]) -> (Vec<f32>, Vec<usize>) {
        let (_, _, _, _, partner_indices, _, latent) = self.forward_internal(input);
        (latent, partner_indices)
    }

    /// Projects `MeaningSpace` latent vector back to output space.
    pub fn decode(&self, latent: &[f32]) -> Vec<f32> {
        let d = self.input_dim;
        let l = self.latent_dim;
        assert_eq!(latent.len(), l, "latent length must match latent_dim");

        let mut out = vec![0.0f32; d];
        for i in 0..d {
            let mut sum = self.b_dec[i];
            for li in 0..l {
                sum += self.w_dec[i * l + li] * latent[li];
            }
            out[i] = sum;
        }
        out
    }

    fn loss_only_f64(&self, input: &[f32]) -> f64 {
        let d = self.input_dim;
        let l = self.latent_dim;
        let (seq_len, d_tok) = Self::token_dims(d);
        let scale = 1.0 / (l.max(1) as f64).sqrt();
        let mut q = vec![0.0f64; seq_len * l];
        let mut k = vec![0.0f64; seq_len * l];
        let mut v = vec![0.0f64; seq_len * l];
        for t in 0..seq_len {
            for r in 0..l {
                let mut sq = 0.0f64;
                let mut sk = 0.0f64;
                let mut sv = 0.0f64;
                for m in 0..d_tok {
                    let tok_m = input[t * d_tok + m] as f64;
                    let w_idx = (t * d_tok + m) * l + r;
                    sq += self.w_q[w_idx] as f64 * tok_m;
                    sk += self.w_k[w_idx] as f64 * tok_m;
                    sv += self.w_v[w_idx] as f64 * tok_m;
                }
                q[t * l + r] = sq;
                k[t * l + r] = sk;
                v[t * l + r] = sv;
            }
        }
        let mut ctx_v = vec![0.0f64; seq_len * l];
        if seq_len > 0 {
            for r in 0..l {
                ctx_v[r] = v[r];
            }
        }
        for t in 1..seq_len {
            let mut partner_idx = 0usize;
            let mut best_score = f64::NEG_INFINITY;
            for e in 0..t {
                let mut dot = 0.0f64;
                for r in 0..l {
                    dot += q[t * l + r] * k[e * l + r];
                }
                let score = scale * dot;
                if score > best_score {
                    best_score = score;
                    partner_idx = e;
                }
            }
            let gate_t = 1.0 / (1.0 + (-best_score).exp());
            for r in 0..l {
                ctx_v[t * l + r] = v[t * l + r] + gate_t * v[partner_idx * l + r];
            }
        }
        let mut latent = vec![0.0f64; l];
        for li in 0..l {
            let mut sum = self.b_enc[li] as f64;
            for t in 0..seq_len {
                for m in 0..d_tok {
                    sum += self.w_enc[li * d + (t * d_tok + m)] as f64
                        * ctx_v[t * l + ((li + m) % l)];
                }
            }
            latent[li] = sum;
        }
        let mut loss = 0.0f64;
        for i in 0..d {
            let mut sum = self.b_dec[i] as f64;
            for li in 0..l {
                sum += self.w_dec[i * l + li] as f64 * latent[li];
            }
            let diff = sum - input[i] as f64;
            loss += diff * diff;
        }
        loss / (d as f64)
    }

    pub fn loss_only(&self, input: &[f32]) -> f32 {
        let latent = self.encode(input);
        let recon = self.decode(&latent);
        let d = self.input_dim as f32;
        recon
            .iter()
            .zip(input.iter())
            .map(|(r, x)| {
                let diff = r - x;
                diff * diff
            })
            .sum::<f32>()
            / d
    }

    #[allow(clippy::type_complexity)]
    fn analytical_grads(
        &self,
        input: &[f32],
    ) -> (
        f32,
        Vec<f32>,
        Vec<f32>,
        Vec<f32>,
        Vec<f32>,
        Vec<f32>,
        Vec<f32>,
        Vec<f32>,
    ) {
        let d = self.input_dim;
        let l = self.latent_dim;
        let (seq_len, d_tok) = Self::token_dims(d);
        let (q, k, v, ctx_v, partner_indices, gates, latent) = self.forward_internal(input);
        let recon = self.decode(&latent);

        let mut loss = 0.0f32;
        let mut d_recon = vec![0.0f32; d];
        let scale = 2.0 / (d as f32);
        for i in 0..d {
            let diff = recon[i] - input[i];
            loss += diff * diff;
            d_recon[i] = scale * diff;
        }
        loss /= d as f32;

        let mut g_w_dec = vec![0.0f32; d * l];
        let mut g_b_dec = vec![0.0f32; d];
        let mut d_latent = vec![0.0f32; l];
        for i in 0..d {
            g_b_dec[i] = d_recon[i];
            for li in 0..l {
                g_w_dec[i * l + li] = d_recon[i] * latent[li];
                d_latent[li] += self.w_dec[i * l + li] * d_recon[i];
            }
        }

        let mut g_w_enc = vec![0.0f32; l * d];
        let mut g_b_enc = vec![0.0f32; l];
        let mut d_ctx_v = vec![0.0f32; seq_len * l];
        for li in 0..l {
            g_b_enc[li] = d_latent[li];
            for t in 0..seq_len {
                for m in 0..d_tok {
                    let col = t * d_tok + m;
                    let r = (li + m) % l;
                    g_w_enc[li * d + col] = d_latent[li] * ctx_v[t * l + r];
                    d_ctx_v[t * l + r] += self.w_enc[li * d + col] * d_latent[li];
                }
            }
        }

        let mut d_v = vec![0.0f32; seq_len * l];
        let mut d_q = vec![0.0f32; seq_len * l];
        let mut d_k = vec![0.0f32; seq_len * l];
        let attn_scale = 1.0 / (l.max(1) as f32).sqrt();

        if seq_len > 0 {
            for r in 0..l {
                d_v[r] += d_ctx_v[r];
            }
        }
        for t in 1..seq_len {
            let p = partner_indices[t];
            let g = gates[t];
            let mut d_gate = 0.0f32;
            for r in 0..l {
                let dcv = d_ctx_v[t * l + r];
                d_v[t * l + r] += dcv;
                d_v[p * l + r] += g * dcv;
                d_gate += dcv * v[p * l + r];
            }
            let d_score = d_gate * g * (1.0 - g) * attn_scale;
            for r in 0..l {
                d_q[t * l + r] += d_score * k[p * l + r];
                d_k[p * l + r] += d_score * q[t * l + r];
            }
        }

        let mut g_w_q = vec![0.0f32; d * l];
        let mut g_w_k = vec![0.0f32; d * l];
        let mut g_w_v = vec![0.0f32; d * l];
        for t in 0..seq_len {
            for m in 0..d_tok {
                let tok_m = input[t * d_tok + m];
                for r in 0..l {
                    let w_idx = (t * d_tok + m) * l + r;
                    g_w_q[w_idx] = d_q[t * l + r] * tok_m;
                    g_w_k[w_idx] = d_k[t * l + r] * tok_m;
                    g_w_v[w_idx] = d_v[t * l + r] * tok_m;
                }
            }
        }

        (loss, g_w_q, g_w_k, g_w_v, g_w_enc, g_b_enc, g_w_dec, g_b_dec)
    }

    /// Computes `dL / d(input)` given upstream `d_latent = dL / d(latent)` for sandwich integration.
    pub fn forward_and_input_grad(&self, input: &[f32], d_latent: &[f32]) -> Vec<f32> {
        let d = self.input_dim;
        let l = self.latent_dim;
        assert_eq!(input.len(), d, "input length must match input_dim");
        assert_eq!(d_latent.len(), l, "d_latent length must match latent_dim");

        let (seq_len, d_tok) = Self::token_dims(d);
        let (q, k, v, _ctx_v, partner_indices, gates, _latent) = self.forward_internal(input);
        let mut d_ctx_v = vec![0.0f32; seq_len * l];
        for li in 0..l {
            for t in 0..seq_len {
                for m in 0..d_tok {
                    let col = t * d_tok + m;
                    let r = (li + m) % l;
                    d_ctx_v[t * l + r] += self.w_enc[li * d + col] * d_latent[li];
                }
            }
        }

        let mut d_v = vec![0.0f32; seq_len * l];
        let mut d_q = vec![0.0f32; seq_len * l];
        let mut d_k = vec![0.0f32; seq_len * l];
        let attn_scale = 1.0 / (l.max(1) as f32).sqrt();

        if seq_len > 0 {
            for r in 0..l {
                d_v[r] += d_ctx_v[r];
            }
        }
        for t in 1..seq_len {
            let p = partner_indices[t];
            let g = gates[t];
            let mut d_gate = 0.0f32;
            for r in 0..l {
                let dcv = d_ctx_v[t * l + r];
                d_v[t * l + r] += dcv;
                d_v[p * l + r] += g * dcv;
                d_gate += dcv * v[p * l + r];
            }
            let d_score = d_gate * g * (1.0 - g) * attn_scale;
            for r in 0..l {
                d_q[t * l + r] += d_score * k[p * l + r];
                d_k[p * l + r] += d_score * q[t * l + r];
            }
        }

        let mut d_input = vec![0.0f32; d];
        for t in 0..seq_len {
            for m in 0..d_tok {
                let mut acc = 0.0f32;
                for r in 0..l {
                    let w_idx = (t * d_tok + m) * l + r;
                    acc += d_q[t * l + r] * self.w_q[w_idx]
                        + d_k[t * l + r] * self.w_k[w_idx]
                        + d_v[t * l + r] * self.w_v[w_idx];
                }
                d_input[t * d_tok + m] = acc;
            }
        }
        d_input
    }

    /// MSE reconstruction loss + exact analytical backprop SGD step.
    pub fn train_step(&mut self, input: &[f32], lr: f32) -> f32 {
        let (loss, g_wq, g_wk, g_wv, g_wenc, g_benc, g_wdec, g_bdec) =
            self.analytical_grads(input);

        for (w, g) in self.w_q.iter_mut().zip(g_wq.iter()) {
            *w -= lr * g;
        }
        for (w, g) in self.w_k.iter_mut().zip(g_wk.iter()) {
            *w -= lr * g;
        }
        for (w, g) in self.w_v.iter_mut().zip(g_wv.iter()) {
            *w -= lr * g;
        }
        for (w, g) in self.w_enc.iter_mut().zip(g_wenc.iter()) {
            *w -= lr * g;
        }
        for (b, g) in self.b_enc.iter_mut().zip(g_benc.iter()) {
            *b -= lr * g;
        }
        for (w, g) in self.w_dec.iter_mut().zip(g_wdec.iter()) {
            *w -= lr * g;
        }
        for (b, g) in self.b_dec.iter_mut().zip(g_bdec.iter()) {
            *b -= lr * g;
        }

        loss
    }

    /// Returns max relative/absolute error between analytical and central finite-diff gradients.
    pub fn finite_diff_grad_check(&self, input: &[f32], eps: f32) -> f32 {
        let (_, g_wq, g_wk, g_wv, g_wenc, g_benc, g_wdec, g_bdec) =
            self.analytical_grads(input);

        let mut clone = AutoEncDecTri {
            input_dim: self.input_dim,
            latent_dim: self.latent_dim,
            meaning_space: MeaningSpace::new(),
            w_q: self.w_q.clone(),
            w_k: self.w_k.clone(),
            w_v: self.w_v.clone(),
            w_enc: self.w_enc.clone(),
            b_enc: self.b_enc.clone(),
            w_dec: self.w_dec.clone(),
            b_dec: self.b_dec.clone(),
        };

        let mut max_err = 0.0f32;
        let check_slice = |buf: &mut [f32],
                           grads: &[f32],
                           eval: &dyn Fn(&AutoEncDecTri) -> f32,
                           model_ref: &mut AutoEncDecTri,
                           max_err: &mut f32| {
            for idx in 0..grads.len() {
                let orig = buf[idx];
                buf[idx] = orig + eps;
                let lp = eval(model_ref);
                buf[idx] = orig - eps;
                let lm = eval(model_ref);
                buf[idx] = orig;

                let fd = (((lp as f64) - (lm as f64)) / (2.0 * eps as f64)) as f32;
                let an = grads[idx];
                let abs_err = (fd - an).abs();
                let denom = fd.abs().max(an.abs()).max(1e-6);
                let err = if denom < 1e-3 { abs_err } else { abs_err / denom };
                if err > *max_err {
                    *max_err = err;
                }
            }
        };

        // Check each parameter group
        let _ = check_slice;
        for idx in 0..g_wq.len() {
            let orig = clone.w_q[idx];
            clone.w_q[idx] = orig + eps;
            let lp = clone.loss_only_f64(input);
            clone.w_q[idx] = orig - eps;
            let lm = clone.loss_only_f64(input);
            clone.w_q[idx] = orig;
            let fd = ((lp - lm) / (2.0 * eps as f64)) as f32;
            let an = g_wq[idx];
            let abs_err = (fd - an).abs();
            let denom = fd.abs().max(an.abs()).max(1e-6);
            max_err = max_err.max(if denom < 1e-3 { abs_err } else { abs_err / denom });
        }
        for idx in 0..g_wk.len() {
            let orig = clone.w_k[idx];
            clone.w_k[idx] = orig + eps;
            let lp = clone.loss_only_f64(input);
            clone.w_k[idx] = orig - eps;
            let lm = clone.loss_only_f64(input);
            clone.w_k[idx] = orig;
            let fd = ((lp - lm) / (2.0 * eps as f64)) as f32;
            let an = g_wk[idx];
            let abs_err = (fd - an).abs();
            let denom = fd.abs().max(an.abs()).max(1e-6);
            max_err = max_err.max(if denom < 1e-3 { abs_err } else { abs_err / denom });
        }
        for idx in 0..g_wv.len() {
            let orig = clone.w_v[idx];
            clone.w_v[idx] = orig + eps;
            let lp = clone.loss_only_f64(input);
            clone.w_v[idx] = orig - eps;
            let lm = clone.loss_only_f64(input);
            clone.w_v[idx] = orig;
            let fd = ((lp - lm) / (2.0 * eps as f64)) as f32;
            let an = g_wv[idx];
            let abs_err = (fd - an).abs();
            let denom = fd.abs().max(an.abs()).max(1e-6);
            max_err = max_err.max(if denom < 1e-3 { abs_err } else { abs_err / denom });
        }
        for idx in 0..g_wenc.len() {
            let orig = clone.w_enc[idx];
            clone.w_enc[idx] = orig + eps;
            let lp = clone.loss_only_f64(input);
            clone.w_enc[idx] = orig - eps;
            let lm = clone.loss_only_f64(input);
            clone.w_enc[idx] = orig;
            let fd = ((lp - lm) / (2.0 * eps as f64)) as f32;
            let an = g_wenc[idx];
            let abs_err = (fd - an).abs();
            let denom = fd.abs().max(an.abs()).max(1e-6);
            max_err = max_err.max(if denom < 1e-3 { abs_err } else { abs_err / denom });
        }
        for idx in 0..g_benc.len() {
            let orig = clone.b_enc[idx];
            clone.b_enc[idx] = orig + eps;
            let lp = clone.loss_only_f64(input);
            clone.b_enc[idx] = orig - eps;
            let lm = clone.loss_only_f64(input);
            clone.b_enc[idx] = orig;
            let fd = ((lp - lm) / (2.0 * eps as f64)) as f32;
            let an = g_benc[idx];
            let abs_err = (fd - an).abs();
            let denom = fd.abs().max(an.abs()).max(1e-6);
            max_err = max_err.max(if denom < 1e-3 { abs_err } else { abs_err / denom });
        }
        for idx in 0..g_wdec.len() {
            let orig = clone.w_dec[idx];
            clone.w_dec[idx] = orig + eps;
            let lp = clone.loss_only_f64(input);
            clone.w_dec[idx] = orig - eps;
            let lm = clone.loss_only_f64(input);
            clone.w_dec[idx] = orig;
            let fd = ((lp - lm) / (2.0 * eps as f64)) as f32;
            let an = g_wdec[idx];
            let abs_err = (fd - an).abs();
            let denom = fd.abs().max(an.abs()).max(1e-6);
            max_err = max_err.max(if denom < 1e-3 { abs_err } else { abs_err / denom });
        }
        for idx in 0..g_bdec.len() {
            let orig = clone.b_dec[idx];
            clone.b_dec[idx] = orig + eps;
            let lp = clone.loss_only_f64(input);
            clone.b_dec[idx] = orig - eps;
            let lm = clone.loss_only_f64(input);
            clone.b_dec[idx] = orig;
            let fd = ((lp - lm) / (2.0 * eps as f64)) as f32;
            let an = g_bdec[idx];
            let abs_err = (fd - an).abs();
            let denom = fd.abs().max(an.abs()).max(1e-6);
            max_err = max_err.max(if denom < 1e-3 { abs_err } else { abs_err / denom });
        }

        max_err
    }

    pub fn serialize_into(&self, out: &mut Vec<u8>) {
        write_usize(out, self.input_dim);
        write_usize(out, self.latent_dim);
        write_f32_slice(out, &self.w_q);
        write_f32_slice(out, &self.w_k);
        write_f32_slice(out, &self.w_v);
        write_f32_slice(out, &self.w_enc);
        write_f32_slice(out, &self.b_enc);
        write_f32_slice(out, &self.w_dec);
        write_f32_slice(out, &self.b_dec);
    }

    pub fn deserialize_from(buf: &[u8], pos: &mut usize) -> Result<Self, String> {
        let input_dim = read_usize(buf, pos)?;
        let latent_dim = read_usize(buf, pos)?;
        let w_q = read_f32_vec(buf, pos)?;
        let w_k = read_f32_vec(buf, pos)?;
        let w_v = read_f32_vec(buf, pos)?;
        let w_enc = read_f32_vec(buf, pos)?;
        let b_enc = read_f32_vec(buf, pos)?;
        let w_dec = read_f32_vec(buf, pos)?;
        let b_dec = read_f32_vec(buf, pos)?;
        Ok(Self {
            input_dim,
            latent_dim,
            meaning_space: MeaningSpace::new(),
            w_q,
            w_k,
            w_v,
            w_enc,
            b_enc,
            w_dec,
            b_dec,
        })
    }
}

fn write_u8(out: &mut Vec<u8>, v: u8) {
    out.push(v);
}

fn write_u16(out: &mut Vec<u8>, v: u16) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn write_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn write_u64(out: &mut Vec<u8>, v: u64) {
    out.extend_from_slice(&v.to_le_bytes());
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

fn read_u16(buf: &[u8], pos: &mut usize) -> Result<u16, String> {
    if *pos + 2 > buf.len() {
        return Err("unexpected EOF reading u16".to_string());
    }
    let v = u16::from_le_bytes(buf[*pos..*pos + 2].try_into().unwrap());
    *pos += 2;
    Ok(v)
}

fn read_u32(buf: &[u8], pos: &mut usize) -> Result<u32, String> {
    if *pos + 4 > buf.len() {
        return Err("unexpected EOF reading u32".to_string());
    }
    let v = u32::from_le_bytes(buf[*pos..*pos + 4].try_into().unwrap());
    *pos += 4;
    Ok(v)
}

fn read_u64(buf: &[u8], pos: &mut usize) -> Result<u64, String> {
    if *pos + 8 > buf.len() {
        return Err("unexpected EOF reading u64".to_string());
    }
    let v = u64::from_le_bytes(buf[*pos..*pos + 8].try_into().unwrap());
    *pos += 8;
    Ok(v)
}

fn read_usize(buf: &[u8], pos: &mut usize) -> Result<usize, String> {
    Ok(read_u64(buf, pos)? as usize)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_autotok_let_toggle_strictly_changes_logits() {
        let mut enabled = AutoTokTri::new(true);
        enabled.observe_feedback(b"hello ", b'w', -1.5);

        let mut disabled = AutoTokTri::new(false);
        disabled.boundary_bias = enabled.boundary_bias;
        disabled.triad = enabled.triad;

        let mut logits_on = [0.0f32; 256];
        let mut logits_off = [0.0f32; 256];
        enabled.fuse_logits(&mut logits_on, b"hello ");
        disabled.fuse_logits(&mut logits_off, b"hello ");

        assert_ne!(logits_on[b'w' as usize], logits_off[b'w' as usize]);
        assert_eq!(logits_off[b'w' as usize], 0.0);
    }

    #[test]
    fn test_autoencdec_tri_finite_diff_grad_check() {
        let model = AutoEncDecTri::new(4, 2, 42);
        let input = [0.3, -0.7, 0.5, 0.1];
        let max_err = model.finite_diff_grad_check(&input, 1e-4);
        assert!(max_err < 2e-3, "finite diff max_err too high: {}", max_err);
    }

    #[test]
    fn test_autoencdec_tri_reduces_reconstruction_loss() {
        let mut model = AutoEncDecTri::new(4, 3, 7);
        let input = [0.6, -0.4, 0.2, 0.8];
        let first_loss = model.train_step(&input, 0.05);
        let mut last_loss = first_loss;
        for _ in 0..80 {
            last_loss = model.train_step(&input, 0.05);
        }
        assert!(
            last_loss < first_loss * 0.25,
            "expected loss to drop significantly: first={}, last={}",
            first_loss,
            last_loss
        );
    }

    #[test]
    fn test_autoencdec_tri_cross_position_attention() {
        let enc = AutoEncDecTri::new(8, 4, 42);
        assert_eq!(enc.w_q.len(), enc.input_dim * enc.latent_dim);
        assert_eq!(enc.w_k.len(), enc.input_dim * enc.latent_dim);
        assert_eq!(enc.w_v.len(), enc.input_dim * enc.latent_dim);
        let a = vec![1.0f32, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        let mut b = a.clone();
        b[3] = 1.0;
        let za = enc.encode(&a);
        let zb = enc.encode(&b);
        assert!(
            (za[0] - zb[0]).abs() > 1e-6,
            "perturbing j=3 did not change z[0]: za[0]={}, zb[0]={}",
            za[0],
            zb[0]
        );
    }
}
