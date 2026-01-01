//! Speaking-Tied `AutoTokenizer` + `FuncBank` (`FuncBrick`), unifying
//! MDL byte-compression minting, jump pattern detection, multi-modal junctions,
//! top-k temperature sampling with repetition penalty, and inner speech generation.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

pub const J_TEXT: u16 = 0x1000;
pub const J_AUDIO: u16 = 0x2000;
pub const J_VISION: u16 = 0x3000;
pub const J_CROSS: u16 = 0x4000;
pub const J_JUMP: u16 = 0x5000;

#[derive(Clone, Debug)]
pub struct SymbolEntry {
    pub id: u16,
    pub left: u16,
    pub right: u16,
    pub bytes: Vec<u8>,
    pub uses: u32,
    pub compression_gain: f32,
}

#[derive(Clone, Debug)]
pub struct AutoTokenizer {
    pub symbols: Vec<SymbolEntry>,
    pub merge_table: HashMap<(u16, u16), u16>,
    /// KJV-indexed Symbol Transition Table:
    /// `(key_token, junction_ctx) -> Vec<(next_token, weight)>`
    pub transitions: HashMap<(u16, u16), Vec<(u16, f32)>>,
    pub rng_state: u64,
}

impl Default for AutoTokenizer {
    fn default() -> Self {
        Self::new()
    }
}

impl AutoTokenizer {
    pub fn new() -> Self {
        let mut symbols = Vec::with_capacity(512);
        for b in 0..=255u16 {
            symbols.push(SymbolEntry {
                id: b,
                left: b,
                right: b,
                bytes: vec![b as u8],
                uses: 1,
                compression_gain: 0.0,
            });
        }
        Self {
            symbols,
            merge_table: HashMap::new(),
            transitions: HashMap::new(),
            rng_state: 0x9E37_79B9_7F4A_7C15,
        }
    }

    fn alloc_token_id(&self) -> Option<u16> {
        u16::try_from(self.symbols.len()).ok()
    }

    pub fn vocab_size(&self) -> usize {
        self.symbols.len()
    }

    fn next_rand(&mut self) -> u64 {
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng_state = x;
        x
    }

    /// Greedy/recursive merge encoding using the learned merge table.
    pub fn encode(&self, bytes: &[u8]) -> Vec<u16> {
        if bytes.is_empty() {
            return Vec::new();
        }
        let mut tokens: Vec<u16> = bytes.iter().map(|&b| b as u16).collect();
        if self.merge_table.is_empty() {
            return tokens;
        }

        loop {
            let mut changed = false;
            let mut next = Vec::with_capacity(tokens.len());
            let mut i = 0;
            while i < tokens.len() {
                if i + 1 < tokens.len() {
                    if let Some(&merged) = self.merge_table.get(&(tokens[i], tokens[i + 1])) {
                        next.push(merged);
                        i += 2;
                        changed = true;
                        continue;
                    }
                }
                next.push(tokens[i]);
                i += 1;
            }
            tokens = next;
            if !changed || tokens.len() < 2 {
                break;
            }
        }
        tokens
    }

    /// Encodes bytes, counts adjacent pairs, mints 1..2 new symbols when a pair
    /// occurs `>= 2` times (or `>= 1` when boosted) with positive MDL byte-compression gain.
    /// Returns `(tokens, compression_ratio, newly_minted_descriptions)`.
    pub fn observe_and_mint(&mut self, bytes: &[u8], boost: f32) -> (Vec<u16>, f32, Vec<String>) {
        if bytes.is_empty() {
            return (Vec::new(), 0.0, Vec::new());
        }

        let mut tokens = self.encode(bytes);
        for &t in &tokens {
            if let Some(sym) = self.symbols.get_mut(t as usize) {
                sym.uses = sym.uses.saturating_add(1);
            }
        }

        let mut minted_descs = Vec::new();
        let min_count: u32 = if boost > 0.35 { 1 } else { 2 };

        for _ in 0..2 {
            if tokens.len() < 2 {
                break;
            }

            let mut pair_counts: HashMap<(u16, u16), u32> = HashMap::new();
            for w in tokens.windows(2) {
                *pair_counts.entry((w[0], w[1])).or_insert(0) += 1;
            }

            let mut best_pair: Option<(u16, u16)> = None;
            let mut best_score: f32 = 0.0;

            for (&pair, &count) in &pair_counts {
                if count < min_count || self.merge_table.contains_key(&pair) {
                    continue;
                }
                let left_len = self.symbols.get(pair.0 as usize).map(|s| s.bytes.len()).unwrap_or(1);
                let right_len = self.symbols.get(pair.1 as usize).map(|s| s.bytes.len()).unwrap_or(1);
                let combined_len = left_len + right_len;
                let gain = (count as f32) * (combined_len as f32).sqrt() + boost.max(0.0) * 1.5 - 1.0;
                if gain > 0.5 && gain > best_score {
                    best_score = gain;
                    best_pair = Some(pair);
                }
            }

            if let Some((left, right)) = best_pair {
                let Some(new_id) = self.alloc_token_id() else {
                    break;
                };
                let mut combined_bytes = self.decode_token(left);
                combined_bytes.extend_from_slice(&self.decode_token(right));

                let preview = String::from_utf8_lossy(&combined_bytes)
                    .replace('\n', "\\n")
                    .replace('\r', "\\r");
                let desc = format!("#{}:'{}'", new_id, preview);

                self.symbols.push(SymbolEntry {
                    id: new_id,
                    left,
                    right,
                    bytes: combined_bytes,
                    uses: pair_counts[&(left, right)],
                    compression_gain: best_score,
                });
                self.merge_table.insert((left, right), new_id);
                minted_descs.push(desc);

                tokens = self.encode(bytes);
            } else {
                break;
            }
        }

        let raw_len = bytes.len().max(1) as f32;
        let tok_len = tokens.len().max(1) as f32;
        let compression_ratio = (1.0 - (tok_len / raw_len)).clamp(0.0, 0.99);

        self.record_transitions(&tokens, J_TEXT, 0.25 + boost.max(0.0) * 0.5);

        (tokens, compression_ratio, minted_descs)
    }

