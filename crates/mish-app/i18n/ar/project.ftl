# SPDX-License-Identifier: GPL-3.0-only
# Projects and compositions: settings, unsaved changes, earlier versions.

unsaved-title = حفظ التغييرات في { $name }؟
unsaved-body = ستفقد تغييراتك إذا لم تحفظها.
unsaved-save = حفظ
unsaved-discard = عدم الحفظ

copy-name = { $name } (نسخة)

in-use-title = { $name } مفتوح في نافذة أخرى
in-use-body = ستكتب كل نافذة فوق عمل الأخرى. يمكنك فتح نسخة من آخر حالة محفوظة؛ أما المشروع نفسه فيبقى كما هو.
in-use-copy = فتح نسخة

unsaved-found-title = مشاريع لم تُحفظ قط
unsaved-found-body = أُغلق البرنامج قبل حفظ هذه المشاريع. كل ما أُنجز فيها موجود هنا.
unsaved-found-open = فتح
unsaved-found-delete = حذف
unsaved-found-sure = حذف نهائي؟
unsaved-found-later = لاحقًا

versions-title = الإصدارات السابقة
versions-body = يُفتح الإصدار كنسخة ويبقى المشروع كما هو. احفظ النسخة حيث تشاء.
versions-none = لا يوجد أي إصدار بعد. يُحتفظ بإصدار مع كل حفظ وأثناء عملك.
versions-open = فتح نسخة

comp-title-new = تركيب جديد
comp-title-edit = إعدادات التركيب
comp-name = الاسم
comp-size = الحجم
comp-width = العرض
comp-height = الارتفاع
comp-rate = معدل الإطارات
comp-duration = المدة
comp-frames = الإطارات: { $n }
comp-background = الخلفية
comp-start = الإطار الأول
comp-start-hint = ساعات:دقائق:ثوانٍ:إطارات
comp-blur = ضبابية الحركة
comp-blur-on = تطبيق الضبابية على الطبقات المفعّلة لها
comp-blur-angle = زاوية الغالق
comp-blur-phase = طور الغالق
comp-blur-samples = العينات، على الأقل

project-settings-title = إعدادات المشروع
project-depth = عمق اللون
project-depth-8 = 8 بت
project-depth-16 = 16 بت
project-depth-32 = 32 بت
project-depth-8-note = سريع ويكفي معظم الأعمال.
project-depth-8-managed = خشن جدًا للضوء الخطي: ستظهر درجات في التدرجات الداكنة. 16 بت أفضل.
project-depth-16-note = تدرجات وتوهجات ناعمة. يستهلك ضعف الذاكرة.
project-depth-32-note = يحتفظ بما هو أسطع من الأبيض. يستهلك أربعة أضعاف الذاكرة.
project-colour = إدارة الألوان
project-colour-manage = إدارة الألوان (ACES 2.0)
project-colour-space = فضاء العمل اللوني
project-colour-on-note = يُحوَّل كل ملف من فضائه اللوني إلى هذا الفضاء، ثم إلى فضاء الشاشة في النهاية. وتُحوَّل ألوان الطبقات عند تشغيل هذا الخيار أو إيقافه.
project-colour-off-note = تُعرض الألوان كما هي في الملفات.
project-mixing = المزج
project-mixing-linear = مزج الألوان في الضوء الخطي
project-mixing-note = تمتزج الشفافية والتوهج والضبابية كما يمتزج الضوء. ستبدو التركيبات المصنوعة بدونه مختلفة.
project-mixing-managed = هكذا دائمًا مع إدارة الألوان.
comp-default-name = تركيب { $n }

project-open-comp = فتح
project-add-to-comp = إضافة إلى التركيب
project-comp-from-footage = تركيب جديد من اللقطات
project-rename = إعادة تسمية
project-add = إضافة إلى المشروع
project-search = بحث
project-search-clear = مسح البحث
project-nothing-found = لم يُعثر على شيء
project-folder-name = مجلد جديد
drawing-shape = شكل
drawing-clip = قص
drawing-picture = صورة
drawing-pattern = نقش
drawing-parts = أجزاء
drawing-not-footage = يصبح هذا الملف تركيبًا فيه طبقات ولا يمكنه أن يحل محل لقطة؛ استورده
drawing-missed-title = لم يُنقل كل شيء
drawing-missed-body = لا تتسع الطبقات هنا لكل ما في الملف. والباقي موجود في تركيبه.
drawing-missed-times = { $n ->
        [one] مرة واحدة
        [two] مرتان
        [few] { $n } مرات
        [many] { $n } مرة
       *[other] { $n } مرة
    }.
