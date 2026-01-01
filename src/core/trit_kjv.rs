//! Branchless balanced ternary (`Trit`), `TernarySlot`, `KjvSoA`, `TetraTrit`,
//! `TriTri`, `StringKjv`, and 2-bit-plane `(pos_bits, neg_bits)` packing for zero-copy GPU handoff.

use std::collections::HashMap;

/// Balanced ternary value: -1 (Neg), 0 (Zero), or +1 (Pos).
#[repr(i8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Trit {
    Neg = -1,
    Zero = 0,
    Pos = 1,
}

impl Trit {
    #[inline]
    pub fn from_i8(v: i8) -> Self {
        if v > 0 {
            Trit::Pos
        } else if v < 0 {
            Trit::Neg
        } else {
            Trit::Zero
        }
    }
}

const TRITS: [Trit; 3] = [Trit::Neg, Trit::Zero, Trit::Pos];
const TRITS4: [Trit; 4] = [Trit::Neg, Trit::Zero, Trit::Pos, Trit::Zero];

/// Branchless signum for `i32`: maps `< 0 -> Neg`, `0 -> Zero`, `> 0 -> Pos`.
#[inline(always)]
pub fn to_trit(x: i32) -> Trit {
    let idx = (((x > 0) as i8) - ((x < 0) as i8) + 1) as usize;
    TRITS[idx]
}

/// Branchless signum for `f32`: maps `< 0.0 -> Neg`, `0.0` (or `NaN`) `-> Zero`, `> 0.0 -> Pos`.
#[inline(always)]
pub fn to_trit_f32(x: f32) -> Trit {
    let idx = (((x > 0.0) as i8) - ((x < 0.0) as i8) + 1) as usize;
    TRITS[idx]
}

/// Fixed 3-slot array indexed directly by `Trit` (`-1, 0, +1 -> 0, 1, 2`).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct TernarySlot<T>(pub [T; 3]);

impl<T> TernarySlot<T> {
    /// Returns a shared reference to the slot for `t` without branching.
    #[inline(always)]
    pub fn get(&self, t: Trit) -> &T {
        let idx = ((t as i8 + 1) as usize) & 3;
        &self.0[idx]
    }

    /// Returns a mutable reference to the slot for `t` without branching.
    #[inline(always)]
    pub fn get_mut(&mut self, t: Trit) -> &mut T {
        let idx = ((t as i8 + 1) as usize) & 3;
        &mut self.0[idx]
    }

    /// Overwrites the slot for `t` without branching.
    #[inline(always)]
    pub fn set(&mut self, t: Trit, v: T) {
        let idx = ((t as i8 + 1) as usize) & 3;
        self.0[idx] = v;
    }
}

/// Structure-of-Arrays (SoA) table keyed by `K`, tagged by `Trit` junction, storing `V`.
#[derive(Clone, Debug, Default)]
pub struct KjvSoA<K, V> {
    pub keys: Vec<K>,
    pub juncs: Vec<i8>,
    pub vals: Vec<V>,
    pub slices: TernarySlot<Vec<usize>>,
}

impl<K, V> KjvSoA<K, V> {
    /// Creates an empty `KjvSoA` table.
    pub fn new() -> Self {
        Self {
            keys: Vec::new(),
            juncs: Vec::new(),
            vals: Vec::new(),
            slices: TernarySlot([Vec::new(), Vec::new(), Vec::new()]),
        }
    }

    /// Total number of rows stored.
    pub fn len(&self) -> usize {
        self.keys.len()
    }

    /// Returns `true` if no rows are stored.
    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    /// Appends a `(key, junction, value)` row and records its row index in `slices`.
    pub fn insert(&mut self, key: K, junc: Trit, val: V) {
        let row = self.keys.len();
        self.keys.push(key);
        self.juncs.push(junc as i8);
        self.vals.push(val);
        self.slices.get_mut(junc).push(row);
    }