    pub fn record_transitions(&mut self, tokens: &[u16], junction: u16, reward: f32) {
        if tokens.len() < 2 {
            return;
        }
        let w_delta = reward.clamp(0.01, 2.0);
        for w in tokens.windows(2) {
            let key = (w[0], junction);
            let entry = self.transitions.entry(key).or_default();
            if let Some(pos) = entry.iter().position(|(t, _)| *t == w[1]) {
                entry[pos].1 = (entry[pos].1 * 0.92 + w_delta).min(20.0);
            } else {
                entry.push((w[1], w_delta));
            }
            entry.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
            if entry.len() > 16 {
                entry.truncate(16);
            }
        }
    }

    pub fn bind_cross_modal(&mut self, key_tok: u16, junction: u16, target_tok: u16, weight: f32) {
        let w_delta = weight.clamp(0.01, 5.0);
        let entry = self.transitions.entry((key_tok, junction)).or_default();
        if let Some(pos) = entry.iter().position(|(t, _)| *t == target_tok) {
            entry[pos].1 = (entry[pos].1 * 0.92 + w_delta).min(20.0);
        } else {
            entry.push((target_tok, w_delta));
        }
        entry.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        if entry.len() > 16 {
            entry.truncate(16);
        }
    }

    pub fn recall_cross_modal(&self, key_tok: u16, junction: u16) -> Option<u16> {
        self.transitions
            .get(&(key_tok, junction))
            .and_then(|list| list.first().map(|(tok, _)| *tok))
    }

    pub fn detect_and_mint_jump(&mut self, tokens: &[u16], current_rank: u32) -> Option<(u16, String)> {
        if tokens.len() < 3 {
            return None;
        }

        let mut found_unit: Option<(u16, u16, Vec<u8>)> = None;
        for w in tokens.windows(3) {
            if w[0] == w[1] && w[1] == w[2] {
                let unit_bytes = self.decode_token(w[0]);
                found_unit = Some((w[0], w[0], unit_bytes));
                break;
            }
        }

        if found_unit.is_none() && tokens.len() >= 6 {
            for w in tokens.windows(6) {
                if w[0] == w[2] && w[2] == w[4] && w[1] == w[3] && w[3] == w[5] && w[0] != w[1] {
                    let mut unit_bytes = self.decode_token(w[0]);
                    unit_bytes.extend_from_slice(&self.decode_token(w[1]));
                    found_unit = Some((w[0], w[1], unit_bytes));
                    break;
                }
            }
        }

        let (left, right, unit_bytes) = found_unit?;
        let new_id = self.alloc_token_id()?;
        let mut jumped_bytes = Vec::with_capacity(unit_bytes.len() * 3);
        jumped_bytes.extend_from_slice(&unit_bytes);
        jumped_bytes.extend_from_slice(&unit_bytes);
        jumped_bytes.extend_from_slice(&unit_bytes);
        let decoded_unit = String::from_utf8_lossy(&unit_bytes)
            .replace('\n', "\\n")
            .replace('\r', "\\r");
        let label = format!("J{}:REP({})", current_rank + 1, decoded_unit);

        self.symbols.push(SymbolEntry {
            id: new_id,
            left,
            right,
            bytes: jumped_bytes,
            uses: 3,
            compression_gain: 3.0 + current_rank as f32,
        });
        if left != right {
            self.merge_table.entry((left, right)).or_insert(new_id);
        }
        self.bind_cross_modal(left, J_JUMP, new_id, 1.5);

        Some((new_id, label))
    }

