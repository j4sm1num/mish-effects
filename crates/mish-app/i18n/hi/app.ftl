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

a11y-stopwatch = { $name } को ऐनिमेट करें
a11y-expression = { $name } का एक्सप्रेशन
a11y-expression-value = { $name }, एक्सप्रेशन से: { $value }
a11y-rename = { $name } का नया नाम
a11y-layer-control = { $what }: { $name }
a11y-marker = फ़्रेम { $frame } पर मार्कर
a11y-expand = { $name } के गुण दिखाएँ
a11y-keyframe = { $name } का कीफ़्रेम, फ़्रेम { $frame }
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
status-version = v{ $version }  pre-alpha
status-opening = { $path } खुल रहा है…
status-new-shape-layer = नई आकृति लेयर: चित्र के पास के टूल से इस पर बनाएँ, या टाइमलाइन में आकृतियाँ जोड़ें
status-open-failed = { $path } नहीं खुल सका: { $why }
status-nothing-to-paste = ये कीफ़्रेम यहाँ नहीं बैठते: वही गुण वाली, बिना लॉक की लेयर चुनें
status-all-locked = कुछ नहीं बदला: चुनी हुई लेयर लॉक हैं
status-nothing-to-split = मौजूदा फ़्रेम से गुज़रती लेयर चुनें, फिर उसे बाँटें
status-baking = कीफ़्रेम की गणना हो रही है…
status-bake-changed = इस बीच प्रोजेक्ट बदल गया, इसलिए कीफ़्रेम नहीं बने: फिर कोशिश करें
status-bake-failed = कीफ़्रेम नहीं बने: { $why }
status-looking = आयात के लिए फ़ाइलें खोजी जा रही हैं…
status-nothing-to-import = आयात करने को कुछ नहीं है: कोई वीडियो, चित्र या ऑडियो फ़ाइल नहीं
status-items-deleted = { $n } आइटम मिटाए गए। पूर्ववत करने पर वे लौट आएँगे
status-importing = { $n } फ़ाइलें पढ़ी जा रही हैं…
status-imported = { $n } फ़ाइलें आयात हुईं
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
why-picture-too-large = { $w } × { $h } ग्राफ़िक्स कार्ड की क्षमता से बड़ा है
why-too-deep = कंपोज़िशन बहुत गहराई तक एक-दूसरे के अंदर हैं
why-too-many-layers = फ़्रेम में बहुत ज़्यादा लेयर हैं
status-no-letters = यहाँ ऐसे अक्षर नहीं हैं जिनसे आकृतियाँ बनें
text-shapes-name = { $name } की रूपरेखा
