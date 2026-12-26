# SPDX-License-Identifier: GPL-3.0-only
# The timeline, the graph editor and everything about layers.

fps = { $rate } к/с

layers-count = { $n ->
        [one] { $n } шар
        [few] { $n } шари
        [many] { $n } шарів
       *[other] { $n } шару
    }

timeline-layer-name = Назва шару
timeline-type = Тип
timeline-search = Пошук шарів і властивостей
timeline-split-how = Виберіть шар, що перетинає поточний кадр
timeline-snap-on = Прилипання ввімкнено (утримуйте основну клавішу, щоб рухати вільно)
timeline-snap-off = Прилипання вимкнено (утримуйте основну клавішу, щоб прилипало)
timeline-waveform = Форма хвилі
timeline-work-area = Робоча область: потягніть, щоб задати діапазон перегляду й рендеру
timeline-keyframes = { $n ->
        [one] { $n } ключовий кадр
        [few] { $n } ключові кадри
        [many] { $n } ключових кадрів
       *[other] { $n } ключового кадру
    }
timeline-hide-shy = Сховати скромні шари зі списку
timeline-motion-blur = Розмиття в русі для шарів, де його ввімкнено
timeline-show-switches = Показати перемикачі шарів
timeline-show-modes = Показати режими накладання, мати й батьківські шари
timeline-show-times = Показати, скільки малюється кожен шар
profile-ms = { $n } мс
profile-cpu = Підготовка (декодування, текст, контури): { $time }
profile-gpu = Малювання: { $time }
profile-total = Усі шари, нічого з кешу: { $time }
profile-error = Не виміряно: { $why }
a11y-layer-time = { $name }: { $time }
timeline-stopwatch = Анімувати: додати ключовий кадр тут або прибрати всі
timeline-graph-on = Показати редактор графіків
timeline-graph-off = Показати смуги шарів

graph-value = Значення
graph-speed = Швидкість
graph-fit = Умістити
graph-fit-tip = Умістити вибрані ключові кадри або всі
graph-auto-height = Автовисота
graph-auto-height-tip = Тримати всі криві на виду (прокручування рухає значення, з Alt змінює їх масштаб)
graph-empty = Виберіть властивість або шар із ключовими кадрами, щоб побачити криві

null-default-name = Порожній { $n }

adjustment-default-name = Коригувальний шар { $n }

solid-default-name = Суцільний { $n }
shape-default-name = Шар фігури { $n }
shape-numbered = { $name } { $n }
shape-group = Група
shape-rectangle = Прямокутник
shape-ellipse = Еліпс
shape-polygon = Багатокутник
shape-star = Зірка
shape-path = Контур
shape-fill = Заливка
shape-stroke = Обведення
shape-visible = Видима
shape-corners = Форма
shape-paint = Фарба
shape-paint-color = Колір
shape-paint-linear = Лінійний градієнт
shape-paint-radial = Радіальний градієнт
shape-rule = Перетини
shape-rule-non-zero = Залиті
shape-rule-even-odd = Залиті через один
shape-cap = Кінці
shape-cap-butt = Рівні
shape-cap-round = Круглі
shape-cap-square = Квадратні
shape-join = Кути
shape-join-miter = Гострі
shape-join-round = Круглі
shape-join-bevel = Зрізані
shape-width = Товщина
shape-width-even = Рівна
shape-width-taper = Зі звуженням
shape-width-wave = Хвилями
shape-width-both = Зі звуженням і хвилями
shape-trim = Обрізання контурів
shape-trim-order = Контури
shape-trim-each = Кожен окремо
shape-trim-row = Один за одним
shape-repeat = Повторювач
shape-copies = Копії лягають
shape-copies-below = Під оригінал
shape-copies-above = Над оригіналом
shape-merge = Об’єднання контурів
shape-merge-mode = Результат
shape-merge-add = Сума
shape-merge-subtract = Перший без решти
shape-merge-intersect = Де перетинаються всі
shape-merge-exclude = Де не перетинаються
shape-merge-merge = Разом, як є
shape-offset = Зсув контурів
shape-round-corners = Скруглення кутів
shape-zig-zag = Зигзаг
shape-new-points = Нові точки
shape-new-corner = Кути
shape-new-smooth = Плавні
shape-pucker = Стискання та роздування
shape-twist = Скручування
shape-wiggle-path = Тремтіння контурів
shape-wiggle-transform = Тремтіння трансформації

mask-name = Маска
mask-new = Нова маска
mask-mode = Режим маски
mask-inverted = Інвертована
mask-none = Немає
mask-add = Додавання
mask-subtract = Віднімання
mask-intersect = Перетин
mask-lighten = Світліше
mask-darken = Темніше
mask-difference = Різниця

part-rename = Перейменувати
part-up = Вище
part-down = Нижче
part-top = На самий верх
part-bottom = У самий низ
part-add = Додати
part-closed = Замкнений контур
part-corner = Кут
part-smooth = Плавно
part-delete-vertices = Видалити вершини

layer-solid = Суцільний
layer-footage = Футаж
layer-comp = Композиція
layer-null = Порожній
layer-shape = Фігура
layer-text = Текст
layer-camera = Камера
layer-light = Світло
layer-model = 3D-модель