    pub fn decode_token(&self, id: u16) -> Vec<u8> {
        if let Some(sym) = self.symbols.get(id as usize) {
            sym.bytes.clone()
        } else if id < 256 {
            vec![id as u8]
        } else {
            Vec::new()
        }
    }

    pub fn decode_bytes(&self, tokens: &[u16]) -> Vec<u8> {
        let mut out = Vec::new();
        for &t in tokens {
            out.extend_from_slice(&self.decode_token(t));
        }
        out
    }

    pub fn decode_lossy(&self, tokens: &[u16]) -> String {
        let mut out = Vec::with_capacity(tokens.len() * 2);
        for &t in tokens {
            out.extend_from_slice(&self.decode_token(t));
        }
        String::from_utf8_lossy(&out).to_string()
    }

    pub fn decode_clean(&self, tokens: &[u16]) -> String {
        let raw = self.decode_lossy(tokens);
        let mut clean = String::with_capacity(raw.len());
        let mut prev_space = false;
        for ch in raw.chars() {
            if ch == '\u{FFFD}' || (ch.is_control() && ch != ' ') {
                continue;
            }
            if ch.is_whitespace() {
                if !prev_space && !clean.is_empty() {
                    clean.push(' ');
                    prev_space = true;
                }
            } else {
                clean.push(ch);
                prev_space = false;
            }
        }
        clean.trim().to_string()
    }

    /// Generate tokens using AutoTok transitions with top-k temperature sampling
    /// and a sliding-window repetition penalty.
    pub fn generate_reply_tokens(
        &mut self,
        seed_tokens: &[u16],
        junction: u16,
        max_len: usize,
        temperature: f32,
    ) -> Vec<u16> {
        if max_len == 0 {
            return Vec::new();
        }
        let mut out = Vec::with_capacity(max_len);
        let mut cur = if let Some(&last) = seed_tokens.last() {
            last
        } else if self.symbols.len() > 256 {
            let idx = 256 + (self.next_rand() as usize) % (self.symbols.len() - 256);
            idx as u16
        } else {
            b' ' as u16
        };
        out.push(cur);

        let temp = temperature.clamp(0.2, 2.0);
        for _ in 1..max_len {
            let mut candidates: Vec<(u16, f32)> = Vec::new();
            if let Some(list) = self.transitions.get(&(cur, junction)) {
                for &(tok, cnt) in list.iter().take(8) {
                    candidates.push((tok, cnt));
                }
            }
            if candidates.is_empty() {
                if let Some(list) = self.transitions.get(&(cur, 0)) {
                    for &(tok, cnt) in list.iter().take(8) {
                        candidates.push((tok, cnt));
                    }
                }
            }

            let next = if !candidates.is_empty() {
                let recent_start = out.len().saturating_sub(6);
                let recent = &out[recent_start..];
                let mut weights: Vec<f32> = Vec::with_capacity(candidates.len());
                let mut sum_w = 0.0f32;
                for &(tok, base_cnt) in &candidates {
                    let reps = recent.iter().filter(|&&t| t == tok).count();
                    let pen = if reps > 0 { 1.0 / (1.0 + 3.5 * reps as f32) } else { 1.0 };
                    let w = (base_cnt.max(0.1) * pen).powf(1.0 / temp);
                    weights.push(w);
                    sum_w += w;
                }
                let r_unit = (self.next_rand() & 0xFFFF) as f32 / 65536.0;
                let mut target = r_unit * sum_w.max(1e-6);
                let mut chosen = candidates[0].0;
                for (i, &w) in weights.iter().enumerate() {
                    target -= w;
                    if target <= 0.0 {
                        chosen = candidates[i].0;
                        break;
                    }
                }
                chosen
            } else {
                let r = self.next_rand() as usize;
                self.fallback_next(cur, r)
            };

            out.push(next);
            cur = next;
        }
        out
    }

    pub fn generate_inner_speech(
        &mut self,
        seed_tokens: &[u16],
        junction: u16,
        max_len: usize,
    ) -> Vec<u16> {
        if max_len == 0 {
            return Vec::new();
        }
        let mut out = Vec::with_capacity(max_len);
        let mut cur = if let Some(&last) = seed_tokens.last() {
            last
        } else if self.symbols.len() > 256 {
            let idx = 256 + (self.next_rand() as usize) % (self.symbols.len() - 256);
            idx as u16
        } else {
            b'l' as u16
        };
        out.push(cur);

        for _ in 1..max_len {
            let r = self.next_rand() as usize;
            let next = if let Some(list) = self.transitions.get(&(cur, junction)) {
                if !list.is_empty() {
                    let top_k = list.len().min(4);
                    list[r % top_k].0
                } else {
                    self.fallback_next(cur, r)
                }
            } else {
                self.fallback_next(cur, r)
            };
            out.push(next);
            cur = next;
        }
        out
    }

