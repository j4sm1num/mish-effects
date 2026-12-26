# SPDX-License-Identifier: GPL-3.0-only
# Effects: effect-<effect> is its name, effect-<effect>-<parameter> that of a parameter, and
# with -<item> after it that of a choice in a menu.

effects-category-blur = धुंधलापन और तीक्ष्णता
effects-category-channel = चैनल
effects-category-color = रंग
effects-category-control = एक्सप्रेशन कंट्रोल
effects-category-distort = विकृति
effects-category-generate = निर्माण
effects-category-noise = नॉइज़ और ग्रेन
effects-category-stylize = शैली
effects-category-transition = ट्रांज़िशन

effects-search = प्रभाव और प्रीसेट खोजें
effects-presets = मेरे प्रीसेट
effects-apply = चुनी गई लेयर पर लगाएँ
effects-add = प्रभाव जोड़ें
effects-on = प्रभाव चालू है
effects-reset = रीसेट करें
effects-pick-layer = प्रभाव लगाने के लिए चित्र वाली लेयर चुनें
effects-none = कोई प्रभाव नहीं
effects-none-hint = यहाँ खींचकर लाएँ या प्लस से जोड़ें
effects-no-picture = इस लेयर में बदलने के लिए कोई चित्र नहीं है, पर इसमें एक्सप्रेशन के कंट्रोल हो सकते हैं
effects-locked = लेयर लॉक है
effects-unknown = प्रोग्राम के इस संस्करण में यह प्रभाव नहीं है। प्रोजेक्ट में यह वैसा ही रहेगा
effects-preset-title = प्रीसेट सहेजें
effects-preset-replaces = इस नाम के प्रीसेट को बदल देगा
effects-preset-saved = प्रीसेट सहेजा गया: { $name }
effects-preset-failed = प्रीसेट बदला नहीं जा सका: { $why }
effects-delete-preset = प्रीसेट मिटाएँ
effects-delete-for-good = हमेशा के लिए मिटाएँ
effects-broken-presets = { $n ->
    [one] { $n } प्रीसेट फ़ाइल पढ़ी नहीं जा सकती
   *[other] { $n } प्रीसेट फ़ाइलें पढ़ी नहीं जा सकतीं
}

curve-add = बिंदु जोड़ें
curve-point = बिंदु { $n }
curve-input = इनपुट
curve-output = आउटपुट
curve-delete = बिंदु मिटाएँ
curve-straight = सीधा करें

table-choose = फ़ाइल चुनें…
table-missing = { $file } नहीं मिली, प्रभाव कुछ नहीं बदलता
table-unreadable = { $file } को LUT के रूप में पढ़ा नहीं जा सका, प्रभाव कुछ नहीं बदलता

effect-directional_blur = दिशात्मक धुंधलापन
effect-directional_blur-direction = दिशा
effect-directional_blur-length = लंबाई

effect-gaussian_blur = गॉसियन धुंधलापन
effect-gaussian_blur-radius = त्रिज्या
effect-gaussian_blur-directions = दिशाएँ
effect-gaussian_blur-directions-both = दोनों
effect-gaussian_blur-directions-across = क्षैतिज
effect-gaussian_blur-directions-down = लंबवत
effect-gaussian_blur-keep_shape = रूपरेखा रखें

effect-lens_blur = लेंस धुंधलापन
effect-lens_blur-radius = त्रिज्या
effect-lens_blur-shape = आइरिस का आकार
effect-lens_blur-shape-circle = वृत्त
effect-lens_blur-shape-three = 3 ब्लेड
effect-lens_blur-shape-four = 4 ब्लेड
effect-lens_blur-shape-five = 5 ब्लेड
effect-lens_blur-shape-six = 6 ब्लेड
effect-lens_blur-shape-seven = 7 ब्लेड
effect-lens_blur-shape-eight = 8 ब्लेड
effect-lens_blur-rotation = घुमाव
effect-lens_blur-roundness = गोलाई
effect-lens_blur-highlights = हाइलाइट तीव्रता
effect-lens_blur-threshold = हाइलाइट सीमा
effect-map_blur = मैप से धुंधलापन
effect-map_blur-radius = त्रिज्या
effect-map_blur-map = मैप लेयर
effect-map_blur-place = मैप की जगह
effect-map_blur-place-stretched = लेयर पर फैला हुआ
effect-map_blur-place-in_place = अपनी जगह पर
effect-map_blur-invert = गहरा हिस्सा धुंधला

effect-sharpen = तीक्ष्णता
effect-sharpen-amount = मात्रा
effect-sharpen-radius = त्रिज्या
effect-sharpen-threshold = सीमा

effect-spin_blur = घूमता धुंधलापन
effect-spin_blur-center = केंद्र
effect-spin_blur-angle = कोण

