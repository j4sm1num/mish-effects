# SPDX-License-Identifier: GPL-3.0-only
"""Glyph outlines from a TrueType font as SVG paths, so the wordmark is drawn as curves.

Reads only what a wordmark needs: cmap (format 4), hmtx, loca and glyf (simple and
composite glyphs with offsets). No kerning: the wordmark sets its own spacing.
"""
import struct


class Font:
    def __init__(self, path):
        self.d = open(path, "rb").read()
        n = struct.unpack_from(">H", self.d, 4)[0]
        self.t = {}
        for i in range(n):
            tag, _, off, ln = struct.unpack_from(">4sIII", self.d, 12 + 16 * i)
            self.t[tag.decode()] = off
        head = self.t["head"]
        self.upm = struct.unpack_from(">H", self.d, head + 18)[0]
        self.long_loca = struct.unpack_from(">h", self.d, head + 50)[0] == 1
        self.nglyphs = struct.unpack_from(">H", self.d, self.t["maxp"] + 4)[0]
        self.nmetrics = struct.unpack_from(">H", self.d, self.t["hhea"] + 34)[0]
        os2 = self.t.get("OS/2")
        self.cap = struct.unpack_from(">h", self.d, os2 + 88)[0] if os2 else int(self.upm * 0.7)
        self.cmap = self._cmap()

    def _cmap(self):
        base = self.t["cmap"]
        n = struct.unpack_from(">H", self.d, base + 2)[0]
        for i in range(n):
            pid, eid, off = struct.unpack_from(">HHI", self.d, base + 4 + 8 * i)
            sub = base + off
            if struct.unpack_from(">H", self.d, sub)[0] == 4 and pid in (0, 3):
                return self._format4(sub)
        raise ValueError("no cmap format 4")

    def _format4(self, sub):
        segx2 = struct.unpack_from(">H", self.d, sub + 6)[0]
        seg = segx2 // 2
        ends = sub + 14
        starts = ends + segx2 + 2
        deltas = starts + segx2
        ranges = deltas + segx2
        m = {}
        for i in range(seg):
            end = struct.unpack_from(">H", self.d, ends + 2 * i)[0]
            start = struct.unpack_from(">H", self.d, starts + 2 * i)[0]
            delta = struct.unpack_from(">h", self.d, deltas + 2 * i)[0]
            ro = struct.unpack_from(">H", self.d, ranges + 2 * i)[0]
            for c in range(start, min(end, 0x04FF) + 1):
                if ro == 0:
                    g = (c + delta) & 0xFFFF
                else:
                    at = ranges + 2 * i + ro + 2 * (c - start)
                    g = struct.unpack_from(">H", self.d, at)[0]
                    g = (g + delta) & 0xFFFF if g else 0
                m[c] = g
        return m

    def advance(self, g):
        i = min(g, self.nmetrics - 1)
        return struct.unpack_from(">H", self.d, self.t["hmtx"] + 4 * i)[0]

    def _loca(self, g):
        if self.long_loca:
            a, b = struct.unpack_from(">II", self.d, self.t["loca"] + 4 * g)
        else:
            a, b = (2 * x for x in struct.unpack_from(">HH", self.d, self.t["loca"] + 2 * g))
        return a, b

    def contours(self, g):
        """List of contours, each a list of (x, y, on_curve) in font units (y up)."""
        a, b = self._loca(g)
        if a == b:
            return []
        p = self.t["glyf"] + a
        nc = struct.unpack_from(">h", self.d, p)[0]
        p += 10
        if nc < 0:
            return self._composite(p)
        ends = struct.unpack_from(f">{nc}H", self.d, p)
        p += 2 * nc
        ilen = struct.unpack_from(">H", self.d, p)[0]
        p += 2 + ilen
        npts = ends[-1] + 1
        flags = []
        while len(flags) < npts:
            f = self.d[p]; p += 1
            flags.append(f)
            if f & 8:
                r = self.d[p]; p += 1
                flags.extend([f] * r)
        xs, ys = [], []
        for coords, short, same in ((xs, 2, 16), (ys, 4, 32)):
            v = 0
            for f in flags:
                if f & short:
                    dv = self.d[p]; p += 1
                    v += dv if f & same else -dv
                elif not f & same:
                    v += struct.unpack_from(">h", self.d, p)[0]; p += 2
                coords.append(v)
        out, s = [], 0
        for e in ends:
            out.append([(xs[i], ys[i], bool(flags[i] & 1)) for i in range(s, e + 1)])
            s = e + 1
        return out

    def _composite(self, p):
        out = []
        while True:
            flags, gi = struct.unpack_from(">HH", self.d, p)
            p += 4
            if flags & 1:
                dx, dy = struct.unpack_from(">hh", self.d, p); p += 4
            else:
                dx, dy = struct.unpack_from(">bb", self.d, p); p += 2
            if flags & 8:
                p += 2
            elif flags & 0x40:
                p += 4
            elif flags & 0x80:
                p += 8
            for c in self.contours(gi):
                out.append([(x + dx, y + dy, on) for x, y, on in c])
            if not flags & 0x20:
                return out


def path(contours, x0, y0, scale):
    """SVG path for contours placed with the baseline at y0 (SVG y down)."""
    def pt(x, y):
        return (x0 + x * scale, y0 - y * scale)
    d = []
    for c in contours:
        n = len(c)
        if n == 0:
            continue
        # start on an on-curve point (or the midpoint of two off-curve ones)
        k = next((i for i, q in enumerate(c) if q[2]), None)
        if k is None:
            a, b = c[0], c[1]
            start = ((a[0] + b[0]) / 2, (a[1] + b[1]) / 2)
            c = c[1:] + c[:1]
        else:
            start = c[k][:2]
            c = c[k + 1:] + c[:k + 1]
        sx, sy = pt(*start)
        d.append(f"M{sx:.1f} {sy:.1f}")
        ctrl = None
        for x, y, on in c:
            if on:
                X, Y = pt(x, y)
                if ctrl:
                    d.append(f"Q{ctrl[0]:.1f} {ctrl[1]:.1f} {X:.1f} {Y:.1f}")
                    ctrl = None
                else:
                    d.append(f"L{X:.1f} {Y:.1f}")
            else:
                if ctrl:
                    mx, my = (ctrl[0] + pt(x, y)[0]) / 2, (ctrl[1] + pt(x, y)[1]) / 2
                    d.append(f"Q{ctrl[0]:.1f} {ctrl[1]:.1f} {mx:.1f} {my:.1f}")
                ctrl = pt(x, y)
        if ctrl:
            d.append(f"Q{ctrl[0]:.1f} {ctrl[1]:.1f} {sx:.1f} {sy:.1f}")
        d.append("Z")
    return "".join(d)


def text(font, s, x, y, cap_height, tracking=0.0):
    """Path for string s with its cap height `cap_height` px; returns (path, end x)."""
    scale = cap_height / font.cap
    out = []
    for ch in s:
        g = font.cmap.get(ord(ch), 0)
        out.append(path(font.contours(g), x, y, scale))
        x += font.advance(g) * scale + tracking * cap_height
    return "".join(out), x - tracking * cap_height