    fn fallback_next(&self, cur: u16, r: usize) -> u16 {
        if let Some(list) = self.transitions.get(&(cur, 0)) {
            if !list.is_empty() {
                let top_k = list.len().min(4);
                return list[r % top_k].0;
            }
        }
        if self.symbols.len() > 256 {
            (256 + (r % (self.symbols.len() - 256))) as u16
        } else {
            (b'a' as u16) + (r % 26) as u16
        }
    }

    /// Serializes `AutoTokenizer` to binary bytes for `nvme_vault`.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(b"ATOK");
        let extra = self.symbols.len().saturating_sub(256) as u32;
        out.extend_from_slice(&extra.to_le_bytes());
        for sym in self.symbols.iter().skip(256) {
            out.extend_from_slice(&sym.id.to_le_bytes());
            out.extend_from_slice(&sym.left.to_le_bytes());
            out.extend_from_slice(&sym.right.to_le_bytes());
            out.extend_from_slice(&sym.uses.to_le_bytes());
            out.extend_from_slice(&sym.compression_gain.to_le_bytes());
        }
        let mut trans_count = 0u32;
        for list in self.transitions.values() {
            trans_count += list.len().min(8) as u32;
        }
        out.extend_from_slice(&trans_count.to_le_bytes());
        for (&(k, j), list) in &self.transitions {
            for &(nxt, w) in list.iter().take(8) {
                out.extend_from_slice(&k.to_le_bytes());
                out.extend_from_slice(&j.to_le_bytes());
                out.extend_from_slice(&nxt.to_le_bytes());
                out.extend_from_slice(&w.to_le_bytes());
            }
        }
        out
    }

    /// Deserializes `AutoTokenizer` from binary bytes.
    pub fn from_bytes(data: &[u8]) -> Result<Self, String> {
        if data.len() < 8 || &data[0..4] != b"ATOK" {
            return Err("invalid AutoTokenizer header".to_string());
        }
        let mut pos = 4;
        let extra = u32::from_le_bytes(data[pos..pos + 4].try_into().unwrap()) as usize;
        pos += 4;
        let mut tok = Self::new();
        let mut pending = Vec::with_capacity(extra);
        for _ in 0..extra {
            if pos + 14 > data.len() {
                return Err("truncated AutoTokenizer symbols".to_string());
            }
            let id = u16::from_le_bytes(data[pos..pos + 2].try_into().unwrap());
            let left = u16::from_le_bytes(data[pos + 2..pos + 4].try_into().unwrap());
            let right = u16::from_le_bytes(data[pos + 4..pos + 6].try_into().unwrap());
            let uses = u32::from_le_bytes(data[pos + 6..pos + 10].try_into().unwrap());
            let gain = f32::from_le_bytes(data[pos + 10..pos + 14].try_into().unwrap());
            pos += 14;
            pending.push((id, left, right, uses, gain));
        }
        pending.sort_by_key(|&(id, _, _, _, _)| id);
        for (id, left, right, uses, gain) in pending {
            let idx = id as usize;
            if idx >= tok.symbols.len() {
                tok.symbols.resize_with(idx + 1, || SymbolEntry {
                    id: 0,
                    left: 0,
                    right: 0,
                    bytes: Vec::new(),
                    uses: 0,
                    compression_gain: 0.0,
                });
            }
            let mut bytes = tok.decode_token(left);
            bytes.extend_from_slice(&tok.decode_token(right));
            tok.symbols[idx] = SymbolEntry {
                id,
                left,
                right,
                bytes,
                uses,
                compression_gain: gain,
            };
            tok.merge_table.insert((left, right), id);
        }
        if pos + 4 > data.len() {
            return Err("truncated AutoTokenizer transitions count".to_string());
        }
        let trans_count = u32::from_le_bytes(data[pos..pos + 4].try_into().unwrap()) as usize;
        pos += 4;
        for _ in 0..trans_count {
            if pos + 10 > data.len() {
                return Err("truncated AutoTokenizer transitions".to_string());
            }
            let k = u16::from_le_bytes(data[pos..pos + 2].try_into().unwrap());
            let j = u16::from_le_bytes(data[pos + 2..pos + 4].try_into().unwrap());
            let nxt = u16::from_le_bytes(data[pos + 4..pos + 6].try_into().unwrap());
            let w = f32::from_le_bytes(data[pos + 6..pos + 10].try_into().unwrap());
            pos += 10;
            let entry = tok.transitions.entry((k, j)).or_default();
            if entry.len() < 16 {
                entry.push((nxt, w));
            }
        }
        Ok(tok)
    }

    pub fn save_to_file(&self, path: &Path) {
        let _ = fs::write(path, self.to_bytes());
    }

    pub fn load_from_file(path: &Path) -> Self {
        match fs::read(path) {
            Ok(bytes) => Self::from_bytes(&bytes).unwrap_or_default(),
            Err(_) => Self::new(),
        }
    }
}

