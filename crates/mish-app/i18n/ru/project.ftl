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
footage-alpha = Прозрачность
footage-alpha-straight = Прямая
footage-alpha-premultiplied = Умноженная
footage-alpha-ignore = Не учитывать
footage-fields = Чересстрочное видео
footage-fields-off = Нет
footage-fields-upper = Сначала верхнее поле
footage-fields-lower = Сначала нижнее поле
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
