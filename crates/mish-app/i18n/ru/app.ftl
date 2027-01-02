# SPDX-License-Identifier: GPL-3.0-only
# Само окно: меню, кнопки, строка состояния, окна файлов, единицы.
# Множественное число: [one] 1, 21, 31…; [few] 2-4, 22-24…; [many] 0, 5-20, 25…

app-name = MISH Effects

untitled = Без имени

menu-file = Файл
menu-edit = Правка
menu-tools = Инструменты
menu-comp = Композиция
menu-layer = Слой
menu-switches = Переключатели
menu-layer-time = Время
menu-anim = Анимация
menu-view = Вид
menu-time = Время
menu-window = Окно
menu-workspace = Рабочее пространство
menu-help = Справка
menu-select-keys = Выделить ключи

a11y-stopwatch = Анимировать: { $name }
a11y-expression = Выражение: { $name }
a11y-expression-value = { $name } по выражению: { $value }
a11y-rename = Новое имя слоя { $name }
a11y-layer-control = { $what }: { $name }
a11y-marker = Маркер в кадре { $frame }
a11y-expand = Показать свойства слоя { $name }
a11y-keyframe = Ключ «{ $name }» в кадре { $frame }
a11y-key-before = Предыдущий ключ «{ $name }»
a11y-key-here = Ключ «{ $name }» здесь
a11y-key-after = Следующий ключ «{ $name }»
a11y-handle-in = Входящая ручка «{ $name }» в кадре { $frame }
a11y-handle-out = Исходящая ручка «{ $name }» в кадре { $frame }
a11y-resize = Масштаб слоя { $name } ({ $where })
a11y-resize-box = Рамка текста { $name } ({ $where })
a11y-write-text = Текст в окне просмотра
a11y-rotate = Поворот слоя { $name } ({ $where })
a11y-path-key = Ключ пути слоя { $name } в кадре { $frame }
a11y-tangent-in = Входящая касательная слоя { $name } в кадре { $frame }
a11y-tangent-out = Исходящая касательная слоя { $name } в кадре { $frame }
a11y-vertex = Вершина { $n }: { $name }
a11y-vertex-in = Входящая касательная вершины { $n }: { $name }
a11y-vertex-soft = Растушёвка у вершины { $n }, { $name }
a11y-vertex-out = Исходящая касательная вершины { $n }: { $name }

tip-unsaved = Есть несохранённые изменения

status-recovered =
    Восстановлено из журнала: { $n } { $n ->
        [one] несохранённое изменение
        [few] несохранённых изменения
       *[many] несохранённых изменений
    }{ $skipped ->
        [0] {""}
       *[other] {" "}(не удалось применить: { $skipped })
    }
status-undone = Отменено: { $what }
status-redone = Повторено: { $what }
status-saved = Сохранено: { $path }
status-save-failed = Не удалось сохранить: { $why }
status-saving = Сохранение: { $path }…
status-save-in-use = Не сохранено: { $path } открыт в другом окне
status-journal-failed = Журнал восстановления недоступен: { $why }
status-software-gpu = Программная отрисовка, аппаратный GPU не найден · { $adapter }
status-no-gpu = Нет отрисовки на GPU
status-no-sound = Воспроизведение без звука: { $why }
status-no-media = Футаж не показывается: нет помощника для медиафайлов
status-version = v{ $version }  альфа
status-opening = Открытие { $path }…
status-new-shape-layer = Новый слой фигур: рисуйте на нём инструментами слева от кадра или добавьте фигуры в таймлайне
status-open-failed = Не удалось открыть { $path }: { $why }
status-nothing-to-paste = Эти ключи некуда вставить: выделите незаблокированный слой с таким же свойством
status-all-locked = Ничего не изменилось: выделенные слои заблокированы
status-nothing-to-split = Выделите слой, через который проходит текущий кадр, и повторите
status-baking = Считаю ключи…
status-lottie = Записываю анимацию…
status-lottie-done = Записано: { $name }, { $size } КБ
status-lottie-failed = Не удалось записать анимацию: { $why }
status-bake-changed = Проект за это время изменился, ключи не созданы: повторите
status-bake-failed = Ключи не созданы: { $why }
status-looking = Поиск файлов для импорта…
status-nothing-to-import = Импортировать нечего: нет видео, изображений и звука
status-items-deleted = Удалено: { $n ->
        [one] { $n } элемент
        [few] { $n } элемента
       *[many] { $n } элементов
    }. Отмена вернёт всё обратно
