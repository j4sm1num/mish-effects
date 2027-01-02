# SPDX-License-Identifier: GPL-3.0-only
# The window itself: menus, buttons, the status bar, file dialogs, units.

app-name = MISH Effects

untitled = Атаусыз

menu-file = Файл
menu-edit = Өңдеу
menu-tools = Құралдар
menu-comp = Композиция
menu-layer = Қабат
menu-switches = Қосқыштар
menu-layer-time = Уақыт
menu-anim = Анимация
menu-view = Көрініс
menu-time = Уақыт
menu-window = Терезе
menu-workspace = Жұмыс кеңістігі
menu-help = Анықтама
menu-select-keys = Негізгі кадрларды таңдау

a11y-stopwatch = Анимациялау: { $name }
a11y-expression = Өрнек: { $name }
a11y-expression-value = { $name }, өрнек бойынша: { $value }
a11y-rename = Жаңа атауы: { $name }
a11y-layer-control = { $what }: { $name }
a11y-marker = { $frame }-кадрдағы белгі
a11y-expand = Сипаттарын көрсету: { $name }
a11y-keyframe = { $name }, { $frame }-кадрдағы негізгі кадр
a11y-key-before = { $name }, алдыңғы негізгі кадр
a11y-key-here = { $name }, осы жердегі негізгі кадр
a11y-key-after = { $name }, келесі негізгі кадр
a11y-handle-in = { $name }, { $frame }-кадрдағы кіріс тұтқасы
a11y-handle-out = { $name }, { $frame }-кадрдағы шығыс тұтқасы
a11y-resize = Өлшемін өзгерту: { $name } ({ $where })
a11y-resize-box = Мәтін жақтауы: { $name } ({ $where })
a11y-write-text = Қарау терезесіндегі мәтін
a11y-rotate = Бұру: { $name } ({ $where })
a11y-path-key = { $name }, { $frame }-кадрдағы траектория кілті
a11y-tangent-in = { $name }, { $frame }-кадрдағы кіріс жанамасы
a11y-tangent-out = { $name }, { $frame }-кадрдағы шығыс жанамасы
a11y-vertex = { $name }, { $n }-төбе
a11y-vertex-in = { $name }, { $n }-төбенің кіріс жанамасы
a11y-vertex-soft = { $name }, { $n }-төбенің жұмсақтығы
a11y-vertex-out = { $name }, { $n }-төбенің шығыс жанамасы

tip-unsaved = Сақталмаған өзгерістер

status-recovered = Журналдан { $n } сақталмаған өзгеріс қалпына келтірілді{ $skipped ->
        [0] {""}
       *[other] {" "}(қолданылмағаны: { $skipped })
    }
status-undone = Болдырылмады: { $what }
status-redone = Қайталанды: { $what }
status-saved = Сақталды: { $path }
status-save-failed = Сақтау мүмкін болмады: { $why }
status-saving = { $path } сақталуда…
status-save-in-use = Сақталмады: { $path } басқа терезеде ашық
status-journal-failed = Апат журналы қолжетімсіз: { $why }
status-software-gpu = Бағдарламалық рендер, бейнекарта табылмады · { $adapter }
status-no-gpu = Бейнекартадағы рендер жоқ
status-no-sound = Дыбыссыз ойнатылуда: { $why }
status-no-media = Футажды көрсету мүмкін емес: медиа көмекшісі жоқ
status-version = v{ $version }  alpha
status-opening = { $path } ашылуда…
status-new-shape-layer = Жаңа фигура қабаты: оған сурет жанындағы құралдармен салыңыз немесе таймлайнда фигуралар қосыңыз
status-open-failed = { $path } ашылмады: { $why }
status-nothing-to-paste = Бұл негізгі кадрлар сәйкес келмейді: дәл сондай сипаты бар, құлыпталмаған қабатты таңдаңыз
status-all-locked = Ештеңе өзгерген жоқ: таңдалған қабаттар құлыптаулы
status-nothing-to-split = Ағымдағы кадрды қиып өтетін қабатты таңдап, оны бөліңіз
status-baking = Негізгі кадрлар есептелуде…
status-lottie = Анимация жазылуда…
status-lottie-done = Жазылды: { $name }, { $size } КБ
status-lottie-failed = Анимацияны жазу мүмкін болмады: { $why }
status-bake-changed = Осы уақытта жоба өзгерді, негізгі кадрлар жасалмады: қайталап көріңіз
status-bake-failed = Негізгі кадрлар жасалмады: { $why }
status-looking = Импорттайтын файлдар ізделуде…
status-nothing-to-import = Импорттайтын ештеңе жоқ: бейне, сурет немесе дыбыс файлдары табылмады
status-items-deleted = { $n } элемент жойылды. Болдырмау оларды қайтарады
status-deleted = Жойылды: { $names }. Болдырмау бәрін қайтарады
status-importing = { $n } файл оқылуда…
status-imported = { $n } файл импортталды
status-imported-sounds = Бірнеше дыбыс жолы бар: қайсысы естілетіні «{ $where }» терезесінде таңдалады
status-imported-film = Өрістерден кинопленка табылып, pulldown алынды; мұны «{ $where }» терезесінде өзгертуге болады
status-imported-layers = Файлда бірнеше қабат бар: қайсысы көрсетілетіні «{ $where }» терезесінде таңдалады
status-imported-multiplied = Түстер мөлдірлікке көбейтілген сияқты; мұны «{ $where }» терезесінде өзгертуге болады
status-import-failed = { $n } файлды импорттау мүмкін болмады: { $why }

