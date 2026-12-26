# SPDX-License-Identifier: GPL-3.0-only
# Панели, кроме таймлайна и просмотра.

panel-hide = Скрыть панель
panel-divider = Граница панелей
panel-project = Проект
panel-composition = Композиция
panel-timeline = Таймлайн
panel-properties = Свойства
panel-effect-controls = Параметры эффектов
panel-expression = Выражение
panel-effects = Эффекты и пресеты
panel-render-queue = Очередь рендера
panel-align = Выравнивание
panel-character = Символ
panel-paragraph = Абзац
panel-info = Инфо
panel-audio = Звук
panel-preview = Превью

align-to = По
align-to-comp = композиции
align-to-selection = выделению
align-distribute = Распределить
align-left = Выровнять левые края
align-center = Выровнять центры по горизонтали
align-right = Выровнять правые края
align-top = Выровнять верхние края
align-middle = Выровнять центры по вертикали
align-bottom = Выровнять нижние края

spread-left = Распределить левые края
spread-center = Распределить центры по горизонтали
spread-right = Распределить правые края
spread-top = Распределить верхние края
spread-middle = Распределить центры по вертикали
spread-bottom = Распределить нижние края

empty-no-project = Проект не открыт
empty-open-hint = Откройте его командой  mish --open project.mish
empty-project = Проект пуст
empty-project-hint = Импортируйте файлы или перетащите их в окно
empty-no-comp = Композиция не выбрана
empty-pick-comp = Выберите её на панели «Проект»
empty-no-layers = Нет слоёв
empty-no-layer-selected = Слой не выбран

info-pointer = Под курсором
info-position = Положение
info-color = Цвет
info-channels = Каналы
info-layer = Выделенный слой
info-in = Первый кадр
info-out = Последний кадр
info-duration = Длительность

audio-output = Выход
audio-left = Л
audio-right = П
audio-layer = Выделенный слой
audio-no-layer = Выделите слой со звуком

preview-playback = Воспроизведение
preview-range = Диапазон
preview-range-work-area = Рабочая область
preview-range-whole = Вся композиция
preview-range-from-here = С текущего времени
preview-loop = Повторять
preview-sound = Со звуком
preview-picture = Изображение
preview-resolution = Разрешение
preview-resolution-tip = Чем ниже разрешение, тем быстрее рендер. Экспорт всегда в полном размере
preview-res-auto = Автоматически
preview-adaptive = Снижать разрешение при перетаскивании
preview-adaptive-tip = Только если кадры не успевают за указателем. Отпустите кнопку, и разрешение вернётся
preview-ahead = Просчитывать кадры заранее
preview-ahead-tip = Сначала кадры рядом с текущим, потом весь диапазон, пока память для кадров не заполнится почти целиком

empty-no-text-layer = Текстовый слой не выбран

footage-audio = звук

prop-anchor = Опорная точка
prop-transform = Трансформация
prop-position = Положение
prop-position-x = Положение X
prop-position-y = Положение Y
prop-position-z = Положение Z
prop-scale = Масштаб
prop-rotation = Поворот
prop-opacity = Непрозрачность
prop-layer-name = Название слоя
prop-text = Текст
prop-font = Шрифт
prop-font-style = Начертание
font-search = Найти шрифт
font-missing = Шрифта «{ $font }» нет на этом компьютере. Вместо него показан { $shown }.
prop-font-size = Кегль
prop-tracking = Трекинг
prop-time-remap = Ремап времени
prop-audio = Звук
prop-audio-levels = Уровни звука
prop-leading = Интерлиньяж
prop-leading-auto = Авто
prop-baseline-shift = Сдвиг вверх
prop-char-width = Ширина
prop-char-height = Высота
prop-indent-left = Отступ слева
prop-indent-right = Отступ справа
prop-indent-first = Первая строка
prop-space-before = До абзаца
prop-space-after = После абзаца
prop-box-size = Размер рамки
prop-box-position = Место рамки
prop-box-width = Ширина рамки
prop-box-height = Высота рамки
text-in-box = В рамке
text-in-box-tip = Строки переносятся у края рамки. Инструментом «Текст» её размер меняют за ручки.
text-left-out = { $n ->
        [one] { $n } строка не помещается в рамку
        [few] { $n } строки не помещаются в рамку
       *[many] { $n } строк не помещается в рамку
    }