drawing-missed-at = أول مرة عند «{ $name }».
drawing-left-text = جاء النص حدودًا: طبقات النص كانت سترتبه على نحو آخر
drawing-left-font = خط غير موجود على هذا الحاسوب: جاء نصه حدودًا بخط آخر
drawing-left-picture = تُركت الصور غير الموجودة في الملف أو التي لا تمكن قراءتها
drawing-left-pattern = تُرك ما هو ملوَّن بنقش كثير الأجزاء
drawing-left-mask = تعذر الاحتفاظ بقناع، فظهر ما كان يخفيه
drawing-left-filter = تُركت المرشحات التي لا يستطيع أي تأثير هنا تكرارها
drawing-left-light = تمتزج بعض الألوان في الملف كالضوء وهنا بالطريقة المعتادة، فتختلف قليلًا
drawing-left-group-opacity = صارت المجموعة الشفافة عدة طبقات، كل واحدة منها شفافة بمفردها
drawing-left-group-blend = صارت المجموعة ذات وضع المزج عدة طبقات، كل واحدة منها تُمزج بمفردها
drawing-left-isolation = ما كان يُمزج داخل مجموعته فقط صار يُمزج أيضًا مع ما تحت المجموعة
drawing-left-focal-point = التدرج الشعاعي الذي كان ضوؤه خارج الوسط صار يبدأ من الوسط
drawing-left-spread = التدرج المتكرر صار يستمر بلونه الأخير
drawing-left-stretched-line = التدرج البيضاوي على الحد صار دائريًا
drawing-left-dashes = من الشرطات المتفاوتة الطول لا تتكرر إلا الشرطة الأولى والفجوة الأولى
drawing-left-clip = تعذّر الإبقاء على قص، فظهر ما كان يقطعه
drawing-left-pages = وصلت الصفحة الأولى فقط
drawing-left-shading = وصل تدرّج من نوع لا تعرفه الأشكال هنا على هيئة صورة
drawing-left-knockout = ما كان يقتطع داخل مجموعة ما تحته صار الآن فوقه
drawing-left-adjustment = تُركت الطبقات التي تغيّر ألوان ما تحتها
drawing-left-style = تُركت أنماط الطبقات، مثل الظلال والحدود
drawing-left-range = شيء كان يظهر فوق الأجزاء الداكنة أو الفاتحة فقط صار يظهر في كل مكان
drawing-left-through = مجموعة كانت طبقاتها تمتزج بما تحتها صارت تُمزج كاملة
drawing-left-inside = خُفّفت تعبئة طبقة بطريقة يُظهرها وضع المزج هنا بشكل مختلف
drawing-left-lettering = جاء النص صورةً: كانت طبقة النص سترتبه بشكل آخر
drawing-left-typeface = أحد الخطوط غير موجود على هذا الحاسوب: جاء نصه صورةً
drawing-left-painted = شكل أو تعبئة بأكثر من لون جاء صورةً
drawing-left-unpainted = تُركت تعبئة لا توجد بكسلاتها في الملف
drawing-left-unknown = تُرك ما لا يُقرأ هنا، مثل الكاميرا أو الصوت
drawing-left-expression = القيم التي تحسبها التعبيرات لها إطاراتها الرئيسية فقط
drawing-left-animator = جاء النص الذي يتحرك حرفًا حرفًا أو على مسار نصًا عاديًا
drawing-left-depth = الطبقات المُدارة في الفراغ مسطحة
drawing-left-skew = الطبقات المائلة مستقيمة
drawing-left-paint-blend = التعبئات والخطوط ذات وضع المزج الخاص موضوعة فوق غيرها فقط
drawing-left-other-font = خط غير موجود على هذا الحاسوب: كُتب نصه بخط آخر
lottie-lost-title = لا تتسع الحركة لكل شيء
lottie-lost-body = لا مكان في هذه الصيغة لبعض ما في التركيب. والباقي في الملف.
lottie-lost-expression = التعبيرات التي تعذر حسابها لها إطاراتها الرئيسية فقط
lottie-lost-space = تُركت الكاميرات والأضواء والنماذج، والطبقات في الفراغ مسطحة
lottie-lost-film = تُركت الأفلام وتسلسلات الصور
lottie-lost-picture = تُركت الصور التي لا تمكن قراءتها أو لا تستطيع المشغلات عرضها
lottie-lost-sound = تُرك الصوت
lottie-lost-effect = تُركت التأثيرات التي لا ترسمها المشغلات
lottie-lost-adjustment = تُركت طبقات الضبط
lottie-lost-blending = أصبحت أوضاع المزج غير الموجودة في الصيغة عادية
lottie-lost-feather = أصبحت الحواف الناعمة للأقنعة حادة
lottie-lost-mask-mode = تُجمع الأقنعة المدموجة بطريقة غير موجودة في الصيغة
lottie-lost-motion-blur = تُرك ضباب الحركة
lottie-lost-emoji = تُركت الحروف التي هي صور، مثل الرموز التعبيرية
lottie-lost-forms = شيء ما يغيّر شكله كثيرًا: ليس لكل إطار شكله الخاص
project-sequences-title = صور مرقّمة
project-sequences-body = { $n ->
        [one] تبدو هذه الصور إطارات فيديو واحد.
       *[other] تبدو هذه الصور إطارات عدة فيديوهات ({ $n }).
    }
