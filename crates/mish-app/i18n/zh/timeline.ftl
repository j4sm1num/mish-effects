# SPDX-License-Identifier: GPL-3.0-only
# The timeline, the graph editor and everything about layers.

fps = { $rate } fps

layers-count = { $n } 个图层

timeline-layer-name = 图层名称
timeline-type = 类型
timeline-search = 查找图层和属性
timeline-split-how = 请选择一个跨越当前帧的图层
timeline-snap-on = 吸附已开启（按住主修饰键可自由拖动）
timeline-snap-off = 吸附已关闭（按住主修饰键可吸附）
timeline-waveform = 波形
timeline-work-area = 工作区域：拖动以设置预览和渲染的范围
timeline-keyframes = { $n } 个关键帧
timeline-hide-shy = 从列表中隐藏消隐图层
timeline-motion-blur = 运动模糊，用于已开启该功能的图层
timeline-show-switches = 显示图层开关
timeline-show-modes = 显示混合模式、遮罩和父级
timeline-show-times = 显示每个图层的绘制用时
profile-ms = { $n } 毫秒
profile-cpu = 准备（解码、文本、路径）：{ $time }
profile-gpu = 绘制：{ $time }
profile-total = 所有图层，不使用缓存：{ $time }
profile-error = 未测量：{ $why }
a11y-layer-time = { $name }: { $time }
timeline-stopwatch = 动画：在此处添加关键帧，或移除所有关键帧
timeline-graph-on = 显示图表编辑器
timeline-graph-off = 显示图层条

graph-value = 值
graph-speed = 速度
graph-fit = 适合
graph-fit-tip = 使所选关键帧或全部关键帧适合视图
graph-auto-height = 自动高度
graph-auto-height-tip = 使所有曲线保持可见（滚动可移动数值，按住 Alt 滚动可缩放）
graph-empty = 选择一个属性或带有关键帧的图层以查看其曲线

null-default-name = 空对象 { $n }

adjustment-default-name = 调整图层 { $n }

solid-default-name = 纯色 { $n }
shape-default-name = 形状图层 { $n }
shape-numbered = { $name } { $n }
shape-group = 组
shape-rectangle = 矩形
shape-ellipse = 椭圆
shape-polygon = 多边形
shape-star = 星形
shape-path = 路径
shape-fill = 填充
shape-stroke = 描边
shape-visible = 可见
shape-corners = 形状
shape-paint = 着色
shape-paint-color = 颜色
shape-paint-linear = 线性渐变
shape-paint-radial = 径向渐变
shape-rule = 重叠部分
shape-rule-non-zero = 填充
shape-rule-even-odd = 交替填充
shape-cap = 端点
shape-cap-butt = 平头
shape-cap-round = 圆头
shape-cap-square = 方头
shape-join = 拐角
shape-join-miter = 尖角
shape-join-round = 圆角
shape-join-bevel = 斜角
shape-width = 宽度
shape-width-even = 均匀
shape-width-taper = 锥形
shape-width-wave = 波浪
shape-width-both = 锥形加波浪
shape-trim = 修剪路径
shape-trim-order = 路径
shape-trim-each = 各自单独
shape-trim-row = 依次进行
shape-repeat = 中继器
shape-copies = 副本位于
shape-copies-below = 原始之下
shape-copies-above = 原始之上
shape-merge = 合并路径
shape-merge-mode = 结果
shape-merge-add = 相加
shape-merge-subtract = 第一个减去其余
shape-merge-intersect = 全部重叠之处
shape-merge-exclude = 不重叠之处
shape-merge-merge = 原样合在一起
shape-offset = 位移路径
shape-round-corners = 圆角
shape-zig-zag = Z 字形
shape-new-points = 新点
shape-new-corner = 角点
shape-new-smooth = 平滑
shape-pucker = 收缩和膨胀
shape-twist = 扭转
shape-wiggle-path = 摆动路径
shape-wiggle-transform = 摆动变换

mask-name = 蒙版
mask-new = 新建蒙版
mask-mode = 蒙版模式
mask-inverted = 反转
mask-none = 无
mask-add = 相加
mask-subtract = 相减
mask-intersect = 交集
mask-lighten = 变亮
mask-darken = 变暗
mask-difference = 差值

