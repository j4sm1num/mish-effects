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
comp-blur-samples = 采样数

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
footage-alpha = 透明度
footage-alpha-straight = 直接
footage-alpha-premultiplied = 预乘
footage-alpha-ignore = 忽略
footage-fields = 隔行视频
footage-fields-off = 否
footage-fields-upper = 高场优先
footage-fields-lower = 低场优先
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
