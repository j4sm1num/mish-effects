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

a11y-stopwatch = Анимировать: { $name }
a11y-expression = Выражение: { $name }
a11y-expression-value = { $name } по выражению: { $value }
a11y-rename = Новое имя слоя { $name }
a11y-layer-control = { $what }: { $name }
a11y-marker = Маркер в кадре { $frame }
a11y-expand = Показать свойства слоя { $name }
a11y-keyframe = Ключ «{ $name }» в кадре { $frame }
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
status-version = v{ $version }  пре-альфа
status-opening = Открытие { $path }…
status-new-shape-layer = Новый слой фигур: рисуйте на нём инструментами слева от кадра или добавьте фигуры в таймлайне
status-open-failed = Не удалось открыть { $path }: { $why }
status-nothing-to-paste = Эти ключи некуда вставить: выделите незаблокированный слой с таким же свойством
status-all-locked = Ничего не изменилось: выделенные слои заблокированы
status-nothing-to-split = Выделите слой, через который проходит текущий кадр, и повторите
status-baking = Считаю ключи…
status-bake-changed = Проект за это время изменился, ключи не созданы: повторите
status-bake-failed = Ключи не созданы: { $why }
status-looking = Поиск файлов для импорта…
status-nothing-to-import = Импортировать нечего: нет видео, изображений и звука
status-items-deleted = Удалено: { $n ->
        [one] { $n } элемент
        [few] { $n } элемента
       *[many] { $n } элементов
    }. Отмена вернёт всё обратно
status-importing = Чтение { $n ->
        [one] { $n } файла
       *[other] { $n } файлов
    }…
status-imported = Импортировано: { $n ->
        [one] { $n } файл
        [few] { $n } файла
       *[many] { $n } файлов
    }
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
why-picture-too-large = { $w } × { $h } больше, чем может нарисовать видеокарта
why-too-deep = композиции вложены слишком глубоко
why-too-many-layers = в кадре слишком много слоёв
status-no-letters = Здесь нет букв, из которых можно сделать фигуры
text-shapes-name = { $name }, контуры
