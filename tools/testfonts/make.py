# SPDX-License-Identifier: GPL-3.0-only
"""Small fonts for tests: boxes in the places of letters, so that what is drawn can be counted.

The fonts of a system differ, so nothing exact can be said about its emoji or variable fonts.
These have one of each kind of what fonts can do. Usage, with fontTools 4.60 installed:
python3 tools/testfonts/make.py crates/mish-text/tests/fonts
"""
import io, os, struct, sys, zlib

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import newTable
from fontTools.ttLib.tables import otTables as ot
from fontTools.ttLib.tables.BitmapGlyphMetrics import SmallGlyphMetrics
from fontTools.ttLib.tables.C_B_D_T_ import cbdt_bitmap_format_17
from fontTools.ttLib.tables.E_B_L_C_ import (
    BitmapSizeTable, SbitLineMetrics, Strike as BitmapStrike, eblc_index_sub_table_1,
)
from fontTools.ttLib.tables.sbixGlyph import Glyph as SbixGlyph
from fontTools.ttLib.tables.sbixStrike import Strike as SbixStrike
from fontTools.ttLib.tables.TupleVariation import TupleVariation

OUT = sys.argv[1]
# Always the same bytes.
os.environ["SOURCE_DATE_EPOCH"] = "0"


def shape(*points):
    pen = TTGlyphPen(None)
    if points:
        pen.moveTo(points[0])
        for p in points[1:]:
            pen.lineTo(p)
        pen.closePath()
    return pen.glyph()


def box(x0, y0, x1, y1):
    return shape((x0, y0), (x0, y1), (x1, y1), (x1, y0))


def start(family, glyphs, cmap):
    """`glyphs` are outlines with their widths by name."""
    fb = FontBuilder(1000, isTTF=True)
    fb.setupGlyphOrder(list(glyphs))
    fb.setupCharacterMap(cmap)
    fb.setupGlyf({n: g for n, (g, _) in glyphs.items()})
    table = fb.font["glyf"]
    fb.setupHorizontalMetrics({n: (w, getattr(table[n], "xMin", 0)) for n, (_, w) in glyphs.items()})
    fb.setupHorizontalHeader(ascent=800, descent=-200)
    fb.setupNameTable({"familyName": family, "styleName": "Regular"})
    fb.setupOS2(sTypoAscender=800, sTypoDescender=-200, usWinAscent=800, usWinDescent=200)
    fb.setupPost()
    fb.font["head"].created = fb.font["head"].modified = 0
    return fb


def save(fb, name):
    fb.font.recalcTimestamp = False
    fb.save(os.path.join(OUT, name))


BASE = {".notdef": (box(50, 0, 450, 700), 500), "space": (shape(), 300)}


def axes():
    fb = start(
        "Mish Test Axes",
        BASE | {
            "A": (box(100, 0, 700, 700), 800),
            "A.alt": (shape((100, 0), (400, 700), (700, 0)), 800),
            "B": (box(100, 0, 600, 700), 700),
            "a": (box(100, 0, 500, 500), 600),
            "a.sc": (box(100, 0, 600, 600), 700),
            "b": (box(100, 0, 400, 500), 500),
        },
        {0x20: "space", 0x41: "A", 0x42: "B", 0x61: "a", 0x62: "b"},
    )
    fb.addOpenTypeFeatures(
        """
        feature smcp { sub a by a.sc; } smcp;
        feature ss01 { featureNames { name "Pointed"; }; sub A by A.alt; } ss01;
        """
    )
    fb.setupFvar(
        [("wght", 100, 400, 900, "Weight"), ("HOLE", 0, 0, 100, "Headroom")], []
    )
    # A box has its corners, then where it starts, its width, and two for writing downwards.
    wide = [(0, 0), (0, 0), (200, 0), (200, 0), (0, 0), (200, 0), (0, 0), (0, 0)]
    thin = [(0, 0), (0, 0), (-300, 0), (-300, 0), (0, 0), (-300, 0), (0, 0), (0, 0)]
    low = [(0, 0), (0, -300), (0, -300), (0, 0), (0, 0), (0, 0), (0, 0), (0, 0)]
    fb.setupGvar({
        "A": [
            TupleVariation({"wght": (0.0, 1.0, 1.0)}, wide),
            TupleVariation({"wght": (-1.0, -1.0, 0.0)}, thin),
            TupleVariation({"HOLE": (0.0, 1.0, 1.0)}, low),
        ]
    })
    save(fb, "axes.ttf")


def solid(i, alpha=1.0):
    return {"Format": ot.PaintFormat.PaintSolid, "PaletteIndex": i, "Alpha": alpha}


def on(glyph, paint):
    return {"Format": ot.PaintFormat.PaintGlyph, "Paint": paint, "Glyph": glyph}


def line(*stops):
    return {"ColorStop": [{"StopOffset": o, "PaletteIndex": i} for o, i in stops], "Extend": "pad"}


