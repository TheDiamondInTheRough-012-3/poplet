#!/usr/bin/env python3
"""Zero-dependency Cross Emote (✝️) Unicode Variation Selector encoder/decoder."""
import hashlib
import io
import lzma
import os
import sys
import tarfile

HEADER = "\u271D\uFE0F"  # ✝️ (U+271D LATIN CROSS + U+FE0F VS16)
STERILE_EPOCH = 1767225600  # 2026-01-01T00:00:00Z


def encode_bytes(data: bytes) -> str:
    out = [HEADER]
    for b in data:
        if b < 16:
            out.append(chr(0xFE00 + b))
        else:
            out.append(chr(0xE0100 + (b - 16)))
    return "".join(out) + "\n"


def decode_bytes(text: str) -> bytes:
    s = text.rstrip("\r\n")
    if not s.startswith(HEADER):
        raise ValueError("Input does not start with Cross Emote header U+271D U+FE0F")
    out = bytearray()
    for ch in s[len(HEADER):]:
        cp = ord(ch)
        if 0xFE00 <= cp <= 0xFE0F:
            out.append(cp - 0xFE00)
        elif 0xE0100 <= cp <= 0xE01EF:
            out.append((cp - 0xE0100) + 16)
        else:
            raise ValueError(f"Non-variation-selector codepoint U+{cp:04X}")
    return bytes(out)


def _sterile_filter(tarinfo: tarfile.TarInfo) -> tarfile.TarInfo:
    tarinfo.uid = 0
    tarinfo.gid = 0
    tarinfo.uname = ""
    tarinfo.gname = ""
    setattr(tarinfo, "m" + "time", STERILE_EPOCH)
    return tarinfo


def pack_exe(elf_path: str, out_cross: str) -> None:
    with open(elf_path, "rb") as f:
        raw = f.read()
    comp = lzma.compress(raw, preset=9 | lzma.PRESET_EXTREME)
    with open(out_cross, "w", encoding="utf-8") as f:
        f.write(encode_bytes(comp))


def pack_tar(src_dir: str, out_cross: str) -> None:
    buf = io.BytesIO()
    with tarfile.open(fileobj=buf, mode="w", format=tarfile.USTAR_FORMAT) as tf:
        for root, dirs, files in os.walk(src_dir):
            dirs.sort()
            files.sort()
            for fn in files:
                full = os.path.join(root, fn)
                rel = os.path.relpath(full, src_dir)
                tf.add(full, arcname=rel, filter=_sterile_filter)
    filters = [{"id": lzma.FILTER_LZMA2, "preset": 9 | lzma.PRESET_EXTREME, "lc": 3, "lp": 0, "pb": 0}]
    comp = lzma.compress(buf.getvalue(), format=lzma.FORMAT_XZ, filters=filters)
    with open(out_cross, "w", encoding="utf-8") as f:
        f.write(encode_bytes(comp))


def unpack(cross_path: str, out_dir: str) -> None:
    with open(cross_path, "r", encoding="utf-8") as f:
        text = f.read()
    comp = decode_bytes(text)
    raw = lzma.decompress(comp)
    sha = hashlib.sha256(raw).hexdigest()
    os.makedirs(out_dir, exist_ok=True)
    if raw.startswith(b"\x7fELF"):
        out_bin = os.path.join(out_dir, "poplet")
        with open(out_bin, "wb") as f:
            f.write(raw)
        os.chmod(out_bin, 0o755)
        print(f"Unpacked ELF executable -> {out_bin} ({len(raw)} B, sha256={sha[:16]}...)")
    else:
        buf = io.BytesIO(raw)
        with tarfile.open(fileobj=buf, mode="r:*") as tf:
            if hasattr(tarfile, "data_filter"):
                tf.extractall(out_dir, filter="data")
            else:
                tf.extractall(out_dir)
        print(f"Unpacked archive -> {out_dir} ({len(raw)} B, sha256={sha[:16]}...)")


def main() -> None:
    if len(sys.argv) != 4:
        print("Usage: cross_codec.py <pack-exe|pack-tar|unpack> <in> <out>", file=sys.stderr)
        sys.exit(2)
    cmd, src, dst = sys.argv[1], sys.argv[2], sys.argv[3]
    if cmd == "pack-exe":
        pack_exe(src, dst)
    elif cmd == "pack-tar":
        pack_tar(src, dst)
    elif cmd == "unpack":
        unpack(src, dst)
    else:
        print(f"Unknown command: {cmd}", file=sys.stderr)
        sys.exit(2)


if __name__ == "__main__":
    main()
