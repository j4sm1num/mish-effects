# SPDX-License-Identifier: GPL-3.0-only
# The timeline, the graph editor and everything about layers.

fps = { $rate } fps

layers-count = { $n } लेयर

timeline-layer-name = लेयर का नाम
timeline-type = प्रकार
timeline-search = लेयर और गुण खोजें
timeline-split-how = मौजूदा फ़्रेम से गुज़रती लेयर चुनें
timeline-snap-on = चिपकना चालू (आज़ाद खींचने के लिए मुख्य कुंजी दबाए रखें)
timeline-snap-off = चिपकना बंद (चिपकाने के लिए मुख्य कुंजी दबाए रखें)
timeline-waveform = तरंग रूप
timeline-work-area = कार्य क्षेत्र: पूर्वावलोकन और रेंडर की सीमा तय करने के लिए खींचें
timeline-keyframes = { $n } कीफ़्रेम
timeline-hide-shy = संकोची लेयर को सूची से छिपाएँ
timeline-motion-blur = गति धुंधलापन, जिन लेयर में चालू है
timeline-show-switches = लेयर स्विच दिखाएँ
timeline-show-modes = ब्लेंडिंग मोड, मैट और पैरेंट दिखाएँ
timeline-show-times = दिखाएँ कि हर लेयर बनने में कितना समय लेती है
profile-ms = { $n } मि.से.
profile-cpu = तैयारी (डिकोडिंग, टेक्स्ट, पथ): { $time }
profile-gpu = चित्रण: { $time }
profile-total = सभी लेयर, कैश के बिना: { $time }
profile-error = मापा नहीं गया: { $why }
a11y-layer-time = { $name }: { $time }
timeline-stopwatch = ऐनिमेट करें: यहाँ कीफ़्रेम जोड़ें, या सभी हटाएँ
timeline-graph-on = ग्राफ़ संपादक दिखाएँ
timeline-graph-off = लेयर पट्टियाँ दिखाएँ

graph-value = मान
graph-speed = गति
graph-fit = फ़िट करें
graph-fit-tip = चुने हुए या सभी कीफ़्रेम दृश्य में फ़िट करें
graph-auto-height = स्वचालित ऊँचाई
graph-auto-height-tip = हर वक्र दिखता रहे (स्क्रॉल मान खिसकाता है, Alt के साथ ज़ूम करता है)
graph-empty = वक्र देखने के लिए कोई गुण या कीफ़्रेम वाली लेयर चुनें

null-default-name = खाली { $n }

adjustment-default-name = समायोजन लेयर { $n }

solid-default-name = ठोस { $n }
shape-default-name = आकृति लेयर { $n }
shape-numbered = { $name } { $n }
shape-group = समूह
shape-rectangle = आयत
shape-ellipse = दीर्घवृत्त
shape-polygon = बहुभुज
shape-star = तारा
shape-path = पथ
shape-fill = भराव
shape-stroke = रेखा
shape-visible = दृश्यमान
shape-corners = रूप
shape-paint = रंगाई
shape-paint-color = रंग
shape-paint-linear = रैखिक ग्रेडिएंट
shape-paint-radial = गोलाकार ग्रेडिएंट
shape-rule = अतिव्यापन
shape-rule-non-zero = भरे हुए
shape-rule-even-odd = एक छोड़कर एक भरा
shape-cap = सिरे
shape-cap-butt = सपाट
shape-cap-round = गोल
shape-cap-square = चौकोर
shape-join = कोने
shape-join-miter = नुकीले
shape-join-round = गोल
shape-join-bevel = कटे हुए
shape-width = चौड़ाई
shape-width-even = एकसमान
shape-width-taper = पतली होती
shape-width-wave = लहरदार
shape-width-both = पतली होती और लहरदार
shape-trim = पथ काटें
shape-trim-order = पथ
shape-trim-each = हर एक अलग
shape-trim-row = एक के बाद एक
shape-repeat = दोहराव
shape-copies = प्रतियाँ रहें
shape-copies-below = मूल के नीचे
shape-copies-above = मूल के ऊपर
shape-merge = पथ मिलाएँ
shape-merge-mode = परिणाम
shape-merge-add = जोड़
shape-merge-subtract = पहला, बाकी के बिना
shape-merge-intersect = जहाँ सब एक-दूसरे पर हैं
shape-merge-exclude = जहाँ एक-दूसरे पर नहीं हैं
shape-merge-merge = जैसे हैं वैसे एक साथ
shape-offset = पथ ऑफ़सेट
shape-round-corners = कोने गोल करें
shape-zig-zag = ज़िगज़ैग
shape-new-points = नए बिंदु
shape-new-corner = कोने
shape-new-smooth = चिकने
shape-pucker = सिकोड़ना और फुलाना
shape-twist = मरोड़
shape-wiggle-path = पथ हिलाएँ
shape-wiggle-transform = रूपांतरण हिलाएँ

mask-name = मास्क
mask-new = नया मास्क
mask-mode = मास्क मोड
mask-inverted = उलटा
mask-none = कोई नहीं
mask-add = जोड़ें
mask-subtract = घटाएँ
mask-intersect = प्रतिच्छेद
mask-lighten = हल्का करें
mask-darken = गहरा करें
mask-difference = अंतर

