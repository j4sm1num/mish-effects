# SPDX-License-Identifier: GPL-3.0-only
# The window itself: menus, buttons, the status bar, file dialogs, units.

app-name = MISH Effects

untitled = Без назви

menu-file = Файл
menu-edit = Редагування
menu-tools = Інструменти
menu-comp = Композиція
menu-layer = Шар
menu-switches = Перемикачі
menu-layer-time = Час
menu-anim = Анімація
menu-view = Вигляд
menu-time = Час
menu-window = Вікно
menu-workspace = Робочий простір
menu-help = Довідка

a11y-stopwatch = Анімувати: { $name }
a11y-expression = Вираз: { $name }
a11y-expression-value = { $name } за виразом: { $value }
a11y-rename = Нова назва: { $name }
a11y-layer-control = { $what }: { $name }
a11y-marker = Маркер на кадрі { $frame }
a11y-expand = Показати властивості: { $name }
a11y-keyframe = { $name }, ключовий кадр на кадрі { $frame }
a11y-handle-in = { $name }, вхідний маніпулятор на кадрі { $frame }
a11y-handle-out = { $name }, вихідний маніпулятор на кадрі { $frame }
a11y-resize = Змінити розмір: { $name } ({ $where })
a11y-resize-box = Рамка тексту: { $name } ({ $where })
a11y-write-text = Текст у вікні перегляду
a11y-rotate = Повернути: { $name } ({ $where })
a11y-path-key = { $name }, ключ траєкторії на кадрі { $frame }
a11y-tangent-in = { $name }, вхідна дотична на кадрі { $frame }
a11y-tangent-out = { $name }, вихідна дотична на кадрі { $frame }
a11y-vertex = { $name }, вершина { $n }
a11y-vertex-in = { $name }, вхідна дотична вершини { $n }
a11y-vertex-soft = { $name }, м’якість вершини { $n }
a11y-vertex-out = { $name }, вихідна дотична вершини { $n }

tip-unsaved = Незбережені зміни

status-recovered = Відновлено з журналу незбережених змін: { $n }{ $skipped ->
        [0] {""}
       *[other] {" "}(не вдалося застосувати: { $skipped })
    }
status-undone = Скасовано: { $what }
status-redone = Повторено: { $what }
status-saved = Збережено { $path }
status-save-failed = Не вдалося зберегти: { $why }
status-saving = Збереження { $path }…
status-save-in-use = Не збережено: { $path } відкрито в іншому вікні
status-journal-failed = Аварійний журнал недоступний: { $why }
status-software-gpu = Програмний рендеринг, відеокарту не знайдено · { $adapter }
status-no-gpu = Немає рендеру на відеокарті
status-no-sound = Відтворення без звуку: { $why }
status-no-media = Футаж не можна показати: бракує медіапомічника
status-version = v{ $version }  pre-alpha
status-opening = Відкриття { $path }…
status-new-shape-layer = Новий шар фігури: малюйте на ньому інструментами поряд із зображенням або додавайте фігури в таймлайні
status-open-failed = Не вдалося відкрити { $path }: { $why }
status-nothing-to-paste = Ці ключові кадри не підходять: виберіть незаблокований шар із такою самою властивістю
status-all-locked = Нічого не змінено: вибрані шари заблоковано
status-nothing-to-split = Виберіть шар, що перетинає поточний кадр, і розріжте його
status-baking = Обчислення ключових кадрів…
status-bake-changed = Проєкт за цей час змінився, ключові кадри не створено: спробуйте ще раз
status-bake-failed = Ключові кадри не створено: { $why }
status-looking = Пошук файлів для імпорту…
status-nothing-to-import = Немає що імпортувати: відео, зображень або звуку не знайдено
status-items-deleted = Видалено елементів: { $n }. Скасування їх поверне
status-importing = Читання файлів: { $n }…
status-imported = Імпортовано файлів: { $n }
status-import-failed = Не вдалося імпортувати файлів: { $n }. { $why }

drop-hint = Відпустіть, щоб імпортувати або відкрити проєкт

button-close = Закрити
button-cancel = Скасувати
button-ok = OK
button-save = Зберегти
button-replace = Замінити

size-kb = { $n } КБ

ago-now = щойно
ago-minutes = { $n } хв тому
ago-hours = { $n } год тому
ago-days = { $n ->
        [one] { $n } день тому
        [few] { $n } дні тому
        [many] { $n } днів тому
       *[other] { $n } дня тому
    }

dialog-open-title = Відкрити проєкт
dialog-save-title = Зберегти проєкт
dialog-import-title = Імпорт файлів
dialog-import-folder-title = Імпорт папки
dialog-export-title = Експорт композиції
dialog-filter-project = Проєкт MISH
dialog-filter-media = Відео, зображення та звук
dialog-filter-all = Усі файли

unit-seconds = {" "}с

size-hd = Full HD
size-uhd = 4K UHD
size-720 = HD 720
size-square = Квадрат
size-vertical = Вертикальний 9:16
size-4-5 = Портретний 4:5
size-custom = Власний

size-mb = { $n } МБ
size-gb = { $n } ГБ

dialog-replace-title = Виберіть файл
dialog-find-title = Де шукати відсутні файли
dialog-table-title = Виберіть LUT
dialog-filter-table = Файли LUT
dialog-collect-title = Куди покласти папку з проєктом

status-replaced = Файл замінено
status-finding = Пошук відсутніх файлів…
status-found = Знайдено { $n } з { $all } відсутніх файлів
status-collecting = Копіювання файлів: { $percent } %
status-collected = Скопійовано файлів: { $n }, { $size }: { $path }
status-collect-missing = Не знайдено файлів: { $n }
status-collect-stopped = Копіювання зупинено, нову папку видалено
status-collect-failed = Проєкт не зібрано: { $why }

# Why something did not work: put after a colon, so without a capital and a full stop.
why-not-found = файл або папку не знайдено
why-denied = немає доступу
why-disk-full = на диску немає місця
why-read-only = диск доступний лише для читання
why-damaged = це не проєкт MISH, або файл пошкоджено ({ $detail })
why-newer = його збережено в новішій версії MISH Effects
why-too-large = файл завеликий
why-no-device = немає пристрою для виведення звуку
why-device-rate = звуковий пристрій працює на { $rate } Гц, така частота не підтримується
why-helper-missing = бракує частини програми, яка читає медіафайли; встановіть програму ще раз
why-helper-other = частина програми, яка читає медіафайли, іншої версії; встановіть програму ще раз
why-helper-stopped = читання медіафайлів несподівано перервалося
why-file-crashes = на цьому файлі декодер аварійно завершується, файл пропущено
why-too-slow = читання тривало довше ніж { $secs } с
why-unsupported = формат не підтримується, або файл пошкоджено
why-picture-too-large = { $w } × { $h } більше, ніж може намалювати відеокарта
why-too-deep = композиції вкладено занадто глибоко
why-too-many-layers = у кадрі забагато шарів
status-no-letters = Тут немає літер, з яких можна зробити фігури
text-shapes-name = { $name }, контури
