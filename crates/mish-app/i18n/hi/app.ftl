# SPDX-License-Identifier: GPL-3.0-only
# The window itself: menus, buttons, the status bar, file dialogs, units.

app-name = MISH Effects

untitled = शीर्षकहीन

menu-file = फ़ाइल
menu-edit = संपादन
menu-tools = टूल
menu-comp = कंपोज़िशन
menu-layer = लेयर
menu-switches = स्विच
menu-layer-time = समय
menu-anim = ऐनिमेशन
menu-view = दृश्य
menu-time = समय
menu-window = विंडो
menu-workspace = कार्यस्थान
menu-help = सहायता
menu-select-keys = कीफ़्रेम चुनें

a11y-stopwatch = { $name } को ऐनिमेट करें
a11y-expression = { $name } का एक्सप्रेशन
a11y-expression-value = { $name }, एक्सप्रेशन से: { $value }
a11y-rename = { $name } का नया नाम
a11y-layer-control = { $what }: { $name }
a11y-marker = फ़्रेम { $frame } पर मार्कर
a11y-expand = { $name } के गुण दिखाएँ
a11y-keyframe = { $name } का कीफ़्रेम, फ़्रेम { $frame }
a11y-key-before = { $name } का पिछला कीफ़्रेम
a11y-key-here = { $name } का कीफ़्रेम यहाँ
a11y-key-after = { $name } का अगला कीफ़्रेम
a11y-handle-in = { $name } का आने वाला हैंडल, फ़्रेम { $frame }
a11y-handle-out = { $name } का जाने वाला हैंडल, फ़्रेम { $frame }
a11y-resize = { $name } का आकार बदलें ({ $where })
a11y-resize-box = { $name } का टेक्स्ट बॉक्स ({ $where })
a11y-write-text = व्यूअर में टेक्स्ट
a11y-rotate = { $name } घुमाएँ ({ $where })
a11y-path-key = { $name } का पथ कीफ़्रेम, फ़्रेम { $frame }
a11y-tangent-in = { $name } की आने वाली स्पर्शरेखा, फ़्रेम { $frame }
a11y-tangent-out = { $name } की जाने वाली स्पर्शरेखा, फ़्रेम { $frame }
a11y-vertex = { $name } का शीर्ष { $n }
a11y-vertex-in = { $name } के शीर्ष { $n } की आने वाली स्पर्शरेखा
a11y-vertex-soft = { $name } के शीर्ष { $n } की कोमलता
a11y-vertex-out = { $name } के शीर्ष { $n } की जाने वाली स्पर्शरेखा

tip-unsaved = बिना सहेजे बदलाव

status-recovered = जर्नल से बिना सहेजे बदलाव वापस मिले: { $n }{ $skipped ->
        [0] {""}
       *[other] {" "}({ $skipped } लागू नहीं हो सके)
    }
status-undone = पूर्ववत किया: { $what }
status-redone = फिर से किया: { $what }
status-saved = { $path } सहेजा गया
status-save-failed = सहेजा नहीं जा सका: { $why }
status-saving = { $path } सहेजा जा रहा है…
status-save-in-use = नहीं सहेजा गया: { $path } दूसरी विंडो में खुला है
status-journal-failed = क्रैश जर्नल उपलब्ध नहीं: { $why }
status-software-gpu = सॉफ़्टवेयर रेंडरिंग, कोई GPU नहीं मिला · { $adapter }
status-no-gpu = कोई GPU रेंडरर नहीं
status-no-sound = बिना आवाज़ चल रहा है: { $why }
status-no-media = फ़ुटेज नहीं दिखाया जा सकता: मीडिया सहायक नहीं मिला
status-version = v{ $version }  alpha
status-opening = { $path } खुल रहा है…
status-new-shape-layer = नई आकृति लेयर: चित्र के पास के टूल से इस पर बनाएँ, या टाइमलाइन में आकृतियाँ जोड़ें
status-open-failed = { $path } नहीं खुल सका: { $why }
status-nothing-to-paste = ये कीफ़्रेम यहाँ नहीं बैठते: वही गुण वाली, बिना लॉक की लेयर चुनें
status-all-locked = कुछ नहीं बदला: चुनी हुई लेयर लॉक हैं
status-nothing-to-split = मौजूदा फ़्रेम से गुज़रती लेयर चुनें, फिर उसे बाँटें
status-baking = कीफ़्रेम की गणना हो रही है…
status-lottie = ऐनिमेशन लिखा जा रहा है…
status-lottie-done = लिखा गया: { $name }, { $size } KB
status-lottie-failed = ऐनिमेशन नहीं लिखा जा सका: { $why }
status-bake-changed = इस बीच प्रोजेक्ट बदल गया, इसलिए कीफ़्रेम नहीं बने: फिर कोशिश करें
status-bake-failed = कीफ़्रेम नहीं बने: { $why }
status-looking = आयात के लिए फ़ाइलें खोजी जा रही हैं…
status-nothing-to-import = आयात करने को कुछ नहीं है: कोई वीडियो, चित्र या ऑडियो फ़ाइल नहीं
status-items-deleted = { $n } आइटम मिटाए गए। पूर्ववत करने पर वे लौट आएँगे
status-deleted = मिटाया गया: { $names }। पूर्ववत करने पर सब लौट आएगा
status-importing = { $n } फ़ाइलें पढ़ी जा रही हैं…
status-imported = { $n } फ़ाइलें आयात हुईं
status-imported-sounds = कई ध्वनि ट्रैक हैं; कौन से सुनाई दें, यह “{ $where }” में चुना जाता है
status-imported-film = फ़ील्ड में फ़िल्म मिली और pulldown हटा दिया गया; इसे “{ $where }” में बदला जा सकता है
status-imported-layers = फ़ाइल में कई लेयर हैं; कौन सी दिखे, यह “{ $where }” में चुना जाता है
status-imported-multiplied = लगता है रंग पारदर्शिता से पूर्वगुणित हैं; इसे “{ $where }” में बदला जा सकता है
status-import-failed = { $n } फ़ाइलें आयात नहीं हो सकीं: { $why }

