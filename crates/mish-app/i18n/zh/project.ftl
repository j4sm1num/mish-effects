# SPDX-License-Identifier: GPL-3.0-only
# Projects and compositions: settings, unsaved changes, earlier versions.

unsaved-title = 是否保存对 { $name } 的更改？
unsaved-body = 如果不保存，您的更改将会丢失。
unsaved-save = 保存
unsaved-discard = 不保存

copy-name = { $name }（副本）

in-use-title = { $name } 已在另一个窗口中打开
in-use-body = 两个窗口会互相覆盖对方的工作。您可以打开上次保存时的副本；项目本身保持不变。
in-use-copy = 打开副本

unsaved-found-title = 从未保存过的项目
unsaved-found-body = 程序在这些项目保存之前关闭了。其中完成的一切都在这里。
unsaved-found-open = 打开
unsaved-found-delete = 删除
unsaved-found-sure = 永久删除？
unsaved-found-later = 稍后

versions-title = 较早的版本
versions-body = 版本会以副本形式打开，项目保持不变。您可以将副本保存到任意位置。
versions-none = 还没有任何版本。每次保存时以及在您工作期间都会保留一个。
versions-open = 打开副本

comp-title-new = 新建合成
comp-title-edit = 合成设置
comp-name = 名称
comp-size = 大小
comp-width = 宽度
comp-height = 高度
comp-rate = 帧速率
comp-duration = 持续时间
comp-frames = { $n } 帧
comp-background = 背景
comp-start = 第一帧
comp-start-hint = 时:分:秒:帧
comp-blur = 运动模糊
comp-blur-on = 对已开启运动模糊的图层进行模糊
comp-blur-angle = 快门角度
comp-blur-phase = 快门相位
comp-blur-samples = 最少采样数

project-settings-title = 项目设置
project-depth = 颜色深度
project-depth-8 = 8 位
project-depth-16 = 16 位
project-depth-32 = 32 位
project-depth-8-note = 速度快，足以应付大多数工作。
project-depth-8-managed = 对线性光来说过于粗糙：暗部渐变会出现色阶。16 位更好。
project-depth-16-note = 渐变和发光更平滑。占用两倍内存。
project-depth-32-note = 保留比白色更亮的内容。占用四倍内存。
project-colour = 颜色管理
project-colour-manage = 管理颜色 (ACES 2.0)
project-colour-space = 工作色彩空间
project-colour-on-note = 每个文件先从自身的色彩空间转换到此空间，最后转换到屏幕的色彩空间。开启或关闭此选项时，图层颜色也会随之转换。
project-colour-off-note = 颜色按文件中的原样显示。
project-mixing = 混合
project-mixing-linear = 在线性光中混合颜色
project-mixing-note = 透明度、发光和模糊会像光一样混合。未使用此选项制作的合成看起来会有所不同。
project-mixing-managed = 使用颜色管理时始终如此。
comp-default-name = 合成 { $n }

