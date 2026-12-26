# SPDX-License-Identifier: GPL-3.0-only
# Таймлайн, редактор графиков и всё о слоях.

fps = { $rate } к/с

layers-count =
    { $n ->
        [one] { $n } слой
        [few] { $n } слоя
       *[many] { $n } слоёв
    }

timeline-layer-name = Имя слоя
timeline-type = Тип
timeline-search = Поиск слоёв и свойств
timeline-split-how = Выделите слой, через который проходит текущий кадр
timeline-snap-on = Привязка включена (с основной клавишей двигается свободно)
timeline-snap-off = Привязка выключена (с основной клавишей привязывается)
timeline-waveform = Волна
timeline-work-area = Рабочая область: перетащите, чтобы задать отрезок для превью и рендера
timeline-keyframes = { $n ->
        [one] { $n } ключ
        [few] { $n } ключа
       *[many] { $n } ключей
    }
timeline-hide-shy = Убрать скромные слои из списка
timeline-motion-blur = Размытие движения для слоёв, у которых оно включено
timeline-show-switches = Показать переключатели слоёв
timeline-show-modes = Показать режимы наложения, матты и родителей
timeline-show-times = Показать, сколько времени рисуется каждый слой
profile-ms = { $n } мс
profile-cpu = Подготовка (декодирование, текст, контуры): { $time }
profile-gpu = Рисование: { $time }
profile-total = Все слои, без кэша: { $time }
profile-error = Не измерено: { $why }
a11y-layer-time = { $name }: { $time }
timeline-stopwatch = Анимировать: ключ в этом кадре или убрать все ключи
timeline-graph-on = Показать редактор графиков
timeline-graph-off = Показать полосы слоёв

graph-value = Значение
graph-speed = Скорость
graph-fit = Вписать
graph-fit-tip = Вписать выделенные ключи или все ключи
graph-auto-height = Автовысота
graph-auto-height-tip = Держать все кривые на виду (прокрутка двигает значения, с Alt масштабирует их)
graph-empty = Выберите свойство или слой с ключами, чтобы увидеть кривые

null-default-name = Пустой { $n }

adjustment-default-name = Корректирующий слой { $n }

solid-default-name = Сплошной { $n }
shape-default-name = Слой фигур { $n }
shape-numbered = { $name } { $n }
shape-group = Группа
shape-rectangle = Прямоугольник
shape-ellipse = Эллипс
shape-polygon = Многоугольник
shape-star = Звезда
shape-path = Контур
shape-fill = Заливка
shape-stroke = Обводка
shape-visible = Видимость
shape-corners = Форма
shape-paint = Краска
shape-paint-color = Цвет
shape-paint-linear = Линейный градиент
shape-paint-radial = Радиальный градиент
shape-rule = Наложения
shape-rule-non-zero = Закрашены
shape-rule-even-odd = Закрашены через один
shape-cap = Концы
shape-cap-butt = Прямые
shape-cap-round = Круглые
shape-cap-square = Квадратные
shape-join = Углы
shape-join-miter = Острые
shape-join-round = Круглые
shape-join-bevel = Срезанные
shape-width = Толщина
shape-width-even = Ровная
shape-width-taper = Сужается
shape-width-wave = Волной
shape-width-both = Сужается и волной
shape-trim = Обрезка контуров
shape-trim-order = Контуры
shape-trim-each = Каждый отдельно
shape-trim-row = Один за другим
shape-repeat = Повторитель
shape-copies = Копии ложатся
shape-copies-below = Под исходную
shape-copies-above = Поверх исходной
shape-merge = Слияние контуров
shape-merge-mode = Результат
shape-merge-add = Объединение
shape-merge-subtract = Первый без остальных
shape-merge-intersect = Где пересеклись все
shape-merge-exclude = Где не пересеклись
shape-merge-merge = Вместе как есть
shape-offset = Смещение контуров
shape-round-corners = Скругление углов
shape-zig-zag = Зигзаг
shape-new-points = Новые точки
shape-new-corner = Углы
shape-new-smooth = Плавные
shape-pucker = Втягивание и раздувание
shape-twist = Скручивание
shape-wiggle-path = Дрожание контуров
shape-wiggle-transform = Дрожание трансформации

mask-name = Маска
mask-new = Новая маска
mask-mode = Режим маски
mask-inverted = Инверсия
mask-none = Нет
mask-add = Сложение
mask-subtract = Вычитание
mask-intersect = Пересечение
mask-lighten = Светлее
mask-darken = Темнее
mask-difference = Разница

part-rename = Переименовать
part-up = На ступень выше
part-down = На ступень ниже
part-top = На самый верх
part-bottom = В самый низ
part-add = Добавить
part-closed = Замкнутый контур
part-corner = Угол
part-smooth = Плавная вершина
part-delete-vertices = Удалить вершины

layer-solid = Сплошной
layer-footage = Футаж
layer-comp = Композиция
layer-null = Пустой
layer-shape = Фигура
layer-text = Текст
layer-camera = Камера
layer-light = Свет
layer-model = 3D-модель

