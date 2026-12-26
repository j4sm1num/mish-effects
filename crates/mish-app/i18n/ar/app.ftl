# SPDX-License-Identifier: GPL-3.0-only
# The window itself: menus, buttons, the status bar, file dialogs, units.

app-name = MISH Effects

untitled = بلا عنوان

menu-file = ملف
menu-edit = تحرير
menu-tools = أدوات
menu-comp = تركيب
menu-layer = طبقة
menu-switches = مفاتيح
menu-layer-time = الزمن
menu-anim = تحريك
menu-view = عرض
menu-time = الزمن
menu-window = نافذة
menu-workspace = مساحة العمل
menu-help = مساعدة

a11y-stopwatch = تحريك { $name }
a11y-expression = تعبير { $name }
a11y-expression-value = { $name } من التعبير: { $value }
a11y-rename = الاسم الجديد: { $name }
a11y-layer-control = { $what }: { $name }
a11y-marker = علامة عند الإطار { $frame }
a11y-expand = إظهار خصائص { $name }
a11y-keyframe = إطار رئيسي لـ { $name } عند الإطار { $frame }
a11y-handle-in = مقبض الدخول لـ { $name } عند الإطار { $frame }
a11y-handle-out = مقبض الخروج لـ { $name } عند الإطار { $frame }
a11y-resize = تغيير حجم { $name } ({ $where })
a11y-resize-box = مربع نص { $name } ({ $where })
a11y-write-text = النص في العارض
a11y-rotate = تدوير { $name } ({ $where })
a11y-path-key = إطار رئيسي لمسار { $name } عند الإطار { $frame }
a11y-tangent-in = مماس الدخول لـ { $name } عند الإطار { $frame }
a11y-tangent-out = مماس الخروج لـ { $name } عند الإطار { $frame }
a11y-vertex = الرأس { $n } في { $name }
a11y-vertex-in = مماس الدخول للرأس { $n } في { $name }
a11y-vertex-soft = نعومة الرأس { $n } في { $name }
a11y-vertex-out = مماس الخروج للرأس { $n } في { $name }

tip-unsaved = تغييرات غير محفوظة

status-recovered = التغييرات غير المحفوظة المستعادة من السجل: { $n }{ $skipped ->
        [0] {""}
       *[other] {" "}(تعذّر تطبيق { $skipped })
    }
status-undone = تم التراجع: { $what }
status-redone = تمت الإعادة: { $what }
status-saved = تم حفظ { $path }
status-save-failed = تعذّر الحفظ: { $why }
status-saving = جارٍ حفظ { $path }…
status-save-in-use = لم يُحفظ: { $path } مفتوح في نافذة أخرى
status-journal-failed = سجل الأعطال غير متاح: { $why }
status-software-gpu = عرض برمجي، لم يُعثر على معالج رسومات · { $adapter }
status-no-gpu = لا يوجد عارض رسومات
status-no-sound = تشغيل بلا صوت: { $why }
status-no-media = تعذّر عرض اللقطات: مساعد الوسائط مفقود
status-version = v{ $version }  pre-alpha
status-opening = جارٍ فتح { $path }…
status-new-shape-layer = طبقة شكل جديدة: ارسم عليها بالأدوات المجاورة للصورة، أو أضف أشكالًا في الخط الزمني
status-open-failed = تعذّر فتح { $path }: { $why }
status-nothing-to-paste = هذه الإطارات الرئيسية غير مناسبة: حدد طبقة غير مقفلة لها الخاصية نفسها
status-all-locked = لم يتغير شيء: الطبقات المحددة مقفلة
status-nothing-to-split = حدد طبقة تعبر الإطار الحالي ثم قسّمها
status-baking = جارٍ حساب الإطارات الرئيسية…
status-bake-changed = تغيّر المشروع في هذه الأثناء فلم تُنشأ إطارات رئيسية: حاول مرة أخرى
status-bake-failed = لم تُنشأ إطارات رئيسية: { $why }
status-looking = جارٍ البحث عن ملفات للاستيراد…
status-nothing-to-import = لا يوجد ما يُستورد: لا ملفات فيديو أو صور أو صوت
status-items-deleted = العناصر المحذوفة: { $n }. التراجع يعيدها
status-importing = جارٍ قراءة الملفات: { $n }…
status-imported = الملفات المستوردة: { $n }
status-import-failed = الملفات التي تعذّر استيرادها: { $n }. { $why }