project-sequences-more = و{ $n } أخرى
project-sequences-join = { $n ->
        [one] استيراد كتسلسل
       *[other] استيراد كتسلسلات
    }
project-sequences-separate = كصور منفصلة
project-delete-title = حذف العناصر: { $n }؟
project-delete-body = الطبقات التي تعرض ما تحذفه وستُحذف أيضًا: { $n }. التراجع يعيد كل شيء.
project-delete-all = حذف الكل

project-missing = الملفات المفقودة: { $n }
project-missing-find = بحث…
project-fonts-missing = الخطوط المفقودة: { $n }
project-fonts-show = إظهار
project-file-missing = مفقود
project-proxy = وكيل
project-proxy-off = استخدام الأصل

footage-title = إعدادات اللقطات
footage-many = الملفات: { $n }
footage-many-hint = لا يُطبَّق على الجميع إلا ما تغيّره هنا
footage-rate-file = من الملف ({ $rate })
footage-rate-set = تعيين
footage-loops = مرات التشغيل
footage-sounds = المسارات الصوتية
footage-sound-track = المسار { $n }
footage-sound-mono = أحادي
footage-sound-stereo = ستيريو
footage-sound-channels = القنوات: { $n }
footage-sound-unreadable = تتعذّر قراءته
footage-sounds-heard = المسارات المسموعة: { $n } من { $all }
footage-layer = طبقة الملف
footage-layer-usual = الصورة المعتادة
footage-alpha = الشفافية
footage-alpha-straight = مباشرة
footage-alpha-premultiplied = مضروبة مسبقًا
footage-alpha-ignore = تجاهل
footage-fields = فيديو متشابك
footage-fields-off = لا
footage-fields-upper = الحقل العلوي أولًا
footage-fields-lower = الحقل السفلي أولًا
footage-film = فيلم داخل الفيديو (pulldown)
footage-film-off = اتركه كما هو
footage-film-from = إزالة، يبدأ من الإطار { $n }
footage-pixels = شكل البكسل
footage-pixels-square = مربع
footage-pixels-ntsc = NTSC
footage-pixels-ntsc-wide = NTSC عريض
footage-pixels-pal = PAL
footage-pixels-pal-wide = PAL عريض
footage-pixels-hdv = HDV 1080
footage-pixels-dvcpro = DVCPRO HD 1080
footage-pixels-anamorphic = مشوّه
footage-colour = الفضاء اللوني
footage-colour-project = مثل المشروع
footage-proxy = الوكيل
footage-proxy-none = نسخة أخف للعمل بها. لم تُختر أي نسخة
footage-proxy-choose = اختيار…
footage-proxy-remove = إزالة
