# SPDX-License-Identifier: GPL-3.0-only
# Проекты и композиции: настройки, несохранённые изменения, прежние версии.

unsaved-title = Сохранить изменения в { $name }?
unsaved-body = Если не сохранить, изменения пропадут.
unsaved-save = Сохранить
unsaved-discard = Не сохранять

copy-name = { $name } (копия)

in-use-title = { $name } уже открыт в другом окне
in-use-body = Два окна затирали бы работу друг друга. Можно открыть копию с последнего сохранения, сам проект не изменится.
in-use-copy = Открыть копию

unsaved-found-title = Несохранённые проекты
unsaved-found-body = Программа закрылась раньше, чем эти проекты сохранили. Всё, что в них сделано, на месте.
unsaved-found-open = Открыть
unsaved-found-delete = Удалить
unsaved-found-sure = Удалить насовсем?
unsaved-found-later = Позже

versions-title = Прежние версии
versions-body = Версия откроется копией, сам проект не изменится. Копию можно сохранить куда угодно.
versions-none = Пока ни одной. Они появляются при каждом сохранении и по ходу работы.
versions-open = Открыть копию

comp-title-new = Новая композиция
comp-title-edit = Настройки композиции
comp-name = Имя
comp-size = Размер
comp-width = Ширина
comp-height = Высота
comp-rate = Частота кадров
comp-duration = Длительность
comp-frames = { $n ->
        [one] { $n } кадр
        [few] { $n } кадра
       *[many] { $n } кадров
    }
comp-background = Фон
comp-start = Первый кадр
comp-start-hint = часы:минуты:секунды:кадры
comp-blur = Размытие движения
comp-blur-on = Размывать слои, у которых оно включено
comp-blur-angle = Угол затвора
comp-blur-phase = Фаза затвора
comp-blur-samples = Сэмплов, не меньше

project-settings-title = Настройки проекта
project-depth = Глубина цвета
project-depth-8 = 8 бит
project-depth-16 = 16 бит
project-depth-32 = 32 бита
project-depth-8-note = Быстро, и для большей части работы хватает.
project-depth-8-managed = Для линейного света грубо: на тёмных градиентах будут ступени. Лучше 16 бит.
project-depth-16-note = Плавные градиенты и свечения. Памяти нужно вдвое больше.
project-depth-32-note = Сохраняет то, что ярче белого. Памяти нужно вчетверо больше.
project-colour = Управление цветом
project-colour-manage = Управлять цветом (ACES 2.0)
project-colour-space = Рабочее пространство
project-colour-on-note = Каждый файл переводится из своего пространства в это, а в конце в пространство экрана. При включении и выключении цвета слоёв пересчитываются.
project-colour-off-note = Цвета показываются такими, какие они в файлах.
project-mixing = Смешивание
project-mixing-linear = Смешивать цвета в линейном свете
project-mixing-note = Прозрачность, свечения и размытие складываются как свет. Готовые композиции станут выглядеть иначе.
project-mixing-managed = При управлении цветом это всегда так.
comp-default-name = Композиция { $n }

project-open-comp = Открыть
project-add-to-comp = Добавить в композицию
project-comp-from-footage = Новая композиция из футажа
project-rename = Переименовать
project-add = Добавить в проект
project-search = Поиск
project-search-clear = Очистить поиск
project-nothing-found = Ничего не найдено
project-folder-name = Новая папка
drawing-shape = Фигура
drawing-clip = Обрезка
drawing-picture = Картинка
drawing-pattern = Узор
drawing-parts = части
drawing-not-footage = такой файл становится композицией со слоями и заменить собой футаж не может; импортируйте его
drawing-missed-title = Перенеслось не всё
drawing-missed-body = Слои здесь вмещают не всё, что есть в файле. Остальное уже в композиции.
drawing-missed-times = { $n ->
        [one] { $n } раз
        [few] { $n } раза
       *[many] { $n } раз
    }.