effect-zoom_blur = ज़ूम धुंधलापन
effect-zoom_blur-center = केंद्र
effect-zoom_blur-amount = मात्रा

effect-color_balance = रंग संतुलन
effect-color_balance-shadow_red = छाया: लाल
effect-color_balance-shadow_green = छाया: हरा
effect-color_balance-shadow_blue = छाया: नीला
effect-color_balance-middle_red = मध्यम: लाल
effect-color_balance-middle_green = मध्यम: हरा
effect-color_balance-middle_blue = मध्यम: नीला
effect-color_balance-light_red = हाइलाइट: लाल
effect-color_balance-light_green = हाइलाइट: हरा
effect-color_balance-light_blue = हाइलाइट: नीला
effect-color_balance-keep_light = ज्योति बनाए रखें

effect-curves = कर्व
effect-curves-all = सभी रंग
effect-curves-red = लाल
effect-curves-green = हरा
effect-curves-blue = नीला
effect-curves-alpha = अल्फ़ा

effect-exposure = एक्सपोज़र
effect-exposure-stops = स्टॉप
effect-exposure-offset = ऑफ़सेट
effect-exposure-gamma = गामा

effect-hue_saturation = रंगत/संतृप्ति
effect-hue_saturation-range = रंग
effect-hue_saturation-range-all = सभी
effect-hue_saturation-range-reds = लाल रंग
effect-hue_saturation-range-yellows = पीले रंग
effect-hue_saturation-range-greens = हरे रंग
effect-hue_saturation-range-cyans = सियान रंग
effect-hue_saturation-range-blues = नीले रंग
effect-hue_saturation-range-magentas = मैजेंटा रंग
effect-hue_saturation-hue = रंगत
effect-hue_saturation-saturation = संतृप्ति
effect-hue_saturation-lightness = हल्कापन
effect-hue_saturation-colorize = रंग चढ़ाएँ

effect-levels = लेवल
effect-levels-channel = चैनल
effect-levels-channel-all = सभी रंग
effect-levels-channel-red = लाल
effect-levels-channel-green = हरा
effect-levels-channel-blue = नीला
effect-levels-channel-alpha = अल्फ़ा
effect-levels-black = इनपुट काला
effect-levels-white = इनपुट सफ़ेद
effect-levels-gamma = गामा
effect-levels-out_black = आउटपुट काला
effect-levels-out_white = आउटपुट सफ़ेद
effect-levels-clip_black = काला काटें
effect-levels-clip_white = सफ़ेद काटें

effect-lut = LUT लगाएँ
effect-lut-file = फ़ाइल
effect-lut-amount = मात्रा

effect-photo_filter = फ़ोटो फ़िल्टर
effect-photo_filter-color = रंग
effect-photo_filter-density = घनत्व
effect-photo_filter-keep_light = ज्योति बनाए रखें

effect-tint = टिंट
effect-tint-black = काला बन जाए
effect-tint-white = सफ़ेद बन जाए
effect-tint-amount = मात्रा

effect-tritone = ट्राइटोन
effect-tritone-shadows = छाया
effect-tritone-middle = मध्यम टोन
effect-tritone-highlights = हाइलाइट
effect-tritone-amount = मात्रा

effect-fill = भराव
effect-fill-color = रंग
effect-fill-amount = मात्रा

effect-four_colors = 4 रंगों का ग्रेडिएंट
effect-four_colors-point_1 = बिंदु 1
effect-four_colors-color_1 = रंग 1
effect-four_colors-point_2 = बिंदु 2
effect-four_colors-color_2 = रंग 2
effect-four_colors-point_3 = बिंदु 3
effect-four_colors-color_3 = रंग 3
effect-four_colors-point_4 = बिंदु 4
effect-four_colors-color_4 = रंग 4
effect-four_colors-softness = कोमलता
effect-four_colors-scatter = बिखराव
effect-four_colors-amount = मात्रा

effect-gradient = ग्रेडिएंट
effect-gradient-start = शुरुआत
effect-gradient-start_color = शुरुआती रंग
effect-gradient-end = अंत
effect-gradient-end_color = अंतिम रंग
effect-gradient-shape = आकार
effect-gradient-shape-linear = रैखिक ग्रेडिएंट
effect-gradient-shape-radial = गोलाकार ग्रेडिएंट
effect-gradient-scatter = बिखराव
effect-gradient-amount = मात्रा

effect-drop_shadow = ड्रॉप शैडो
effect-drop_shadow-color = रंग
effect-drop_shadow-opacity = अपारदर्शिता
effect-drop_shadow-direction = दिशा
effect-drop_shadow-distance = दूरी
effect-drop_shadow-softness = कोमलता
effect-drop_shadow-only = केवल छाया