drop-hint = आयात करने या प्रोजेक्ट खोलने के लिए यहाँ छोड़ें

button-close = बंद करें
button-cancel = रद्द करें
button-ok = ठीक है
button-save = सहेजें
button-replace = बदलें

size-kb = { $n } KB

ago-now = अभी-अभी
ago-minutes = { $n } मिनट पहले
ago-hours = { $n } घंटे पहले
ago-days = { $n } दिन पहले

dialog-open-title = प्रोजेक्ट खोलें
dialog-save-title = प्रोजेक्ट सहेजें
dialog-import-title = फ़ाइलें आयात करें
dialog-import-folder-title = फ़ोल्डर आयात करें
dialog-export-title = कंपोज़िशन निर्यात करें
dialog-filter-project = MISH प्रोजेक्ट
dialog-filter-media = वीडियो, चित्र और ऑडियो फ़ाइलें
dialog-filter-picture = तस्वीरें
dialog-filter-all = सभी फ़ाइलें

unit-seconds = {" "}से.

size-hd = Full HD
size-uhd = 4K UHD
size-720 = HD 720
size-square = वर्ग
size-vertical = खड़ा 9:16
size-4-5 = पोर्ट्रेट 4:5
size-custom = अपना

size-mb = { $n } MB
size-gb = { $n } GB

dialog-replace-title = फ़ाइल चुनें
dialog-find-title = गायब फ़ाइलें कहाँ खोजें
dialog-table-title = LUT चुनें
dialog-filter-table = LUT फ़ाइलें
dialog-collect-title = प्रोजेक्ट का फ़ोल्डर कहाँ रखें

status-replaced = फ़ाइल बदली गई
status-finding = गायब फ़ाइलें खोजी जा रही हैं…
status-found = { $all } में से { $n } गायब फ़ाइलें मिलीं
status-collecting = फ़ाइलें कॉपी हो रही हैं: { $percent } %
status-collected = { $n } फ़ाइलें कॉपी हुईं, { $size }: { $path }
status-collect-missing = { $n } फ़ाइलें नहीं मिलीं
status-collect-stopped = कॉपी रोकी गई, नया फ़ोल्डर हटा दिया गया
status-proxy = प्रॉक्सी बन रही हैं: { $percent } %
status-proxy-more = इंतज़ार में: { $n }
status-proxy-made = { $name } अब अपनी प्रॉक्सी से दिख रहा है। रेंडर मूल फ़ाइल से होता है
status-proxy-lost = जो फ़्रेम पढ़े नहीं जा सके: { $n }
status-proxy-stopped = प्रॉक्सी बनाना रोका गया, अधूरी प्रॉक्सी हटा दी गई
status-proxy-failed = { $name } की प्रॉक्सी नहीं बन सकी: { $why }
status-collect-failed = प्रोजेक्ट इकट्ठा नहीं हुआ: { $why }

