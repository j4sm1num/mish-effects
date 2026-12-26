# SPDX-License-Identifier: GPL-3.0-only
"""Small fonts for the references of writing systems: one sentence of each.

What is left of a font are the letters of its sentence and the rules that put them together, at
one weight. The fonts are free (SIL OFL 1.1, the authors are in OFL.txt beside them) and come from
https://github.com/google/fonts. Usage, with fontTools 4.60 and the whole fonts in <from>:
python3 tools/testfonts/scripts.py <from> crates/mish-render/tests/scripts
"""
import os, sys

from fontTools import subset
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

FROM, TO = sys.argv[1:3]
# The first sentence of the Universal Declaration of Human Rights.
TEXTS = {
    "arabic": "يولد جميع الناس أحرارًا متساوين في الكرامة والحقوق.",
    "hebrew": "כל בני האדם נולדו בני חורין ושווים בערכם ובזכויותיהם.",
    "devanagari": "सभी मनुष्यों को गौरव और अधिकारों के मामले में जन्मजात स्वतन्त्रता और समानता प्राप्त है।",
    "bengali": "সমস্ত মানুষ স্বাধীনভাবে সমান মর্যাদা এবং অধিকার নিয়ে জন্মগ্রহণ করে।",
    "tamil": "மனிதப் பிறிவியினர் சகலரும் சுதந்திரமாகவே பிறக்கின்றனர்.",
    "thai": "มนุษย์ทั้งหลายเกิดมามีอิสระและเสมอภาคกันในเกียรติศักดิ์และสิทธิ",
    "japanese": "すべての人間は、生まれながらにして自由であり、「尊厳と権利」とについて平等である。",
    "chinese": "人人生而自由，在尊严和权利上一律平等。",
    "korean": "모든 인간은 태어날 때부터 자유로우며 그 존엄과 권리에 있어 동등하다.",
}

os.makedirs(TO, exist_ok=True)
for name, text in TEXTS.items():
    font = TTFont(os.path.join(FROM, name + ".ttf"), recalcTimestamp=False)
    if "fvar" in font:
        at = {a.axisTag: 400 if a.axisTag == "wght" else 100 for a in font["fvar"].axes}
        font = instancer.instantiateVariableFont(font, at)
    missing = sorted(set(text) - {chr(c) for c in font.getBestCmap()})
    assert not missing, (name, missing)
    how = subset.Options()
    how.layout_features = ["*"]
    how.name_IDs = [0, 1, 2, 5, 13, 14]
    how.hinting = False
    how.notdef_outline = True
    how.drop_tables += ["DSIG", "STAT", "MVAR"]
    cut = subset.Subsetter(how)
    cut.populate(text=text + " ")
    cut.subset(font)
    font["head"].modified = font["head"].created
    path = os.path.join(TO, name + ".ttf")
    font.save(path)
    print(name, os.path.getsize(path), "vert" if "GSUB" in font and any(
        r.FeatureTag == "vert" for r in font["GSUB"].table.FeatureList.FeatureRecord) else "")
