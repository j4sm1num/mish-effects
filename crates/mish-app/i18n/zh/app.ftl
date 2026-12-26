# SPDX-License-Identifier: GPL-3.0-only
# The window itself: menus, buttons, the status bar, file dialogs, units.

app-name = MISH Effects

untitled = 未命名

menu-file = 文件
menu-edit = 编辑
menu-tools = 工具
menu-comp = 合成
menu-layer = 图层
menu-switches = 开关
menu-layer-time = 时间
menu-anim = 动画
menu-view = 视图
menu-time = 时间
menu-window = 窗口
menu-workspace = 工作区
menu-help = 帮助

a11y-stopwatch = 为 { $name } 设置动画
a11y-expression = { $name } 的表达式
a11y-expression-value = { $name } 的表达式结果：{ $value }
a11y-rename = { $name } 的新名称
a11y-layer-control = { $what }: { $name }
a11y-marker = 第 { $frame } 帧的标记
a11y-expand = 显示 { $name } 的属性
a11y-keyframe = { $name } 在第 { $frame } 帧的关键帧
a11y-handle-in = { $name } 在第 { $frame } 帧的传入手柄
a11y-handle-out = { $name } 在第 { $frame } 帧的传出手柄
a11y-resize = 调整 { $name } 的大小（{ $where }）
a11y-resize-box = { $name } 的文本框（{ $where }）
a11y-write-text = 查看器中的文本
a11y-rotate = 旋转 { $name }（{ $where }）
a11y-path-key = { $name } 在第 { $frame } 帧的路径关键帧
a11y-tangent-in = { $name } 在第 { $frame } 帧的传入切线
a11y-tangent-out = { $name } 在第 { $frame } 帧的传出切线
a11y-vertex = { $name } 的顶点 { $n }
a11y-vertex-in = { $name } 的顶点 { $n } 的传入切线
a11y-vertex-soft = { $name } 的顶点 { $n } 的柔和度
a11y-vertex-out = { $name } 的顶点 { $n } 的传出切线

tip-unsaved = 未保存的更改

status-recovered = 已从日志恢复 { $n } 项未保存的更改{ $skipped ->
        [0] {""}
       *[other] （{ $skipped } 项无法应用）
    }
status-undone = 已撤销：{ $what }
status-redone = 已重做：{ $what }
status-saved = 已保存 { $path }
status-save-failed = 无法保存：{ $why }
status-saving = 正在保存 { $path }…
status-save-in-use = 未保存：{ $path } 已在另一个窗口中打开
status-journal-failed = 崩溃日志不可用：{ $why }
status-software-gpu = 软件渲染，未找到硬件 GPU · { $adapter }
status-no-gpu = 没有 GPU 渲染器
status-no-sound = 无声播放：{ $why }
status-no-media = 无法显示素材：缺少媒体助手
status-version = v{ $version }  pre-alpha
status-opening = 正在打开 { $path }…
status-new-shape-layer = 新形状图层：用画面旁的工具在上面绘制，或在时间轴中添加形状
status-open-failed = 无法打开 { $path }：{ $why }
status-nothing-to-paste = 这些关键帧不适用：请选择具有相同属性且未锁定的图层
status-all-locked = 未做任何更改：所选图层已锁定
status-nothing-to-split = 请选择一个跨越当前帧的图层，然后将其拆分
status-baking = 正在计算关键帧…
status-bake-changed = 项目在此期间已更改，未创建关键帧：请重试
status-bake-failed = 未创建关键帧：{ $why }
status-looking = 正在查找要导入的文件…
status-nothing-to-import = 没有可导入的内容：没有视频、图像或音频文件
status-items-deleted = 已删除 { $n } 项。撤销可将其恢复
status-importing = 正在读取 { $n } 个文件…
status-imported = 已导入 { $n } 个文件
status-import-failed = 无法导入 { $n } 个文件：{ $why }

drop-hint = 拖放到此处以导入或打开项目

button-close = 关闭
button-cancel = 取消
button-ok = 确定
button-save = 保存
button-replace = 替换

size-kb = { $n } KB

ago-now = 刚刚
ago-minutes = { $n } 分钟前
ago-hours = { $n } 小时前
ago-days = { $n } 天前

dialog-open-title = 打开项目
dialog-save-title = 保存项目
dialog-import-title = 导入文件
dialog-import-folder-title = 导入文件夹
dialog-export-title = 导出合成
dialog-filter-project = MISH 项目
dialog-filter-media = 视频、图像和音频文件
dialog-filter-all = 所有文件

unit-seconds = {" "}秒

size-hd = Full HD
size-uhd = 4K UHD
size-720 = HD 720
size-square = 正方形
size-vertical = 竖屏 9:16
size-4-5 = 竖幅 4:5
size-custom = 自定义

size-mb = { $n } MB
size-gb = { $n } GB

dialog-replace-title = 选择文件
dialog-find-title = 在哪里查找缺失的文件
dialog-table-title = 选择 LUT
dialog-filter-table = LUT 文件
dialog-collect-title = 项目文件夹放在哪里

status-replaced = 文件已替换
status-finding = 正在查找缺失的文件…
status-found = 已找到 { $all } 个缺失文件中的 { $n } 个
status-collecting = 正在复制文件：{ $percent } %
status-collected = 已复制 { $n } 个文件，{ $size }：{ $path }
status-collect-missing = 未找到 { $n } 个文件
status-collect-stopped = 已停止复制，新文件夹已移除
status-collect-failed = 项目未能收集：{ $why }

# Why something did not work: put after a colon, so without a capital and a full stop.
why-not-found = 找不到文件或文件夹
why-denied = 没有访问权限
why-disk-full = 磁盘空间已满
why-read-only = 磁盘为只读
why-damaged = 这不是 MISH 项目，或文件已损坏 ({ $detail })
why-newer = 它是用更新版本的 MISH Effects 保存的
why-too-large = 文件过大
why-no-device = 没有声音输出设备
why-device-rate = 声音设备以 { $rate } Hz 运行，不受支持
why-helper-missing = 缺少读取媒体的程序组件，请重新安装程序
why-helper-other = 读取媒体的程序组件版本不一致，请重新安装程序
why-helper-stopped = 读取媒体时意外中断
why-file-crashes = 此文件会使解码器崩溃，已跳过
why-too-slow = 读取时间超过 { $secs } 秒
why-unsupported = 格式不受支持，或文件已损坏
why-picture-too-large = { $w } × { $h } 超出了显卡的绘制能力
why-too-deep = 合成嵌套过深
why-too-many-layers = 帧中的图层过多
status-no-letters = 这里没有可以转换为形状的文字
text-shapes-name = { $name }轮廓