part-rename = 重命名
part-up = 上移
part-down = 下移
part-top = 移到顶部
part-bottom = 移到底部
part-add = 添加
part-closed = 闭合路径
part-corner = 角点
part-smooth = 平滑
part-delete-vertices = 删除顶点

layer-solid = 纯色
layer-footage = 素材
layer-comp = 合成
layer-null = 空对象
layer-shape = 形状
layer-text = 文本
layer-camera = 摄像机
layer-light = 灯光
layer-model = 3D 模型

switch-video = 视频
switch-sound = 声音
switch-solo = 独奏：只显示和播放独奏图层
switch-shy = 消隐：上方的按钮会从列表中隐藏此类图层
switch-collapse = 折叠：内部图层保持其质量，并与外部图层混合
switch-motion-blur = 运动模糊
switch-adjustment = 调整图层：改变下方的内容，而不是遮盖它
switch-guide = 参考图层：在此可见，但不会导出
switch-lock = 锁定

stretch-title = 时间伸缩
stretch-factor = 伸缩系数
stretch-length = 持续 { $n } 秒
stretch-hold = 保持不动的位置
stretch-hold-start = 图层的起点
stretch-hold-now = 当前帧
stretch-hold-end = 图层的终点
stretch-ok = 伸缩

precompose-default-name = 预合成 { $n }
precompose-title = 预合成
precompose-what = 移入新合成的内容
precompose-layers = 图层及其所有设置
precompose-layers-hint = 关键帧、模式和遮罩会一同移动。新合成的大小和长度与当前合成相同。
precompose-source = 仅限源
precompose-source-hint = 适用于单个图层：其关键帧和设置保留在此处。新合成的大小和长度与源相同。
precompose-open = 打开新合成
precompose-ok = 预合成

marker-comment = 注释
marker-length = 长度
marker-delete = 删除标记

column-none = 无
column-blend = 混合模式
column-matte = 轨道遮罩
column-parent = 父级
column-source = 替换源

source-none = 没有可供选择的素材或合成

column-label = 标签

blend-preserve = 保留基础透明度
blend-preserve-tip = 图层只在下方图层不透明的地方显示

matte-alpha = Alpha
matte-luma = 亮度
matte-inverted = 反转
matte-alpha-inverted = Alpha，反转
matte-luma-inverted = 亮度，反转

label-none = 无标签
label-red = 红色
label-orange = 橙色
label-yellow = 黄色
label-green = 绿色
label-teal = 青色
label-blue = 蓝色
label-purple = 紫色
label-pink = 粉色
label-select = 选择带此标签的图层

blend-normal = 正常
blend-dissolve = 溶解
blend-dancing-dissolve = 动态抖动溶解
blend-darken = 变暗
blend-multiply = 相乘
blend-color-burn = 颜色加深
blend-classic-color-burn = 经典颜色加深
blend-linear-burn = 线性加深
blend-darker-color = 较深的颜色
blend-add = 相加
blend-lighten = 变亮
blend-screen = 屏幕
blend-color-dodge = 颜色减淡
blend-classic-color-dodge = 经典颜色减淡
blend-linear-dodge = 线性减淡
blend-lighter-color = 较浅的颜色
blend-overlay = 叠加
blend-soft-light = 柔光
blend-hard-light = 强光
blend-linear-light = 线性光
blend-vivid-light = 亮光
blend-pin-light = 点光
blend-hard-mix = 纯色混合
blend-difference = 差值
blend-classic-difference = 经典差值
blend-exclusion = 排除
blend-subtract = 相减
blend-divide = 相除
blend-hue = 色相
blend-saturation = 饱和度
blend-color = 颜色
blend-luminosity = 发光度
blend-stencil-alpha = 模板 Alpha
blend-stencil-luma = 模板亮度
blend-silhouette-alpha = 轮廓 Alpha
blend-silhouette-luma = 轮廓亮度
blend-alpha-add = Alpha 添加
blend-luminescent-premul = 冷光预乘
