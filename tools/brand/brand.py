# SPDX-License-Identifier: GPL-3.0-only
import math, os, sys, base64, subprocess
OUT = sys.argv[1]
P, L, W = "#0E2A2B", "#E6FF5C", "#FFF6E5"
def mish(x): return x * math.tanh(math.log1p(math.exp(x)))
def curve(x0, x1, X0, X1, Y0, Y1, n=200):
    fmin, fmax = -0.30884, mish(x1)
    return [(X0 + (X1 - X0) * i / n, Y0 + (Y1 - Y0) * (mish(x0 + (x1 - x0) * i / n) - fmin) / (fmax - fmin)) for i in range(n + 1)]
def trim(pts, c0, r0, c1, r1):
    return [p for p in pts if math.dist(p, c0) > r0 and math.dist(p, c1) > r1]
def tapered(pts, w0, w1, gamma):
    n = len(pts) - 1; left, right = [], []
    for i, (x, y) in enumerate(pts):
        a, b = pts[max(i - 1, 0)], pts[min(i + 1, n)]
        dx, dy = b[0] - a[0], b[1] - a[1]; l = math.hypot(dx, dy) or 1
        nx, ny = -dy / l, dx / l; w = (w0 + (w1 - w0) * (i / n) ** gamma) / 2
        left.append((x + nx * w, y + ny * w)); right.append((x - nx * w, y - ny * w))
    d = "M" + " L".join(f"{x:.1f} {y:.1f}" for x, y in left + right[::-1]) + "Z"
    (sx, sy), (ex, ey) = pts[0], pts[-1]
    d += f"M{sx-w0/2:.1f} {sy:.1f}a{w0/2:.1f} {w0/2:.1f} 0 1 0 {w0:.1f} 0a{w0/2:.1f} {w0/2:.1f} 0 1 0 {-w0:.1f} 0Z"
    return d
def diamond(c, r):
    cx, cy = c
    return f"M{cx:.1f} {cy-r:.1f}L{cx+r:.1f} {cy:.1f}L{cx:.1f} {cy+r:.1f}L{cx-r:.1f} {cy:.1f}Z"

def glyph(fill_curve, fill_key, big=True):
    """The mark in a 512 box: tapered Mish curve between two keyframe diamonds."""
    if big:
        pts = curve(-4.6, 1.85, 104, 398, 372, 156)
        s, e = pts[0], pts[-1]; rs, re = 44, 54; gap = 9
        body = trim(pts, s, rs + gap, e, re + gap)
        return (f'<path d="{tapered(body, 18, 58, 1.5)}" fill="{fill_curve}"/>'
                f'<path d="{diamond(s, rs)}{diamond(e, re)}" fill="{fill_key}"/>')
    # small: fewer samples matter less; thick uniform stroke, one large key, no start key.
    pts = curve(-3.6, 1.6, 104, 372, 372, 168)
    e = pts[-1]; re = 88
    body = trim(pts, (-999, -999), 0, e, re + 22)
    d = "M" + " L".join(f"{x:.1f} {y:.1f}" for x, y in body)
    return (f'<path d="{d}" fill="none" stroke="{fill_curve}" stroke-width="76" stroke-linecap="round" stroke-linejoin="round"/>'
            f'<path d="{diamond(e, re)}" fill="{fill_key}"/>')

TILE = f'<rect width="512" height="512" rx="112" fill="{P}"/>'
def doc(body, vb="0 0 512 512", title="MISH Effects"):
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{vb}" role="img" aria-label="{title}"><title>{title}</title>{body}</svg>\n'

os.makedirs(OUT, exist_ok=True)
open(f"{OUT}/icon.svg", "w").write(doc(TILE + glyph(L, W)))
open(f"{OUT}/icon-small.svg", "w").write(doc(TILE + glyph(L, W, big=False)))
# mono: bare mark, single colour, no tile; gaps keep the keys readable on any background.
open(f"{OUT}/icon-mono.svg", "w").write(doc(f'<g>{glyph("#000", "#000")}</g>', vb="44 86 424 340"))

# --- platform icons: each system has its own icon grid ---
def squircle(x, y, size, n=5.0, steps=256):
    """Superellipse |u|^n + |v|^n = 1: the continuous-corner shape of macOS and iOS icons."""
    r = size / 2; cx, cy = x + r, y + r; pts = []
    for i in range(steps):
        t = 2 * math.pi * i / steps; c, s_ = math.cos(t), math.sin(t)
        pts.append((cx + r * math.copysign(abs(c) ** (2 / n), c), cy + r * math.copysign(abs(s_) ** (2 / n), s_)))
    return "M" + " L".join(f"{px:.2f} {py:.2f}" for px, py in pts) + "Z"
def inner(x, y, size, big):
    return f'<svg x="{x}" y="{y}" width="{size}" height="{size}" viewBox="0 0 512 512">{glyph(L, W, big)}</svg>'