effect-glow = चमक
effect-glow-threshold = सीमा
effect-glow-radius = त्रिज्या
effect-glow-intensity = तीव्रता
effect-glow-colors = रंग
effect-glow-colors-own = लेयर के
effect-glow-colors-chosen = चुना हुआ
effect-glow-color = रंग
effect-glow-mode = मोड
effect-glow-mode-add = जोड़ें
effect-glow-mode-screen = स्क्रीन
effect-glow-only = केवल चमक

effect-mirror = दर्पण
effect-mirror-center = केंद्र
effect-mirror-angle = कोण

effect-offset = ऑफ़सेट
effect-offset-center = नया केंद्र
effect-offset-original = मूल से मिश्रण

effect-gradient_wipe = ग्रेडिएंट वाइप
effect-gradient_wipe-completion = पूर्णता
effect-gradient_wipe-softness = कोमलता
effect-gradient_wipe-invert = पहले उजले भाग
effect-gradient_wipe-map = मैप लेयर
effect-gradient_wipe-place = मैप की जगह
effect-gradient_wipe-place-stretched = लेयर पर फैला हुआ
effect-gradient_wipe-place-in_place = अपनी जगह पर

effect-linear_wipe = रैखिक वाइप
effect-linear_wipe-completion = पूर्णता
effect-linear_wipe-angle = दिशा
effect-linear_wipe-feather = फ़ेदर

effect-radial_wipe = गोलाकार वाइप
effect-radial_wipe-completion = पूर्णता
effect-radial_wipe-start = आरंभिक कोण
effect-radial_wipe-center = केंद्र
effect-radial_wipe-way = घूमने की दिशा
effect-radial_wipe-way-clockwise = घड़ी की दिशा में
effect-radial_wipe-way-counterclockwise = घड़ी की उलटी दिशा में
effect-radial_wipe-way-both = दोनों ओर
effect-radial_wipe-feather = फ़ेदर

effect-motion_tile = टाइल
effect-motion_tile-center = टाइल का केंद्र
effect-motion_tile-tile_width = टाइल की चौड़ाई
effect-motion_tile-tile_height = टाइल की ऊँचाई
effect-motion_tile-output_width = आउटपुट चौड़ाई
effect-motion_tile-output_height = आउटपुट ऊँचाई
effect-motion_tile-mirror = दर्पण किनारे
effect-motion_tile-phase = चरण
effect-motion_tile-rows = पंक्ति खिसकाएँ

effect-transform = रूपांतरण
effect-transform-anchor = ऐंकर बिंदु
effect-transform-position = स्थिति
effect-transform-uniform = समानुपातिक
effect-transform-scale = पैमाना
effect-transform-scale_width = चौड़ाई पैमाना
effect-transform-skew = तिरछापन
effect-transform-skew_axis = तिरछेपन की धुरी
effect-transform-rotation = घुमाव
effect-transform-opacity = अपारदर्शिता

effect-fractal_noise = फ़्रैक्टल नॉइज़
effect-fractal_noise-kind = प्रकार
effect-fractal_noise-kind-basic = सामान्य
effect-fractal_noise-kind-turbulent = अशांत
effect-fractal_noise-kind-ridged = कटक
effect-fractal_noise-invert = उलटें
effect-fractal_noise-contrast = कंट्रास्ट
effect-fractal_noise-brightness = चमक
effect-fractal_noise-size = आकार
effect-fractal_noise-stretch = खिंचाव
effect-fractal_noise-rotation = घुमाव
effect-fractal_noise-offset = ऑफ़सेट
effect-fractal_noise-complexity = जटिलता
effect-fractal_noise-influence = विवरण की ताकत
effect-fractal_noise-detail = विवरण का आकार
effect-fractal_noise-evolution = विकास
effect-fractal_noise-cycle = लूप, चक्कर
effect-fractal_noise-seed = यादृच्छिक बीज
effect-fractal_noise-amount = मात्रा

effects-no-layer = कोई नहीं
effects-this-layer = यही लेयर
effects-is-on = चालू
effects-off = बंद
effects-names-hint = हर पंक्ति में एक

effect-angle_control = कोण कंट्रोल
effect-angle_control-angle = कोण

effect-checkbox_control = चेकबॉक्स कंट्रोल
effect-checkbox_control-checkbox = चेकबॉक्स

effect-color_control = रंग कंट्रोल
effect-color_control-color = रंग

effect-dropdown_menu_control = मेनू कंट्रोल
effect-dropdown_menu_control-menu = मेनू
effect-dropdown_menu_control-items = आइटम

effect-layer_control = लेयर कंट्रोल
effect-layer_control-layer = लेयर

effect-point_control = बिंदु कंट्रोल
effect-point_control-point = बिंदु

effect-slider_control = स्लाइडर कंट्रोल
effect-slider_control-slider = स्लाइडर