project-open-comp = 打开
project-add-to-comp = 添加到合成
project-comp-from-footage = 从素材新建合成
project-rename = 重命名
project-add = 添加到项目
project-search = 搜索
project-search-clear = 清除搜索
project-nothing-found = 未找到任何内容
project-folder-name = 新建文件夹
drawing-shape = 形状
drawing-clip = 剪切
drawing-picture = 图片
drawing-pattern = 图案
drawing-parts = 部件
drawing-not-footage = 此文件会成为带图层的合成，不能替换素材；请导入它
drawing-missed-title = 并非所有内容都已转入
drawing-missed-body = 这里的图层容纳不下文件中的所有内容。其余部分已在合成中。
drawing-missed-times = { $n } 次。
drawing-missed-at = 首次出现在“{ $name }”。
drawing-left-text = 文本以轮廓形式转入：文本图层的排布会与原来不同
drawing-left-font = 此计算机上缺少某个字体：其文本以另一字体的轮廓形式转入
drawing-left-picture = 不在文件内或无法读取的图片已略过
drawing-left-pattern = 用部件过多的图案填充的内容已略过
drawing-left-mask = 有一个蒙版无法保留，因此被它隐藏的内容会显示出来
drawing-left-filter = 此处没有效果可以重现的滤镜已略过
drawing-left-light = 文件中有些颜色按光线方式混合，而此处按通常方式混合，因此略有不同
drawing-left-group-opacity = 一个透明的组变成了多个图层，各自透明
drawing-left-group-blend = 一个带混合模式的组变成了多个图层，各自混合
drawing-left-isolation = 原本只在组内混合的内容，现在也会与组下方的内容混合
drawing-left-focal-point = 亮点偏离中心的径向渐变现在从中心开始
drawing-left-spread = 重复的渐变现在以最后一种颜色延续
drawing-left-stretched-line = 描边上的椭圆渐变现在是圆形的
drawing-left-dashes = 长度不一的虚线只重复第一段虚线和第一个间隔
drawing-left-clip = 有一处剪切无法保留，因此被它切掉的内容会显示出来
drawing-left-pages = 只导入了第一页
drawing-left-shading = 这里的形状没有的一种渐变已作为图片导入
drawing-left-knockout = 组内原本镂空其下方内容的对象，现在盖在其上方
drawing-left-adjustment = 改变下方图层颜色的图层已略去
drawing-left-style = 阴影、描边等图层样式已略去
drawing-left-range = 原本只在暗处或亮处可见的内容现在处处可见
drawing-left-through = 原本让其中图层与下方内容混合的组，现在作为整体混合
drawing-left-inside = 图层的填充被减淡，而在其混合模式下此处的显示有所不同
drawing-left-lettering = 文本以图片形式导入：文本图层的排版会有所不同
drawing-left-typeface = 此电脑上没有某个字体：其文本以图片形式导入
drawing-left-painted = 有多种颜色的形状或填充以图片形式导入
drawing-left-unpainted = 文件中没有像素的填充已略去
project-sequences-title = 带编号的图片
project-sequences-body = { $n ->
        [1] 这些图片看起来像一段视频的帧。
       *[other] 这些图片看起来像 { $n } 段视频的帧。
    }
project-sequences-more = 以及另外 { $n } 个
project-sequences-join = { $n ->
       *[other] 导入为序列
    }
project-sequences-separate = 作为单独的图片
project-delete-title = 删除 { $n } 项？
project-delete-body = 有 { $n } 个图层显示了您要删除的内容，也将一并删除。撤销可全部恢复。
project-delete-all = 全部删除

project-missing = 缺少 { $n } 个文件
project-missing-find = 查找…
project-fonts-missing = 缺少 { $n } 种字体
project-fonts-show = 显示
project-file-missing = 缺失
project-proxy = 代理
project-proxy-off = 使用原始文件

footage-title = 素材设置
footage-many = { $n } 个文件
footage-many-hint = 只有您在此处更改的内容会应用于全部文件
footage-rate-file = 来自文件（{ $rate }）
footage-rate-set = 设定
footage-loops = 播放次数
footage-sounds = 音轨
footage-sound-track = 音轨 { $n }
footage-sound-mono = 单声道
footage-sound-stereo = 立体声
footage-sound-channels = { $n } 声道
footage-sound-unreadable = 无法读取
footage-sounds-heard = 播放的音轨：{ $n } / { $all }
footage-layer = 文件中的图层
footage-layer-usual = 默认画面
footage-alpha = 透明度
footage-alpha-straight = 直接
footage-alpha-premultiplied = 预乘
footage-alpha-ignore = 忽略
footage-fields = 隔行视频
footage-fields-off = 否
footage-fields-upper = 高场优先
footage-fields-lower = 低场优先
footage-film = 视频中的胶片（下拉）
footage-film-off = 保持原样
footage-film-from = 去除，从第 { $n } 帧开始
footage-pixels = 像素形状
footage-pixels-square = 方形
footage-pixels-ntsc = NTSC
footage-pixels-ntsc-wide = NTSC 宽屏
footage-pixels-pal = PAL
footage-pixels-pal-wide = PAL 宽屏
footage-pixels-hdv = HDV 1080
footage-pixels-dvcpro = DVCPRO HD 1080
footage-pixels-anamorphic = 变形
footage-colour = 色彩空间
footage-colour-project = 与项目相同
footage-proxy = 代理
footage-proxy-none = 供工作使用的较轻副本。尚未选择
footage-proxy-choose = 选择…
footage-proxy-remove = 移除
