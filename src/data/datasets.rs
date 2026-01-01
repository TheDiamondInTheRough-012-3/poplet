use std::fs;
use std::path::Path;

pub const KJV_PATH: &str = "./data/kjv_t0.bin";
pub const EXPECTED_KJV_SHA256: &str =
    "8d4cd267149795cdb66793a4728da9320bcbe7799a81e4d80ccb78b0eb2029b1";
pub const MIN_KJV_BYTES: usize = 4_000_000;

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

/// Bare-metal SHA-256 (zero external crates) for T_0 AlphaOmega KJV seal.
pub fn sha256(bytes: &[u8]) -> [u8; 32] {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
        0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];

    let bit_len = (bytes.len() as u64).wrapping_mul(8);
    let mut msg = Vec::with_capacity(bytes.len() + 72);
    msg.extend_from_slice(bytes);
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut out = [0u8; 32];
    for (i, &word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

pub fn sha256_hex(digest: &[u8; 32]) -> String {
    let mut s = String::with_capacity(64);
    for &b in digest {
        s.push_str(&format!("{:02x}", b));
    }
    s
}

/// Strictly loads KJV bytes from `KJV_PATH`, verifies size >= 4_000_000 bytes
/// and exact SHA-256 == `EXPECTED_KJV_SHA256`. Panics on any mismatch.
pub fn load_kjv_bytes() -> (Vec<u8>, [u8; 32], bool) {
    let path = Path::new(KJV_PATH);
    if !path.exists() {
        panic!("FATAL: KJV dataset missing at {}", KJV_PATH);
    }
    let bytes = fs::read(path)
        .unwrap_or_else(|e| panic!("FATAL: Failed to read {}: {}", KJV_PATH, e));
    if bytes.len() < MIN_KJV_BYTES {
        panic!(
            "FATAL: KJV dataset at {} too small: {} bytes (expected >= {})",
            KJV_PATH,
            bytes.len(),
            MIN_KJV_BYTES
        );
    }
    let hash = sha256(&bytes);
    let hex = sha256_hex(&hash);
    if hex != EXPECTED_KJV_SHA256 {
        panic!(
            "FATAL: KJV SHA-256 mismatch at {}!\n  got:      {}\n  expected: {}",
            KJV_PATH, hex, EXPECTED_KJV_SHA256
        );
    }
    (bytes, hash, true)
}

pub struct KjvSplit {
    pub train: Vec<u8>,
    pub val: Vec<u8>,
    pub sha256_hex: String,
    pub from_disk: bool,
}

impl KjvSplit {
    pub fn load() -> Self {
        let (bytes, hash, from_disk) = load_kjv_bytes();
        let split_idx = (bytes.len() * 9) / 10;
        Self {
            train: bytes[..split_idx].to_vec(),
            val: bytes[split_idx..].to_vec(),
            sha256_hex: sha256_hex(&hash),
            from_disk,
        }
    }
}

/// Syracuse step on odd positive integer `n`: `(3n + 1) / 2^k` until odd.
#[inline]
pub fn syracuse_next(n: u64) -> (u64, u32) {
    let mut x = n.wrapping_mul(3).wrapping_add(1);
    let k = x.trailing_zeros();
    x >>= k;
    (x, k)
}

/// Generates a stream of `(parity_bit, v2_exponent)` from Collatz trajectories
/// starting at odd seeds in `[start_seed, start_seed + 2 * num_seeds)`.
pub fn generate_collatz_stream(start_seed: u64, num_seeds: usize, max_len: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(max_len);
    let mut seed = if start_seed % 2 == 0 {
        start_seed + 1
    } else {
        start_seed
    };
    for _ in 0..num_seeds {
        let mut x = seed;
        let mut steps = 0usize;
        while x > 1 && steps < 128 && out.len() < max_len {
            let (next, k) = syracuse_next(x);
            // Predictable structural bit: (k == 1) vs (k > 1) parity of 2-adic valuation
            let bit = if k == 1 { 1u8 } else { 0u8 };
            out.push(bit);
            x = next;
            steps += 1;
        }
        if out.len() >= max_len {
            break;
        }
        seed += 2;
    }
    out
}

/// Train Collatz stream: seeds strictly in `[3, 500_000)`.
pub fn collatz_train_stream(max_len: usize) -> Vec<u8> {
    generate_collatz_stream(3, 50_000, max_len)
}

/// Held-out Val Collatz stream: seeds strictly `> 1_000_000`, disjoint from train.
pub fn collatz_val_stream(max_len: usize) -> Vec<u8> {
    generate_collatz_stream(1_000_003, 50_000, max_len)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sha256_abc() {
        let d = sha256(b"abc");
        assert_eq!(
            sha256_hex(&d),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn test_load_kjv_and_collatz() {
        let split = KjvSplit::load();
        assert!(split.from_disk);
        assert_eq!(split.sha256_hex, EXPECTED_KJV_SHA256);
        assert!(split.train.len() + split.val.len() >= MIN_KJV_BYTES);

        let tr = collatz_train_stream(512);
        let va = collatz_val_stream(512);
        assert_eq!(tr.len(), 512);
        assert_eq!(va.len(), 512);
    }
}
