# SPDX-License-Identifier: GPL-3.0-only
# Settings, themes, shortcuts, the command palette, the first run, updates.

palette-hint = 输入命令
palette-nothing = 没有匹配的命令

settings-title = 设置
settings-language = 语言
settings-language-system = 系统（{ $name }）
settings-theme = 主题
settings-scale = 界面缩放
settings-scale-room = 此窗口最多可容纳 { $most } %。如需更大，请放大窗口。
settings-scale-waits = 已选择 { $n } %，但此窗口只能容纳 { $most } %。窗口变大后界面也会变大。
settings-page-general = 常规
settings-page-look = 外观
settings-page-size = 大小和字体
settings-page-projects = 项目
settings-page-cache = 缓存
settings-text-size = 文字大小
settings-text-size-hint = 仅文字。如需连同按钮和行一起放大，请更改界面缩放。
settings-font = 界面字体
settings-number-font = 数字和时间码的字体
settings-font-own = 内置：{ $name }
settings-font-missing = 此电脑上没有“{ $name }”，改用 { $own }。
settings-sample = 示例
settings-sample-text = 天地玄黄，宇宙洪荒
settings-size-reset = 恢复默认大小和字体
settings-surround = 画面周围
settings-surround-theme = 跟随主题
settings-surround-black = 黑色
settings-surround-grey = 中灰色
settings-surround-white = 白色
settings-surround-hint = 仅在查看器中显示，不会出现在成片中。
settings-movement = 动画和滚动
settings-motion = 菜单和窗口淡入显示
settings-scroll-bars = 始终显示滚动条
settings-tips = 指针下的提示
settings-tips-at-once = 立即
settings-tips-soon = 半秒后
settings-tips-late = 一秒半后
settings-start = 启动时
settings-reopen = 打开上次的项目
status-scale = 界面缩放 { $n } %
settings-keyboard = 键盘
settings-edit-shortcuts = 编辑快捷键…
settings-versions = 项目的较早版本
settings-versions-every = { $n ->
        [0] 仅在保存时
        [1] 每分钟
       *[other] 每 { $n } 分钟
    }
settings-versions-hint = 保存在程序自己的文件夹中。只有在您保存时，项目文件才会更改。
settings-updates = 检查更新
settings-cache = 已完成帧的缓存

cache-video = 显存
cache-memory = 内存
cache-disk = 磁盘
cache-off = 关闭
cache-taken = 已使用 { $size }
cache-disk-busy = 正被另一个窗口使用
cache-disk-failed = 无法写入：{ $why }
cache-hint = 绘制过的帧可以立即播放。磁盘上的帧在重新启动后仍然保留。它们会在时间轴顶部标出。

theme-graphite = 石墨
theme-black = 黑色
theme-light = 浅色
theme-festive = 节日
theme-loud = 朋克
theme-new-year = 新年
theme-lunar-new-year = 农历新年
theme-valentine = 情人节
theme-mimosa = 三八节
theme-halloween = 万圣节
theme-serbia = 塞尔维亚，2月15日
theme-pakistan = 巴基斯坦，8月14日
theme-india = 印度，8月15日
theme-ukraine = 乌克兰，8月24日
theme-proud = 骄傲与女性主义
theme-pride = 骄傲
theme-lesbian = 女同性恋
theme-gay = 男同性恋
theme-bisexual = 双性恋
theme-transgender = 跨性别
theme-pansexual = 泛性恋
theme-nonbinary = 非二元性别
theme-asexual = 无性恋
theme-feminism = 女性主义
theme-zine = 独立小志
theme-safety-pin = 安全别针
theme-acid = 酸液

shortcuts-title = 键盘快捷键
shortcuts-reset-all = 全部重置
shortcuts-physical-note = 快捷键对应按键的位置，因此在任何键盘布局下都一样。
shortcuts-search = 按名称或按键搜索
shortcuts-conflict = 也用于：{ $actions }
shortcuts-remove = 移除此快捷键
shortcuts-press = 请按键… Esc 取消
shortcuts-add = 添加快捷键
shortcuts-reset = 恢复默认值

welcome-title = 欢迎使用 MISH Effects
welcome-subtitle = 开始之前有三个问题。
welcome-later = 这些以后都可以在设置中更改。
welcome-start = 开始
welcome-choose = 请选择何时检查更新

update-found = 版本 { $version } 已可用
update-at-start = 程序启动时
update-manual = 仅在我要求时
update-privacy = 版本列表从 GitHub 获取。不会发送任何关于您或您项目的信息。
update-check-now = 立即检查
update-have = 您的版本是 { $version }
update-checking = 正在检查更新…
update-newest = 您使用的是最新版本
update-failed = 无法检查更新
update-no-connection = 无法连接到 GitHub。
update-too-many = GitHub 要求稍候。请一小时后再试。
update-bad-answer = GitHub 返回了意外的响应。
update-again = 重试
update-open-page = 打开下载页面
update-no-notes = 没有说明