drop-hint = Импорттау немесе жобаны ашу үшін осында тастаңыз

button-close = Жабу
button-cancel = Бас тарту
button-ok = OK
button-save = Сақтау
button-replace = Ауыстыру

size-kb = { $n } КБ

ago-now = жаңа ғана
ago-minutes = { $n } минут бұрын
ago-hours = { $n } сағат бұрын
ago-days = { $n } күн бұрын

dialog-open-title = Жобаны ашу
dialog-save-title = Жобаны сақтау
dialog-import-title = Файлдарды импорттау
dialog-import-folder-title = Қалтаны импорттау
dialog-export-title = Композицияны экспорттау
dialog-filter-project = MISH жобасы
dialog-filter-media = Бейне, сурет және дыбыс файлдары
dialog-filter-picture = Суреттер
dialog-filter-all = Барлық файлдар

unit-seconds = {" "}с

size-hd = Full HD
size-uhd = 4K UHD
size-720 = HD 720
size-square = Шаршы
size-vertical = Тік 9:16
size-4-5 = Портрет 4:5
size-custom = Өзгеше

size-mb = { $n } МБ
size-gb = { $n } ГБ

dialog-replace-title = Файлды таңдаңыз
dialog-find-title = Жоқ файлдарды қайдан іздеу керек
dialog-table-title = LUT таңдаңыз
dialog-filter-table = LUT файлдары
dialog-collect-title = Жоба қалтасын қайда қою керек

status-replaced = Файл ауыстырылды
status-finding = Жоқ файлдар ізделуде…
status-found = Жоқ { $all } файлдың { $n } табылды
status-collecting = Файлдар көшірілуде: { $percent } %
status-collected = { $n } файл көшірілді, { $size }: { $path }
status-collect-missing = { $n } файл табылмады
status-collect-stopped = Көшіру тоқтатылды, жаңа қалта жойылды
status-proxy = Прокси жасалуда: { $percent } %
status-proxy-more = кезекте: { $n }
status-proxy-made = { $name } енді проксиден көрсетіледі. Рендер файлдың өзінен жасалады
status-proxy-lost = Оқылмаған кадрлар: { $n }
status-proxy-stopped = Прокси жасау тоқтатылды, аяқталмағаны жойылды
status-proxy-failed = { $name } үшін прокси жасалмады: { $why }
status-collect-failed = Жоба жиналмады: { $why }

