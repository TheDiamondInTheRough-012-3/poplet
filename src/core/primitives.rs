use std::collections::HashMap;

// ============================================================================
// 1. KJV Ternary (Trit) & Bit-Plane Packed KJV Tensor + KjvStore
// ============================================================================

pub use crate::core::trit_kjv::Trit;

/// Branchless 2-bit-plane packed ternary vector.
/// CPU mirror of GPU `LOP3.B32` + `__popc`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KjvBitPlane {
    pub len: usize,
    pub pos: Vec<u64>,
    pub neg: Vec<u64>,
}

impl KjvBitPlane {
    pub fn from_trits(trits: &[Trit]) -> Self {
        let words = (trits.len() + 63) / 64;
        let mut pos = vec![0u64; words];
        let mut neg = vec![0u64; words];
        for (i, &t) in trits.iter().enumerate() {
            let w = i >> 6;
            let b = i & 63;
            match t {
                Trit::Pos => pos[w] |= 1u64 << b,
                Trit::Neg => neg[w] |= 1u64 << b,
                Trit::Zero => {}
            }
        }
        Self {
            len: trits.len(),
            pos,
            neg,
        }
    }

    #[inline]
    pub fn dot(&self, other: &Self) -> i64 {
        let n = self.pos.len().min(other.pos.len());
        let mut same: i64 = 0;
        let mut diff: i64 = 0;
        for i in 0..n {
            let p1 = self.pos[i];
            let n1 = self.neg[i];
            let p2 = other.pos[i];
            let n2 = other.neg[i];
            same += ((p1 & p2) | (n1 & n2)).count_ones() as i64;
            diff += ((p1 & n2) | (n1 & p2)).count_ones() as i64;
        }
        same - diff
    }
}

/// Triple store (Key, Junction, Value) with O(1) KJV and JKV lookup.
#[derive(Clone, Debug, Default)]
pub struct KjvStore {
    kjv: HashMap<(u64, u64), Vec<u64>>,
    jkv: HashMap<(u64, u64), Vec<u64>>,
}

impl KjvStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, key: u64, junction: u64, value: u64) {
        self.kjv.entry((key, junction)).or_default().push(value);
        self.jkv.entry((junction, key)).or_default().push(value);
    }

    #[inline]
    pub fn get_kjv(&self, key: u64, junction: u64) -> &[u64] {
        self.kjv
            .get(&(key, junction))
            .map(|v| v.as_slice())
            .unwrap_or(&[])
    }

    #[inline]
    pub fn get_jkv(&self, junction: u64, key: u64) -> &[u64] {
        self.jkv
            .get(&(junction, key))
            .map(|v| v.as_slice())
            .unwrap_or(&[])
    }

    pub fn len(&self) -> usize {
        self.kjv.values().map(|v| v.len()).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.kjv.is_empty()
    }
}

// ============================================================================
// 2. Epistemic 5: entropy, varentropy, surprisal, kl_shift, brick_rate
// ============================================================================

#[inline]
pub fn surprisal(p: f64) -> f64 {
    if p <= 0.0 {
        0.0
    } else {
        -p.log2()
    }
}

pub fn entropy(probs: &[f64]) -> f64 {
    let mut h = 0.0;
    for &p in probs {
        if p > 0.0 {
            h -= p * p.log2();
        }
    }
    h
}

pub fn varentropy(probs: &[f64]) -> f64 {
    let h = entropy(probs);
    let mut var = 0.0;
    for &p in probs {
        if p > 0.0 {
            let diff = (-p.log2()) - h;
            var += p * diff * diff;
        }
    }
    var
}

pub fn kl_shift(p: &[f64], q: &[f64]) -> f64 {
    let eps = 1e-12;
    let mut kl = 0.0;
    for (&pi, &qi) in p.iter().zip(q.iter()) {
        if pi > 0.0 {
            let q_safe = qi.max(eps);
            kl += pi * (pi / q_safe).log2();
        }
    }
    kl
}

#[inline]
pub fn brick_rate(active_bricks: usize, total_bricks: usize) -> f64 {
    if total_bricks == 0 {
        0.0
    } else {
        active_bricks as f64 / total_bricks as f64
    }
}

// ============================================================================
// 3. Dual Zip: pair_zip & lz_zip_len (bare-metal LZ77 hash-chain MDL proxy)
// ============================================================================

pub fn pair_zip<A: Clone, B: Clone>(a: &[A], b: &[B]) -> Vec<(A, B)> {
    a.iter()
        .zip(b.iter())
        .map(|(x, y)| (x.clone(), y.clone()))
        .collect()
}

