# SPDX-License-Identifier: GPL-3.0-only
"""The MISH Effects mark, its system icons, wordmark and social preview, as SVG.

The mark is a drawing of a graph editor: the Mish curve f(x) = x * tanh(ln(1 + e^x)) as a
lemon stroke between two rounded keyframes, each with a tangent handle, over a faint grid.
Usage: python3 tools/brand/brand.py assets/brand   (then `cargo xtask icons`)
"""
import math, os, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ttf

OUT = sys.argv[1]
ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")
P, L, W = "#0E2A2B", "#E6FF5C", "#FFF6E5"   # petrol, lemon, warm white
GRID = "#15393A"      # grid lines, one step above the tile
SHADOW = "#08201F"    # the curve's cast shadow, one step below the tile


def mish(x):
    return x * math.tanh(math.log1p(math.exp(x)))


def curve(x0, x1, X0, X1, Y0, Y1, n=240):
    ys = [mish(x0 + (x1 - x0) * i / n) for i in range(n + 1)]
    lo, hi = min(ys), max(ys)
    return [(X0 + (X1 - X0) * i / n, Y0 + (Y1 - Y0) * (y - lo) / (hi - lo)) for i, y in enumerate(ys)]


def bezier(pts, step):
    """Catmull-Rom spline through every `step`-th point, as cubic Bezier segments."""
    p = pts[::step]
    if p[-1] != pts[-1]:
        p.append(pts[-1])
    d = []
    for i in range(len(p) - 1):
        a, b, c, e = p[max(i - 1, 0)], p[i], p[i + 1], p[min(i + 2, len(p) - 1)]
        c1 = (b[0] + (c[0] - a[0]) / 6, b[1] + (c[1] - a[1]) / 6)
        c2 = (c[0] - (e[0] - b[0]) / 6, c[1] - (e[1] - b[1]) / 6)
        d.append(f"C{c1[0]:.1f} {c1[1]:.1f} {c2[0]:.1f} {c2[1]:.1f} {c[0]:.1f} {c[1]:.1f}")
    return f"M{p[0][0]:.1f} {p[0][1]:.1f}", "".join(d)


def stroke(pts, width, step=6):
    """Outline of a stroke whose width goes from width(0) to width(1), with round caps."""
    n = len(pts) - 1
    left, right = [], []
    for i, (x, y) in enumerate(pts):
        a, b = pts[max(i - 1, 0)], pts[min(i + 1, n)]
        dx, dy = b[0] - a[0], b[1] - a[1]
        l = math.hypot(dx, dy) or 1
        w = width(i / n) / 2
        left.append((x - dy / l * w, y + dx / l * w))
        right.append((x + dy / l * w, y - dx / l * w))
    m, d = bezier(left, step)
    _, back = bezier(right[::-1], step)
    r1, r0 = width(1) / 2, width(0) / 2
    return (f"{m}{d}A{r1:.1f} {r1:.1f} 0 0 0 {right[-1][0]:.1f} {right[-1][1]:.1f}"
            f"{back}A{r0:.1f} {r0:.1f} 0 0 0 {left[0][0]:.1f} {left[0][1]:.1f}Z")


def trim(pts, c0, r0, c1, r1):
    return [p for p in pts if math.dist(p, c0) > r0 and math.dist(p, c1) > r1]


def key(c, r, fill):
    """Keyframe: a square on its corner with rounded corners; r is centre to corner."""
    s = r * math.sqrt(2)
    return (f'<rect x="{c[0]-s/2:.1f}" y="{c[1]-s/2:.1f}" width="{s:.1f}" height="{s:.1f}" '
            f'rx="{s*0.22:.1f}" transform="rotate(45 {c[0]:.1f} {c[1]:.1f})" fill="{fill}"/>')


def layout():
    """Curve, keys and handles, centred in the 512 box (optically a little low)."""
    pts = curve(-3.6, 1.7, 0, 262, 228, 0)
    s, e = pts[0], pts[-1]
    a = pts[-6]
    l = math.dist(a, e)
    tx, ty = (e[0] - a[0]) / l, (e[1] - a[1]) / l
    h1, h2 = (s[0] - 76, s[1] + 3), (e[0] + tx * 70, e[1] + ty * 70)
    xs = [h1[0] - 12, h2[0] + 12, e[0] + 48]
    ys = [h2[1] - 12, s[1] + 34]
    dx, dy = 256 - (min(xs) + max(xs)) / 2, 262 - (min(ys) + max(ys)) / 2
    mv = lambda p: (p[0] + dx, p[1] + dy)
    return [mv(p) for p in pts], mv(s), mv(e), mv(h1), mv(h2)


