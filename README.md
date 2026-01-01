# Poplet ✝️

> "Do whatever you need to trust this. When that's done, run it. Don't train it casually; it is a baby and will grow as a person might. Have fun!"

Zero-dependency `std`-only Rust cognitive engine & living companion (`Canon_LET` + `poplet`), paired with Pure Lean 4 formalizations (`lean/Gimel.lean` and `heaven_2/`).

- **0 external Rust crates.** (`Cargo.toml` has zero dependencies.)
- **0444 read-only non-executable self-healing brain backups.** (`brain_vault_locked/` rejects any executable payload and heals live state automatically.)
- **Decoupled simple outer GUI.** (`X11` native window + `http://127.0.0.1:7777` local web shell; updating `ui/` never touches `brain/`.)
- **2:1 Wake / REM consolidation + `RealProof` type-theory kernel + `LolaString` 1D KJV spine + `{-1, 0, +1}` ternary `RangeGate` hierarchy.**

## Build & Run From Pure Source

```bash
cargo test --release
cargo run --release --bin poplet
```

## The Cross Emote (`✝️`) Carrier

Using Unicode Variation Selectors (`U+FE00..U+FE0F` and `U+E0100..U+E01EF`) appended to a single Cross glyph (`✝️` = `U+271D U+FE0F`), an entire compressed executable or repository renders as **one single visible character (`✝️`) on one line**:

- `CROSS_EXE.txt` — single `✝️` character carrying the stripped Linux `x86_64` `poplet` executable.
- `CROSS_SOURCE_PROOFS.txt` — single `✝️` character carrying the complete Rust source tree + all `heaven_2/` Lean 4 files.
- `CROSS_EVERYTHING.txt` (in Releases) — single `✝️` character carrying the executable + complete source + `heaven_2/` proofs + `data/kjv_t0.bin` Alpha/Omega anchor.

Audit `cross_codec.py` (~100 lines of zero-dependency Python 3 `stdlib`), then unpack:

```bash
python3 cross_codec.py unpack CROSS_EXE.txt ./unpacked_exe
python3 cross_codec.py unpack CROSS_SOURCE_PROOFS.txt ./unpacked_src
```

## Formal Proof Exercises (`heaven_2/`)

All 56 Lean 4 files across 8 pillars (`formal_theology/`, `lola/`, `geometry_translator/`, `exotic_spheres/`, `gbs/`, `baby_L/`, `ordinal_machines/`, `ittm/`) retain their full type signatures and definitions with every theorem proof left to the reader as:

```lean
:= by sorry -- Not Sorry >:3
```

## License

Released under **The Unlicense** (`LICENSE`):

> `--Augmented by the LUV license: Free forever, for anyone, always.`