    /// Branchless lookup of all row indices matching `junc`.
    #[inline(always)]
    pub fn indices_for(&self, junc: Trit) -> &[usize] {
        self.slices.get(junc).as_slice()
    }
}

/// 4 balanced trits packed into 1 exact byte:
/// `[T (bits 0..2), W (bits 2..4), L (bits 4..6), Apex (bits 6..8)]`.
/// Each 2-bit lane encodes: `-1 => 0b00`, `0 => 0b01`, `+1 => 0b10`.
/// Apex: `-1 = veto/prune`, `0 = fluid/in-RAM`, `+1 = sealed/NVMe-crystallized`.
#[repr(transparent)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub struct TetraTrit(pub u8);

impl TetraTrit {
    #[inline(always)]
    pub fn pack(t: Trit, w: Trit, l: Trit, apex: Trit) -> Self {
        let b0 = ((t as i8 + 1) as u8) & 0b11;
        let b1 = (((w as i8 + 1) as u8) & 0b11) << 2;
        let b2 = (((l as i8 + 1) as u8) & 0b11) << 4;
        let b3 = (((apex as i8 + 1) as u8) & 0b11) << 6;
        Self(b0 | b1 | b2 | b3)
    }

    #[inline(always)]
    pub fn unpack(&self) -> (Trit, Trit, Trit, Trit) {
        let t = TRITS4[(self.0 & 0b11) as usize];
        let w = TRITS4[((self.0 >> 2) & 0b11) as usize];
        let l = TRITS4[((self.0 >> 4) & 0b11) as usize];
        let apex = TRITS4[((self.0 >> 6) & 0b11) as usize];
        (t, w, l, apex)
    }

    #[inline(always)]
    pub fn apex(&self) -> Trit {
        TRITS4[((self.0 >> 6) & 0b11) as usize]
    }
}

/// Packs a slice of `Trit`s into `(pos_bits, neg_bits)` 64-bit bit-planes
/// for zero-copy RTX 4050 SM 8.9 GPU handoff (`LOP3.B32` + `__popc`).
pub fn pack_trit_planes(trits: &[Trit]) -> (Vec<u64>, Vec<u64>) {
    let words = trits.len().div_ceil(64);
    let mut pos_bits = vec![0u64; words];
    let mut neg_bits = vec![0u64; words];
    for (i, &t) in trits.iter().enumerate() {
        let w = i >> 6;
        let b = i & 63;
        match t {
            Trit::Pos => pos_bits[w] |= 1u64 << b,
            Trit::Neg => neg_bits[w] |= 1u64 << b,
            Trit::Zero => {}
        }
    }
    (pos_bits, neg_bits)
}

/// Unpacks `(pos_bits, neg_bits)` back into `Vec<Trit>` of length `len`.
pub fn unpack_trit_planes(pos_bits: &[u64], neg_bits: &[u64], len: usize) -> Vec<Trit> {
    let mut out = Vec::with_capacity(len);
    for i in 0..len {
        let w = i >> 6;
        let b = i & 63;
        let p = (pos_bits.get(w).copied().unwrap_or(0) >> b) & 1;
        let n = (neg_bits.get(w).copied().unwrap_or(0) >> b) & 1;
        let val = (p as i8) - (n as i8);
        out.push(TRITS[(val + 1) as usize]);
    }
    out
}

/// Computes the exact ternary dot product on packed `(pos_bits, neg_bits)` bit-planes.
#[inline]
pub fn dot_trit_planes(
    pos_a: &[u64],
    neg_a: &[u64],
    pos_b: &[u64],
    neg_b: &[u64],
) -> i64 {
    let n = pos_a.len().min(neg_a.len()).min(pos_b.len()).min(neg_b.len());
    let mut same: i64 = 0;
    let mut diff: i64 = 0;
    for i in 0..n {
        let p1 = pos_a[i];
        let n1 = neg_a[i];
        let p2 = pos_b[i];
        let n2 = neg_b[i];
        same += ((p1 & p2) | (n1 & n2)).count_ones() as i64;
        diff += ((p1 & n2) | (n1 & p2)).count_ones() as i64;
    }
    same - diff
}