status-deleted = Удалено: { $names }. Отмена вернёт всё обратно
status-importing = Чтение { $n ->
        [one] { $n } файла
       *[other] { $n } файлов
    }…
status-imported = Импортировано: { $n ->
        [one] { $n } файл
        [few] { $n } файла
       *[many] { $n } файлов
    }
status-imported-sounds = Звуковых дорожек несколько: какие слышны, выбирается в окне «{ $where }»
status-imported-film = В полях найдена киноплёнка, pulldown убран; изменить это можно в окне «{ $where }»
status-imported-layers = В файле несколько слоёв: какой показывать, выбирается в окне «{ $where }»
status-imported-multiplied = Похоже, цвета умножены на прозрачность; изменить это можно в окне «{ $where }»
status-import-failed = Не удалось импортировать { $n ->
        [one] { $n } файл
        [few] { $n } файла
       *[many] { $n } файлов
    }: { $why }

drop-hint = Отпустите, чтобы импортировать файлы или открыть проект

button-close = Закрыть
button-cancel = Отмена
button-ok = ОК
button-save = Сохранить
button-replace = Заменить

size-kb = { $n } КБ

ago-now = только что
ago-minutes = { $n ->
        [one] { $n } минуту назад
        [few] { $n } минуты назад
       *[many] { $n } минут назад
    }
ago-hours = { $n ->
        [one] { $n } час назад
        [few] { $n } часа назад
       *[many] { $n } часов назад
    }
ago-days = { $n ->
        [one] { $n } день назад
        [few] { $n } дня назад
       *[many] { $n } дней назад
    }

dialog-open-title = Открыть проект
dialog-save-title = Сохранить проект
dialog-import-title = Импорт файлов
dialog-import-folder-title = Импорт папки
dialog-export-title = Экспорт композиции
dialog-filter-project = Проект MISH
dialog-filter-media = Видео, изображения и звук
dialog-filter-picture = Картинки
dialog-filter-all = Все файлы

unit-seconds = {" "}с

size-hd = Full HD
size-uhd = 4K UHD
size-720 = HD 720
size-square = Квадрат
size-vertical = Вертикальное 9:16
size-4-5 = Портрет 4:5
size-custom = Свой

size-mb = { $n } МБ
size-gb = { $n } ГБ

dialog-replace-title = Выберите файл
dialog-find-title = Где искать потерянные файлы
dialog-table-title = Выберите LUT
dialog-filter-table = Файлы LUT
dialog-collect-title = Куда положить папку с проектом

status-replaced = Файл заменён
status-finding = Поиск потерянных файлов…
status-found = Найдено потерянных файлов: { $n } из { $all }
status-collecting = Копирование файлов: { $percent } %
status-collected = Скопировано: { $n ->
        [one] { $n } файл
        [few] { $n } файла
       *[many] { $n } файлов
    }, { $size }: { $path }
status-collect-missing = Не найдено файлов: { $n }
status-collect-stopped = Копирование остановлено, новая папка удалена
status-proxy = Создание прокси: { $percent } %
status-proxy-more = в очереди: { $n }
status-proxy-made = { $name } теперь показывается из прокси. Рендер идёт с самого файла
status-proxy-lost = Не удалось прочитать кадров: { $n }
status-proxy-stopped = Создание прокси остановлено, недоделанный удалён
status-proxy-failed = Не удалось создать прокси для { $name }: { $why }
status-collect-failed = Собрать проект не удалось: { $why }

