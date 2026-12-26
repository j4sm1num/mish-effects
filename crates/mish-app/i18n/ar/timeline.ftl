# SPDX-License-Identifier: GPL-3.0-only
# The timeline, the graph editor and everything about layers.

fps = { $rate } إطار/ث

layers-count = { $n ->
        [zero] لا طبقات
        [one] طبقة واحدة
        [two] طبقتان
        [few] { $n } طبقات
        [many] { $n } طبقة
       *[other] { $n } طبقة
    }

timeline-layer-name = اسم الطبقة
timeline-type = النوع
timeline-search = البحث عن طبقات وخصائص
timeline-split-how = حدد طبقة تعبر الإطار الحالي
timeline-snap-on = الالتصاق مفعّل (اضغط المفتاح الأساسي للسحب بحرية)
timeline-snap-off = الالتصاق معطّل (اضغط المفتاح الأساسي للالتصاق)
timeline-waveform = شكل الموجة
timeline-work-area = منطقة العمل: اسحب لتحديد نطاق المعاينة والعرض
timeline-keyframes = الإطارات الرئيسية: { $n }
timeline-hide-shy = إخفاء الطبقات الخجولة من القائمة
timeline-motion-blur = ضبابية الحركة للطبقات المفعّلة لها
timeline-show-switches = إظهار مفاتيح الطبقات
timeline-show-modes = إظهار أوضاع المزج والأقنعة والأصول
timeline-show-times = إظهار الوقت الذي يستغرقه رسم كل طبقة
profile-ms = { $n } م.ث
profile-cpu = التحضير (فك الترميز، النص، المسارات): { $time }
profile-gpu = الرسم: { $time }
profile-total = كل الطبقات، بلا ذاكرة مؤقتة: { $time }
profile-error = لم يُقَس: { $why }
a11y-layer-time = { $name }: { $time }
timeline-stopwatch = تحريك: أضف إطارًا رئيسيًا هنا، أو أزل كل الإطارات الرئيسية
timeline-graph-on = إظهار محرر المنحنيات
timeline-graph-off = إظهار أشرطة الطبقات

graph-value = القيمة
graph-speed = السرعة
graph-fit = ملاءمة
graph-fit-tip = ملاءمة الإطارات الرئيسية المحددة، أو كلها، في العرض
graph-auto-height = ارتفاع تلقائي
graph-auto-height-tip = إبقاء كل المنحنيات ظاهرة (التمرير يحرّك القيم، ومع Alt يكبّرها)
graph-empty = حدد خاصية أو طبقة لها إطارات رئيسية لرؤية منحنياتها

null-default-name = فارغ { $n }

adjustment-default-name = طبقة ضبط { $n }

solid-default-name = لون { $n }
shape-default-name = طبقة شكل { $n }
shape-numbered = { $name } { $n }
shape-group = مجموعة
shape-rectangle = مستطيل
shape-ellipse = قطع ناقص
shape-polygon = مضلع
shape-star = نجمة
shape-path = مسار
shape-fill = تعبئة
shape-stroke = حد
shape-visible = ظاهر
shape-corners = الهيئة
shape-paint = الطلاء
shape-paint-color = لون
shape-paint-linear = تدرج خطي
shape-paint-radial = تدرج شعاعي
shape-rule = التداخلات
shape-rule-non-zero = معبأة
shape-rule-even-odd = معبأة بالتناوب
shape-cap = الأطراف
shape-cap-butt = مستوية
shape-cap-round = دائرية
shape-cap-square = مربعة
shape-join = الزوايا
shape-join-miter = حادة
shape-join-round = دائرية
shape-join-bevel = مشطوفة
shape-width = السمك
shape-width-even = منتظم
shape-width-taper = متناقص
shape-width-wave = متموج
shape-width-both = متناقص ومتموج
shape-trim = اقتطاع المسارات
shape-trim-order = المسارات
shape-trim-each = كل على حدة
shape-trim-row = واحد تلو الآخر
shape-repeat = مكرر
shape-copies = موضع النسخ
shape-copies-below = تحت الأصل
shape-copies-above = فوق الأصل
shape-merge = دمج المسارات
shape-merge-mode = النتيجة
shape-merge-add = اتحاد
shape-merge-subtract = الأول بدون البقية
shape-merge-intersect = حيث تتداخل كلها
shape-merge-exclude = حيث لا تتداخل
shape-merge-merge = معًا كما هي
shape-offset = إزاحة المسارات
shape-round-corners = تدوير الزوايا
shape-zig-zag = متعرج
shape-new-points = النقاط الجديدة
shape-new-corner = زوايا
shape-new-smooth = ناعمة
shape-pucker = انكماش وانتفاخ
shape-twist = التواء
shape-wiggle-path = اهتزاز المسارات
shape-wiggle-transform = اهتزاز التحويل