/// 9-byte atomic KJV ternary tensor matching `cuda_metal.rs`'s `TriTri` layout.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct TriTri {
    pub tk: i8,
    pub tj: i8,
    pub tv: i8,
    pub wk: i8,
    pub wj: i8,
    pub wv: i8,
    pub lk: i8,
    pub lj: i8,
    pub lv: i8,
}

const _: () = assert!(core::mem::size_of::<TriTri>() == 9);

impl TriTri {
    /// Constructs a `TriTri` from 9 `Trit`s `[tk, tj, tv, wk, wj, wv, lk, lj, lv]`.
    #[inline(always)]
    pub fn from_trits(trits: [Trit; 9]) -> Self {
        Self {
            tk: trits[0] as i8,
            tj: trits[1] as i8,
            tv: trits[2] as i8,
            wk: trits[3] as i8,
            wj: trits[4] as i8,
            wv: trits[5] as i8,
            lk: trits[6] as i8,
            lj: trits[7] as i8,
            lv: trits[8] as i8,
        }
    }

    /// Converts the 9 `i8` lanes into `[Trit; 9]` branchlessly.
    #[inline(always)]
    pub fn to_trits(&self) -> [Trit; 9] {
        [
            to_trit(self.tk as i32),
            to_trit(self.tj as i32),
            to_trit(self.tv as i32),
            to_trit(self.wk as i32),
            to_trit(self.wj as i32),
            to_trit(self.wv as i32),
            to_trit(self.lk as i32),
            to_trit(self.lj as i32),
            to_trit(self.lv as i32),
        ]
    }

    /// Branchless ternary dot product over all 9 lanes.
    #[inline(always)]
    pub fn dot_tri(&self, other: &Self) -> i32 {
        (self.tk as i32) * (other.tk as i32)
            + (self.tj as i32) * (other.tj as i32)
            + (self.tv as i32) * (other.tv as i32)
            + (self.wk as i32) * (other.wk as i32)
            + (self.wj as i32) * (other.wj as i32)
            + (self.wv as i32) * (other.wv as i32)
            + (self.lk as i32) * (other.lk as i32)
            + (self.lj as i32) * (other.lj as i32)
            + (self.lv as i32) * (other.lv as i32)
    }

    /// Packs the 9 lanes into `(pos_bits, neg_bits)` in the low 9 bits of `u64`.
    #[inline(always)]
    pub fn pack_u64_planes(&self) -> (u64, u64) {
        let lanes = [
            self.tk, self.tj, self.tv, self.wk, self.wj, self.wv, self.lk, self.lj, self.lv,
        ];
        let mut pos = 0u64;
        let mut neg = 0u64;
        let mut i = 0;
        while i < 9 {
            let v = lanes[i];
            pos |= ((v > 0) as u64) << i;
            neg |= ((v < 0) as u64) << i;
            i += 1;
        }
        (pos, neg)
    }

    /// Summarizes `(T, W, L, Apex)` into a 1-byte `TetraTrit` branchlessly.
    #[inline(always)]
    pub fn tetra_summary(&self) -> TetraTrit {
        let t_sum = (self.tk as i32) + (self.tj as i32) + (self.tv as i32);
        let w_sum = (self.wk as i32) + (self.wj as i32) + (self.wv as i32);
        let l_sum = (self.lk as i32) + (self.lj as i32) + (self.lv as i32);
        let apex_sum = t_sum + w_sum + l_sum;
        TetraTrit::pack(
            to_trit(t_sum),
            to_trit(w_sum),
            to_trit(l_sum),
            to_trit(apex_sum),
        )
    }
}

/// Ordered KJV truth-string entry.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StringKjvEntry {
    pub index: usize,
    pub key: u64,
    pub junction: Trit,
    pub value: u64,
    pub coord: [f32; 4],
}

