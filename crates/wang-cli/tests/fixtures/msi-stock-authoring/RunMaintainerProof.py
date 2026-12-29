#!/usr/bin/env python3
"""Maintainer C parser and writer mock only; no Windows execution/installation."""
from pathlib import Path
import hashlib
import re
import struct
import subprocess
import tempfile

here = Path(__file__).resolve().parent
source = here.parents[3] / "wang-aot" / "src"
match = re.search(r'Crypto.HexDecodeBytes\("([0-9a-f]+)"\)', (here / "NativeProbe.wang").read_text())
wire = bytes.fromhex(match[1])
assert len(wire) == 510
assert hashlib.sha256(wire).hexdigest() == "f05984ca073fe95b0a4522793e0df3cb4984158679fd95c729f6f4a1bba75eb0"
with tempfile.TemporaryDirectory(prefix="wang-msi-maintainer-") as work:
    work = Path(work)
    for name in ("ParserProof", "WriterOwnershipProof"):
        subprocess.run(["clang", "-std=c11", "-fshort-wchar", "-O2", "-I", str(source), str(here / (name + ".c")), "-o", str(work / name)], check=True)
    input_path = work / "request.bin"
    input_path.write_bytes(wire)
    subprocess.run([str(work / "ParserProof"), str(input_path)], check=True)
    subprocess.run([str(work / "WriterOwnershipProof"), str(input_path)], check=True)
    # Every truncated prefix plus a trailing byte and header/CAB mutations.
    damaged = [wire[:n] for n in range(len(wire))] + [wire + b"\x00"]
    cabinet = wire.index(b"MSCF")
    for offset in (0, 7, 8, 12, 14, 16, 18, cabinet, cabinet+4, cabinet+8,
                   cabinet+16, cabinet+20, cabinet+24, cabinet+26, cabinet+28,
                   cabinet+30, cabinet+36, cabinet+40, cabinet+42):
        bad = bytearray(wire)
        bad[offset] ^= 0x80
        damaged.append(bad)
    for i, bad in enumerate(damaged):
        input_path.write_bytes(bad)
        result = subprocess.run([str(work / "ParserProof"), str(input_path)],
                                stdout=subprocess.DEVNULL)
        assert result.returncode == 1, (i, result.returncode)
    print(f"fixed parser refusals: {len(damaged)}")
