# SPDX-License-Identifier: GPL-3.0-only
"""Writes scenes.json: the test scenes both After Effects (render.jsx) and MISH
(`cargo xtask fidelity`) build and render.

Run: python3 tools/ae-reference/make_scenes.py
The output is deterministic; commit it together with this file.
"""

import json
import pathlib

MODES = [
    "normal", "dissolve", "dancing_dissolve", "darken", "multiply", "color_burn",
    "classic_color_burn", "linear_burn", "darker_color", "add", "lighten", "screen",
    "color_dodge", "classic_color_dodge", "linear_dodge", "lighter_color", "overlay",
    "soft_light", "hard_light", "linear_light", "vivid_light", "pin_light", "hard_mix",
    "difference", "classic_difference", "exclusion", "subtract", "divide", "hue",
    "saturation", "color", "luminosity", "stencil_alpha", "stencil_luma",
    "silhouette_alpha", "silhouette_luma", "alpha_add", "luminescent_premul",
]

# Base colors under the blended layers: black, white, greys and saturated colors.
BASE = [
    [0.0, 0.0, 0.0], [1.0, 1.0, 1.0], [0.5, 0.5, 0.5], [0.2, 0.2, 0.2],
    [0.9, 0.2, 0.1], [0.1, 0.7, 0.3], [0.15, 0.3, 0.85], [0.95, 0.8, 0.25],
]
TOP = [[0.8, 0.4, 0.1], [0.3, 0.6, 0.9], [0.5, 0.5, 0.5], [0.95, 0.95, 0.2]]


def solid(name, color, w, h, x, y, **extra):
    """A solid with its anchor in the middle, positioned by its top left corner."""
    layer = {
        "name": name,
        "solid": {"color": color, "size": [w, h]},
        "anchor": [w / 2, h / 2],
        "position": [x + w / 2, y + h / 2],
    }
    layer.update(extra)
    return layer


def background(w, h, color=(0.0, 0.0, 0.0)):
    return solid("Background", list(color), w, h, 0, 0)


def scene(name, layers, w=256, h=128, comps=None, **extra):
    s = {
        "name": name,
        "width": w,
        "height": h,
        "fps": 30,
        "frame": 0,
        "bpc": 32,
        "linear": False,
        "layers": [background(w, h)] + layers,
        "comps": comps or [],
        "compare": True,
    }
    s.update(extra)
    return s


def blend_scene(mode, bpc=32):
    layers = []
    for i, c in enumerate(BASE):
        layers.append(solid(f"Base {i}", c, 32, 128, 32 * i, 0))
    for row, opacity in enumerate([100, 60]):
        for i, c in enumerate(TOP):
            layers.append(solid(f"Top {row}{i}", c, 64, 64, 64 * i, 64 * row,
                                mode=mode, opacity=opacity))
    suffix = "" if bpc == 32 else f"-{bpc}bpc"
    note = "random pattern differs by design" if "dissolve" in mode else ""
    return scene(f"blend-{mode.replace('_', '-')}{suffix}", layers, bpc=bpc,
                 compare=not note, note=note)