#[derive(Clone, Debug)]
struct BhNode {
    center: [f32; 4],
    half_extent: f32,
    com: [f32; 4],
    mass: usize,
    children: [Option<usize>; 16],
    points: Vec<usize>,
}

impl BhNode {
    fn new(center: [f32; 4], half_extent: f32) -> Self {
        Self {
            center,
            half_extent,
            com: [0.0; 4],
            mass: 0,
            children: [None; 16],
            points: Vec::new(),
        }
    }

    #[inline]
    fn contains(&self, coord: [f32; 4]) -> bool {
        (coord[0] - self.center[0]).abs() <= self.half_extent
            && (coord[1] - self.center[1]).abs() <= self.half_extent
            && (coord[2] - self.center[2]).abs() <= self.half_extent
            && (coord[3] - self.center[3]).abs() <= self.half_extent
    }

    #[inline]
    fn orthant(&self, coord: [f32; 4]) -> usize {
        ((coord[0] >= self.center[0]) as usize)
            | (((coord[1] >= self.center[1]) as usize) << 1)
            | (((coord[2] >= self.center[2]) as usize) << 2)
            | (((coord[3] >= self.center[3]) as usize) << 3)
    }

    #[inline]
    fn child_center(&self, orth: usize) -> [f32; 4] {
        let q = self.half_extent * 0.5;
        [
            self.center[0] + if (orth & 1) != 0 { q } else { -q },
            self.center[1] + if (orth & 2) != 0 { q } else { -q },
            self.center[2] + if (orth & 4) != 0 { q } else { -q },
            self.center[3] + if (orth & 8) != 0 { q } else { -q },
        ]
    }

    #[inline]
    fn min_box_dist_sq(&self, target: [f32; 4]) -> f32 {
        let mut d2 = 0.0f32;
        for d in 0..4 {
            let lo = self.center[d] - self.half_extent;
            let hi = self.center[d] + self.half_extent;
            if target[d] < lo {
                let diff = lo - target[d];
                d2 += diff * diff;
            } else if target[d] > hi {
                let diff = target[d] - hi;
                d2 += diff * diff;
            }
        }
        d2
    }
}

/// Ordered KJV truth-string index supporting:
/// - monotonic append from origin (`0..M`)
/// - `O(log M)` tangent-bundle / binary-search + 4D Barnes-Hut hyperoctree lookup (`query_tangent_bh`)
/// - `O(1)` awake spatial-hash lookup (`query_awake_hash`)
/// - `O(N * d)` exact REM consolidation sweep (`sweep_rem_exact`)
#[derive(Clone, Debug)]
pub struct StringKjv {
    entries: Vec<StringKjvEntry>,
    sorted_keys: Vec<(u64, usize)>,
    spatial_hash: HashMap<u64, Vec<usize>>,
    cell_size: f32,
    bh_centroid: [f32; 4],
    bh_nodes: Vec<BhNode>,
    bh_root: Option<usize>,
}

impl Default for StringKjv {
    fn default() -> Self {
        Self::new(1.0)
    }
}