part-rename = नाम बदलें
part-up = ऊपर ले जाएँ
part-down = नीचे ले जाएँ
part-top = सबसे ऊपर ले जाएँ
part-bottom = सबसे नीचे ले जाएँ
part-add = जोड़ें
part-closed = बंद पथ
part-corner = कोना
part-smooth = चिकना
part-delete-vertices = शीर्ष मिटाएँ

layer-solid = ठोस
layer-footage = फ़ुटेज
layer-comp = कंपोज़िशन
layer-null = खाली
layer-shape = आकृति
layer-text = टेक्स्ट
layer-camera = कैमरा
layer-light = प्रकाश
layer-model = 3D मॉडल

switch-video = वीडियो
switch-sound = ध्वनि
switch-solo = सोलो: सिर्फ़ सोलो लेयर दिखती और सुनाई देती हैं
switch-shy = संकोची: ऊपर का बटन ऐसी लेयर को सूची से छिपाता है
switch-collapse = समेटें: अंदर की लेयर अपनी गुणवत्ता रखती हैं और बाहर की लेयर से मिलती हैं
switch-motion-blur = गति धुंधलापन
switch-adjustment = समायोजन लेयर: नीचे की चीज़ को ढकने के बजाय बदलती है
switch-guide = गाइड लेयर: यहाँ दिखती है, निर्यात में नहीं
switch-lock = लॉक

stretch-title = समय खींचें
stretch-factor = खिंचाव गुणक
stretch-length = अवधि { $n } से.
stretch-hold = जगह पर रहे
stretch-hold-start = लेयर की शुरुआत
stretch-hold-now = मौजूदा फ़्रेम
stretch-hold-end = लेयर का अंत
stretch-ok = खींचें

precompose-default-name = प्रीकंप { $n }
precompose-title = प्रीकंपोज़ करें
precompose-what = नई कंपोज़िशन में क्या जाएगा
precompose-layers = सभी सेटिंग के साथ लेयर
precompose-layers-hint = कीफ़्रेम, मोड और मैट साथ जाते हैं। नई कंपोज़िशन का आकार और अवधि इसी जैसी होती है।
precompose-source = सिर्फ़ स्रोत
precompose-source-hint = एक लेयर के लिए: उसके कीफ़्रेम और सेटिंग यहीं रहते हैं। नई कंपोज़िशन का आकार और अवधि स्रोत जैसी होती है।
precompose-open = नई कंपोज़िशन खोलें
precompose-ok = प्रीकंपोज़ करें

marker-comment = टिप्पणी
marker-length = लंबाई
marker-delete = मार्कर मिटाएँ

column-none = कोई नहीं
column-blend = ब्लेंडिंग मोड
column-matte = ट्रैक मैट
column-parent = पैरेंट
column-source = स्रोत बदलें

source-none = चुनने के लिए कोई फ़ुटेज या कंपोज़िशन नहीं

column-label = लेबल

blend-preserve = नीचे की पारदर्शिता बनाए रखें
blend-preserve-tip = लेयर वहीं दिखती है जहाँ नीचे की लेयर अपारदर्शी हैं

matte-alpha = अल्फ़ा
matte-luma = ल्यूमा
matte-inverted = उलटा
matte-alpha-inverted = अल्फ़ा, उलटा
matte-luma-inverted = ल्यूमा, उलटा

label-none = कोई लेबल नहीं
label-red = लाल
label-orange = नारंगी
label-yellow = पीला
label-green = हरा
label-teal = फ़िरोज़ी
label-blue = नीला
label-purple = बैंगनी
label-pink = गुलाबी
label-select = इस लेबल वाली लेयर चुनें

blend-normal = सामान्य
blend-dissolve = घुलना
blend-dancing-dissolve = नाचता घुलना
blend-darken = गहरा करें
blend-multiply = गुणा
blend-color-burn = कलर बर्न
blend-classic-color-burn = क्लासिक कलर बर्न
blend-linear-burn = लीनियर बर्न
blend-darker-color = ज़्यादा गहरा रंग
blend-add = जोड़ें
blend-lighten = हल्का करें
blend-screen = स्क्रीन
blend-color-dodge = कलर डॉज
blend-classic-color-dodge = क्लासिक कलर डॉज
blend-linear-dodge = लीनियर डॉज
blend-lighter-color = ज़्यादा हल्का रंग
blend-overlay = ओवरले
blend-soft-light = कोमल प्रकाश
blend-hard-light = कड़ा प्रकाश
blend-linear-light = रैखिक प्रकाश
blend-vivid-light = चटख प्रकाश
blend-pin-light = पिन प्रकाश
blend-hard-mix = कड़ा मिश्रण
blend-difference = अंतर
blend-classic-difference = क्लासिक अंतर
blend-exclusion = अपवर्जन
blend-subtract = घटाएँ
blend-divide = भाग
blend-hue = रंगत
blend-saturation = संतृप्ति
blend-color = रंग
blend-luminosity = ज्योति
blend-stencil-alpha = स्टेंसिल अल्फ़ा
blend-stencil-luma = स्टेंसिल ल्यूमा
blend-silhouette-alpha = सिल्हूट अल्फ़ा
blend-silhouette-luma = सिल्हूट ल्यूमा
blend-alpha-add = अल्फ़ा जोड़
blend-luminescent-premul = दीप्त पूर्वगुणन