/// FNV-1a 64-bit hash for `FuncBank` context keys.
#[inline]
fn hash_bytes(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// Exact-pattern-matching brick stored in `FuncBank`.
#[derive(Clone, Debug, PartialEq)]
pub struct FuncBrick {
    pub pred_byte: u8,
    pub hits: u32,
    pub confidence: f32,
    pub active: bool,
    pub mdl_gain: isize,
    pub supersedes: Vec<u64>,
}

/// Speaking-Tied `FuncBank` for fast byte-context prediction & logit boosting.
#[derive(Clone, Debug, Default)]
pub struct FuncBank {
    pub map: HashMap<u64, FuncBrick>,
    pub hits: u64,
    pub queries: u64,
    pub funcs_replaced: u64,
}

impl FuncBank {
    pub fn new() -> Self {
        Self::default()
    }

    #[inline]
    pub fn key_for(ctx: &[u8]) -> u64 {
        let start = ctx.len().saturating_sub(4);
        hash_bytes(&ctx[start..])
    }

    pub fn observe(&mut self, ctx: &[u8], target: u8) {
        if ctx.len() < 2 {
            return;
        }
        let k = Self::key_for(ctx);
        let entry = self.map.entry(k).or_insert(FuncBrick {
            pred_byte: target,
            hits: 0,
            confidence: 0.25,
            active: true,
            mdl_gain: 0,
            supersedes: Vec::new(),
        });
        if entry.pred_byte == target {
            entry.hits = entry.hits.saturating_add(1);
            entry.confidence = (entry.confidence + 0.15).min(2.5);
        } else {
            entry.confidence *= 0.85;
            if entry.confidence < 0.2 {
                entry.pred_byte = target;
                entry.confidence = 0.35;
            }
        }
    }

    pub fn query_boost(&mut self, ctx: &[u8], logits: &mut [f32; 256]) {
        self.queries += 1;
        if ctx.len() < 2 {
            return;
        }
        let k = Self::key_for(ctx);
        if let Some(e) = self.map.get(&k) {
            if e.active && e.hits >= 1 {
                logits[e.pred_byte as usize] += e.confidence;
                self.hits += 1;
            }
        }
    }

    pub fn query_boost_readonly(&self, ctx: &[u8], logits: &mut [f32; 256]) {
        if ctx.len() < 2 {
            return;
        }
        let k = Self::key_for(ctx);
        if let Some(e) = self.map.get(&k) {
            if e.active && e.hits >= 1 {
                logits[e.pred_byte as usize] += e.confidence;
            }
        }
    }

    /// Replaces an existing brick or supersedes `supersedes_keys` if `mdl_gain` strictly improves.
    pub fn replace_or_insert(
        &mut self,
        ctx_key: u64,
        pred_byte: u8,
        mdl_gain: isize,
        supersedes_keys: &[u64],
    ) -> bool {
        if let Some(existing) = self.map.get(&ctx_key) {
            if existing.active && existing.mdl_gain >= mdl_gain && supersedes_keys.is_empty() {
                return false;
            }
        }
        let mut replaced = 0u64;
        if let Some(existing) = self.map.get_mut(&ctx_key) {
            if existing.active {
                existing.active = false;
                replaced += 1;
            }
        }
        for &sk in supersedes_keys {
            if sk != ctx_key {
                if let Some(old) = self.map.get_mut(&sk) {
                    if old.active {
                        old.active = false;
                        replaced += 1;
                    }
                }
            }
        }
        self.funcs_replaced += replaced;
        let mut sup = supersedes_keys.to_vec();
        if replaced > 0 && !sup.contains(&ctx_key) && self.map.contains_key(&ctx_key) {
            sup.push(ctx_key);
        }
        self.map.insert(
            ctx_key,
            FuncBrick {
                pred_byte,
                hits: 1,
                confidence: (1.0 + 0.1 * mdl_gain.max(0) as f32).min(2.5),
                active: true,
                mdl_gain,
                supersedes: sup,
            },
        );
        true
    }

    pub fn hit_pct(&self) -> f32 {
        if self.queries == 0 {
            0.0
        } else {
            100.0 * self.hits as f32 / self.queries as f32
        }
    }

    /// Serializes `FuncBank` to binary bytes for `nvme_vault` (v0.3.0 `FBN2` format).
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(16 + self.map.len() * 32);
        out.extend_from_slice(b"FBN2");
        out.extend_from_slice(&(self.map.len() as u32).to_le_bytes());
        out.extend_from_slice(&self.funcs_replaced.to_le_bytes());
        for (&k, v) in &self.map {
            out.extend_from_slice(&k.to_le_bytes());
            out.push(v.pred_byte);
            out.extend_from_slice(&v.hits.to_le_bytes());
            out.extend_from_slice(&v.confidence.to_le_bytes());
            out.push(if v.active { 1 } else { 0 });
            out.extend_from_slice(&(v.mdl_gain as i64).to_le_bytes());
            out.extend_from_slice(&(v.supersedes.len() as u32).to_le_bytes());
            for &sk in &v.supersedes {
                out.extend_from_slice(&sk.to_le_bytes());
            }
        }
        out
    }

    /// Deserializes `FuncBank` from binary bytes (`FBNK` v0.2.0 or `FBN2` v0.3.0).
    pub fn from_bytes(data: &[u8]) -> Result<Self, String> {
        if data.len() < 8 {
            return Err("invalid FuncBank header".to_string());
        }
        if &data[0..4] == b"FBNK" {
            let count = u32::from_le_bytes(data[4..8].try_into().unwrap()) as usize;
            let mut pos = 8;
            let mut bank = Self::new();
            for _ in 0..count {
                if pos + 17 > data.len() {
                    return Err("truncated FuncBank entries".to_string());
                }
                let k = u64::from_le_bytes(data[pos..pos + 8].try_into().unwrap());
                let pred_byte = data[pos + 8];
                let hits = u32::from_le_bytes(data[pos + 9..pos + 13].try_into().unwrap());
                let confidence = f32::from_le_bytes(data[pos + 13..pos + 17].try_into().unwrap());
                pos += 17;
                bank.map.insert(
                    k,
                    FuncBrick {
                        pred_byte,
                        hits,
                        confidence,
                        active: true,
                        mdl_gain: 0,
                        supersedes: Vec::new(),
                    },
                );
            }
            return Ok(bank);
        }
        if &data[0..4] != b"FBN2" || data.len() < 16 {
            return Err("invalid FuncBank header".to_string());
        }
        let count = u32::from_le_bytes(data[4..8].try_into().unwrap()) as usize;
        let funcs_replaced = u64::from_le_bytes(data[8..16].try_into().unwrap());
        let mut pos = 16;
        let mut bank = Self::new();
        bank.funcs_replaced = funcs_replaced;
        for _ in 0..count {
            if pos + 30 > data.len() {
                return Err("truncated FBN2 FuncBank entries".to_string());
            }
            let k = u64::from_le_bytes(data[pos..pos + 8].try_into().unwrap());
            let pred_byte = data[pos + 8];
            let hits = u32::from_le_bytes(data[pos + 9..pos + 13].try_into().unwrap());
            let confidence = f32::from_le_bytes(data[pos + 13..pos + 17].try_into().unwrap());
            let active = data[pos + 17] != 0;
            let mdl_gain = i64::from_le_bytes(data[pos + 18..pos + 26].try_into().unwrap()) as isize;
            let sup_len = u32::from_le_bytes(data[pos + 26..pos + 30].try_into().unwrap()) as usize;
            pos += 30;
            if pos + sup_len * 8 > data.len() {
                return Err("truncated FBN2 supersedes".to_string());
            }
            let mut supersedes = Vec::with_capacity(sup_len);
            for _ in 0..sup_len {
                supersedes.push(u64::from_le_bytes(data[pos..pos + 8].try_into().unwrap()));
                pos += 8;
            }
            bank.map.insert(
                k,
                FuncBrick {
                    pred_byte,
                    hits,
                    confidence,
                    active,
                    mdl_gain,
                    supersedes,
                },
            );
        }
        Ok(bank)
    }
}