switch-video = Видео
switch-sound = Звук
switch-solo = Соло: видны и слышны только такие слои
switch-shy = Скромный: кнопка сверху убирает такие слои из списка
switch-collapse = Свёртка: слои внутри сохраняют качество и смешиваются с внешними
switch-motion-blur = Размытие движения
switch-adjustment = Корректирующий слой: меняет то, что под ним, а не закрывает
switch-guide = Направляющий слой: виден здесь, в экспорт не идёт
switch-lock = Блокировка

stretch-title = Растянуть время
stretch-factor = Растяжение
stretch-length = длится { $n } с
stretch-hold = Остаётся на месте
stretch-hold-start = Начало слоя
stretch-hold-now = Текущий кадр
stretch-hold-end = Конец слоя
stretch-ok = Растянуть

precompose-default-name = Сборка { $n }
precompose-title = Собрать в композицию
precompose-what = Что уходит в новую композицию
precompose-layers = Слои со всеми настройками
precompose-layers-hint = Ключи, режимы и матты уходят вместе со слоями. Размер и длина как у этой композиции.
precompose-source = Только источник
precompose-source-hint = Для одного слоя: его ключи и настройки остаются здесь. Размер и длина как у источника.
precompose-open = Открыть новую композицию
precompose-ok = Собрать

marker-comment = Комментарий
marker-length = Длина
marker-delete = Удалить маркер

column-none = Нет
column-blend = Режим наложения
column-matte = Матт
column-parent = Родитель
column-source = Заменить источник

source-none = Нет футажа и композиций на выбор

column-label = Метка

blend-preserve = Только поверх непрозрачного
blend-preserve-tip = Слой виден только там, где непрозрачны слои под ним

matte-alpha = Альфа
matte-luma = Яркость
matte-inverted = Инверсия
matte-alpha-inverted = Альфа, инверсия
matte-luma-inverted = Яркость, инверсия

label-none = Без метки
label-red = Красная
label-orange = Оранжевая
label-yellow = Жёлтая
label-green = Зелёная
label-teal = Бирюзовая
label-blue = Синяя
label-purple = Фиолетовая
label-pink = Розовая
label-select = Выделить слои с этой меткой

blend-normal = Обычный
blend-dissolve = Растворение
blend-dancing-dissolve = Живое растворение
blend-darken = Затемнение
blend-multiply = Умножение
blend-color-burn = Затемнение основы
blend-classic-color-burn = Затемнение основы, старое
blend-linear-burn = Линейное затемнение
blend-darker-color = Более тёмный цвет
blend-add = Сложение
blend-lighten = Осветление
blend-screen = Экран
blend-color-dodge = Осветление основы
blend-classic-color-dodge = Осветление основы, старое
blend-linear-dodge = Линейное осветление
blend-lighter-color = Более светлый цвет
blend-overlay = Перекрытие
blend-soft-light = Мягкий свет
blend-hard-light = Жёсткий свет
blend-linear-light = Линейный свет
blend-vivid-light = Яркий свет
blend-pin-light = Точечный свет
blend-hard-mix = Жёсткое смешение
blend-difference = Разница
blend-classic-difference = Разница, старая
blend-exclusion = Исключение
blend-subtract = Вычитание
blend-divide = Деление
blend-hue = Цветовой тон
blend-saturation = Насыщенность
blend-color = Цветность
blend-luminosity = Яркость
blend-stencil-alpha = Трафарет по альфе
blend-stencil-luma = Трафарет по яркости
blend-silhouette-alpha = Силуэт по альфе
blend-silhouette-luma = Силуэт по яркости
blend-alpha-add = Сложение альфы
blend-luminescent-premul = Свечение поверх альфы

prop-animators = Аниматоры
animator-add = Добавить аниматор
animator-name = Аниматор
animator-on = Включён
animator-range = Диапазон
animator-wiggle = Дрожание
animator-around = Вращать вокруг
animator-per = Считать по
animator-letters = Буквы
animator-letters-only = Буквы без пробелов
animator-words = Слова
animator-lines = Строки
animator-shape = Форма
animator-square = Прямоугольник
animator-ramp-up = Нарастание
animator-ramp-down = Спад
animator-triangle = Треугольник
animator-round = Дуга
animator-smooth = Плавная
animator-together = С теми, что выше
animator-min = Меньшее
animator-max = Большее
animator-ends = Границы в
animator-percent = Проценты
animator-counted = Буквы, слова, строки
animator-order = Порядок
animator-in-order = Как читается
animator-by-lot = Случайный
animator-directions = Направления
animator-apart = Каждое само по себе
animator-alike = Одинаково
animator-typewriter = Печатная машинка
animator-fade-letters = Появление по буквам
animator-fade-words = Появление по словам
animator-fade-random = Появление вразброс
animator-rise-letters = Подъём по буквам
animator-rise-lines = Подъём по строкам
animator-grow = Рост
animator-spin-in = Появление с поворотом
animator-gather = Сборка
animator-wave = Волна
animator-shake = Дрожь
prop-more-stroke = Добавка к обводке
prop-range-start = Начало
prop-range-end = Конец
prop-range-offset = Сдвиг
prop-range-from = С какой
prop-range-to = По какую
prop-range-shift = Сдвиг на
prop-range-amount = Сила
prop-range-smoothness = Сглаживание
prop-range-ease-high = Замедление вверху
prop-range-ease-low = Замедление внизу
prop-wiggle-most = Наибольшее
prop-wiggle-least = Наименьшее