def scenes():
    out = [blend_scene(m) for m in MODES]
    out += [blend_scene(m, bpc) for m in ["multiply", "screen", "overlay"] for bpc in (8, 16)]

    for mode in ["alpha", "alpha_inverted", "luma", "luma_inverted"]:
        out.append(scene(f"matte-{mode.replace('_', '-')}", [
            solid("Matte", [0.6, 0.6, 0.6], 120, 80, 68, 24, rotation=30, enabled=False),
            solid("Red", [0.9, 0.2, 0.1], 256, 128, 0, 0),
            solid("Green", [0.1, 0.7, 0.3], 200, 100, 28, 14,
                  matte={"layer": "Matte", "mode": mode}),
        ]))

    out.append(scene("preserve-transparency", [
        {"name": "Inner", "comp": "Inner", "anchor": [128, 64], "position": [128, 64]},
    ], comps=[{"name": "Inner", "width": 256, "height": 128, "layers": [
        solid("Half", [0.9, 0.2, 0.1], 128, 128, 0, 0, rotation=10),
        solid("Over", [0.1, 0.7, 0.3], 256, 128, 0, 0, preserve=True),
    ]}]))

    stripes = [solid(f"Stripe {i}", [1.0, 1.0, 1.0], 1, 256, 2 * i, 0) for i in range(128)]
    out.append(scene("nested-minified", [
        {"name": "Stripes", "comp": "Stripes", "anchor": [128, 128], "position": [128, 64],
         "scale": [25, 25], "rotation": 20},
    ], comps=[{"name": "Stripes", "width": 256, "height": 256, "layers": stripes}],
        note="filtering differs between programs; expect a larger error"))

    out.append(scene("collapse-multiply", [
        solid("Grey", [0.5, 0.5, 0.5], 256, 128, 0, 0),
        {"name": "Inner", "comp": "Inner", "anchor": [64, 64], "position": [128, 64],
         "collapse": True, "rotation": 15},
    ], comps=[{"name": "Inner", "width": 128, "height": 128, "layers": [
        solid("Mul", [0.9, 0.6, 0.2], 128, 128, 0, 0, mode="multiply"),
    ]}]))

    out.append(scene("adjustment-multiply", [
        solid("Left", [0.9, 0.2, 0.1], 128, 128, 0, 0),
        solid("Right", [0.1, 0.7, 0.3], 128, 128, 128, 0),
        solid("Adjust", [1.0, 1.0, 1.0], 128, 64, 64, 32, adjustment=True, mode="multiply"),
    ]))

    out.append(scene("motion-blur", [
        solid("Bar", [1.0, 0.8, 0.2], 40, 20, 0, 54, motion_blur=True, keys={
            "position": [[0, [20, 64]], [2, [140, 64]]],
            "rotation": [[0, 0], [2, 90]],
        }),
    ], frame=1, motion_blur={"angle": 180, "phase": -90, "samples": 16}))

    out.append(scene("transform-subpixel", [
        solid("A", [0.9, 0.2, 0.1], 50, 30, 20.3, 10.7, rotation=33, scale=[70, 120]),
        solid("B", [0.1, 0.7, 0.3], 80, 80, 120.5, 30.25, rotation=-12.5, opacity=75),
        solid("C", [0.15, 0.3, 0.85], 9, 9, 200.37, 90.61),
    ]))

    out.append(scene("opacity-stack", [
        solid(f"Layer {i}", c, 140, 90, 20 + 25 * i, 10 + 6 * i, opacity=35 + 15 * i)
        for i, c in enumerate(BASE[4:])
    ]))

    for linear in (False, True):
        out.append(scene(f"gamma-{'linear' if linear else 'video'}", [
            solid("White", [1.0, 1.0, 1.0], 128, 128, 64, 0, opacity=40),
            solid("Red", [0.9, 0.2, 0.1], 128, 64, 0, 64, opacity=50, mode="screen"),
        ], linear=linear))
    return out


def main():
    data = {
        "version": 1,
        "about": "Test scenes for the fidelity report. Generated by make_scenes.py; "
                 "layers are listed bottom first.",
        "scenes": scenes(),
    }
    path = pathlib.Path(__file__).with_name("scenes.json")
    # One scene per line: readable diffs without a huge file.
    lines = [json.dumps(s, separators=(",", ":")) for s in data["scenes"]]
    head = json.dumps({k: v for k, v in data.items() if k != "scenes"})[:-1]
    text = head + ', "scenes": [\n' + ",\n".join(lines) + "\n]}\n"
    json.loads(text)
    path.write_text(text, encoding="utf-8")
    print(f"wrote {path} ({len(data['scenes'])} scenes)")


if __name__ == "__main__":
    main()
