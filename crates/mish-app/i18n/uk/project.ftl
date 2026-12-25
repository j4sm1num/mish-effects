# SPDX-License-Identifier: GPL-3.0-only
# Projects and compositions: settings, unsaved changes, earlier versions.

unsaved-title = Зберегти зміни в { $name }?
unsaved-body = Якщо не зберегти зміни, їх буде втрачено.
unsaved-save = Зберегти
unsaved-discard = Не зберігати

copy-name = { $name } (копія)

in-use-title = { $name } відкрито в іншому вікні
in-use-body = Два вікна перезаписували б роботу одне одного. Можна відкрити копію в тому вигляді, як її востаннє збережено; сам проєкт не зміниться.
in-use-copy = Відкрити копію

unsaved-found-title = Проєкти, які так і не зберегли
unsaved-found-body = Програма закрилася раніше, ніж ці проєкти було збережено. Усе зроблене в них збереглося тут.
unsaved-found-open = Відкрити
unsaved-found-delete = Видалити
unsaved-found-sure = Видалити назавжди?
unsaved-found-later = Пізніше

versions-title = Попередні версії
versions-body = Версія відкривається як копія, а проєкт лишається як є. Збережіть копію, де забажаєте.
versions-none = Поки що жодної. Версія зберігається з кожним збереженням і під час роботи.
versions-open = Відкрити копію

comp-title-new = Нова композиція
comp-title-edit = Налаштування композиції
comp-name = Назва
comp-size = Розмір
comp-width = Ширина
comp-height = Висота
comp-rate = Частота кадрів
comp-duration = Тривалість
comp-frames = Кадрів: { $n }
comp-background = Тло
comp-start = Перший кадр
comp-start-hint = години:хвилини:секунди:кадри
comp-blur = Розмиття в русі
comp-blur-on = Розмивати шари, для яких його ввімкнено
comp-blur-angle = Кут затвора
comp-blur-phase = Фаза затвора
comp-blur-samples = Семпли

project-settings-title = Налаштування проєкту
project-depth = Глибина кольору
project-depth-8 = 8 біт
project-depth-16 = 16 біт
project-depth-32 = 32 біти
project-depth-8-note = Швидко й досить для більшості робіт.
project-depth-8-managed = Замало для лінійного світла: на темних градієнтах буде видно сходинки. Краще 16 біт.
project-depth-16-note = Плавні градієнти та світіння. Потребує вдвічі більше пам’яті.
project-depth-32-note = Зберігає те, що яскравіше за біле. Потребує вчетверо більше пам’яті.
project-colour = Керування кольором
project-colour-manage = Керувати кольором (ACES 2.0)
project-colour-space = Робочий простір кольору
project-colour-on-note = Кожен файл перетворюється зі свого колірного простору в цей, а наприкінці в простір екрана. Кольори шарів перетворюються, коли ви вмикаєте чи вимикаєте керування.
project-colour-off-note = Кольори показано такими, як у файлах.
project-mixing = Змішування
project-mixing-linear = Змішувати кольори в лінійному світлі
project-mixing-note = Прозорість, світіння й розмиття змішуються, як справжнє світло. Композиції, зроблені без цього, виглядатимуть інакше.
project-mixing-managed = З керуванням кольором це завжди так.
comp-default-name = Композиція { $n }

project-open-comp = Відкрити
project-add-to-comp = Додати до композиції
project-comp-from-footage = Нова композиція з футажу
project-rename = Перейменувати
project-add = Додати до проєкту
project-search = Пошук
project-search-clear = Очистити пошук
project-nothing-found = Нічого не знайдено
project-folder-name = Нова папка
project-sequences-title = Пронумеровані зображення
project-sequences-body = { $n ->
        [one] Ці зображення схожі на кадри одного відео.
       *[other] Ці зображення схожі на кадри кількох відео ({ $n }).
    }
project-sequences-more = і ще { $n }
project-sequences-join = { $n ->
        [one] Імпортувати як секвенцію
       *[other] Імпортувати як секвенції
    }
project-sequences-separate = Як окремі зображення
project-delete-title = Видалити елементів: { $n }?
project-delete-body = Разом із цим буде видалено шарів, які це показують: { $n }. Скасування все поверне.
project-delete-all = Видалити все

project-missing = Не знайдено файлів: { $n }
project-missing-find = Знайти…
project-fonts-missing = Не знайдено шрифтів: { $n }
project-fonts-show = Показати
project-file-missing = не знайдено
project-proxy = проксі
project-proxy-off = Показувати оригінал

footage-title = Налаштування футажу
footage-many = Файлів: { $n }
footage-many-hint = Для всіх зміниться лише те, що ви тут зміните
footage-rate-file = З файлу ({ $rate })
footage-rate-set = Задати
footage-loops = Скільки разів відтворити
footage-alpha = Прозорість
footage-alpha-straight = Пряма
footage-alpha-premultiplied = Помножена
footage-alpha-ignore = Ігнорувати
footage-fields = Черезрядкове відео
footage-fields-off = Ні
footage-fields-upper = Спершу верхнє поле
footage-fields-lower = Спершу нижнє поле
footage-pixels = Форма пікселя
footage-pixels-square = Квадратна
footage-pixels-ntsc = NTSC
footage-pixels-ntsc-wide = NTSC, широкий
footage-pixels-pal = PAL
footage-pixels-pal-wide = PAL, широкий
footage-pixels-hdv = HDV 1080
footage-pixels-dvcpro = DVCPRO HD 1080
footage-pixels-anamorphic = Анаморфна
footage-colour = Колірний простір
footage-colour-project = Як у проєкті
footage-proxy = Проксі
footage-proxy-none = Легша копія для роботи. Не вибрано
footage-proxy-choose = Вибрати…
footage-proxy-remove = Прибрати
