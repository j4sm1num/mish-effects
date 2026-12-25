# SPDX-License-Identifier: GPL-3.0-only
# Projects and compositions: settings, unsaved changes, earlier versions.

unsaved-title = { $name } के बदलाव सहेजें?
unsaved-body = न सहेजने पर आपके बदलाव खो जाएँगे।
unsaved-save = सहेजें
unsaved-discard = न सहेजें

copy-name = { $name } (प्रति)

in-use-title = { $name } दूसरी विंडो में खुला है
in-use-body = दो विंडो एक-दूसरे के काम को मिटा देंगी। आप आखिरी बार सहेजी गई स्थिति की प्रति खोल सकते हैं; प्रोजेक्ट खुद वैसा ही रहेगा।
in-use-copy = प्रति खोलें

unsaved-found-title = कभी न सहेजे गए प्रोजेक्ट
unsaved-found-body = इन प्रोजेक्ट को सहेजने से पहले प्रोग्राम बंद हो गया। उनमें किया गया सारा काम यहाँ है।
unsaved-found-open = खोलें
unsaved-found-delete = मिटाएँ
unsaved-found-sure = हमेशा के लिए मिटाएँ?
unsaved-found-later = बाद में

versions-title = पुराने संस्करण
versions-body = संस्करण प्रति के रूप में खुलता है और प्रोजेक्ट वैसा ही रहता है। प्रति जहाँ चाहें सहेजें।
versions-none = अभी कोई नहीं है। हर बार सहेजने पर और काम करते समय एक रखा जाता है।
versions-open = प्रति खोलें

comp-title-new = नई कंपोज़िशन
comp-title-edit = कंपोज़िशन सेटिंग
comp-name = नाम
comp-size = आकार
comp-width = चौड़ाई
comp-height = ऊँचाई
comp-rate = फ़्रेम दर
comp-duration = अवधि
comp-frames = { $n } फ़्रेम
comp-background = पृष्ठभूमि
comp-start = पहला फ़्रेम
comp-start-hint = घंटे:मिनट:सेकंड:फ़्रेम
comp-blur = गति धुंधलापन
comp-blur-on = जिन लेयर में यह चालू है, उन्हें धुंधला करें
comp-blur-angle = शटर कोण
comp-blur-phase = शटर चरण
comp-blur-samples = सैंपल

project-settings-title = प्रोजेक्ट सेटिंग
project-depth = रंग गहराई
project-depth-8 = 8 बिट
project-depth-16 = 16 बिट
project-depth-32 = 32 बिट
project-depth-8-note = तेज़, और ज़्यादातर काम के लिए काफ़ी।
project-depth-8-managed = रैखिक प्रकाश के लिए बहुत मोटा: गहरे ग्रेडिएंट में सीढ़ियाँ दिखेंगी। 16 बिट बेहतर है।
project-depth-16-note = चिकने ग्रेडिएंट और चमक। दोगुनी मेमोरी लेता है।
project-depth-32-note = सफ़ेद से ज़्यादा चमकीला भी बचाए रखता है। चार गुना मेमोरी लेता है।
project-colour = रंग प्रबंधन
project-colour-manage = रंग प्रबंधित करें (ACES 2.0)
project-colour-space = कार्य रंग-स्थान
project-colour-on-note = हर फ़ाइल अपने रंग-स्थान से इसमें और अंत में स्क्रीन के रंग-स्थान में बदली जाती है। इसे चालू या बंद करने पर लेयर के रंग भी बदले जाते हैं।
project-colour-off-note = रंग वैसे ही दिखते हैं जैसे फ़ाइलों में हैं।
project-mixing = मिश्रण
project-mixing-linear = रंगों को रैखिक प्रकाश में मिलाएँ
project-mixing-note = पारदर्शिता, चमक और धुंधलापन असली प्रकाश की तरह मिलते हैं। इसके बिना बनी कंपोज़िशन अलग दिखेंगी।
project-mixing-managed = रंग प्रबंधन के साथ हमेशा ऐसा ही होता है।
comp-default-name = कंपोज़िशन { $n }

project-open-comp = खोलें
project-add-to-comp = कंपोज़िशन में जोड़ें
project-comp-from-footage = फ़ुटेज से नई कंपोज़िशन
project-rename = नाम बदलें
project-add = प्रोजेक्ट में जोड़ें
project-search = खोजें
project-search-clear = खोज साफ़ करें
project-nothing-found = कुछ नहीं मिला
project-folder-name = नया फ़ोल्डर
project-sequences-title = क्रमांकित चित्र
project-sequences-body = { $n ->
        [1] ये चित्र एक वीडियो के फ़्रेम जैसे लगते हैं।
       *[other] ये चित्र { $n } वीडियो के फ़्रेम जैसे लगते हैं।
    }
project-sequences-more = और { $n }
project-sequences-join = { $n ->
       *[other] सीक्वेंस के रूप में आयात करें
    }
project-sequences-separate = अलग-अलग चित्रों के रूप में
project-delete-title = { $n } आइटम मिटाएँ?
project-delete-body = जो आप मिटा रहे हैं, उसे दिखाने वाली { $n } लेयर भी मिट जाएँगी। पूर्ववत करने पर सब लौट आएगा।
project-delete-all = सब मिटाएँ

project-missing = { $n } फ़ाइलें गायब हैं
project-missing-find = खोजें…
project-fonts-missing = { $n } फ़ॉन्ट गायब हैं
project-fonts-show = दिखाएँ
project-file-missing = गायब
project-proxy = प्रॉक्सी
project-proxy-off = मूल इस्तेमाल करें

footage-title = फ़ुटेज सेटिंग
footage-many = { $n } फ़ाइलें
footage-many-hint = यहाँ बदली गई चीज़ें ही सब पर लागू होंगी
footage-rate-file = फ़ाइल से ({ $rate })
footage-rate-set = तय करें
footage-loops = कितनी बार चलाएँ
footage-alpha = पारदर्शिता
footage-alpha-straight = सीधी
footage-alpha-premultiplied = पूर्वगुणित
footage-alpha-ignore = अनदेखा करें
footage-fields = इंटरलेस्ड वीडियो
footage-fields-off = नहीं
footage-fields-upper = ऊपरी फ़ील्ड पहले
footage-fields-lower = निचला फ़ील्ड पहले
footage-pixels = पिक्सेल का आकार
footage-pixels-square = वर्गाकार
footage-pixels-ntsc = NTSC
footage-pixels-ntsc-wide = NTSC चौड़ा
footage-pixels-pal = PAL
footage-pixels-pal-wide = PAL चौड़ा
footage-pixels-hdv = HDV 1080
footage-pixels-dvcpro = DVCPRO HD 1080
footage-pixels-anamorphic = एनामॉर्फ़िक
footage-colour = रंग-स्थान
footage-colour-project = प्रोजेक्ट जैसा
footage-proxy = प्रॉक्सी
footage-proxy-none = काम के लिए हल्की प्रति। कोई नहीं चुनी गई
footage-proxy-choose = चुनें…
footage-proxy-remove = हटाएँ