WIDTH = lambda t: 26 + 14 * t   # a slight swell: the motion speeds up


def mark(curve_col=L, key_col=W, handle_col=W, hole=P, grid=True, shadow=True):
    """The full mark in a 512 box (from 48 px up)."""
    pts, s, e, h1, h2 = layout()
    rs, re = 32, 48
    out = ""
    if grid:
        for v in (512 / 3, 1024 / 3):
            out += f'<path d="M{v:.1f} 56V456M56 {v:.1f}H456" stroke="{GRID}" stroke-width="4" stroke-linecap="round"/>'
    body = trim(pts, s, rs + 12, e, re + 12)
    if shadow:
        out += f'<path d="{stroke([(x, y + 14) for x, y in body], WIDTH)}" fill="{SHADOW}"/>'
    out += f'<path d="{stroke(body, WIDTH)}" fill="{curve_col}"/>'
    out += (f'<path d="M{h1[0]:.1f} {h1[1]:.1f}L{s[0]:.1f} {s[1]:.1f}M{e[0]:.1f} {e[1]:.1f}L{h2[0]:.1f} {h2[1]:.1f}" '
            f'stroke="{handle_col}" stroke-width="6" stroke-linecap="round"/>')
    for h in (h1, h2):
        out += f'<circle cx="{h[0]:.1f}" cy="{h[1]:.1f}" r="11" fill="{hole}" stroke="{handle_col}" stroke-width="6"/>'
    return out + key(s, rs, key_col) + key(e, re, key_col)


def mark_small(curve_col=L, key_col=W, gap=64):
    """16-32 px: a thick curve and the last keyframe only. In one colour the curve needs a
    real gap before the keyframe (`gap` > 74), on the tile the colours separate them."""
    pts, s, e, _, _ = layout()
    body = trim(pts, s, -1, e, gap)
    return f'<path d="{stroke(body, lambda t: 54 + 26 * t)}" fill="{curve_col}"/>' + key(e, 74, key_col)


def bounds(small, pad):
    """viewBox around the drawn mark without its tile, `pad` units of margin, square."""
    pts, s, e, h1, h2 = layout()
    if small:
        body = trim(pts, s, -1, e, 64)
        xy = [(x + dx, y + dy) for x, y in body for dx in (-40, 40) for dy in (-40, 40)]
        xy += [(e[0] + dx, e[1] + dy) for dx in (-74, 74) for dy in (-74, 74)]
    else:
        xy = [(x + dx, y + dy) for x, y in pts for dx in (-20, 20) for dy in (-20, 20)]
        xy += [(c[0] + dx, c[1] + dy) for c, r in ((s, 32), (e, 48), (h1, 14), (h2, 14)) for dx in (-r, r) for dy in (-r, r)]
    x0, x1 = min(p[0] for p in xy) - pad, max(p[0] for p in xy) + pad
    y0, y1 = min(p[1] for p in xy) - pad, max(p[1] for p in xy) + pad
    side = max(x1 - x0, y1 - y0)
    cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
    return f"{cx - side / 2:.0f} {cy - side / 2:.0f} {side:.0f} {side:.0f}"


def doc(body, vb="0 0 512 512", title="MISH Effects"):
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{vb}" role="img" aria-label="{title}">'
            f'<title>{title}</title>{body}</svg>\n')


def write(name, text):
    path = os.path.join(OUT, name)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    open(path, "w").write(text)


TILE = f'<rect width="512" height="512" rx="112" fill="{P}"/>'
os.makedirs(OUT, exist_ok=True)
write("icon.svg", doc(TILE + mark()))
write("icon-small.svg", doc(TILE + mark_small()))
# One colour, no tile; holes in the handles stay open on any background.
write("icon-mono.svg", doc(mark("#000", "#000", "#000", "none", grid=False, shadow=False), vb=bounds(False, 8)))


# --- platform icons: each system has its own icon grid ---
def squircle(x, y, size, n=5.0, steps=256):
    """Superellipse |u|^n + |v|^n = 1: the continuous-corner shape of macOS and iOS icons."""
    r = size / 2
    cx, cy = x + r, y + r
    pts = []
    for i in range(steps):
        t = 2 * math.pi * i / steps
        c, s_ = math.cos(t), math.sin(t)
        pts.append((cx + r * math.copysign(abs(c) ** (2 / n), c), cy + r * math.copysign(abs(s_) ** (2 / n), s_)))
    return "M" + " L".join(f"{px:.2f} {py:.2f}" for px, py in pts) + "Z"