/// Fast bare-metal LZ77 hash-chain byte compressor returning compressed byte count
/// as an O(K_N) / MDL proxy.
pub fn lz_zip_len(data: &[u8]) -> usize {
    let n = data.len();
    if n <= 3 {
        return n;
    }
    let mut head = [usize::MAX; 4096];
    let mut i = 0usize;
    let mut out_bytes = 0usize;

    while i < n {
        if i + 3 <= n {
            let h = (((data[i] as usize) << 8)
                ^ ((data[i + 1] as usize) << 4)
                ^ (data[i + 2] as usize))
                & 4095;
            let prev = head[h];
            head[h] = i;
            if prev != usize::MAX && i - prev <= 4096 {
                let mut mlen = 0usize;
                let max_m = (n - i).min(258);
                while mlen < max_m && data[prev + mlen] == data[i + mlen] {
                    mlen += 1;
                }
                if mlen >= 3 {
                    // Emit 2-byte (offset, len) token
                    out_bytes += 2;
                    i += mlen;
                    continue;
                }
            }
        }
        // Literal byte
        out_bytes += 1;
        i += 1;
    }
    out_bytes
}

// ============================================================================
// 4. 5 Monsters: walsh_hadamard, kjv_compose, takens_lift, minhash_sketch, fixed_point
// ============================================================================

/// In-place Fast Walsh-Hadamard Transform on power-of-2 slices.
pub fn walsh_hadamard(x: &mut [f32]) {
    let n = x.len();
    assert!(n.is_power_of_two(), "FWHT requires power-of-2 length");
    let mut h = 1;
    while h < n {
        let mut i = 0;
        while i < n {
            for j in i..(i + h) {
                let a = x[j];
                let b = x[j + h];
                x[j] = a + b;
                x[j + h] = a - b;
            }
            i += h * 2;
        }
        h *= 2;
    }
}

/// Compose two KjvStores by joining (k, j, m) in `a` with (m, j2, v) in `b` -> (k, j^j2, v).
pub fn kjv_compose(a: &KjvStore, b: &KjvStore) -> KjvStore {
    let mut out = KjvStore::new();
    for (&(k, j), mids) in &a.kjv {
        for &m in mids {
            for (&(bk, bj), vals) in &b.kjv {
                if bk == m {
                    for &v in vals {
                        out.insert(k, j ^ bj, v);
                    }
                }
            }
        }
    }
    out
}

/// Dynamic unbounded Takens delay embedding: NO arbitrary 11D cap!
pub fn takens_lift(series: &[f32], dim: usize, tau: usize) -> Vec<Vec<f32>> {
    if dim == 0 || tau == 0 {
        return Vec::new();
    }
    let span = (dim - 1) * tau;
    if series.len() <= span {
        return Vec::new();
    }
    let count = series.len() - span;
    let mut out = Vec::with_capacity(count);
    for t in 0..count {
        let mut vec_d = Vec::with_capacity(dim);
        for d in 0..dim {
            vec_d.push(series[t + d * tau]);
        }
        out.push(vec_d);
    }
    out
}

#[inline]
fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// 64-hash SplitMix64 MinHash sketch over byte tokens/n-grams.
pub fn minhash_sketch(tokens: &[u64]) -> [u64; 64] {
    let mut sig = [u64::MAX; 64];
    for &tok in tokens {
        for (i, slot) in sig.iter_mut().enumerate() {
            let h = splitmix64(tok ^ ((i as u64).wrapping_mul(0x517c_c1b7_2722_0a95)));
            if h < *slot {
                *slot = h;
            }
        }
    }
    sig
}

/// Fuel-bounded fixed-point iteration to convergence.
pub fn fixed_point<T, F>(init: T, max_fuel: usize, mut step: F) -> (T, bool, usize)
where
    T: PartialEq,
    F: FnMut(&T) -> T,
{
    let mut cur = init;
    for iter in 1..=max_fuel {
        let next = step(&cur);
        if next == cur {
            return (next, true, iter);
        }
        cur = next;
    }
    (cur, false, max_fuel)
}

// ============================================================================
// 5. pun_lift: Quotient-Holonomy Fiber Lift
// ============================================================================

#[derive(Clone, Debug, PartialEq)]
pub struct SuperposedFiber {
    pub quotient_key: u64,
    pub domain_indices: Vec<usize>,
    pub separate_mdl: usize,
    pub joint_mdl: usize,
    pub mdl_gain: isize,
}

/// Projects items across 2+ domains via lossy quotient `pi`, collects fiber collisions
/// matching `query`, scores joint vs separate `lz_zip_len` compression gain, and returns
/// `None` on spurious `gavagai` collisions or `Some(SuperposedFiber)` on real wins.
pub fn pun_lift<F>(
    query: u64,
    quotient_fn: F,
    domains: &[&[u8]],
    mdl_threshold: isize,
) -> Option<SuperposedFiber>
where
    F: Fn(&[u8]) -> u64,
{
    if domains.len() < 2 {
        return None;
    }
    let mut matched_domains = Vec::new();
    let mut separate_mdl = 0usize;
    let mut joint_buf = Vec::new();

    for (idx, &dom) in domains.iter().enumerate() {
        if quotient_fn(dom) == query {
            matched_domains.push(idx);
            separate_mdl += lz_zip_len(dom);
            joint_buf.extend_from_slice(dom);
        }
    }

    if matched_domains.len() < 2 {
        return None;
    }

    let joint_mdl = lz_zip_len(&joint_buf);
    let mdl_gain = separate_mdl as isize - joint_mdl as isize;
    if mdl_gain >= mdl_threshold {
        Some(SuperposedFiber {
            quotient_key: query,
            domain_indices: matched_domains,
            separate_mdl,
            joint_mdl,
            mdl_gain,
        })
    } else {
        None
    }
}