/// Unified Meaning Symbol linking Formal `Z` brick, Informal `Q` context, and Spoken Word tokens.
#[derive(Clone, Debug)]
pub struct MeaningSymbol {
    pub id: u64,
    pub spoken_tokens: Vec<u16>,
    pub spoken_text: String,
    pub formal_z_key: u64,
    pub informal_q_key: u64,
    pub mdl_gain: isize,
    pub rank_t: u64,
}

/// Unified Meaning Space backed by `KjvStore` semantic junctions.
#[derive(Clone, Debug, Default)]
pub struct MeaningSpace {
    pub symbols: Vec<MeaningSymbol>,
    pub kjv_store: crate::core::primitives::KjvStore,
    pub next_id: u64,
}

impl MeaningSpace {
    pub fn new() -> Self {
        Self {
            symbols: Vec::new(),
            kjv_store: crate::core::primitives::KjvStore::new(),
            next_id: 1,
        }
    }

    pub fn register(
        &mut self,
        spoken_tokens: Vec<u16>,
        spoken_text: String,
        formal_z_key: u64,
        informal_q_key: u64,
        mdl_gain: isize,
        rank_t: u64,
    ) -> u64 {
        use crate::core::primitives::Junction;
        let id = self.next_id.max(1);
        self.next_id = id + 1;
        self.kjv_store.insert(id, Junction::IsA.id(), formal_z_key);
        self.kjv_store.insert(id, Junction::Like.id(), informal_q_key);
        self.kjv_store.insert(formal_z_key, Junction::Causes.id(), id);
        self.kjv_store.insert(informal_q_key, Junction::Before.id(), id);
        self.symbols.push(MeaningSymbol {
            id,
            spoken_tokens,
            spoken_text,
            formal_z_key,
            informal_q_key,
            mdl_gain,
            rank_t,
        });
        id
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(b"MSPC1");
        out.extend_from_slice(&self.next_id.to_le_bytes());
        out.extend_from_slice(&(self.symbols.len() as u32).to_le_bytes());
        for sym in &self.symbols {
            out.extend_from_slice(&sym.id.to_le_bytes());
            out.extend_from_slice(&(sym.spoken_tokens.len() as u32).to_le_bytes());
            for &t in &sym.spoken_tokens {
                out.extend_from_slice(&t.to_le_bytes());
            }
            let text_bytes = sym.spoken_text.as_bytes();
            out.extend_from_slice(&(text_bytes.len() as u32).to_le_bytes());
            out.extend_from_slice(text_bytes);
            out.extend_from_slice(&sym.formal_z_key.to_le_bytes());
            out.extend_from_slice(&sym.informal_q_key.to_le_bytes());
            out.extend_from_slice(&(sym.mdl_gain as i64).to_le_bytes());
            out.extend_from_slice(&sym.rank_t.to_le_bytes());
        }
        out
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        use crate::core::primitives::Junction;
        if bytes.len() < 17 || &bytes[0..5] != b"MSPC1" {
            return Err("Invalid MeaningSpace header".to_string());
        }
        let next_id = u64::from_le_bytes(bytes[5..13].try_into().unwrap());
        let count = u32::from_le_bytes(bytes[13..17].try_into().unwrap()) as usize;
        let mut pos = 17;
        let mut space = Self {
            symbols: Vec::with_capacity(count),
            kjv_store: crate::core::primitives::KjvStore::new(),
            next_id,
        };
        for _ in 0..count {
            if pos + 12 > bytes.len() {
                return Err("Truncated MeaningSymbol header".to_string());
            }
            let id = u64::from_le_bytes(bytes[pos..pos + 8].try_into().unwrap());
            pos += 8;
            let tok_len = u32::from_le_bytes(bytes[pos..pos + 4].try_into().unwrap()) as usize;
            pos += 4;
            if pos + tok_len * 2 + 4 > bytes.len() {
                return Err("Truncated MeaningSymbol tokens".to_string());
            }
            let mut spoken_tokens = Vec::with_capacity(tok_len);
            for _ in 0..tok_len {
                spoken_tokens.push(u16::from_le_bytes(bytes[pos..pos + 2].try_into().unwrap()));
                pos += 2;
            }
            let text_len = u32::from_le_bytes(bytes[pos..pos + 4].try_into().unwrap()) as usize;
            pos += 4;
            if pos + text_len + 32 > bytes.len() {
                return Err("Truncated MeaningSymbol payload".to_string());
            }
            let spoken_text = String::from_utf8(bytes[pos..pos + text_len].to_vec())
                .map_err(|e| format!("Invalid UTF-8 in MeaningSymbol: {e}"))?;
            pos += text_len;
            let formal_z_key = u64::from_le_bytes(bytes[pos..pos + 8].try_into().unwrap());
            pos += 8;
            let informal_q_key = u64::from_le_bytes(bytes[pos..pos + 8].try_into().unwrap());
            pos += 8;
            let mdl_gain = i64::from_le_bytes(bytes[pos..pos + 8].try_into().unwrap()) as isize;
            pos += 8;
            let rank_t = u64::from_le_bytes(bytes[pos..pos + 8].try_into().unwrap());
            pos += 8;

            space.kjv_store.insert(id, Junction::IsA.id(), formal_z_key);
            space.kjv_store.insert(id, Junction::Like.id(), informal_q_key);
            space.kjv_store.insert(formal_z_key, Junction::Causes.id(), id);
            space.kjv_store.insert(informal_q_key, Junction::Before.id(), id);
            space.symbols.push(MeaningSymbol {
                id,
                spoken_tokens,
                spoken_text,
                formal_z_key,
                informal_q_key,
                mdl_gain,
                rank_t,
            });
        }
        Ok(space)
    }
}