# macOS: 1024 canvas, 824 body at 100 (Apple icon grid), shadow below. Without this margin the
# icon looks larger than every other app in the Dock, and macOS 26 puts icons that do not
# fill the squircle onto a grey plate.
SHADOW = ('<defs><filter id="s" x="-10%" y="-10%" width="120%" height="130%">'
          '<feGaussianBlur in="SourceAlpha" stdDeviation="14"/><feOffset dy="12"/>'
          '<feComponentTransfer><feFuncA type="linear" slope="0.35"/></feComponentTransfer>'
          '<feMerge><feMergeNode/><feMergeNode in="SourceGraphic"/></feMerge></filter></defs>')
def macos(big):
    return doc(SHADOW + f'<g filter="url(#s)"><path d="{squircle(100, 100, 824)}" fill="{P}"/></g>' + inner(100, 100, 824, big), vb="0 0 1024 1024")
open(f"{OUT}/icon-macos.svg", "w").write(macos(True))
open(f"{OUT}/icon-macos-small.svg", "w").write(macos(False))
# Layers for Icon Composer (macOS 26 Liquid Glass: light, dark and tinted looks are made by
# the system from a background and a foreground layer).
os.makedirs(f"{OUT}/macos-layers", exist_ok=True)
open(f"{OUT}/macos-layers/background.svg", "w").write(doc(f'<rect width="1024" height="1024" fill="{P}"/>', vb="0 0 1024 1024"))
open(f"{OUT}/macos-layers/mark.svg", "w").write(doc(inner(0, 0, 1024, True), vb="0 0 1024 1024"))
# Linux app menus (GNOME, KDE): square icons keep a small margin, like their neighbours.
def linux(big):
    return doc(f'<rect x="24" y="24" width="464" height="464" rx="100" fill="{P}"/>' + inner(24, 24, 464, big))
open(f"{OUT}/icon-linux.svg", "w").write(linux(True))
open(f"{OUT}/icon-linux-small.svg", "w").write(linux(False))
# GNOME symbolic icon: one colour, recoloured by the theme.
open(f"{OUT}/icon-symbolic.svg", "w").write(doc(f'<g>{glyph("#2e3436", "#2e3436", False)}</g>', vb="64 120 384 300"))

# --- wordmark: own monoline letters on a 100-unit cap height, drawn as stroked paths (no font) ---
LET = {
 "M": ("M0 100V0L36 62L72 0V100", 72),
 "I": ("M0 0V100", 0),
 "S": ("M55 18C49 6 39 0 28 0C13 0 3 9 3 23C3 38 15 44 29 49C44 54 57 60 57 76C57 91 45 100 29 100C16 100 6 94 0 82", 57),
 "H": ("M0 0V100M62 0V100M0 50H62", 62),
 "E": ("M52 0H0V100H52M0 50H44", 52),
 "F": ("M52 0H0V100M0 50H44", 52),
 "C": ("M68 22C61 8 48 0 34 0C14 0 0 21 0 50C0 79 14 100 34 100C48 100 61 92 68 78", 68),
 "T": ("M0 0H60M30 0V100", 60),
}
def word(text, x, y, scale, sw, track):
    out = []
    for ch in text:
        if ch == " ":
            x += 34 * scale; continue
        d, w = LET[ch]
        out.append(f'<path transform="translate({x:.1f} {y:.1f}) scale({scale})" d="{d}" stroke-width="{sw/scale:.2f}"/>')
        x += (w + track) * scale
    return "".join(out), x
def wordmark(text_color):
    mark = f'<svg x="0" y="0" width="160" height="160" viewBox="0 0 512 512">{TILE}{glyph(L, W)}</svg>'
    a, x = word("MISH", 196, 38, 0.84, 15, 36)
    b, x2 = word("EFFECTS", x + 30, 65, 0.42, 9, 46)
    g = f'<g fill="none" stroke="{text_color}" stroke-linecap="round" stroke-linejoin="round">{a}{b}</g>'
    return doc(mark + g, vb=f"0 0 {x2 + 4:.0f} 160")
open(f"{OUT}/wordmark-light.svg", "w").write(wordmark(P))   # for light backgrounds
open(f"{OUT}/wordmark-dark.svg", "w").write(wordmark(W))    # for dark backgrounds

# social preview 1280x640
a, x = word("MISH", 520, 214, 1.5, 24, 36)
b, x2 = word("EFFECTS", 524, 404, 0.62, 12, 46)
tag = word  # tagline is set in the README, not baked into the picture
social = (f'<rect width="1280" height="640" fill="{P}"/>'
          f'<svg x="120" y="160" width="320" height="320" viewBox="0 0 512 512">{glyph(L, W)}</svg>'
          f'<g fill="none" stroke="{W}" stroke-linecap="round" stroke-linejoin="round">{a}</g>'
          f'<g fill="none" stroke="{L}" stroke-linecap="round" stroke-linejoin="round">{b}</g>')
open(f"{OUT}/social-preview.svg", "w").write(doc(social, vb="0 0 1280 640"))
print("ok", round(x2))
