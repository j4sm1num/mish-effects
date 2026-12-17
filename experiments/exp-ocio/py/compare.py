# SPDX-License-Identifier: GPL-3.0-only
"""Run the exp-ocio transforms through PyOpenColorIO (C++ OCIO) and compare.

usage: python compare.py out/ocio-rs.f32
"""
import struct, sys
import PyOpenColorIO as OCIO

CONFIG = "studio-config-v4.0.0_aces-v2.0_ocio-v2.5"
CASES = [
    ("ACEScg -> ACEScct", "cs", "ACEScg", "ACEScct", ""),
    ("ACEScg -> sRGB Encoded Rec.709", "cs", "ACEScg", "sRGB Encoded Rec.709 (sRGB)", ""),
    ("ACES 2.0 SDR sRGB", "dv", "ACEScg", "sRGB - Display", "ACES 2.0 - SDR 100 nits (Rec.709)"),
    ("ACES 2.0 HDR PQ 1000", "dv", "ACEScg", "Rec.2100-PQ - Display", "ACES 2.0 - HDR 1000 nits (P3 D65)"),
]

def inputs():
    levels = [-0.05 if i == 0 else 0.001 * 2 ** (i * 0.9) for i in range(17)]
    return [struct.unpack("<f", struct.pack("<f", x))[0] for r in levels for g in levels for b in levels for x in (r, g, b)]

def main(path):
    print("PyOpenColorIO", OCIO.__version__)
    cfg = OCIO.Config.CreateFromBuiltinConfig(CONFIG)
    data = open(path, "rb").read()
    rs = struct.unpack(f"<{len(data)//4}f", data)
    inp = inputs()
    n = len(inp)
    worst_all = 0.0
    for k, (label, kind, a, b, c) in enumerate(CASES):
        if kind == "cs":
            p = cfg.getProcessor(a, b)
        else:
            p = cfg.getProcessor(OCIO.DisplayViewTransform(src=a, display=b, view=c), OCIO.TRANSFORM_DIR_FORWARD)
        cpu = p.getDefaultCPUProcessor()
        # With a Python list, applyRGB returns the result instead of changing the list.
        ref = cpu.applyRGB(list(inp))
        mine = rs[k * n:(k + 1) * n]
        diffs = [abs(x - y) for x, y in zip(mine, ref)]
        exact = sum(1 for x, y in zip(mine, ref) if struct.pack("<f", x) == struct.pack("<f", y))
        worst = max(diffs)
        rel = max(d / max(abs(y), 1e-3) for d, y in zip(diffs, ref))
        at = max(range(n), key=lambda i: diffs[i])
        worst_all = max(worst_all, worst)
        print(f"  {label:<34} max |diff| {worst:.3e} (at ref {ref[at]:.4g})  max rel {rel:.2e}  bit-identical {exact}/{n}")
    print("RESULT:", "match within 1e-6" if worst_all <= 1e-6 else f"max difference {worst_all:.3e}")

if __name__ == "__main__":
    main(sys.argv[1])
