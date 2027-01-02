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
comp-blur-samples = Семплів, не менше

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
drawing-shape = Фігура
drawing-clip = Обрізка
drawing-picture = Зображення
drawing-pattern = Візерунок
drawing-parts = частини
drawing-not-footage = такий файл стає композицією із шарами й не може замінити собою футаж; імпортуйте його
drawing-missed-title = Перенеслося не все
drawing-missed-body = Шари тут вміщують не все, що є у файлі. Решта вже в композиції.
drawing-missed-times = { $n ->
        [one] { $n } раз
        [few] { $n } рази
        [many] { $n } разів
       *[other] { $n } раза
    }.
drawing-missed-at = Уперше: «{ $name }».
drawing-left-text = Текст прийшов контурами: текстові шари розташували б його інакше
drawing-left-font = Шрифту немає на цьому комп’ютері: текст прийшов контурами іншого шрифту
drawing-left-picture = Зображення, яких немає в самому файлі або які не читаються, пропущено
drawing-left-pattern = Те, що зафарбовано візерунком із надто багатьох частин, пропущено
drawing-left-mask = Маску не вдалося зберегти, тому видно те, що вона приховувала
drawing-left-filter = Фільтри, які тут не повторить жоден ефект, пропущено
drawing-left-light = У файлі кольори десь змішуються як світло, а тут звичайним чином, тому вони трохи відрізняються
drawing-left-group-opacity = Прозора група стала кількома шарами, кожен прозорий сам по собі
drawing-left-group-blend = Група з режимом накладання стала кількома шарами, кожен накладається сам по собі
drawing-left-isolation = Те, що накладалося лише всередині своєї групи, тепер накладається й на те, що під нею
drawing-left-focal-point = Радіальний градієнт зі зміщеним відблиском тепер починається із середини
drawing-left-spread = Градієнт, що повторюється, тепер продовжується останнім кольором
drawing-left-stretched-line = Овальний градієнт на обведенні став круглим
drawing-left-dashes = Зі штрихів різної довжини повторюються лише перший штрих і перший проміжок
drawing-left-clip = Обрізку не вдалося зберегти, тому видно те, що вона відтинала
drawing-left-pages = Узято лише першу сторінку
drawing-left-shading = Градієнт такого виду, якого фігури тут не мають, прийшов картинкою
drawing-left-knockout = Те, що вирізало в групі розташоване під ним, тепер лежить поверх
drawing-left-adjustment = Шари, які змінюють кольори тих, що під ними, пропущено
drawing-left-style = Стилі шарів, наприклад тіні та обведення, пропущено
drawing-left-range = Те, що було видно лише на темних або світлих місцях, тепер видно всюди
drawing-left-through = Група, шари якої накладалися на те, що під нею, тепер накладається цілою
drawing-left-inside = Заливку шару було послаблено так, що в його режимі накладання тут це виглядає інакше
drawing-left-lettering = Текст прийшов картинкою: текстовий шар розташував би його інакше
drawing-left-typeface = Шрифту немає на цьому комп’ютері: текст прийшов картинкою
drawing-left-painted = Фігура або заливка з кількох кольорів прийшла картинкою
drawing-left-unpainted = Заливку, пікселів якої у файлі немає, пропущено
drawing-left-unknown = Те, що тут не читається, наприклад камеру чи звук, пропущено
drawing-left-expression = У значень, які обчислюють вирази, залишилися тільки ключові кадри
drawing-left-animator = Текст, що рухається по літерах або вздовж контуру, став звичайним текстом
drawing-left-depth = Шари, повернуті в просторі, лежать пласко
drawing-left-skew = Нахилені шари стоять прямо
drawing-left-paint-blend = Заливки й обведення з власним режимом накладання просто лежать зверху
drawing-left-other-font = Шрифту немає на цьому комп’ютері: текст набрано іншим
lottie-lost-title = До анімації увійшло не все
lottie-lost-body = Для частини того, що є в композиції, у цьому форматі немає місця. Решта у файлі.
lottie-lost-expression = У виразів, які не вдалося обчислити, залишилися тільки ключові кадри
lottie-lost-space = Камери, світло й моделі пропущено, а шари в просторі лежать пласко
lottie-lost-film = Відео та секвенції пропущено
lottie-lost-picture = Зображення, які не читаються або яких не покажуть плеєри, пропущено
lottie-lost-sound = Звук пропущено
lottie-lost-effect = Ефекти, яких не малюють плеєри, пропущено
lottie-lost-adjustment = Коригувальні шари пропущено
lottie-lost-blending = Режими накладання, яких немає у форматі, стали звичайними
lottie-lost-feather = М’які краї масок стали різкими
lottie-lost-mask-mode = Маски, поєднані способом, якого немає у форматі, просто додаються
lottie-lost-motion-blur = Розмиття в русі пропущено
lottie-lost-emoji = Літери-картинки, наприклад емодзі, пропущено
lottie-lost-forms = Щось надто часто змінює форму: своя форма є не в кожного кадру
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
footage-sounds = Звукові доріжки
footage-sound-track = Доріжка { $n }
footage-sound-mono = моно
footage-sound-stereo = стерео
footage-sound-channels = каналів: { $n }
footage-sound-unreadable = не читається
footage-sounds-heard = Звучить доріжок: { $n } з { $all }
footage-layer = Шар файлу
footage-layer-usual = Звичайна картинка
footage-alpha = Прозорість
footage-alpha-straight = Пряма
footage-alpha-premultiplied = Помножена
footage-alpha-ignore = Ігнорувати
footage-fields = Черезрядкове відео
footage-fields-off = Ні
footage-fields-upper = Спершу верхнє поле
footage-fields-lower = Спершу нижнє поле
footage-film = Кіноплівка у відео (pulldown)
footage-film-off = Залишити як є
footage-film-from = Прибрати, початок з кадру { $n }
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