drop-hint = أفلت للاستيراد أو لفتح مشروع

button-close = إغلاق
button-cancel = إلغاء
button-ok = موافق
button-save = حفظ
button-replace = استبدال

size-kb = { $n } ك.ب

ago-now = الآن
ago-minutes = قبل { $n } دقيقة
ago-hours = قبل { $n } ساعة
ago-days = { $n ->
        [one] قبل يوم
        [two] قبل يومين
        [few] قبل { $n } أيام
        [many] قبل { $n } يومًا
       *[other] قبل { $n } يوم
    }

dialog-open-title = فتح مشروع
dialog-save-title = حفظ المشروع
dialog-import-title = استيراد ملفات
dialog-import-folder-title = استيراد مجلد
dialog-export-title = تصدير التركيب
dialog-filter-project = مشروع MISH
dialog-filter-media = ملفات فيديو وصور وصوت
dialog-filter-all = كل الملفات

unit-seconds = {" "}ث

size-hd = Full HD
size-uhd = 4K UHD
size-720 = HD 720
size-square = مربع
size-vertical = عمودي 9:16
size-4-5 = طولي 4:5
size-custom = مخصص

size-mb = { $n } م.ب
size-gb = { $n } ج.ب

dialog-replace-title = اختر ملفًا
dialog-find-title = مكان البحث عن الملفات المفقودة
dialog-table-title = اختر ملف LUT
dialog-filter-table = ملفات LUT
dialog-collect-title = مكان وضع مجلد المشروع

status-replaced = تم استبدال الملف
status-finding = جارٍ البحث عن الملفات المفقودة…
status-found = عُثر على { $n } من { $all } من الملفات المفقودة
status-collecting = جارٍ نسخ الملفات: { $percent } %
status-collected = الملفات المنسوخة: { $n }، { $size }: { $path }
status-collect-missing = الملفات غير الموجودة: { $n }
status-collect-stopped = توقف النسخ وأُزيل المجلد الجديد
status-collect-failed = لم يُجمع المشروع: { $why }

# Why something did not work: put after a colon, so without a capital and a full stop.
why-not-found = لم يُعثر على الملف أو المجلد
why-denied = الوصول مرفوض
why-disk-full = لا توجد مساحة على القرص
why-read-only = القرص للقراءة فقط
why-damaged = هذا ليس مشروع MISH أو أن الملف تالف ({ $detail })
why-newer = حُفظ بإصدار أحدث من MISH Effects
why-too-large = الملف كبير جدًا
why-no-device = لا يوجد جهاز لإخراج الصوت
why-device-rate = يعمل جهاز الصوت بتردد { $rate } هرتز، وهو غير مدعوم
why-helper-missing = جزء البرنامج الذي يقرأ الوسائط مفقود؛ أعد تثبيت البرنامج
why-helper-other = جزء البرنامج الذي يقرأ الوسائط من إصدار آخر؛ أعد تثبيت البرنامج
why-helper-stopped = توقفت قراءة الوسائط بشكل غير متوقع
why-file-crashes = يتعطل مفكك الترميز عند هذا الملف، وقد تم تخطيه
why-too-slow = استغرقت القراءة أكثر من { $secs } ث
why-unsupported = التنسيق غير مدعوم أو أن الملف تالف
why-picture-too-large = حجم { $w } × { $h } أكبر مما يمكن لبطاقة الرسوميات رسمه
why-too-deep = التراكيب متداخلة بعمق زائد
why-too-many-layers = في الإطار طبقات كثيرة جدًا
status-no-letters = لا توجد حروف يمكن صنع أشكال منها
text-shapes-name = حدود { $name }