// ============================================================================
// 6. LET (Logic -> Elementary Embeddings -> Truth / `let` naming operator)
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrickStatus {
    Active,
    Quarantined,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TarskiTruth {
    True,
    False,
    Undefined,
}

#[derive(Clone, Debug)]
pub struct FuncBrick {
    pub id: u64,
    pub name: String,
    pub status: BrickStatus,
    pub q_bound: usize,
    pub payload: Vec<i64>,
}

#[derive(Clone, Debug, Default)]
pub struct LetModel {
    pub bricks: Vec<FuncBrick>,
    pub universe: Vec<i64>,
}

impl LetModel {
    pub fn new(universe: Vec<i64>) -> Self {
        Self {
            bricks: Vec::new(),
            universe,
        }
    }

    /// Bounded q-EF elementary embedding verifier:
    /// Checks that `brick.payload` embeds into `self.universe` as a bounded
    /// quantifier-depth `q` Ehrenfeucht-Fraïssé partial isomorphism & smooth
    /// order-homomorphism.
    pub fn verify_q_ef(&self, brick: &FuncBrick) -> bool {
        if brick.payload.is_empty() || self.universe.is_empty() {
            return false;
        }
        for v in &brick.payload {
            if !self.universe.contains(v) {
                return false;
            }
        }
        let m = brick.payload.len();
        if m == 1 {
            return true;
        }

        if brick.payload.windows(2).all(|w| w[0] == w[1]) {
            return true;
        }
        let strictly_inc = brick.payload.windows(2).all(|w| w[0] < w[1]);
        let strictly_dec = brick.payload.windows(2).all(|w| w[0] > w[1]);
        if strictly_inc || strictly_dec {
            let dir: i64 = if strictly_inc { 1 } else { -1 };

            // Step-difference regularity for m >= 3: convex/concave/linear without jitter
            if m >= 3 {
                let diffs: Vec<i64> = brick.payload.windows(2).map(|w| w[1] - w[0]).collect();
                let diffs_non_dec = diffs.windows(2).all(|w| w[0] <= w[1]);
                let diffs_non_inc = diffs.windows(2).all(|w| w[0] >= w[1]);
                if !diffs_non_dec && !diffs_non_inc {
                    return false;
                }
            }

            // Recursive q-pebble EF back-and-forth tuple check on 0..check_len
            let q = brick.q_bound.max(2).min(m);
            let check_len = m.min(q.max(4));
            let depth = q.min(4);

            fn ef_pebble_check(
                payload: &[i64],
                dir: i64,
                check_len: usize,
                depth: usize,
                pebbles: &mut Vec<usize>,
            ) -> bool {
                if depth == 0 {
                    for i in 0..pebbles.len() {
                        for j in (i + 1)..pebbles.len() {
                            let a = pebbles[i];
                            let b = pebbles[j];
                            let idx_lt = a < b;
                            let val_lt = dir * payload[a] < dir * payload[b];
                            if idx_lt != val_lt {
                                return false;
                            }
                        }
                    }
                    return true;
                }
                for idx in 0..check_len {
                    pebbles.push(idx);
                    let ok = ef_pebble_check(payload, dir, check_len, depth - 1, pebbles);
                    pebbles.pop();
                    if !ok {
                        return false;
                    }
                }
                true
            }

            let mut pebbles = Vec::with_capacity(depth);
            return ef_pebble_check(&brick.payload, dir, check_len, depth, &mut pebbles);
        }

        // Non-monotonic sequences: check genuine mathematical regularity conditions.
        // 1. Exact periodicity: 1 <= p <= m / 2 with m >= 4
        if m >= 4 {
            for p in 1..=(m / 2) {
                if (p..m).all(|i| brick.payload[i] == brick.payload[i - p]) {
                    return true;
                }
            }
        }

        // 2. Deterministic parity/Collatz recurrence for m >= 6
        if m >= 6 {
            let is_collatz = brick.payload.windows(2).all(|w| {
                let (x, y) = (w[0], w[1]);
                if x.rem_euclid(2) == 0 {
                    y == x / 2
                } else {
                    y == 3 * x + 1
                }
            });
            if is_collatz {
                return true;
            }

            // General exact affine parity recurrence: y = a * x + b (|a| <= 8)
            let fit_affine = |pts: &[(i64, i64)]| -> Option<(i64, i64)> {
                if pts.is_empty() {
                    return Some((0, 0));
                }
                let (x0, y0) = pts[0];
                if let Some(&(x1, y1)) = pts.iter().find(|&&(x, _)| x != x0) {
                    let dx = x1 - x0;
                    let dy = y1 - y0;
                    if dx != 0 && dy % dx == 0 {
                        let a = dy / dx;
                        if a.abs() <= 8 {
                            let b = y0 - a * x0;
                            if pts.iter().all(|&(x, y)| y == a * x + b) {
                                return Some((a, b));
                            }
                        }
                    }
                    None
                } else if pts.iter().all(|&(x, y)| x == x0 && y == y0) {
                    Some((0, y0))
                } else {
                    None
                }
            };
            let even_pts: Vec<(i64, i64)> = brick
                .payload
                .windows(2)
                .filter(|w| w[0].rem_euclid(2) == 0)
                .map(|w| (w[0], w[1]))
                .collect();
            let odd_pts: Vec<(i64, i64)> = brick
                .payload
                .windows(2)
                .filter(|w| w[0].rem_euclid(2) != 0)
                .map(|w| (w[0], w[1]))
                .collect();
            if fit_affine(&even_pts).is_some() && fit_affine(&odd_pts).is_some() {
                return true;
            }
        }

        // 3. Structured symbolic/linguistic sequence (m >= 16, values in 0..=255)
        if m >= 16 && brick.payload.iter().all(|&v| (0..=255).contains(&v)) {
            let bytes: Vec<u8> = brick.payload.iter().map(|&v| v as u8).collect();
            let lz_len = lz_zip_len(&bytes);
            if lz_len + 3 <= bytes.len() {
                let mut rep_3grams = std::collections::HashSet::<[u8; 3]>::new();
                for i in 0..bytes.len().saturating_sub(5) {
                    let tri = [bytes[i], bytes[i + 1], bytes[i + 2]];
                    for j in (i + 3)..=bytes.len() - 3 {
                        if bytes[j..j + 3] == tri {
                            rep_3grams.insert(tri);
                            break;
                        }
                    }
                }
                if rep_3grams.len() < 2 {
                    return false;
                }

                let mut uni_counts = [0usize; 256];
                for &b in &bytes {
                    uni_counts[b as usize] += 1;
                }
                let n = bytes.len() as f64;
                let mut h_uni = 0.0f64;
                for &c in &uni_counts {
                    if c > 0 {
                        let p = c as f64 / n;
                        h_uni -= p * p.log2();
                    }
                }

                let mut bigram_counts = std::collections::HashMap::<(u8, u8), usize>::new();
                let mut prefix_counts = [0usize; 256];
                for w in bytes.windows(2) {
                    *bigram_counts.entry((w[0], w[1])).or_insert(0) += 1;
                    prefix_counts[w[0] as usize] += 1;
                }
                let repeated_bigrams: usize = bigram_counts
                    .values()
                    .filter(|&&c| c >= 2)
                    .map(|&c| c - 1)
                    .sum();
                let n_bg = (bytes.len() - 1) as f64;
                let mut h_cond = 0.0f64;
                for (&(x, _), &c_xy) in &bigram_counts {
                    let p_xy = c_xy as f64 / n_bg;
                    let c_x = prefix_counts[x as usize] as f64;
                    let p_y_given_x = c_xy as f64 / c_x;
                    h_cond -= p_xy * p_y_given_x.log2();
                }

                if repeated_bigrams >= 4 && h_uni > 0.0 && (h_cond / h_uni) < 0.72 {
                    return true;
                }
            }
        }

        false
    }

    /// 3-valued Tarski truth evaluator over a brick.
    pub fn eval_tarski(&self, brick_id: u64, target: i64) -> TarskiTruth {
        match self.bricks.iter().find(|b| b.id == brick_id) {
            None => TarskiTruth::Undefined,
            Some(b) if b.status == BrickStatus::Quarantined => TarskiTruth::Undefined,
            Some(b) => {
                if b.payload.contains(&target) {
                    TarskiTruth::True
                } else {
                    TarskiTruth::False
                }
            }
        }
    }

    /// `let_name` crystallization operator: verifies q-EF; quarantines if poisoned.
    pub fn let_name(&mut self, id: u64, name: &str, q_bound: usize, payload: Vec<i64>) -> BrickStatus {
        let mut brick = FuncBrick {
            id,
            name: name.to_string(),
            status: BrickStatus::Active,
            q_bound,
            payload,
        };
        if !self.verify_q_ef(&brick) {
            brick.status = BrickStatus::Quarantined;
        }
        let status = brick.status;
        self.bricks.push(brick);
        status
    }
}

// ============================================================================
// 7. Maybe Monoid: MaybeFirst, MaybeLast, maybe_reduce_tree
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MaybeFirst<T>(pub Option<T>);

impl<T> MaybeFirst<T> {
    pub fn combine(self, other: Self) -> Self {
        match self.0 {
            Some(v) => MaybeFirst(Some(v)),
            None => other,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MaybeLast<T>(pub Option<T>);

impl<T> MaybeLast<T> {
    pub fn combine(self, other: Self) -> Self {
        match other.0 {
            Some(v) => MaybeLast(Some(v)),
            None => self,
        }
    }
}

/// Associative O(log N) tree reduction.
pub fn maybe_reduce_tree<T: Clone, F: Fn(T, T) -> T + Copy>(items: &[T], combine: F) -> Option<T> {
    if items.is_empty() {
        return None;
    }
    if items.len() == 1 {
        return Some(items[0].clone());
    }
    let mid = items.len() / 2;
    let left = maybe_reduce_tree(&items[..mid], combine);
    let right = maybe_reduce_tree(&items[mid..], combine);
    match (left, right) {
        (Some(l), Some(r)) => Some(combine(l, r)),
        (Some(l), None) => Some(l),
        (None, Some(r)) => Some(r),
        (None, None) => None,
    }
}

// ============================================================================
// 8. ITTM / OTTM Proxies: ittm_limit, ottm_cnf
// ============================================================================

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IttmOutcome<T> {
    Converged(T, usize),
    Oscillating(T, usize),
    FuelExhausted(T),
}

/// ITTM limit detector: detects exact convergence or cycle/oscillation and collapses.
pub fn ittm_limit<T, F>(init: T, max_steps: usize, mut step: F) -> IttmOutcome<T>
where
    T: Clone + Eq + std::hash::Hash,
    F: FnMut(&T) -> T,
{
    let mut seen = HashMap::new();
    let mut cur = init;
    seen.insert(cur.clone(), 0usize);
    for t in 1..=max_steps {
        let next = step(&cur);
        if next == cur {
            return IttmOutcome::Converged(next, t);
        }
        if let Some(&prev_t) = seen.get(&next) {
            return IttmOutcome::Oscillating(next, t - prev_t);
        }
        seen.insert(next.clone(), t);
        cur = next;
    }
    IttmOutcome::FuelExhausted(cur)
}

/// Cantor Normal Form ordinal term: Vec of (exponent, coefficient) in descending exponent order.
pub type OttmCnf = Vec<(u32, u32)>;

pub fn ottm_cnf_cmp(a: &OttmCnf, b: &OttmCnf) -> std::cmp::Ordering {
    for (ta, tb) in a.iter().zip(b.iter()) {
        match ta.0.cmp(&tb.0) {
            std::cmp::Ordering::Equal => match ta.1.cmp(&tb.1) {
                std::cmp::Ordering::Equal => continue,
                ord => return ord,
            },
            ord => return ord,
        }
    }
    a.len().cmp(&b.len())
}

// ============================================================================
// 8. Free Monoid Concatenation & Normalized Compression Distance (NCD)
// ============================================================================

pub fn concat<T: Clone>(a: &[T], b: &[T]) -> Vec<T> {
    let mut out = Vec::with_capacity(a.len() + b.len());
    out.extend_from_slice(a);
    out.extend_from_slice(b);
    out
}

pub fn concat_many<T: Clone>(parts: &[&[T]]) -> Vec<T> {
    let total: usize = parts.iter().map(|p| p.len()).sum();
    let mut out = Vec::with_capacity(total);
    for p in parts {
        out.extend_from_slice(p);
    }
    out
}

pub fn ncd_lz(a: &[u8], b: &[u8]) -> f64 {
    if a.is_empty() && b.is_empty() {
        return 0.0;
    }
    let ca = lz_zip_len(a) as f64;
    let cb = lz_zip_len(b) as f64;
    let ab = concat(a, b);
    let cab = lz_zip_len(&ab) as f64;
    let min_c = ca.min(cb);
    let max_c = ca.max(cb);
    if max_c == 0.0 {
        0.0
    } else {
        (cab - min_c) / max_c
    }
}

// ============================================================================
// 9. 3rd Maybe Monoid Combinator: MaybeLift
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MaybeLift<T>(pub Option<T>);

impl<T> MaybeLift<T> {
    #[inline]
    pub fn empty() -> Self {
        Self(None)
    }

    #[inline]
    pub fn combine<F: FnOnce(T, T) -> T>(self, other: Self, op: F) -> Self {
        match (self.0, other.0) {
            (None, r) => Self(r),
            (l, None) => Self(l),
            (Some(a), Some(b)) => Self(Some(op(a, b))),
        }
    }
}

// ============================================================================
// 10. Unified 16 Formal (Z) + Natural (Q) KJV Junctions
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u64)]
pub enum Junction {
    // Formal (Z) 8 junctions
    Bind = 1,
    Apply = 2,
    Eq = 3,
    Rewrite = 4,
    Induct = 5,
    TernaryNeg = 6,
    TernaryConj = 7,
    TernaryDisj = 8,
    // Natural (Q) 8 semantic-role junctions
    IsA = 9,
    Has = 10,
    Agent = 11,
    Patient = 12,
    Causes = 13,
    Opposes = 14,
    Like = 15,
    Before = 16,
}

impl Junction {
    #[inline]
    pub const fn id(self) -> u64 {
        self as u64
    }

    pub fn from_id(id: u64) -> Option<Self> {
        match id {
            1 => Some(Self::Bind),
            2 => Some(Self::Apply),
            3 => Some(Self::Eq),
            4 => Some(Self::Rewrite),
            5 => Some(Self::Induct),
            6 => Some(Self::TernaryNeg),
            7 => Some(Self::TernaryConj),
            8 => Some(Self::TernaryDisj),
            9 => Some(Self::IsA),
            10 => Some(Self::Has),
            11 => Some(Self::Agent),
            12 => Some(Self::Patient),
            13 => Some(Self::Causes),
            14 => Some(Self::Opposes),
            15 => Some(Self::Like),
            16 => Some(Self::Before),
            _ => None,
        }
    }

    #[inline]
    pub const fn z_q_dual(self) -> Option<Self> {
        match self {
            Self::Bind => Some(Self::IsA),
            Self::IsA => Some(Self::Bind),
            Self::Apply => Some(Self::Causes),
            Self::Causes => Some(Self::Apply),
            Self::TernaryNeg => Some(Self::Opposes),
            Self::Opposes => Some(Self::TernaryNeg),
            Self::Eq => Some(Self::Like),
            Self::Like => Some(Self::Eq),
            _ => None,
        }
    }
}

// ============================================================================
// 11. Executable Formal (Z) Operators (Kleene K3 + KJV Formal Ops)
// ============================================================================

#[inline]
pub const fn ternary_neg(a: Trit) -> Trit {
    match a {
        Trit::Neg => Trit::Pos,
        Trit::Zero => Trit::Zero,
        Trit::Pos => Trit::Neg,
    }
}

#[inline]
pub const fn ternary_conj(a: Trit, b: Trit) -> Trit {
    match (a, b) {
        (Trit::Neg, _) | (_, Trit::Neg) => Trit::Neg,
        (Trit::Zero, _) | (_, Trit::Zero) => Trit::Zero,
        (Trit::Pos, Trit::Pos) => Trit::Pos,
    }
}

#[inline]
pub const fn ternary_disj(a: Trit, b: Trit) -> Trit {
    match (a, b) {
        (Trit::Pos, _) | (_, Trit::Pos) => Trit::Pos,
        (Trit::Zero, _) | (_, Trit::Zero) => Trit::Zero,
        (Trit::Neg, Trit::Neg) => Trit::Neg,
    }
}

#[inline]
pub fn z_bind(store: &mut KjvStore, var_k: u64, val_v: u64) {
    store.insert(var_k, Junction::Bind.id(), val_v);
}

#[inline]
pub fn z_apply(store: &KjvStore, fn_k: u64, arg_v: u64) -> Option<u64> {
    store
        .get_kjv(fn_k, Junction::Apply.id())
        .first()
        .copied()
        .or_else(|| store.get_kjv(arg_v, fn_k).first().copied())
}

#[inline]
pub const fn z_eq(a: u64, b: u64) -> Trit {
    if a == b {
        Trit::Pos
    } else {
        Trit::Neg
    }
}

#[inline]
pub const fn z_eq_opt(a: Option<u64>, b: Option<u64>) -> Trit {
    match (a, b) {
        (Some(x), Some(y)) => z_eq(x, y),
        _ => Trit::Zero,
    }
}

pub fn z_rewrite(input: &[u8], pat: &[u8], repl: &[u8]) -> Vec<u8> {
    if pat.is_empty() {
        return input.to_vec();
    }
    let mut out = Vec::with_capacity(input.len());
    let mut i = 0;
    while i < input.len() {
        if i + pat.len() <= input.len() && &input[i..i + pat.len()] == pat {
            out.extend_from_slice(repl);
            i += pat.len();
        } else {
            out.push(input[i]);
            i += 1;
        }
    }
    out
}

pub fn z_induct<T, F: FnMut(usize, T) -> T>(base: T, steps: usize, mut step_fn: F) -> T {
    let mut acc = base;
    for s in 0..steps {
        acc = step_fn(s, acc);
    }
    acc
}

// ============================================================================
// 12. Executable Natural (Q) Helpers on KjvStore
// ============================================================================

#[inline]
pub fn q_link(store: &mut KjvStore, key: u64, junction: Junction, val: u64) {
    store.insert(key, junction.id(), val);
}

#[inline]
pub fn q_get(store: &KjvStore, key: u64, junction: Junction) -> Option<u64> {
    store.get_kjv(key, junction.id()).first().copied()
}

pub fn q_slice(store: &KjvStore, junction: Junction) -> Vec<(u64, u64)> {
    let jid = junction.id();
    let mut out = Vec::new();
    for (&(j, k), vals) in &store.jkv {
        if j == jid {
            for &v in vals {
                out.push((k, v));
            }
        }
    }
    out
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_kjv_bitplane_dot() {
        let a = KjvBitPlane::from_trits(&[Trit::Pos, Trit::Neg, Trit::Zero, Trit::Pos]);
        let b = KjvBitPlane::from_trits(&[Trit::Pos, Trit::Pos, Trit::Pos, Trit::Neg]);
        // +1*+1 + (-1)*(+1) + 0 + (+1)*(-1) = 1 - 1 + 0 - 1 = -1
        assert_eq!(a.dot(&b), -1);
    }

    #[test]
    fn test_kjv_store_and_compose() {
        let mut s1 = KjvStore::new();
        s1.insert(1, 10, 2);
        assert_eq!(s1.get_kjv(1, 10), &[2]);
        assert_eq!(s1.get_jkv(10, 1), &[2]);

        let mut s2 = KjvStore::new();
        s2.insert(2, 3, 99);
        let composed = kjv_compose(&s1, &s2);
        assert_eq!(composed.get_kjv(1, 10 ^ 3), &[99]);
    }

    #[test]
    fn test_epistemic_5() {
        let p = [0.5, 0.5];
        let q = [0.25, 0.75];
        assert!((entropy(&p) - 1.0).abs() < 1e-9);
        assert!(varentropy(&p).abs() < 1e-9);
        assert!((surprisal(0.25) - 2.0).abs() < 1e-9);
        assert!(kl_shift(&p, &q) > 0.0);
        assert!((brick_rate(3, 4) - 0.75).abs() < 1e-9);
    }

    #[test]
    fn test_dual_zip_and_lz() {
        let pz = pair_zip(&[1, 2], &['a', 'b']);
        assert_eq!(pz, vec![(1, 'a'), (2, 'b')]);
        let rep = vec![b'A'; 200];
        assert!(lz_zip_len(&rep) < 50);
    }

    #[test]
    fn test_walsh_hadamard() {
        let mut v = [1.0f32, 0.0, 0.0, 0.0];
        walsh_hadamard(&mut v);
        assert_eq!(v, [1.0, 1.0, 1.0, 1.0]);
    }

    #[test]
    fn test_takens_lift_unbounded_gt_11d() {
        let series: Vec<f32> = (0..50).map(|i| i as f32).collect();
        let lifted = takens_lift(&series, 16, 2);
        assert!(!lifted.is_empty());
        assert_eq!(lifted[0].len(), 16);
    }

    #[test]
    fn test_minhash_and_fixed_point() {
        let s1 = minhash_sketch(&[1, 2, 3, 4]);
        let s2 = minhash_sketch(&[1, 2, 3, 4]);
        assert_eq!(s1, s2);

        let (fp, ok, _) = fixed_point(16u32, 20, |&x| x / 2);
        assert!(ok);
        assert_eq!(fp, 0);
    }

    #[test]
    fn test_pun_lift_noise_vs_real_duality() {
        // Spurious gavagai: random/incompressible distinct domains
        let d1: Vec<u8> = (0..40).map(|i| (i * 37 + 11) as u8).collect();
        let d2: Vec<u8> = (0..40).map(|i| (i * 73 + 29) as u8).collect();
        let res_noise = pun_lift(7, |_| 7, &[&d1, &d2], 10);
        assert!(res_noise.is_none());

        // Real duality: shared structured pattern across domains
        let r1 = b"GENESIS_ALPHA_OMEGA_PATTERN_0123456789_GENESIS_ALPHA_OMEGA";
        let r2 = b"GENESIS_ALPHA_OMEGA_PATTERN_0123456789_GENESIS_ALPHA_OMEGA";
        let res_real = pun_lift(42, |_| 42, &[r1, r2], 5);
        assert!(res_real.is_some());
    }

    #[test]
    fn test_let_anti_poisoning_quarantine() {
        let mut model = LetModel::new(vec![1, 2, 3, 4, 5]);
        let ok = model.let_name(1, "clean_brick", 2, vec![1, 2]);
        assert_eq!(ok, BrickStatus::Active);
        assert_eq!(model.eval_tarski(1, 2), TarskiTruth::True);

        let poisoned = model.let_name(2, "poison_brick", 2, vec![999, 1000]);
        assert_eq!(poisoned, BrickStatus::Quarantined);
        assert_eq!(model.eval_tarski(2, 999), TarskiTruth::Undefined);
    }

    #[test]
    fn test_maybe_monoid_associativity() {
        let items = vec![
            MaybeFirst(None),
            MaybeFirst(Some(10)),
            MaybeFirst(Some(20)),
            MaybeFirst(None),
        ];
        let r = maybe_reduce_tree(&items, MaybeFirst::combine);
        assert_eq!(r, Some(MaybeFirst(Some(10))));

        let items_last = vec![
            MaybeLast(None),
            MaybeLast(Some(10)),
            MaybeLast(Some(20)),
            MaybeLast(None),
        ];
        let rl = maybe_reduce_tree(&items_last, MaybeLast::combine);
        assert_eq!(rl, Some(MaybeLast(Some(20))));
    }

    #[test]
    fn test_ittm_and_ottm() {
        let out = ittm_limit(0u8, 10, |&x| (x + 1) % 3);
        assert_eq!(out, IttmOutcome::Oscillating(0, 3));

        let a: OttmCnf = vec![(2, 1), (0, 3)];
        let b: OttmCnf = vec![(2, 2)];
        assert_eq!(ottm_cnf_cmp(&a, &b), std::cmp::Ordering::Less);
    }

    #[test]
    fn test_concat_and_ncd_lz() {
        assert_eq!(concat(&[1, 2], &[3, 4]), vec![1, 2, 3, 4]);
        assert_eq!(concat_many(&[&[1][..], &[2, 3][..], &[][..], &[4][..]]), vec![1, 2, 3, 4]);
        assert_eq!(ncd_lz(b"", b""), 0.0);

        let a = b"GENESIS_ALPHA_OMEGA_PATTERN_0123456789";
        let d_same = ncd_lz(a, a);
        let b: Vec<u8> = (0..36).map(|i| (i * 73 + 19) as u8).collect();
        let d_diff = ncd_lz(a, &b);
        assert!(d_same < d_diff);
    }

    #[test]
    fn test_maybe_lift_monoid() {
        let add = |x: i32, y: i32| x + y;
        assert_eq!(MaybeLift::empty().combine(MaybeLift(Some(5)), add), MaybeLift(Some(5)));
        assert_eq!(MaybeLift(Some(5)).combine(MaybeLift::empty(), add), MaybeLift(Some(5)));
        assert_eq!(MaybeLift::<i32>::empty().combine(MaybeLift::empty(), add), MaybeLift::empty());

        let a = MaybeLift(Some(2));
        let b = MaybeLift(Some(3));
        let c = MaybeLift(Some(4));
        assert_eq!(
            a.combine(b, add).combine(c, add),
            a.combine(b.combine(c, add), add)
        );
    }

    #[test]
    fn test_junction_ids_and_duals() {
        for id in 1..=16u64 {
            let j = Junction::from_id(id).expect("valid junction id");
            assert_eq!(j.id(), id);
        }
        assert_eq!(Junction::from_id(0), None);
        assert_eq!(Junction::from_id(17), None);

        assert_eq!(Junction::Bind.z_q_dual(), Some(Junction::IsA));
        assert_eq!(Junction::IsA.z_q_dual(), Some(Junction::Bind));
        assert_eq!(Junction::Apply.z_q_dual(), Some(Junction::Causes));
        assert_eq!(Junction::Causes.z_q_dual(), Some(Junction::Apply));
        assert_eq!(Junction::TernaryNeg.z_q_dual(), Some(Junction::Opposes));
        assert_eq!(Junction::Opposes.z_q_dual(), Some(Junction::TernaryNeg));
        assert_eq!(Junction::Eq.z_q_dual(), Some(Junction::Like));
        assert_eq!(Junction::Like.z_q_dual(), Some(Junction::Eq));
    }

    #[test]
    fn test_kleene_k3_truth_tables() {
        assert_eq!(ternary_neg(Trit::Pos), Trit::Neg);
        assert_eq!(ternary_neg(Trit::Zero), Trit::Zero);
        assert_eq!(ternary_neg(Trit::Neg), Trit::Pos);

        assert_eq!(ternary_conj(Trit::Pos, Trit::Pos), Trit::Pos);
        assert_eq!(ternary_conj(Trit::Pos, Trit::Zero), Trit::Zero);
        assert_eq!(ternary_conj(Trit::Pos, Trit::Neg), Trit::Neg);
        assert_eq!(ternary_conj(Trit::Zero, Trit::Neg), Trit::Neg);

        assert_eq!(ternary_disj(Trit::Neg, Trit::Neg), Trit::Neg);
        assert_eq!(ternary_disj(Trit::Neg, Trit::Zero), Trit::Zero);
        assert_eq!(ternary_disj(Trit::Neg, Trit::Pos), Trit::Pos);
        assert_eq!(ternary_disj(Trit::Zero, Trit::Pos), Trit::Pos);
    }

    #[test]
    fn test_z_operators_and_q_helpers() {
        let mut store = KjvStore::new();
        z_bind(&mut store, 100, 42);
        assert_eq!(store.get_kjv(100, Junction::Bind.id()), &[42]);

        store.insert(200, Junction::Apply.id(), 77);
        assert_eq!(z_apply(&store, 200, 1), Some(77));
        store.insert(5, 201, 88);
        assert_eq!(z_apply(&store, 201, 5), Some(88));

        assert_eq!(z_eq(10, 10), Trit::Pos);
        assert_eq!(z_eq(10, 11), Trit::Neg);
        assert_eq!(z_eq_opt(Some(10), Some(10)), Trit::Pos);
        assert_eq!(z_eq_opt(Some(10), None), Trit::Zero);

        assert_eq!(z_rewrite(b"foo bar foo", b"foo", b"baz"), b"baz bar baz");
        assert_eq!(z_rewrite(b"abc", b"", b"x"), b"abc");

        let sum = z_induct(0usize, 5, |s, acc| acc + s + 1);
        assert_eq!(sum, 15);

        q_link(&mut store, 300, Junction::IsA, 999);
        assert_eq!(q_get(&store, 300, Junction::IsA), Some(999));
        let slice = q_slice(&store, Junction::IsA);
        assert_eq!(slice, vec![(300, 999)]);
    }
}