# Why something did not work: put after a colon, so without a capital and a full stop.
why-not-found = फ़ाइल या फ़ोल्डर नहीं मिला
why-denied = पहुँच की अनुमति नहीं है
why-disk-full = डिस्क पर जगह नहीं बची
why-read-only = डिस्क केवल पढ़ी जा सकती है
why-damaged = यह MISH प्रोजेक्ट नहीं है या फ़ाइल खराब है ({ $detail })
why-newer = इसे MISH Effects के नए संस्करण में सहेजा गया था
why-too-large = फ़ाइल बहुत बड़ी है
why-no-device = आवाज़ का कोई आउटपुट उपकरण नहीं है
why-device-rate = आवाज़ का उपकरण { $rate } Hz पर चलता है, जो समर्थित नहीं है
why-helper-missing = मीडिया पढ़ने वाला हिस्सा गायब है; प्रोग्राम फिर से इंस्टॉल करें
why-helper-other = मीडिया पढ़ने वाला हिस्सा दूसरे संस्करण का है; प्रोग्राम फिर से इंस्टॉल करें
why-helper-stopped = मीडिया पढ़ना अचानक रुक गया
why-file-crashes = इस फ़ाइल पर डिकोडर क्रैश होता है, इसे छोड़ दिया गया
why-too-slow = पढ़ने में { $secs } से. से ज़्यादा समय लगा
why-unsupported = फ़ॉर्मेट समर्थित नहीं है या फ़ाइल खराब है
why-drawing-large = ड्रॉइंग { $n } MB से बड़ी है
why-drawing-packed = यह संपीड़ित SVG है; पहले इसे अनपैक करें
why-drawing-damaged = यह SVG फ़ाइल नहीं है या खराब है ({ $why })
why-drawing-no-size = ड्रॉइंग का कोई आकार नहीं है
why-drawing-wide = ड्रॉइंग की एक भुजा { $n } पिक्सेल से बड़ी है
why-drawing-shapes = ड्रॉइंग में { $n } से ज़्यादा आकृतियाँ हैं
why-drawing-empty = इसमें ऐसा कुछ नहीं है जो आकृतियों में समा सके
why-drawing-pdf = यह PDF फ़ाइल नहीं है या खराब है ({ $why })
why-drawing-locked = फ़ाइल पासवर्ड से बंद है
why-drawing-postscript = फ़ाइल के अंदर PDF नहीं है; इसे PDF सामग्री के साथ फिर से सहेजें
why-drawing-slow = पेज पढ़ने में बहुत ज़्यादा समय लग रहा है
why-drawing-layers = फ़ाइल में { $n } से अधिक परतें हैं
why-drawing-psd = यह PSD फ़ाइल नहीं है, या यह खराब है ({ $why })
why-drawing-lottie = यह Lottie ऐनिमेशन नहीं है, या यह खराब है ({ $why })
why-picture-too-large = { $w } × { $h } ग्राफ़िक्स कार्ड की क्षमता से बड़ा है
why-too-deep = कंपोज़िशन बहुत गहराई तक एक-दूसरे के अंदर हैं
why-too-many-layers = फ़्रेम में बहुत ज़्यादा लेयर हैं
why-no-comp = यह कंपोज़िशन अब प्रोजेक्ट में नहीं है
why-kept = { $why }; तैयार फ़ाइल यहाँ है: { $file }
status-no-letters = यहाँ कोई अक्षर नहीं है
text-shapes-name = { $name } की रूपरेखा
text-masks-name = { $name } के मास्क
status-masks-plain = मास्क में एक ही रंग होता है: अक्षरों की रूपरेखा, दूसरे रंग या टेक्स्ट के मास्क छूट गए

hint-select = क्लिक: लेयर चुनें। खींचें: खिसकाएँ। दायाँ क्लिक: क्या कर सकते हैं
hint-pen = क्लिक: कोना। खींचें: चिकना बिंदु। पहले बिंदु पर क्लिक से पथ बंद होता है
hint-pick = क्लिक: वहाँ का रंग लें। Esc: जैसा था वैसा रहने दें
hint-pick-objects = क्लिक: वस्तु जोड़ें या हटाएँ। Esc: चुनना समाप्त करें
hint-figure = बनाने के लिए खींचें। तस्वीर वाली चुनी हुई लेयर पर मास्क बनता है
hint-text = क्लिक: टेक्स्ट की पंक्ति या मौजूदा टेक्स्ट में। खींचें: टेक्स्ट बॉक्स
hint-ruler = क्लिक करें या खींचें: दूसरे समय पर जाएँ। Shift: कीफ़्रेम और मार्कर से चिपकता है
hint-bar = खींचें: लेयर को समय में खिसकाएँ। सिरा खींचें: काटें, Alt के साथ: कीफ़्रेम समेत फैलाएँ। Shift: कीफ़्रेम और मार्कर से चिपकता है
hint-key = खींचें: खिसकाएँ। Shift: दूसरे कीफ़्रेम से चिपकता है। Alt: चुने हुए फैलाएँ। Ctrl या Cmd: कॉपी छोड़ें। दायाँ क्लिक: और
hint-ground = खींचें: आयत से कीफ़्रेम चुनें। Shift: चुने हुए में जोड़ें
hint-property = क्लिक: चुनें। डबल क्लिक: इसके कीफ़्रेम चुनें
hint-row = क्लिक: चुनें। खींचें: क्रम बदलें। डबल क्लिक: नाम। दायाँ क्लिक: और
hint-navigator = खींचें: दिखने वाला हिस्सा खिसकाएँ
hint-number = बगल में खींचें: संख्या बदलें। क्लिक: लिखें
hint-comp = क्लिक: खोलें। दायाँ क्लिक: और
hint-footage = डबल क्लिक: कंपोज़िशन में जोड़ें। दायाँ क्लिक: और