switch-video = Відео
switch-sound = Звук
switch-solo = Соло: видно й чутно лише такі шари
switch-shy = Скромний: кнопка вгорі ховає такі шари зі списку
switch-collapse = Згортання: шари всередині зберігають якість і змішуються із зовнішніми
switch-motion-blur = Розмиття в русі
switch-adjustment = Коригувальний шар: змінює те, що під ним, а не закриває
switch-guide = Напрямний шар: видно тут, але не в експорті
switch-lock = Заблокувати

stretch-title = Розтягнення часу
stretch-factor = Коефіцієнт розтягнення
stretch-length = триває { $n } с
stretch-hold = Лишається на місці
stretch-hold-start = Початок шару
stretch-hold-now = Поточний кадр
stretch-hold-end = Кінець шару
stretch-ok = Розтягнути

precompose-default-name = Прекомпозиція { $n }
precompose-title = Прекомпозиція
precompose-what = Що потрапить у нову композицію
precompose-layers = Шари з усіма налаштуваннями
precompose-layers-hint = Ключові кадри, режими й мати переходять разом із ними. Розмір і тривалість нової композиції такі, як у цієї.
precompose-source = Лише джерело
precompose-source-hint = Для одного шару: його ключові кадри й налаштування лишаються тут. Розмір і тривалість нової композиції такі, як у джерела.
precompose-open = Відкрити нову композицію
precompose-ok = Створити

marker-comment = Коментар
marker-length = Тривалість
marker-delete = Видалити маркер

column-none = Немає
column-blend = Режим накладання
column-matte = Трек-мат
column-parent = Батьківський шар
column-source = Замінити джерело

source-none = Немає футажу чи композицій для вибору

column-label = Мітка

blend-preserve = Зберігати прозорість нижніх шарів
blend-preserve-tip = Шар видно лише там, де нижні шари непрозорі

matte-alpha = Альфа
matte-luma = Яскравість
matte-inverted = Інвертовано
matte-alpha-inverted = Альфа, інвертовано
matte-luma-inverted = Яскравість, інвертовано

label-none = Без мітки
label-red = Червона
label-orange = Помаранчева
label-yellow = Жовта
label-green = Зелена
label-teal = Бірюзова
label-blue = Синя
label-purple = Фіолетова
label-pink = Рожева
label-select = Вибрати шари з цією міткою

blend-normal = Звичайний
blend-dissolve = Розчинення
blend-dancing-dissolve = Мерехтливе розчинення
blend-darken = Темніше
blend-multiply = Множення
blend-color-burn = Затемнення основи
blend-classic-color-burn = Класичне затемнення основи
blend-linear-burn = Лінійне затемнення
blend-darker-color = Темніший колір
blend-add = Додавання
blend-lighten = Світліше
blend-screen = Екран
blend-color-dodge = Освітлення основи
blend-classic-color-dodge = Класичне освітлення основи
blend-linear-dodge = Лінійне освітлення
blend-lighter-color = Світліший колір
blend-overlay = Перекриття
blend-soft-light = М’яке світло
blend-hard-light = Жорстке світло
blend-linear-light = Лінійне світло
blend-vivid-light = Яскраве світло
blend-pin-light = Точкове світло
blend-hard-mix = Жорстке змішування
blend-difference = Різниця
blend-classic-difference = Класична різниця
blend-exclusion = Виключення
blend-subtract = Віднімання
blend-divide = Ділення
blend-hue = Відтінок
blend-saturation = Насиченість
blend-color = Колір
blend-luminosity = Світність
blend-stencil-alpha = Трафарет за альфою
blend-stencil-luma = Трафарет за яскравістю
blend-silhouette-alpha = Силует за альфою
blend-silhouette-luma = Силует за яскравістю
blend-alpha-add = Додавання альфи
blend-luminescent-premul = Світіння з помноженою альфою
prop-animators = Аніматори
animator-add = Додати аніматор
animator-name = Аніматор
animator-on = Увімкнено
animator-range = Діапазон
animator-wiggle = Тремтіння
animator-around = Обертати навколо
animator-per = Рахувати за
animator-letters = Літери
animator-letters-only = Літери без пробілів
animator-words = Слова
animator-lines = Рядки
animator-shape = Форма
animator-square = Прямокутник
animator-ramp-up = Наростання
animator-ramp-down = Спад
animator-triangle = Трикутник
animator-round = Дуга
animator-smooth = Плавна
animator-together = З тими, що вище
animator-min = Менше
animator-max = Більше
animator-ends = Межі в
animator-percent = Відсотки
animator-counted = Літери, слова, рядки
animator-order = Порядок
animator-in-order = Як читається
animator-by-lot = Випадковий
animator-directions = Напрямки
animator-apart = Кожне окремо
animator-alike = Однаково
animator-typewriter = Друкарська машинка
animator-fade-letters = Поява за літерами
animator-fade-words = Поява за словами
animator-fade-random = Поява врозкид
animator-rise-letters = Підйом за літерами
animator-rise-lines = Підйом за рядками
animator-grow = Зростання
animator-spin-in = Поява з поворотом
animator-gather = Збирання
animator-wave = Хвиля
animator-shake = Дрож
prop-more-stroke = Додаток до обведення
prop-range-start = Початок
prop-range-end = Кінець
prop-range-offset = Зсув
prop-range-from = З якої
prop-range-to = По яку
prop-range-shift = Зсув на
prop-range-amount = Сила
prop-range-smoothness = Згладжування
prop-range-ease-high = Сповільнення вгорі
prop-range-ease-low = Сповільнення внизу
prop-wiggle-most = Найбільше
prop-wiggle-least = Найменше