impl StringKjv {
    /// Creates an empty `StringKjv` with the given spatial-hash `cell_size`.
    pub fn new(cell_size: f32) -> Self {
        let cs = if cell_size > 0.0 { cell_size } else { 1.0 };
        Self {
            entries: Vec::new(),
            sorted_keys: Vec::new(),
            spatial_hash: HashMap::new(),
            cell_size: cs,
            bh_centroid: [0.0; 4],
            bh_nodes: Vec::new(),
            bh_root: None,
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn entries(&self) -> &[StringKjvEntry] {
        &self.entries
    }

    #[inline]
    fn hash_coord(coord: [f32; 4], cell_size: f32) -> u64 {
        let inv = 1.0 / cell_size;
        let q0 = (coord[0] * inv).floor() as i64 as u64;
        let q1 = (coord[1] * inv).floor() as i64 as u64;
        let q2 = (coord[2] * inv).floor() as i64 as u64;
        let q3 = (coord[3] * inv).floor() as i64 as u64;
        let mut h = 0xcbf29ce484222325u64;
        for q in [q0, q1, q2, q3] {
            h ^= q;
            h = h.wrapping_mul(0x100000001b3);
        }
        h
    }

    #[inline]
    fn dist_sq(a: [f32; 4], b: [f32; 4]) -> f32 {
        let d0 = a[0] - b[0];
        let d1 = a[1] - b[1];
        let d2 = a[2] - b[2];
        let d3 = a[3] - b[3];
        d0 * d0 + d1 * d1 + d2 * d2 + d3 * d3
    }

    /// Appends a new truth-string node at monotonic index `0..M`.
    pub fn append(&mut self, key: u64, junction: Trit, value: u64, coord: [f32; 4]) -> usize {
        let index = self.entries.len();
        let entry = StringKjvEntry {
            index,
            key,
            junction,
            value,
            coord,
        };
        self.entries.push(entry);

        let pos = self.sorted_keys.partition_point(|&(k, _)| k < key);
        self.sorted_keys.insert(pos, (key, index));

        let cell = Self::hash_coord(coord, self.cell_size);
        self.spatial_hash.entry(cell).or_default().push(index);

        let n = self.entries.len() as f32;
        let inv_n = 1.0 / n;
        for i in 0..4 {
            self.bh_centroid[i] += (coord[i] - self.bh_centroid[i]) * inv_n;
        }

        self.bh_insert(index, coord);
        index
    }

    fn bh_insert(&mut self, index: usize, coord: [f32; 4]) {
        match self.bh_root {
            None => {
                let mut root = BhNode::new(coord, 1.0);
                root.com = coord;
                root.mass = 1;
                root.points.push(index);
                self.bh_nodes.push(root);
                self.bh_root = Some(0);
            }
            Some(root_idx) => {
                if !self.bh_nodes[root_idx].contains(coord) {
                    self.bh_rebuild();
                } else {
                    self.bh_insert_into(root_idx, index, coord, 0);
                }
            }
        }
    }

    fn bh_rebuild(&mut self) {
        if self.entries.is_empty() {
            self.bh_nodes.clear();
            self.bh_root = None;
            return;
        }
        let mut min_c = [f32::INFINITY; 4];
        let mut max_c = [f32::NEG_INFINITY; 4];
        for e in &self.entries {
            for d in 0..4 {
                if e.coord[d] < min_c[d] {
                    min_c[d] = e.coord[d];
                }
                if e.coord[d] > max_c[d] {
                    max_c[d] = e.coord[d];
                }
            }
        }
        let mut center = [0.0f32; 4];
        let mut max_half = 1.0f32;
        for d in 0..4 {
            center[d] = 0.5 * (min_c[d] + max_c[d]);
            let half = 0.5 * (max_c[d] - min_c[d]);
            if half > max_half {
                max_half = half;
            }
        }
        self.bh_nodes.clear();
        self.bh_nodes.push(BhNode::new(center, max_half * 1.25));
        self.bh_root = Some(0);
        for i in 0..self.entries.len() {
            let c = self.entries[i].coord;
            self.bh_insert_into(0, i, c, 0);
        }
    }

    fn bh_insert_into(&mut self, node_idx: usize, index: usize, coord: [f32; 4], depth: usize) {
        let new_mass = self.bh_nodes[node_idx].mass + 1;
        let old_mass_f = self.bh_nodes[node_idx].mass as f32;
        let inv_new = 1.0 / (new_mass as f32);
        for d in 0..4 {
            self.bh_nodes[node_idx].com[d] =
                (self.bh_nodes[node_idx].com[d] * old_mass_f + coord[d]) * inv_new;
        }
        self.bh_nodes[node_idx].mass = new_mass;

        let is_leaf = self.bh_nodes[node_idx].children.iter().all(|c| c.is_none());
        if is_leaf {
            self.bh_nodes[node_idx].points.push(index);
            if self.bh_nodes[node_idx].points.len() > 8
                && self.bh_nodes[node_idx].half_extent > 1e-4
                && depth < 16
            {
                let old_points = std::mem::take(&mut self.bh_nodes[node_idx].points);
                for pt_idx in old_points {
                    let pt_coord = self.entries[pt_idx].coord;
                    let orth = self.bh_nodes[node_idx].orthant(pt_coord);
                    let child_idx = match self.bh_nodes[node_idx].children[orth] {
                        Some(ci) => ci,
                        None => {
                            let cc = self.bh_nodes[node_idx].child_center(orth);
                            let ce = self.bh_nodes[node_idx].half_extent * 0.5;
                            let ci = self.bh_nodes.len();
                            self.bh_nodes.push(BhNode::new(cc, ce));
                            self.bh_nodes[node_idx].children[orth] = Some(ci);
                            ci
                        }
                    };
                    self.bh_insert_into(child_idx, pt_idx, pt_coord, depth + 1);
                }
            }
        } else {
            let orth = self.bh_nodes[node_idx].orthant(coord);
            let child_idx = match self.bh_nodes[node_idx].children[orth] {
                Some(ci) => ci,
                None => {
                    let cc = self.bh_nodes[node_idx].child_center(orth);
                    let ce = self.bh_nodes[node_idx].half_extent * 0.5;
                    let ci = self.bh_nodes.len();
                    self.bh_nodes.push(BhNode::new(cc, ce));
                    self.bh_nodes[node_idx].children[orth] = Some(ci);
                    ci
                }
            };
            self.bh_insert_into(child_idx, index, coord, depth + 1);
        }
    }

    fn bh_query_node(
        &self,
        node_idx: usize,
        target_coord: [f32; 4],
        max_dist_sq: f32,
        best: &mut Option<(usize, f32)>,
    ) {
        let node = &self.bh_nodes[node_idx];
        let limit = match best {
            Some((_, bd)) => max_dist_sq.min(*bd),
            None => max_dist_sq,
        };
        if node.min_box_dist_sq(target_coord) > limit {
            return;
        }

        if !node.points.is_empty() {
            for &idx in &node.points {
                let d2 = Self::dist_sq(self.entries[idx].coord, target_coord);
                let cur_limit = match best {
                    Some((_, bd)) => max_dist_sq.min(*bd),
                    None => max_dist_sq,
                };
                if d2 <= cur_limit {
                    *best = Some((idx, d2));
                }
            }
            return;
        }

        let dist_com_sq = Self::dist_sq(node.com, target_coord).max(1e-12);
        let theta_sq = (node.half_extent * node.half_extent) / dist_com_sq;
        let mut children_dist: [(usize, f32); 16] = [(0, f32::INFINITY); 16];
        let mut count = 0usize;
        for &c_opt in &node.children {
            if let Some(ci) = c_opt {
                let d2 = if theta_sq < 0.25 {
                    Self::dist_sq(self.bh_nodes[ci].com, target_coord)
                } else {
                    self.bh_nodes[ci].min_box_dist_sq(target_coord)
                };
                children_dist[count] = (ci, d2);
                count += 1;
            }
        }
        children_dist[..count].sort_unstable_by(|a, b| a.1.total_cmp(&b.1));
        for &(ci, _) in &children_dist[..count] {
            self.bh_query_node(ci, target_coord, max_dist_sq, best);
        }
    }

    /// `O(log M)` tangent-bundle binary-search + 4D Barnes-Hut hyperoctree spatial proximity lookup.
    pub fn query_tangent_bh(
        &self,
        key: u64,
        target_coord: [f32; 4],
        max_dist_sq: f32,
    ) -> Option<usize> {
        if self.sorted_keys.is_empty() {
            return None;
        }
        let start = self.sorted_keys.partition_point(|&(k, _)| k < key);
        let mut i = start;
        while i < self.sorted_keys.len() && self.sorted_keys[i].0 == key {
            let idx = self.sorted_keys[i].1;
            if Self::dist_sq(self.entries[idx].coord, target_coord) <= max_dist_sq {
                return Some(idx);
            }
            i += 1;
        }
        if let Some(root) = self.bh_root {
            let mut best: Option<(usize, f32)> = None;
            self.bh_query_node(root, target_coord, max_dist_sq, &mut best);
            return best.map(|(idx, _)| idx);
        }
        None
    }

    /// `O(1)` awake spatial-hash lookup for all indices in the quantized cell.
    pub fn query_awake_hash(&self, coord: [f32; 4]) -> &[usize] {
        let cell = Self::hash_coord(coord, self.cell_size);
        self.spatial_hash
            .get(&cell)
            .map(|v| v.as_slice())
            .unwrap_or(&[])
    }

    /// `O(N * d)` exact REM consolidation sweep returning all indices within `max_dist_sq`.
    pub fn sweep_rem_exact(&self, target_coord: [f32; 4], max_dist_sq: f32) -> Vec<usize> {
        let mut out = Vec::new();
        for e in &self.entries {
            if Self::dist_sq(e.coord, target_coord) <= max_dist_sq {
                out.push(e.index);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_branchless_to_trit() {
        assert_eq!(to_trit(-42), Trit::Neg);
        assert_eq!(to_trit(0), Trit::Zero);
        assert_eq!(to_trit(99), Trit::Pos);

        assert_eq!(to_trit_f32(-0.001), Trit::Neg);
        assert_eq!(to_trit_f32(0.0), Trit::Zero);
        assert_eq!(to_trit_f32(f32::NAN), Trit::Zero);
        assert_eq!(to_trit_f32(1.5), Trit::Pos);
    }

    #[test]
    fn test_ternary_slot() {
        let mut slot = TernarySlot([10, 20, 30]);
        assert_eq!(*slot.get(Trit::Neg), 10);
        assert_eq!(*slot.get(Trit::Zero), 20);
        assert_eq!(*slot.get(Trit::Pos), 30);

        slot.set(Trit::Zero, 99);
        *slot.get_mut(Trit::Pos) += 5;
        assert_eq!(*slot.get(Trit::Zero), 99);
        assert_eq!(*slot.get(Trit::Pos), 35);
    }

    #[test]
    fn test_tetra_trit_all_81_combinations() {
        let all = [Trit::Neg, Trit::Zero, Trit::Pos];
        let mut count = 0;
        for &t in &all {
            for &w in &all {
                for &l in &all {
                    for &apex in &all {
                        let packed = TetraTrit::pack(t, w, l, apex);
                        let (ut, uw, ul, uapex) = packed.unpack();
                        assert_eq!(ut, t);
                        assert_eq!(uw, w);
                        assert_eq!(ul, l);
                        assert_eq!(uapex, apex);
                        assert_eq!(packed.apex(), apex);
                        count += 1;
                    }
                }
            }
        }
        assert_eq!(count, 81);
    }

    #[test]
    fn test_kjv_soa_slice_lookup() {
        let mut kjv = KjvSoA::new();
        assert!(kjv.is_empty());
        kjv.insert("k_neg", Trit::Neg, 10);
        kjv.insert("k_zero", Trit::Zero, 20);
        kjv.insert("k_pos_1", Trit::Pos, 30);
        kjv.insert("k_pos_2", Trit::Pos, 40);

        assert_eq!(kjv.len(), 4);
        assert_eq!(kjv.indices_for(Trit::Neg), &[0]);
        assert_eq!(kjv.indices_for(Trit::Zero), &[1]);
        assert_eq!(kjv.indices_for(Trit::Pos), &[2, 3]);
        assert_eq!(kjv.vals[kjv.indices_for(Trit::Pos)[1]], 40);
    }

    #[test]
    fn test_bit_plane_pack_unpack_and_dot_parity() {
        let a: Vec<Trit> = (0..135)
            .map(|i| match i % 5 {
                0 => Trit::Pos,
                1 => Trit::Neg,
                2 => Trit::Zero,
                3 => Trit::Pos,
                _ => Trit::Neg,
            })
            .collect();
        let b: Vec<Trit> = (0..135)
            .map(|i| match i % 3 {
                0 => Trit::Pos,
                1 => Trit::Zero,
                _ => Trit::Neg,
            })
            .collect();

        let (pa, na) = pack_trit_planes(&a);
        let (pb, nb) = pack_trit_planes(&b);

        assert_eq!(unpack_trit_planes(&pa, &na, a.len()), a);
        assert_eq!(unpack_trit_planes(&pb, &nb, b.len()), b);

        let expected_dot: i64 = a
            .iter()
            .zip(b.iter())
            .map(|(&x, &y)| (x as i64) * (y as i64))
            .sum();
        assert_eq!(dot_trit_planes(&pa, &na, &pb, &nb), expected_dot);
    }

    #[test]
    fn test_tri_tri_size_and_branchless_dot_parity() {
        assert_eq!(core::mem::size_of::<TriTri>(), 9);
        let a_trits = [
            Trit::Pos,
            Trit::Neg,
            Trit::Zero,
            Trit::Pos,
            Trit::Pos,
            Trit::Neg,
            Trit::Zero,
            Trit::Neg,
            Trit::Pos,
        ];
        let b_trits = [
            Trit::Pos,
            Trit::Pos,
            Trit::Neg,
            Trit::Zero,
            Trit::Pos,
            Trit::Neg,
            Trit::Neg,
            Trit::Zero,
            Trit::Pos,
        ];
        let a = TriTri::from_trits(a_trits);
        let b = TriTri::from_trits(b_trits);
        assert_eq!(a.to_trits(), a_trits);
        assert_eq!(b.to_trits(), b_trits);

        let expected: i32 = a_trits
            .iter()
            .zip(b_trits.iter())
            .map(|(&x, &y)| (x as i32) * (y as i32))
            .sum();
        assert_eq!(a.dot_tri(&b), expected);

        let (pa, na) = a.pack_u64_planes();
        let (pb, nb) = b.pack_u64_planes();
        assert_eq!(dot_trit_planes(&[pa], &[na], &[pb], &[nb]) as i32, expected);

        let tetra = a.tetra_summary();
        assert_eq!(tetra.unpack(), (Trit::Zero, Trit::Pos, Trit::Zero, Trit::Pos));
    }

    #[test]
    fn test_string_kjv_lookups() {
        let mut sk = StringKjv::new(1.0);
        let i0 = sk.append(100, Trit::Pos, 1, [0.1, 0.2, 0.3, 0.4]);
        let i1 = sk.append(200, Trit::Zero, 2, [5.1, 5.2, 5.3, 5.4]);
        let i2 = sk.append(150, Trit::Neg, 3, [0.2, 0.3, 0.4, 0.5]);
        assert_eq!((i0, i1, i2), (0, 1, 2));
        assert_eq!(sk.len(), 3);

        // O(log M) tangent-bundle + BH lookup
        assert_eq!(
            sk.query_tangent_bh(150, [0.2, 0.3, 0.4, 0.5], 0.01),
            Some(2)
        );
        assert_eq!(
            sk.query_tangent_bh(150, [9.0, 9.0, 9.0, 9.0], 0.01),
            None
        );

        // O(1) awake spatial-hash lookup
        let cell_hits = sk.query_awake_hash([0.15, 0.25, 0.35, 0.45]);
        assert_eq!(cell_hits, &[0, 2]);

        // O(N * d) exact REM consolidation sweep
        let rem_hits = sk.sweep_rem_exact([0.15, 0.25, 0.35, 0.45], 0.05);
        assert_eq!(rem_hits, vec![0, 2]);
    }
}