def inner(x, y, size, body):
    return f'<svg x="{x}" y="{y}" width="{size}" height="{size}" viewBox="0 0 512 512">{body}</svg>'


# macOS: 1024 canvas, 824 body at 100 (Apple icon grid), shadow below. Without this margin the
# icon looks larger than every other app in the Dock, and macOS 26 puts icons that do not
# fill the squircle onto a grey plate.
DROP = ('<defs><filter id="s" x="-10%" y="-10%" width="120%" height="130%">'
        '<feGaussianBlur in="SourceAlpha" stdDeviation="14"/><feOffset dy="12"/>'
        '<feComponentTransfer><feFuncA type="linear" slope="0.35"/></feComponentTransfer>'
        '<feMerge><feMergeNode/><feMergeNode in="SourceGraphic"/></feMerge></filter></defs>')


def macos(body):
    return doc(DROP + f'<g filter="url(#s)"><path d="{squircle(100, 100, 824)}" fill="{P}"/></g>'
               + inner(100, 100, 824, body), vb="0 0 1024 1024")


write("icon-macos.svg", macos(mark()))
write("icon-macos-small.svg", macos(mark_small()))
# Layers for Icon Composer (macOS 26: the system makes the light, dark and tinted looks from a
# background and a foreground). The grid belongs to the background, the system draws shadows.
grid_only = "".join(
    f'<path d="M{v:.1f} 56V456M56 {v:.1f}H456" stroke="{GRID}" stroke-width="4" stroke-linecap="round"/>'
    for v in (512 / 3, 1024 / 3))
write("macos-layers/background.svg",
      doc(f'<rect width="1024" height="1024" fill="{P}"/>' + inner(0, 0, 1024, grid_only), vb="0 0 1024 1024"))
write("macos-layers/mark.svg", doc(inner(0, 0, 1024, mark(grid=False, shadow=False)), vb="0 0 1024 1024"))


# Linux app menus (GNOME, KDE): square icons keep a small margin, like their neighbours.
def linux(body):
    return doc(f'<rect x="24" y="24" width="464" height="464" rx="100" fill="{P}"/>' + inner(24, 24, 464, body))


write("icon-linux.svg", linux(mark()))
write("icon-linux-small.svg", linux(mark_small()))
# GNOME symbolic icon: one colour, recoloured by the theme.
write("icon-symbolic.svg", doc(mark_small("#2e3436", "#2e3436", gap=104), vb=bounds(True, 8)))

# --- wordmark: the UI typeface (IBM Plex Sans, OFL) converted to curves, no live text ---
fonts = os.path.join(ROOT, "assets", "fonts")
semi = ttf.Font(os.path.join(fonts, "IBMPlexSans-SemiBold.ttf"))
regular = ttf.Font(os.path.join(fonts, "IBMPlexSans-Regular.ttf"))


def wordmark(main, sub):
    tile = f'<svg x="0" y="0" width="160" height="160" viewBox="0 0 512 512">{TILE}{mark()}</svg>'
    a, x = ttf.text(semi, "MISH", 200, 108, 56, 0.03)
    b, x2 = ttf.text(regular, "Effects", x + 22, 108, 56, 0.0)
    return doc(tile + f'<path d="{a}" fill="{main}"/><path d="{b}" fill="{sub}"/>', vb=f"0 0 {x2 + 6:.0f} 160")


write("wordmark-light.svg", wordmark(P, "#3D5B5C"))   # for light backgrounds
write("wordmark-dark.svg", wordmark(W, "#BFC8C0"))    # for dark backgrounds

# --- social preview 1280x640: the grid runs across the card, the mark sits on it ---
lines = "".join(f'<path d="M{x} 0V640" stroke="{GRID}" stroke-width="3"/>' for x in range(160, 1280, 160))
lines += "".join(f'<path d="M0 {y}H1280" stroke="{GRID}" stroke-width="3"/>' for y in range(160, 640, 160))
a, x = ttf.text(semi, "MISH", 548, 322, 74, 0.03)
b, _ = ttf.text(regular, "Effects", x + 30, 322, 74, 0.0)
c, _ = ttf.text(regular, "Motion graphics and compositing", 550, 396, 28, 0.01)
social = (f'<rect width="1280" height="640" fill="{P}"/>{lines}'
          f'<svg x="96" y="120" width="400" height="400" viewBox="0 0 512 512">{mark(grid=False)}</svg>'
          f'<path d="{a}" fill="{W}"/><path d="{b}" fill="{L}"/><path d="{c}" fill="#9DB3AE"/>')
write("social-preview.svg", doc(social, vb="0 0 1280 640"))
print("ok")