mask-name = قناع
mask-new = قناع جديد
mask-mode = وضع القناع
mask-inverted = معكوس
mask-none = بلا
mask-add = إضافة
mask-subtract = طرح
mask-intersect = تقاطع
mask-lighten = تفتيح
mask-darken = تغميق
mask-difference = فرق

part-rename = إعادة تسمية
part-up = نقل لأعلى
part-down = نقل لأسفل
part-top = نقل إلى القمة
part-bottom = نقل إلى القاع
part-add = إضافة
part-closed = مسار مغلق
part-corner = زاوية
part-smooth = ناعم
part-delete-vertices = حذف الرؤوس

layer-solid = لون
layer-footage = لقطات
layer-comp = تركيب
layer-null = فارغ
layer-shape = شكل
layer-text = نص
layer-camera = كاميرا
layer-light = ضوء
layer-model = نموذج ثلاثي الأبعاد

switch-video = فيديو
switch-sound = صوت
switch-solo = منفرد: لا يُرى ولا يُسمع إلا هذه الطبقات
switch-shy = خجولة: يخفي الزر أعلاه هذه الطبقات من القائمة
switch-collapse = طي: تحتفظ الطبقات الداخلية بجودتها وتمتزج بالخارجية
switch-motion-blur = ضبابية الحركة
switch-adjustment = طبقة ضبط: تغيّر ما تحتها بدلًا من تغطيته
switch-guide = طبقة دليل: تظهر هنا ولا تُصدَّر
switch-lock = قفل

stretch-title = تمديد الزمن
stretch-factor = معامل التمديد
stretch-length = المدة { $n } ث
stretch-hold = يبقى في مكانه
stretch-hold-start = بداية الطبقة
stretch-hold-now = الإطار الحالي
stretch-hold-end = نهاية الطبقة
stretch-ok = تمديد

precompose-default-name = تركيب مسبق { $n }
precompose-title = تركيب مسبق
precompose-what = ما ينتقل إلى التركيب الجديد
precompose-layers = الطبقات مع كل إعداداتها
precompose-layers-hint = تنتقل معها الإطارات الرئيسية والأوضاع والأقنعة. للتركيب الجديد حجم هذا التركيب ومدته.
precompose-source = المصدر فقط
precompose-source-hint = لطبقة واحدة: تبقى إطاراتها الرئيسية وإعداداتها هنا. للتركيب الجديد حجم المصدر ومدته.
precompose-open = فتح التركيب الجديد
precompose-ok = إنشاء

marker-comment = تعليق
marker-length = المدة
marker-delete = حذف العلامة

column-none = بلا
column-blend = وضع المزج
column-matte = قناع التتبع
column-parent = الأصل
column-source = استبدال المصدر

source-none = لا توجد لقطات أو تركيبات للاختيار منها

column-label = التصنيف

blend-preserve = الحفاظ على الشفافية السفلية
blend-preserve-tip = لا تظهر الطبقة إلا حيث تكون الطبقات تحتها معتمة