def colors():
    names = ["layers", "linear", "radial", "sweep", "ring", "moved"]
    all_of = {n: (box(0, 0, 1000, 1000), 1000) for n in names}
    fb = start(
        "Mish Test Colors",
        BASE | all_of | {
            "full": (box(0, 0, 1000, 1000), 1000),
            "left": (box(0, 0, 500, 1000), 1000),
            "right": (box(500, 0, 1000, 1000), 1000),
            "middle": (box(250, 250, 750, 750), 1000),
        },
        {0x20: "space"} | {0x1F600 + i: n for i, n in enumerate(names)},
    )
    red, green, blue, white, black, text = 0, 1, 2, 3, 4, 0xFFFF
    F = ot.PaintFormat
    fb.setupCOLR({
        "layers": [("left", red), ("right", text)],
        "linear": on("full", {
            "Format": F.PaintLinearGradient, "ColorLine": line((0, red), (1, blue)),
            "x0": 0, "y0": 0, "x1": 1000, "y1": 0, "x2": 0, "y2": 1000,
        }),
        "radial": on("full", {
            "Format": F.PaintRadialGradient, "ColorLine": line((0, white), (1, black)),
            "x0": 500, "y0": 500, "r0": 0, "x1": 500, "y1": 500, "r1": 500,
        }),
        # From the right against the clock: green is at the top.
        "sweep": on("full", {
            "Format": F.PaintSweepGradient,
            "ColorLine": line((0, red), (0.25, green), (0.5, blue), (1, red)),
            "centerX": 500, "centerY": 500, "startAngle": 0, "endAngle": 360,
        }),
        "ring": {
            "Format": F.PaintComposite, "CompositeMode": "dest_out",
            "SourcePaint": on("middle", solid(black)), "BackdropPaint": on("full", solid(green)),
        },
        "moved": {
            "Format": F.PaintTranslate, "dx": 250, "dy": 250,
            "Paint": on("middle", solid(blue, 0.5)),
        },
    })
    rgb = [(1, 0, 0, 1), (0, 1, 0, 1), (0, 0, 1, 1), (1, 1, 1, 1), (0, 0, 0, 1)]
    fb.setupCPAL([rgb])
    save(fb, "colors.ttf")


def png(side):
    """Red and green above blue and a half clear white, one quarter each."""
    red, green, blue, white = (255, 0, 0, 255), (0, 255, 0, 255), (0, 0, 255, 255), (255, 255, 255, 128)
    rows = b""
    for y in range(side):
        pair = (red, green) if y < side // 2 else (blue, white)
        rows += b"\0" + b"".join(bytes(pair[x >= side // 2]) for x in range(side))

    def chunk(tag, data):
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data))

    head = struct.pack(">IIBBBBB", side, side, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b"")


def strikes():
    whole = (box(0, 0, 1000, 1000), 1000)
    fb = start(
        "Mish Test Strikes",
        BASE | {"quarters": whole, "turned": whole},
        {0x20: "space", 0x1F600: "quarters", 0x1F601: "turned"},
    )
    sbix = newTable("sbix")
    sbix.version, sbix.flags, sbix.strikes = 1, 1, {}
    for ppem in (20, 80):
        s = SbixStrike(ppem=ppem, resolution=72)
        for n in fb.font.getGlyphOrder():
            s.glyphs[n] = SbixGlyph(glyphName=n)
        s.glyphs["quarters"] = SbixGlyph(glyphName="quarters", graphicType="png ", imageData=png(ppem))
        # It only names the one that it is made from.
        s.glyphs["turned"] = SbixGlyph(glyphName="turned", graphicType="flip", referenceGlyphName="quarters")
        sbix.strikes[ppem] = s
    fb.font["sbix"] = sbix
    save(fb, "strikes.ttf")


def bitmaps():
    fb = start(
        "Mish Test Bitmaps",
        BASE | {"quarters": (shape(), 1000)},
        {0x20: "space", 0x1F600: "quarters"},
    )
    side = 40
    m = SmallGlyphMetrics()
    m.height = m.width = m.Advance = side
    # It stands on the line.
    m.BearingX, m.BearingY = 0, side
    g = cbdt_bitmap_format_17(b"", fb.font)
    g.metrics, g.imageData = m, png(side)
    cbdt = newTable("CBDT")
    cbdt.version, cbdt.strikeData = 3.0, [{"quarters": g}]
    size = BitmapSizeTable()
    size.colorRef, size.flags, size.bitDepth, size.ppemX, size.ppemY = 0, 1, 32, side, side
    for way in ("hori", "vert"):
        s = SbitLineMetrics()
        s.ascender, s.descender, s.widthMax = side, 0, side
        s.caretSlopeNumerator = s.caretSlopeDenominator = s.caretOffset = 0
        s.minOriginSB = s.minAdvanceSB = s.maxBeforeBL = s.minAfterBL = s.pad1 = s.pad2 = 0
        setattr(size, way, s)
    index = eblc_index_sub_table_1(b"", fb.font)
    index.indexFormat, index.imageFormat, index.names = 1, 17, ["quarters"]
    strike = BitmapStrike()
    strike.bitmapSizeTable, strike.indexSubTables = size, [index]
    cblc = newTable("CBLC")
    cblc.version, cblc.strikes = 3.0, [strike]
    fb.font["CBDT"], fb.font["CBLC"] = cbdt, cblc
    save(fb, "bitmaps.ttf")


axes()
colors()
strikes()
bitmaps()
