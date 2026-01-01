//! Zero-drift CRC32 NVMe `TRI^i` crystal paging with atomic crash-safe saves
//! (`.tmp` + `sync_all()` + atomic `rename` + optional rolling `.bak`).

use std::fs;
use std::io::{Read, Write};
use std::path::Path;

pub const VAULT_MAGIC: &[u8; 4] = b"LETV";
pub const VAULT_VERSION: u32 = 1;
const HEADER_LEN: usize = 16; // 4 (magic) + 4 (version) + 4 (payload_len) + 4 (crc32)

/// Standard IEEE 802.3 CRC32 (polynomial `0xEDB88320`).
pub fn crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

/// Encodes `payload` into a `LETV` crystal frame:
/// `[LETV (4B) | version (4B LE) | payload_len (4B LE) | crc32 (4B LE) | payload]`.
pub fn encode_frame(payload: &[u8]) -> Vec<u8> {
    let crc = crc32(payload);
    let mut frame = Vec::with_capacity(HEADER_LEN + payload.len());
    frame.extend_from_slice(VAULT_MAGIC);
    frame.extend_from_slice(&VAULT_VERSION.to_le_bytes());
    frame.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    frame.extend_from_slice(&crc.to_le_bytes());
    frame.extend_from_slice(payload);
    frame
}

/// Verifies a `LETV` crystal frame and returns a copy of the payload.
pub fn decode_frame(frame: &[u8]) -> Result<Vec<u8>, String> {
    if frame.len() < HEADER_LEN {
        return Err(format!(
            "truncated frame: {} bytes (expected >= {})",
            frame.len(),
            HEADER_LEN
        ));
    }
    if &frame[0..4] != VAULT_MAGIC {
        return Err("invalid magic header (expected LETV)".to_string());
    }
    let version = u32::from_le_bytes([frame[4], frame[5], frame[6], frame[7]]);
    if version != VAULT_VERSION {
        return Err(format!("unsupported vault version: {}", version));
    }
    let payload_len = u32::from_le_bytes([frame[8], frame[9], frame[10], frame[11]]) as usize;
    let expected_crc = u32::from_le_bytes([frame[12], frame[13], frame[14], frame[15]]);
    let payload = &frame[HEADER_LEN..];
    if payload.len() != payload_len {
        return Err(format!(
            "payload length mismatch: header={}, actual={}",
            payload_len,
            payload.len()
        ));
    }
    let actual_crc = crc32(payload);
    if actual_crc != expected_crc {
        return Err(format!(
            "CRC32 mismatch: expected={:#010x}, actual={:#010x}",
            expected_crc, actual_crc
        ));
    }
    Ok(payload.to_vec())
}

/// Atomically saves `payload` wrapped in a `LETV` CRC32 frame to `path`:
/// 1. Writes to `<path>.tmp` and calls `sync_all()`.
/// 2. If `keep_bak` is `true` and `path` exists, copies/renames existing `path` to `<path>.bak`.
/// 3. Atomically renames `<path>.tmp` to `path`.
pub fn save_atomic(path: &Path, payload: &[u8], keep_bak: bool) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    let frame = encode_frame(payload);
    let tmp_path = path.with_extension("tmp");
    {
        let mut f = fs::File::create(&tmp_path)?;
        f.write_all(&frame)?;
        f.sync_all()?;
    }
    if keep_bak && path.exists() {
        let bak_path = path.with_extension("bak");
        let _ = fs::copy(path, &bak_path);
    }
    fs::rename(&tmp_path, path)?;
    Ok(())
}

/// Loads and verifies a `LETV` crystal frame from `path`.
pub fn load_verified(path: &Path) -> Result<Vec<u8>, String> {
    let mut f = fs::File::open(path).map_err(|e| format!("open failed: {}", e))?;
    let mut buf = Vec::new();
    f.read_to_end(&mut buf)
        .map_err(|e| format!("read failed: {}", e))?;
    decode_frame(&buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_crc32_known_vector() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b""), 0x0000_0000);
    }

    #[test]
    fn test_atomic_save_load_and_corruption_detection() {
        let dir = std::env::temp_dir();
        let path = dir.join("canon_let_nvme_vault_test.bin");
        let bak_path = path.with_extension("bak");
        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(&bak_path);

        let payload_v1 = b"crystal_page_alpha_001";
        save_atomic(&path, payload_v1, true).expect("save v1");
        let loaded_v1 = load_verified(&path).expect("load v1");
        assert_eq!(loaded_v1, payload_v1);

        // Overwrite with v2 and verify .bak was created
        let payload_v2 = b"crystal_page_beta_002_updated";
        save_atomic(&path, payload_v2, true).expect("save v2");
        assert!(bak_path.exists());
        assert_eq!(load_verified(&path).expect("load v2"), payload_v2);
        assert_eq!(load_verified(&bak_path).expect("load bak"), payload_v1);

        // Corrupt 1 byte in the payload and verify rejection
        let mut raw = fs::read(&path).unwrap();
        let last = raw.len() - 1;
        raw[last] ^= 0xFF;
        fs::write(&path, &raw).unwrap();
        assert!(load_verified(&path).is_err());

        // Truncate and verify rejection
        fs::write(&path, &raw[..8]).unwrap();
        assert!(load_verified(&path).is_err());

        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(&bak_path);
    }

    #[test]
    fn test_zero_drift_f32_roundtrip_and_fuzz_no_panic() {
        let dir = std::env::temp_dir();
        let path = dir.join("canon_let_nvme_vault_f32_test.bin");
        let _ = fs::remove_file(&path);

        let vals: [f32; 6] = [
            0.0,
            -0.0,
            1.0,
            -123.456_78,
            f32::from_bits(0x3F80_0001),
            f32::MIN_POSITIVE,
        ];
        let mut payload = Vec::with_capacity(vals.len() * 4);
        for v in vals {
            payload.extend_from_slice(&v.to_le_bytes());
        }
        save_atomic(&path, &payload, false).expect("save f32");
        let loaded = load_verified(&path).expect("load f32");
        assert_eq!(loaded.len(), payload.len());
        for (i, &orig) in vals.iter().enumerate() {
            let b = &loaded[i * 4..(i + 1) * 4];
            let rec = f32::from_le_bytes([b[0], b[1], b[2], b[3]]);
            assert_eq!(rec.to_bits(), orig.to_bits(), "bit-exact f32 drift at {}", i);
        }
        let _ = fs::remove_file(&path);

        // Fuzz short / corrupt buffers: must never panic
        for len in 0..=20 {
            let buf = vec![0xAAu8; len];
            assert!(decode_frame(&buf).is_err());
        }
        let mut bad_ver = encode_frame(b"hello");
        bad_ver[4] = 99;
        assert!(decode_frame(&bad_ver).is_err());

        let mut bad_len = encode_frame(b"hello");
        bad_len[8] = 0xFF;
        assert!(decode_frame(&bad_len).is_err());
    }
}
