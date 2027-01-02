#!/usr/bin/env python3
"""What stood at the address of a GPU page fault.

    python3 tools/macos/gpu-fault.py <ledger> [<gpuEvent .ips or 0xADDRESS>]...

The ledger is the file of WINMAC_METAL_GPU_LEDGER (tools/metal/bridge/gpu-ledger.h). Without more, the GPU reports macOS
wrote in the 10 minutes before the ledger are read.
<ledger>.slots beside it has what each descriptor named then: heap slot address view metadata wrap key flags.
"""
import json
import sys
from pathlib import Path


def faults(names, ledger):
    if not names:
        end = ledger.stat().st_mtime
        names = [p for p in Path("/Library/Logs/DiagnosticReports").glob("gpuEvent-wine-*.ips") if -600 < p.stat().st_mtime - end < 600]
    for name in sorted(map(str, names)):
        if name.startswith("0x"):
            yield name, int(name, 16)
            continue
        report = json.loads(Path(name).read_text().split("\n", 1)[1])
        fault = report["analysis"].get("bif0_fault")
        if fault:
            yield Path(name).name, fault["address"]


def holds(at, size, address):
    return at <= address < at + max(size, 1)


def look(lines, address):
    """Lines of the ledger whose memory holds the address, the live ones first, the newest event next."""
    found = [l for l in lines if holds(l[1], l[2], address)]
    return [l for l in found if l[0] == "L"] + sorted((l for l in found if l[0] != "L"), key=lambda l: l[3])


def read(path):
    for text in Path(path).read_text().splitlines():
        p = text.split()
        if p[0] == "L":
            yield ("L", int(p[1], 16), int(p[2]), 0.0, p[3], 0)
        else:
            yield (p[0], int(p[2], 16), int(p[3]), float(p[1]), p[4], int(p[5]))


if __name__ == "__main__":
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    path = Path(sys.argv[1])
    lines = list(read(path))
    say = {"L": "resident at the error", "+": "made resident", "-": "taken out", "e": "let go inside its heap", "z": "wrapped, not resident yet",
           "n": "made", "d": "ended"}
    for name, address in faults(sys.argv[2:], path):
        print(f"{name}: {address:#x}")
        for op, at, size, ago, kind, serial in look(lines, address)[:12]:
            print(f"  {say[op]:24} {kind:45} {at:#x} + {size:<11} offset {address - at:#x}" + ("" if op == "L" else f", {ago:.2f} s before, submission {serial}"))
        ends = [(l[1] + l[2], l) for l in lines if l[0] == "L" and l[1] and l[1] + l[2] <= address]
        if ends and not look(lines, address):
            end, near = max(ends)
            print(f"  nothing known there; the resident one before it ends {address - end:#x} lower: {near[4]} {near[1]:#x} + {near[2]}")
