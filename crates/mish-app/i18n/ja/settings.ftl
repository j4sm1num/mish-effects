# SPDX-License-Identifier: GPL-3.0-only
# Settings, themes, shortcuts, the command palette, the first run, updates.

palette-hint = コマンドを入力
palette-nothing = 一致するコマンドがありません

settings-title = 設定
settings-language = 言語
settings-language-system = システム（{ $name }）
settings-theme = テーマ
settings-scale = インターフェイスの倍率
settings-scale-room = このウィンドウに収まるのは { $most } % までです。さらに大きくするには、ウィンドウを広げてください。
settings-scale-waits = { $n } % が選ばれていますが、このウィンドウには { $most } % までしか収まりません。ウィンドウを広げると大きくなります。
settings-page-general = 一般
settings-page-look = 外観
settings-page-size = サイズとフォント
settings-page-projects = プロジェクト
settings-page-cache = キャッシュ
settings-text-size = 文字の大きさ
settings-text-size-hint = 文字だけが変わります。ボタンや行も含めて大きくするには、倍率を変えてください。
settings-font = インターフェイスのフォント
settings-number-font = 数字とタイムコードのフォント
settings-font-own = 内蔵：{ $name }
settings-font-missing = 「{ $name }」はこのコンピューターにありません。代わりに { $own } を使います。
settings-sample = サンプル
settings-sample-text = いろはにほへと ちりぬるを
settings-size-reset = 標準の大きさとフォントに戻す
settings-surround = 画像の周囲
settings-surround-theme = テーマに合わせる
settings-surround-black = ブラック
settings-surround-grey = 中間のグレー
settings-surround-white = ホワイト
settings-surround-hint = ビューアーだけの表示です。完成した映像には含まれません。
settings-movement = 動きとスクロール
settings-motion = メニューとウィンドウをフェードインする
settings-scroll-bars = スクロールバーを常に表示
settings-tips = ポインターの下のヒント
settings-tips-at-once = すぐに表示
settings-tips-soon = 0.5 秒後
settings-tips-late = 1.5 秒後
settings-start = 起動時
settings-reopen = 最後のプロジェクトを開く
status-scale = インターフェイスの倍率 { $n } %
settings-keyboard = キーボード
settings-edit-shortcuts = ショートカットを編集…
settings-versions = プロジェクトの以前のバージョン
settings-versions-every = { $n ->
        [0] 保存時のみ
        [1] 毎分
       *[other] { $n } 分ごと
    }
settings-versions-hint = プログラムのフォルダーに保管されます。プロジェクトファイルは、保存したときだけ変わります。
settings-updates = アップデートを確認
settings-cache = 完成フレームのキャッシュ

cache-video = ビデオメモリ
cache-memory = メモリ
cache-disk = ディスク
cache-off = オフ
cache-taken = { $size } 使用中
cache-disk-busy = 別のウィンドウが使用中
cache-disk-failed = 書き込めません：{ $why }
cache-hint = 一度描画したフレームはすぐに再生されます。ディスク上のものは再起動後も残ります。タイムラインの上端に印が付きます。

theme-graphite = グラファイト
theme-black = ブラック
theme-light = ライト
theme-festive = 祝日
theme-loud = パンク
theme-new-year = 新年
theme-lunar-new-year = 旧正月
theme-valentine = バレンタインデー
theme-mimosa = 3月8日
theme-halloween = ハロウィン
theme-serbia = セルビア 2月15日
theme-pakistan = パキスタン 8月14日
theme-india = インド 8月15日
theme-ukraine = ウクライナ 8月24日
theme-proud = プライドとフェミニズム
theme-pride = プライド
theme-lesbian = レズビアン
theme-gay = ゲイ
theme-bisexual = バイセクシュアル
theme-transgender = トランスジェンダー
theme-pansexual = パンセクシュアル
theme-nonbinary = ノンバイナリー
theme-asexual = アセクシュアル
theme-feminism = フェミニズム
theme-zine = ZINE
theme-safety-pin = 安全ピン
theme-acid = アシッド

shortcuts-title = キーボードショートカット
shortcuts-reset-all = すべてリセット
shortcuts-physical-note = ショートカットはキーの位置に従うので、どのキーボード配列でも同じです。
shortcuts-search = 名前またはキーで検索
shortcuts-conflict = ほかの使用先：{ $actions }
shortcuts-remove = このショートカットを削除
shortcuts-press = キーを押してください… Esc でキャンセル
shortcuts-add = ショートカットを追加
shortcuts-reset = 初期設定に戻す

welcome-title = MISH Effects へようこそ
welcome-subtitle = 始める前に 3 つの質問があります。
welcome-later = どれも後から設定で変更できます。
welcome-start = 開始
welcome-choose = アップデートを確認するタイミングを選んでください

update-found = バージョン { $version } を利用できます
update-at-start = プログラムの起動時
update-manual = 自分で指示したときだけ
update-privacy = バージョンの一覧を GitHub に問い合わせます。あなたやプロジェクトの情報は送信されません。
update-check-now = 今すぐ確認
update-have = お使いのバージョンは { $version } です
update-checking = アップデートを確認中…
update-newest = 最新バージョンです
update-failed = アップデートを確認できませんでした
update-no-connection = GitHub に接続できません。
update-too-many = GitHub から待つように求められました。1 時間後にもう一度お試しください。
update-bad-answer = GitHub から予期しない応答がありました。
update-again = もう一度試す
update-open-page = ダウンロードページを開く
update-no-notes = 説明はありません