drawing-missed-at = Первый раз: «{ $name }».
drawing-left-text = Текст пришёл контурами: текстовые слои расположили бы его иначе
drawing-left-font = Шрифта нет на этом компьютере: текст пришёл контурами другого шрифта
drawing-left-picture = Картинки, которых нет в самом файле или которые не читаются, пропущены
drawing-left-pattern = То, что закрашено узором из слишком многих частей, пропущено
drawing-left-mask = Маску не удалось сохранить, поэтому видно то, что она скрывала
drawing-left-filter = Фильтры, которые здесь не повторит ни один эффект, пропущены
drawing-left-light = В файле цвета где-то смешиваются как свет, а здесь обычным образом, поэтому они немного отличаются
drawing-left-group-opacity = Прозрачная группа стала несколькими слоями, каждый прозрачен сам по себе
drawing-left-group-blend = Группа с режимом наложения стала несколькими слоями, каждый накладывается сам по себе
drawing-left-isolation = То, что накладывалось только внутри своей группы, теперь накладывается и на то, что под ней
drawing-left-focal-point = Радиальный градиент со смещённым бликом теперь начинается из центра
drawing-left-spread = Повторяющийся градиент теперь продолжается последним цветом
drawing-left-stretched-line = Овальный градиент на обводке стал круглым
drawing-left-dashes = Из пунктира с разными штрихами повторяются только первый штрих и первый промежуток
drawing-left-clip = Обрезку не удалось сохранить, поэтому видно то, что она отсекала
drawing-left-pages = Взята только первая страница
drawing-left-shading = Градиент такого вида, какого у фигур здесь нет, пришёл картинкой
drawing-left-knockout = То, что вырезало в группе лежащее под ним, теперь лежит поверх
drawing-left-adjustment = Слои, которые меняют цвета лежащих под ними, пропущены
drawing-left-style = Стили слоёв, например тени и обводки, пропущены
drawing-left-range = То, что было видно только на тёмных или светлых местах, теперь видно везде
drawing-left-through = Группа, слои которой накладывались на лежащее под ней, теперь накладывается целиком
drawing-left-inside = Заливка слоя была ослаблена так, что в его режиме наложения здесь это выглядит иначе
drawing-left-lettering = Текст пришёл картинкой: текстовый слой расположил бы его иначе
drawing-left-typeface = Шрифта нет на этом компьютере: текст пришёл картинкой
drawing-left-painted = Фигура или заливка из нескольких цветов пришла картинкой
drawing-left-unpainted = Заливка, пикселей которой в файле нет, пропущена
drawing-left-unknown = То, что здесь не читается, например камера или звук, пропущено
drawing-left-expression = У значений, которые считают выражения, остались только ключи
drawing-left-animator = Текст, который движется по буквам или по контуру, стал обычным текстом
drawing-left-depth = Слои, повёрнутые в пространстве, лежат плоско
drawing-left-skew = Наклонённые слои стоят прямо
drawing-left-paint-blend = Заливки и обводки со своим режимом наложения просто лежат поверх
drawing-left-other-font = Шрифта нет на этом компьютере: текст набран другим
lottie-lost-title = В анимацию вошло не всё
lottie-lost-body = Для части того, что есть в композиции, в этом формате нет места. Остальное в файле.
lottie-lost-expression = У выражений, которые не удалось посчитать, остались только ключи
lottie-lost-space = Камеры, свет и модели пропущены, а слои в пространстве лежат плоско
lottie-lost-film = Видео и секвенции пропущены
lottie-lost-picture = Картинки, которые не читаются или которых не покажут плееры, пропущены
lottie-lost-sound = Звук пропущен
lottie-lost-effect = Эффекты, которых не рисуют плееры, пропущены
lottie-lost-adjustment = Корректирующие слои пропущены
lottie-lost-blending = Режимы наложения, которых нет в формате, стали обычными
lottie-lost-feather = Мягкие края масок стали резкими
lottie-lost-mask-mode = Маски, соединённые способом, которого нет в формате, просто складываются
lottie-lost-motion-blur = Размытие в движении пропущено
lottie-lost-emoji = Буквы-картинки, например эмодзи, пропущены
lottie-lost-forms = Что-то слишком часто меняет форму: своя форма есть не у каждого кадра
project-sequences-title = Пронумерованные изображения
project-sequences-body = Похоже, это кадры видео. Найдено секвенций: { $n }.
project-sequences-more = и ещё { $n }
project-sequences-join = { $n ->
        [one] Импортировать секвенцию
       *[other] Импортировать секвенции
    }
project-sequences-separate = Отдельными картинками
project-delete-title = Удалить { $n ->
        [one] { $n } элемент
        [few] { $n } элемента
       *[many] { $n } элементов
    }?
project-delete-body = { $n ->
        [one] Вместе с этим удалится { $n } слой, который это показывает.
        [few] Вместе с этим удалятся { $n } слоя, которые это показывают.
       *[many] Вместе с этим удалятся { $n } слоёв, которые это показывают.
    } Отмена вернёт всё обратно.
project-delete-all = Удалить всё

project-missing = Не найдено файлов: { $n }
project-missing-find = Найти…
project-fonts-missing = Не найдено шрифтов: { $n }
project-fonts-show = Показать
project-file-missing = не найден
project-proxy = прокси
project-proxy-off = Показывать оригинал

footage-title = Настройки футажа
footage-many = Файлов: { $n }
footage-many-hint = Для всех изменится только то, что вы здесь поменяете
footage-rate-file = Из файла ({ $rate })
footage-rate-set = Своя
footage-loops = Сколько раз проиграть
footage-sounds = Звуковые дорожки
footage-sound-track = Дорожка { $n }
footage-sound-mono = моно
footage-sound-stereo = стерео
footage-sound-channels = каналов: { $n }
footage-sound-unreadable = не читается
footage-sounds-heard = Звучит дорожек: { $n } из { $all }
footage-layer = Слой файла
footage-layer-usual = Обычная картинка
footage-alpha = Прозрачность
footage-alpha-straight = Прямая
footage-alpha-premultiplied = Умноженная
footage-alpha-ignore = Не учитывать
footage-fields = Чересстрочное видео
footage-fields-off = Нет
footage-fields-upper = Сначала верхнее поле
footage-fields-lower = Сначала нижнее поле
footage-film = Киноплёнка в видео (pulldown)
footage-film-off = Оставить как есть
footage-film-from = Убрать, начало с кадра { $n }
footage-pixels = Форма пикселя
footage-pixels-square = Квадратный
footage-pixels-ntsc = NTSC
footage-pixels-ntsc-wide = NTSC широкий
footage-pixels-pal = PAL
footage-pixels-pal-wide = PAL широкий
footage-pixels-hdv = HDV 1080
footage-pixels-dvcpro = DVCPRO HD 1080
footage-pixels-anamorphic = Анаморфный
footage-colour = Цветовое пространство
footage-colour-project = Как в проекте
footage-proxy = Прокси
footage-proxy-none = Лёгкая копия для работы. Не выбрана
footage-proxy-choose = Выбрать…
footage-proxy-remove = Убрать
