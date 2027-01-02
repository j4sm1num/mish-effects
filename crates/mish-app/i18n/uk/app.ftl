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
menu-select-keys = Виділити ключові кадри

a11y-stopwatch = Анімувати: { $name }
a11y-expression = Вираз: { $name }
a11y-expression-value = { $name } за виразом: { $value }
a11y-rename = Нова назва: { $name }
a11y-layer-control = { $what }: { $name }
a11y-marker = Маркер на кадрі { $frame }
a11y-expand = Показати властивості: { $name }
a11y-keyframe = { $name }, ключовий кадр на кадрі { $frame }
a11y-key-before = { $name }, попередній ключовий кадр
a11y-key-here = { $name }, ключовий кадр тут
a11y-key-after = { $name }, наступний ключовий кадр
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
status-version = v{ $version }  alpha
status-opening = Відкриття { $path }…
status-new-shape-layer = Новий шар фігури: малюйте на ньому інструментами поряд із зображенням або додавайте фігури в таймлайні
status-open-failed = Не вдалося відкрити { $path }: { $why }
status-nothing-to-paste = Ці ключові кадри не підходять: виберіть незаблокований шар із такою самою властивістю
status-all-locked = Нічого не змінено: вибрані шари заблоковано
status-nothing-to-split = Виберіть шар, що перетинає поточний кадр, і розріжте його
status-baking = Обчислення ключових кадрів…
status-lottie = Записую анімацію…
status-lottie-done = Записано: { $name }, { $size } КБ
status-lottie-failed = Не вдалося записати анімацію: { $why }
status-bake-changed = Проєкт за цей час змінився, ключові кадри не створено: спробуйте ще раз
status-bake-failed = Ключові кадри не створено: { $why }
status-looking = Пошук файлів для імпорту…
status-nothing-to-import = Немає що імпортувати: відео, зображень або звуку не знайдено
status-items-deleted = Видалено елементів: { $n }. Скасування їх поверне
status-deleted = Видалено: { $names }. Скасування все поверне
status-importing = Читання файлів: { $n }…
status-imported = Імпортовано файлів: { $n }
status-imported-sounds = Звукових доріжок кілька: які з них чути, вибирається у вікні «{ $where }»
status-imported-film = У полях знайдено кіноплівку, pulldown прибрано; змінити це можна у вікні «{ $where }»
status-imported-layers = У файлі кілька шарів: який показувати, вибирається у вікні «{ $where }»
status-imported-multiplied = Схоже, кольори помножені на прозорість; змінити це можна у вікні «{ $where }»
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
dialog-filter-picture = Картинки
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
status-proxy = Створення проксі: { $percent } %
status-proxy-more = у черзі: { $n }
status-proxy-made = { $name } тепер показується з проксі. Рендер іде із самого файлу
status-proxy-lost = Не вдалося прочитати кадрів: { $n }
status-proxy-stopped = Створення проксі зупинено, недороблений видалено
status-proxy-failed = Не вдалося створити проксі для { $name }: { $why }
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
why-drawing-large = малюнок більший за { $n } МБ
why-drawing-packed = це стиснений SVG; спочатку розпакуйте його
why-drawing-damaged = це не файл SVG, або його пошкоджено ({ $why })
why-drawing-no-size = малюнок не має розміру
why-drawing-wide = малюнок більший за { $n } пікселів по стороні
why-drawing-shapes = у малюнку більше ніж { $n } фігур
why-drawing-empty = у ньому немає нічого, що можуть вмістити фігури
why-drawing-pdf = це не файл PDF, або його пошкоджено ({ $why })
why-drawing-locked = файл закрито паролем
why-drawing-postscript = усередині файлу немає PDF; збережіть його ще раз із вмістом PDF
why-drawing-slow = сторінка читається надто довго
why-drawing-layers = у файлі понад { $n } шарів
why-drawing-psd = це не файл PSD, або він пошкоджений ({ $why })
why-drawing-lottie = це не анімація Lottie, або вона пошкоджена ({ $why })
why-picture-too-large = { $w } × { $h } більше, ніж може намалювати відеокарта
why-too-deep = композиції вкладено занадто глибоко
why-too-many-layers = у кадрі забагато шарів
why-no-comp = цієї композиції більше немає в проєкті
why-kept = { $why }; готове лежить у { $file }
status-no-letters = Тут немає літер
text-shapes-name = { $name }, контури
text-masks-name = { $name }, маски
status-masks-plain = Маски мають один колір: обведення літер, інші кольори або маски самого тексту не перенесено

hint-select = Клацання: вибрати шар. Потягнути: пересунути. Праве клацання: що з ним зробити
hint-pen = Клацання: кут. Потягнути: плавна точка. Клацання по першій точці замкне контур
hint-pick = Клацання: взяти цей колір. Esc: лишити як було
hint-pick-objects = Клацання: додати об’єкт або прибрати. Esc: завершити вибір
hint-figure = Потягніть, щоб намалювати. На вибраному шарі із зображенням вийде маска
hint-text = Клацання: рядок тексту або правка готового. Потягнути: рамка для тексту
hint-ruler = Клацніть або потягніть: перейти до іншого часу. Shift: липне до ключів і маркерів
hint-bar = Потягнути: зсунути шар у часі. Потягнути за край: підрізати, з Alt: розтягнути разом із ключами. Shift: липне до ключів і маркерів
hint-key = Потягнути: пересунути. Shift: липне до інших ключів. Alt: розтягнути вибрані. Ctrl або Cmd: лишити копію. Праве клацання: ще
hint-ground = Потягнути: виділити ключі рамкою. Shift: додати до виділених
hint-property = Клацання: вибрати. Подвійне: виділити всі її ключі
hint-row = Клацання: вибрати. Потягнути: змінити порядок. Подвійне: ім’я. Праве: ще
hint-navigator = Потягнути: зсунути видиму частину
hint-number = Потягнути вбік: змінити число. Клацання: ввести його
hint-comp = Клацання: відкрити. Праве клацання: ще
hint-footage = Подвійне клацання: додати до композиції. Праве клацання: ще