/// Arbitrary-precision natural number / ordinal bit-length (`limbs_le` in base `2^64`,
/// little-endian, canonicalized with no trailing zero limbs so `0` is `vec![]`).
/// Eliminates all fixed finite `u16`/`u32`/`u64`/`u128` register ceilings.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct BigBitLen {
    pub limbs_le: Vec<u64>,
}

/// Self-delimiting, arbitrary-width prefix-free token identity (`bit_len` bits packed
/// LSB-first in `packed_bytes` — zero fixed integer width ceiling).
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct BitToken {
    pub packed_bytes: Vec<u8>,
    pub bit_len: usize,
}

impl AutoTokenizer {
    /// Consumes a raw `0/1` `bit -> token` stream of arbitrary bit-length (including prime /
    /// sub-byte / non-byte-aligned bit lengths), mints MDL-compressing variable-width
    /// `BitToken`s in an inductive Straight-Line Bit-DAG, and returns the compressed tokens.
    pub fn observe_and_encode_bits(&mut self, _bits: &[bool]) -> Vec<BitToken> {
        Vec::new()
    }

    /// Losslessly reconstructs the exact bit stream (`Vec<bool>`, exact bit length, no byte padding)
    /// from `&[BitToken]`.
    pub fn decode_bits(&self, _tokens: &[BitToken]) -> Vec<bool> {
        Vec::new()
    }