# Почему не получилось: стоит после двоеточия, поэтому без заглавной буквы и точки.
why-not-found = файл или папка не найдены
why-denied = нет доступа
why-disk-full = на диске нет места
why-read-only = диск доступен только для чтения
why-damaged = это не проект MISH, или файл повреждён ({ $detail })
why-newer = проект сохранён в более новой версии MISH Effects
why-too-large = файл слишком большой
why-no-device = нет устройства вывода звука
why-device-rate = звуковое устройство работает на { $rate } Гц, эта частота не поддерживается
why-helper-missing = не хватает части программы, которая читает медиафайлы; установите программу заново
why-helper-other = часть программы, которая читает медиафайлы, другой версии; установите программу заново
why-helper-stopped = чтение медиафайлов неожиданно прервалось
why-file-crashes = на этом файле декодер аварийно завершается, файл пропущен
why-too-slow = чтение заняло больше { $secs } с
why-unsupported = формат не поддерживается, или файл повреждён
why-drawing-large = рисунок больше { $n } МБ
why-drawing-packed = это сжатый SVG, сначала распакуйте его
why-drawing-damaged = это не файл SVG, или он повреждён ({ $why })
why-drawing-no-size = у рисунка нет размера
why-drawing-wide = рисунок больше { $n } пикселей по стороне
why-drawing-shapes = в рисунке больше { $n } фигур
why-drawing-empty = в нём нет ничего, что можно сделать фигурами
why-drawing-pdf = это не файл PDF, или он повреждён ({ $why })
why-drawing-locked = файл закрыт паролем
why-drawing-postscript = внутри файла нет PDF; сохраните его ещё раз с содержимым PDF
why-drawing-slow = страница читается слишком долго
why-drawing-layers = в файле больше { $n } слоёв
why-drawing-psd = это не файл PSD, или он повреждён ({ $why })
why-drawing-lottie = это не анимация Lottie, или она повреждена ({ $why })
why-picture-too-large = { $w } × { $h } больше, чем может нарисовать видеокарта
why-too-deep = композиции вложены слишком глубоко
why-too-many-layers = в кадре слишком много слоёв
why-no-comp = этой композиции больше нет в проекте
why-kept = { $why }; готовое лежит в { $file }
status-no-letters = Здесь нет букв
text-shapes-name = { $name }, контуры
text-masks-name = { $name }, маски
status-masks-plain = У масок один цвет: обводка букв, другие цвета или маски самого текста не перенесены

hint-select = Щелчок: выбрать слой. Потянуть: передвинуть. Правый щелчок: что с ним сделать
hint-pen = Щелчок: угол. Потянуть: плавная точка. Щелчок по первой точке замкнёт контур
hint-pick = Щелчок: взять этот цвет. Escape: оставить как было
hint-pick-objects = Щелчок: добавить объект или убрать. Escape: закончить выбор
hint-figure = Потяните, чтобы нарисовать. На выбранном слое с картинкой получится маска
hint-text = Щелчок: строка текста или правка готовой. Потянуть: рамка для текста
hint-ruler = Щёлкните или потяните: перейти к другому времени. Shift: липнет к ключам и маркерам
hint-bar = Потянуть: сдвинуть слой во времени. Потянуть за край: подрезать, с Alt: растянуть вместе с ключами. Shift: липнет к ключам и маркерам
hint-key = Потянуть: сдвинуть. Shift: липнет к другим ключам. Alt: растянуть выбранные. Ctrl или Cmd: оставить копию. Правый щелчок: ещё
hint-ground = Потянуть: выделить ключи рамкой. Shift: добавить к выделенным
hint-property = Щелчок: выбрать. Двойной щелчок: выделить все ключи
hint-row = Щелчок: выбрать. Потянуть: поменять порядок. Двойной щелчок: имя. Правый: ещё
hint-navigator = Потянуть: сдвинуть видимую часть
hint-number = Потянуть вбок: изменить число. Щелчок: ввести его
hint-comp = Щелчок: открыть. Правый щелчок: ещё
hint-footage = Двойной щелчок: добавить в композицию. Правый щелчок: ещё