prop-fill = Заливка
prop-stroke-color = Цвет обводки
text-stroke-above = Обводка поверх заливки
text-vertical = Строки сверху вниз, справа налево
text-animate = Анимировать текст
prop-source-text = Исходный текст
text-path = Вдоль маски
text-path-none = Прямо
text-path-no-mask = Сначала нарисуйте на тексте маску пером или другой фигурой
text-path-straight-first = Не для текста вдоль маски: сначала выберите «Прямо»
text-path-reversed = С другого конца
text-path-upright = Буквы стоят прямо
text-path-spread = На всю длину
prop-first-margin = Отступ в начале
prop-last-margin = Отступ в конце
text-capitals = Все прописные
text-small-capitals = Капитель
text-superscript = Верхний индекс
text-subscript = Нижний индекс
text-features = OpenType
text-features-tip = Лигатуры, цифры и другие варианты букв, которые есть в шрифте
text-features-none = В шрифте таких возможностей нет
text-axes-reset = Как в начертании
text-axes-reset-tip = Вернуть оси туда, где они у начертания шрифта, вместе с ключами
prop-axis-weight = Насыщенность
prop-axis-width = Ширина шрифта
prop-axis-optical-size = Оптический размер
prop-axis-slant = Наклон
prop-axis-italic = Курсив
feature-liga = Лигатуры
feature-clig = Контекстные лигатуры
feature-dlig = Редкие лигатуры
feature-hlig = Исторические лигатуры
feature-calt = Контекстные варианты
feature-kern = Кернинг
feature-swsh = Росчерки
feature-cswh = Контекстные росчерки
feature-salt = Другие варианты букв
feature-titl = Буквы для заголовков
feature-hist = Исторические буквы
feature-lnum = Маюскульные цифры
feature-onum = Минускульные цифры
feature-pnum = Пропорциональные цифры
feature-tnum = Цифры одной ширины
feature-frac = Дроби
feature-afrc = Дроби с прямой чертой
feature-zero = Ноль с отметкой
feature-ordn = Порядковые числительные
feature-sups = Верхний индекс из шрифта
feature-subs = Нижний индекс из шрифта
feature-sinf = Научный нижний индекс
feature-case = Знаки для прописных
feature-set = Набор { $n }
feature-variant = Вариант { $n }
values-mixed = Разные
prop-justify = Выключка
prop-solid = Сплошной
prop-color = Цвет
prop-masks = Маски
prop-effects = Эффекты
prop-contents = Содержимое
prop-path = Контур
prop-path-vertices = { $n ->
        [one] { $n } вершина
        [few] { $n } вершины
       *[other] { $n } вершин
    }
prop-feather = Растушёвка
prop-expansion = Расширение
prop-size = Размер
prop-roundness = Скругление
prop-points = Число углов
prop-outer-radius = Внешний радиус
prop-inner-radius = Внутренний радиус
prop-outer-roundness = Скругление внешнее
prop-inner-roundness = Скругление внутреннее
prop-skew = Наклон
prop-skew-axis = Ось наклона
prop-gradient = Цвета
prop-gradient-start = Начало
prop-gradient-end = Конец
prop-stroke-width = Толщина линии
prop-miter-limit = Предел острия
prop-dash = Штрих
prop-gap = Промежуток
prop-dash-offset = Сдвиг штриха
prop-taper-start = Сужение в начале
prop-taper-start-width = Толщина в начале
prop-taper-start-ease = Плавность в начале
prop-taper-end = Сужение в конце
prop-taper-end-width = Толщина в конце
prop-taper-end-ease = Плавность в конце
prop-wave-amount = Глубина волны
prop-wave-length = Длина волны
prop-wave-phase = Фаза волны
prop-vertices = Вершины
vertices-x = Вершины, X
vertices-y = Вершины, Y
vertices-width = Вершины, ширина
vertices-height = Вершины, высота
vertices-feather = Вершины, растушёвка
vertices-turn = Повернуть вершины на
prop-trim-start = Начало
prop-trim-end = Конец
prop-trim-offset = Сдвиг
prop-copies = Копии
prop-copy-offset = Сдвиг копий
prop-start-opacity = Непрозрачность первой
prop-end-opacity = Непрозрачность последней
prop-radius = Радиус
prop-amount = Величина
prop-wave-size = Размах
prop-ridges = Гребней на отрезок
prop-detail = Точек на отрезок
prop-pucker = Сила
prop-angle = Угол
prop-center = Центр
prop-wiggles = Колебаний в секунду
prop-correlation = Согласованность
prop-time-phase = Фаза по времени
prop-space-phase = Фаза вдоль контура
prop-seed = Случайное число

gradient-add = Щёлкните, чтобы добавить цвет
gradient-stop = Цвет { $n }
gradient-place = Место
gradient-delete = Удалить цвет

justify-left = Влево
justify-center = По центру
justify-right = Вправо
justify-last-left = По ширине, последняя строка влево
justify-last-center = По ширине, последняя строка по центру
justify-last-right = По ширине, последняя строка вправо
justify-all = По ширине все строки

text-default = Заголовок

colour-shade = Насыщенность и яркость
colour-hue = Оттенок
colour-hex = Цвет текстом, например #FF8000

expression-button = Выражение. Перетащите на другое свойство, чтобы связать с ним
expression-none = Свойство не выбрано
expression-none-hint = Нажмите = рядом со свойством, чтобы написать для него выражение
expression-hint = wiggle(2, 30)
expression-on = Выражение включено
expression-is-off = Выражение выключено
expression-link = Перетащите на свойство или слой, чтобы вставить его имя
expression-insert = Вставить
expression-remove = Удалить выражение
expression-apply = Применить
expression-gives = Результат: { $value }
expression-wrong-at = Строка { $line }, столбец { $column }: { $why }
expression-problems = { $n ->
    [one] Не работает { $n } выражение
    [few] Не работают { $n } выражения
   *[many] Не работают { $n } выражений
}
expression-menu-property = Свойство
expression-menu-layer = Слой
expression-menu-transform = Трансформация
expression-menu-comp = Композиция
expression-menu-functions = Функции

full-view-leave = Выйти из полного экрана
full-view-time = Время