# Why something did not work: put after a colon, so without a capital and a full stop.
why-not-found = файл немесе қалта табылмады
why-denied = рұқсат жоқ
why-disk-full = дискіде орын жоқ
why-read-only = диск тек оқуға арналған
why-damaged = бұл MISH жобасы емес немесе файл бүлінген ({ $detail })
why-newer = ол MISH Effects бағдарламасының жаңарақ нұсқасында сақталған
why-too-large = файл тым үлкен
why-no-device = дыбыс шығаратын құрылғы жоқ
why-device-rate = дыбыс құрылғысы { $rate } Гц жиілікте жұмыс істейді, ол қолдау таппайды
why-helper-missing = бағдарламаның медиафайлдарды оқитын бөлігі жоқ; бағдарламаны қайта орнатыңыз
why-helper-other = бағдарламаның медиафайлдарды оқитын бөлігінің нұсқасы басқа; бағдарламаны қайта орнатыңыз
why-helper-stopped = медиафайлдарды оқу күтпеген жерден тоқтады
why-file-crashes = бұл файлда декодер апатты түрде тоқтайды, файл өткізіп жіберілді
why-too-slow = оқу { $secs } с-тан ұзаққа созылды
why-unsupported = пішімге қолдау жоқ немесе файл бүлінген
why-drawing-large = сызба { $n } МБ-тан үлкен
why-drawing-packed = бұл сығылған SVG; алдымен оны тарқатыңыз
why-drawing-damaged = бұл SVG файлы емес немесе ол бүлінген ({ $why })
why-drawing-no-size = сызбаның өлшемі жоқ
why-drawing-wide = сызбаның бір қабырғасы { $n } пиксельден үлкен
why-drawing-shapes = сызбада { $n } фигурадан көп бар
why-drawing-empty = онда фигураларға сыятын ештеңе жоқ
why-drawing-pdf = бұл PDF файлы емес немесе ол бүлінген ({ $why })
why-drawing-locked = файл құпиясөзбен жабылған
why-drawing-postscript = файлдың ішінде PDF жоқ; оны PDF мазмұнымен қайта сақтаңыз
why-drawing-slow = бетті оқу тым ұзаққа созылды
why-drawing-layers = файлда { $n } қабаттан көп
why-drawing-psd = бұл PSD файлы емес немесе ол зақымдалған ({ $why })
why-drawing-lottie = бұл Lottie анимациясы емес немесе ол зақымдалған ({ $why })
why-picture-too-large = { $w } × { $h } бейнекарта сала алатын өлшемнен үлкен
why-too-deep = композициялар тым терең кірістірілген
why-too-many-layers = кадрда қабат тым көп
why-no-comp = бұл композиция жобада енді жоқ
why-kept = { $why }; дайын файл мына жерде: { $file }
status-no-letters = Мұнда әріптер жоқ
text-shapes-name = { $name }, контурлар
text-masks-name = { $name }, маскалар
status-masks-plain = Маскаларда бір ғана түс бар: әріптердің жиегі, басқа түстер немесе мәтін маскалары қосылмады

hint-select = Басу: қабатты таңдау. Сүйреу: жылжыту. Оң жақпен басу: әрекеттер
hint-pen = Басу: бұрыш. Сүйреу: тегіс нүкте. Бірінші нүктені басу контурды тұйықтайды
hint-pick = Басу: сол жердің түсін алу. Esc: бұрынғыдай қалдыру
hint-pick-objects = Басу: нысанды қосу немесе алып тастау. Esc: таңдауды аяқтау
hint-figure = Салу үшін сүйреңіз. Суреті бар таңдалған қабатта маска шығады
hint-text = Басу: мәтін жолы немесе бар мәтінді түзету. Сүйреу: мәтін жақтауы
hint-ruler = Басыңыз немесе сүйреңіз: басқа уақытқа өту. Shift: кілттер мен белгілерге жабысады
hint-bar = Сүйреу: қабатты уақытта жылжыту. Шетінен сүйреу: кесу, Alt басып: кілттерімен бірге созу. Shift: кілттер мен белгілерге жабысады
hint-key = Сүйреу: жылжыту. Shift: басқа кілттерге жабысады. Alt: таңдалғандарын созу. Ctrl немесе Cmd: көшірмесін қалдыру. Оң жақпен басу: тағы
hint-ground = Сүйреу: кілттерді жақтаумен таңдау. Shift: таңдалғандарға қосу
hint-property = Басу: таңдау. Екі рет басу: барлық кілтін таңдау
hint-row = Басу: таңдау. Сүйреу: ретін өзгерту. Екі рет басу: атау. Оң жақпен: тағы
hint-navigator = Сүйреу: көрінетін бөлікті жылжыту
hint-number = Бүйірге сүйреу: санды өзгерту. Басу: енгізу
hint-comp = Басу: ашу. Оң жақпен басу: тағы
hint-footage = Екі рет басу: композицияға қосу. Оң жақпен басу: тағы