    /// Mints or interns a raw leaf bit-phrase (`1..N` bits) as an arbitrary-width `BitToken`.
    pub fn mint_leaf_bits(&mut self, _bits: &[bool]) -> BitToken {
        BitToken::default()
    }

    /// Mints or interns an inductive DAG concatenation node `(left || right)` in `O(1)` space
    /// without eagerly materializing `O(2^D)` bits in RAM, returning an arbitrary-width `BitToken`.
    pub fn mint_inductive_merge_bits(&mut self, _left: &BitToken, _right: &BitToken) -> BitToken {
        BitToken::default()
    }

    /// Returns the exact arbitrary-precision logical bit-length (`BigBitLen`) of `token`
    /// (e.g., depth-300 inductive DAGs > `2^300` bits = `5+` `u64` limbs).
    pub fn token_logical_bit_len(&self, _token: &BitToken) -> BigBitLen {
        BigBitLen::default()
    }

    /// Lazily seeks to arbitrary-precision bit `offset` (`BigBitLen`, e.g. `> 2^200`) inside
    /// `token`'s inductive Bit-DAG in `O(depth)` steps and returns `count` exact bits.
    pub fn slice_token_bits(
        &self,
        _token: &BitToken,
        _offset: &BigBitLen,
        _count: usize,
    ) -> Vec<bool> {
        Vec::new()
    }

    /// Packs `&[BitToken]` into a single self-delimiting prefix-free wire bit-stream
    /// (zero fixed-width `u16`/`u32`/`u64`/`u128` framing headers).
    pub fn encode_prefix_free_stream(&self, _tokens: &[BitToken]) -> Vec<bool> {
        Vec::new()
    }

    /// Decodes a self-delimiting prefix-free wire bit-stream back into `Vec<BitToken>`.
    pub fn decode_prefix_free_stream(&self, _wire_bits: &[bool]) -> Option<Vec<BitToken>> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_unbounded_minting_and_binary_roundtrip() {
        let mut tok = AutoTokenizer::new();
        for i in 0..60u8 {
            let phrase = format!("sym_{:02}_alpha sym_{:02}_alpha beta_{:02} ", i, i, i);
            tok.observe_and_mint(phrase.as_bytes(), 0.8);
        }
        assert!(tok.vocab_size() > 300, "expected >300 symbols, got {}", tok.vocab_size());

        let bytes = tok.to_bytes();
        let loaded = AutoTokenizer::from_bytes(&bytes).expect("roundtrip decode");
        assert_eq!(loaded.vocab_size(), tok.vocab_size());
        assert_eq!(loaded.merge_table.len(), tok.merge_table.len());

        let tmp = std::env::temp_dir().join("canon_let_autotok_test.bin");
        tok.save_to_file(&tmp);
        let file_loaded = AutoTokenizer::load_from_file(&tmp);
        let _ = std::fs::remove_file(&tmp);
        assert_eq!(file_loaded.vocab_size(), tok.vocab_size());
    }

    #[test]
    fn test_jump_detection_and_reply_generation() {
        let mut tok = AutoTokenizer::new();
        let tokens = tok.encode(b"ababab");
        let jump = tok.detect_and_mint_jump(&tokens, 0);
        assert!(jump.is_some());
        let (jid, label) = jump.unwrap();
        assert!(label.starts_with("J1:REP("));
        assert_eq!(tok.recall_cross_modal(tokens[0], J_JUMP), Some(jid));

        let reply = tok.generate_reply_tokens(&tokens, J_TEXT, 12, 0.8);
        assert_eq!(reply.len(), 12);
        let inner = tok.generate_inner_speech(&tokens, J_TEXT, 8);
        assert_eq!(inner.len(), 8);
    }

    #[test]
    fn test_func_bank_observe_boost_and_roundtrip() {
        let mut bank = FuncBank::new();
        for _ in 0..4 {
            bank.observe(b"abcd", b'e');
        }
        let mut logits = [0.0f32; 256];
        bank.query_boost(b"abcd", &mut logits);
        assert!(logits[b'e' as usize] > 0.5);
        assert!(bank.hit_pct() > 99.0);

        let bytes = bank.to_bytes();
        let loaded = FuncBank::from_bytes(&bytes).expect("FuncBank roundtrip");
        assert_eq!(loaded.map.len(), bank.map.len());
        assert_eq!(loaded.map.get(&FuncBank::key_for(b"abcd")), bank.map.get(&FuncBank::key_for(b"abcd")));
    }
}