matte-alpha = ألفا
matte-luma = الإضاءة
matte-inverted = معكوس
matte-alpha-inverted = ألفا، معكوس
matte-luma-inverted = الإضاءة، معكوسة

label-none = بلا تصنيف
label-red = أحمر
label-orange = برتقالي
label-yellow = أصفر
label-green = أخضر
label-teal = فيروزي
label-blue = أزرق
label-purple = بنفسجي
label-pink = وردي
label-select = تحديد الطبقات ذات هذا التصنيف

blend-normal = عادي
blend-dissolve = إذابة
blend-dancing-dissolve = إذابة متراقصة
blend-darken = تغميق
blend-multiply = ضرب
blend-color-burn = حرق اللون
blend-classic-color-burn = حرق اللون التقليدي
blend-linear-burn = حرق خطي
blend-darker-color = اللون الأغمق
blend-add = إضافة
blend-lighten = تفتيح
blend-screen = شاشة
blend-color-dodge = تفتيح اللون
blend-classic-color-dodge = تفتيح اللون التقليدي
blend-linear-dodge = تفتيح خطي
blend-lighter-color = اللون الأفتح
blend-overlay = تراكب
blend-soft-light = ضوء ناعم
blend-hard-light = ضوء قاسٍ
blend-linear-light = ضوء خطي
blend-vivid-light = ضوء ساطع
blend-pin-light = ضوء نقطي
blend-hard-mix = مزج قاسٍ
blend-difference = فرق
blend-classic-difference = الفرق التقليدي
blend-exclusion = استبعاد
blend-subtract = طرح
blend-divide = قسمة
blend-hue = تدرج اللون
blend-saturation = التشبع
blend-color = اللون
blend-luminosity = السطوع
blend-stencil-alpha = استنسل ألفا
blend-stencil-luma = استنسل الإضاءة
blend-silhouette-alpha = ظل ألفا
blend-silhouette-luma = ظل الإضاءة
blend-alpha-add = إضافة ألفا
blend-luminescent-premul = ضرب مسبق متوهج
prop-animators = محرّكات النص
animator-add = إضافة محرّك نص
animator-name = محرّك النص
animator-on = مفعّل
animator-range = النطاق
animator-wiggle = اهتزاز
animator-around = الدوران حول
animator-per = على أساس
animator-letters = الحروف
animator-letters-only = الحروف دون المسافات
animator-words = الكلمات
animator-lines = الأسطر
animator-shape = الشكل
animator-square = مربع
animator-ramp-up = تصاعد
animator-ramp-down = تنازل
animator-triangle = مثلث
animator-round = دائري
animator-smooth = ناعم
animator-together = مع ما فوقه
animator-min = الأصغر
animator-max = الأكبر
animator-ends = الحدود بوحدة
animator-percent = نسبة مئوية
animator-counted = حروف وكلمات وأسطر
animator-order = الترتيب
animator-in-order = حسب القراءة
animator-by-lot = عشوائي
animator-directions = الاتجاهات
animator-apart = كل على حدة
animator-alike = متماثلة
animator-typewriter = آلة كاتبة
animator-fade-letters = ظهور حرفًا حرفًا
animator-fade-words = ظهور كلمة كلمة
animator-fade-random = ظهور عشوائي
animator-rise-letters = صعود حرفًا حرفًا
animator-rise-lines = صعود سطرًا سطرًا
animator-grow = نمو
animator-spin-in = دخول مع دوران
animator-gather = تجمّع
animator-wave = موجة
animator-shake = ارتعاش
prop-more-stroke = حد إضافي
prop-range-start = البداية
prop-range-end = النهاية
prop-range-offset = الإزاحة
prop-range-from = الأول
prop-range-to = الأخير
prop-range-shift = النقل
prop-range-amount = المقدار
prop-range-smoothness = النعومة
prop-range-ease-high = تخفيف عند الأعلى
prop-range-ease-low = تخفيف عند الأدنى
prop-wiggle-most = الأقصى
prop-wiggle-least = الأدنى
