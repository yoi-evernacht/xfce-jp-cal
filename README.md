# xfce-jp-cal

Xfce4パネル用の日時表示プラグイン（日本の祝日対応カレンダー付き）。

## 機能

- パネル上に日時を任意の strftime 形式で表示（毎秒更新）
- クリックで月カレンダーをポップアップ
  - 日本の祝日を赤字でハイライト
  - 振替休日・国民の休日を自動計算
  - 春分の日・秋分の日は内閣府近似式で計算（1980〜2099年）
- 右クリックメニューから書式設定ダイアログを呼び出し可能

## 祝日定義

`data/holidays.def` に記述。ビルド時にバイナリへ埋め込まれます。  
祝日法改正時はこのファイルのみ更新して再ビルドすれば反映されます。

```
# フォーマット
FIXED   MM DD  名前          # 毎年固定の日付
NTH     MM N WD  名前        # 第N X曜日 (WD: MON/TUE/WED/THU/FRI/SAT/SUN)
SHUNBUN 名前                 # 春分の日（天文計算）
SHUBUN  名前                 # 秋分の日（天文計算）
```

振替休日（祝日が日曜→翌月曜）および国民の休日（祝日に挟まれた平日）はコードで自動計算されます。

## ビルド要件

| ソフトウェア | バージョン |
|---|---|
| Rust | 1.70 以上 |
| libxfce4panel-2.0 | 4.18 以上 |
| GTK3 (libgtk-3-dev) | 3.22 以上 |
| pkg-config | — |

### Arch Linux / Manjaro

```bash
sudo pacman -S rust gtk3 xfce4-panel base-devel
```

### Debian / Ubuntu / Linux Mint

```bash
sudo apt install rustup libgtk-3-dev libxfce4panel-2.0-dev pkg-config
rustup default stable
```

### Fedora

```bash
sudo dnf install rust cargo gtk3-devel xfce4-panel-devel pkgconf
```

## インストール

### 1. リポジトリの取得

```bash
git clone https://github.com/youruser/xfce-jp-cal.git
cd xfce-jp-cal
```

### 2a. システム全体にインストール（推奨・root権限が必要）

```bash
make release
sudo make install
```

インストール先：
- `.so`ファイル → `/usr/lib/xfce4/panel/plugins/libxfce_jp_cal.so`
- `.desktop`ファイル → `/usr/share/xfce4/panel/plugins/xfce-jp-cal.desktop`

### 2b. ユーザーローカルにインストール（root不要）

```bash
make install-user
```

インストール先：
- `.so`ファイル → `~/.local/lib/xfce4/panel/plugins/libxfce_jp_cal.so`
- `.desktop`ファイル → `~/.local/share/xfce4/panel/plugins/xfce-jp-cal.desktop`

> **注意**: ユーザーローカルのプラグインパスが Xfce に認識されるよう、`~/.local/lib` が  
> `XDG_DATA_DIRS` または `LIBXFCE4PANEL_MODULE_PATH` に含まれている必要があります。  
> 認識されない場合はシステムインストール（2a）を使用してください。

### 3. パネルの再起動

```bash
xfce4-panel -r
```

またはセッションからログアウト→再ログインでも可。

### 4. プラグインをパネルに追加

1. パネルを右クリック →「パネル」→「パネルの設定」
2. 「アイテム」タブ →「＋」ボタン
3. 一覧から **JP Calendar** を選択 →「追加」

## 設定

プラグインを右クリック →「プラグインの設定」で書式文字列を変更できます。

| 書式 | 出力例 |
|---|---|
| `%Y年%m月%d日(%a) %H:%M` | `2026年03月29日(日) 11:05` |
| `%m/%d %H:%M:%S` | `03/29 11:05:42` |
| `%H:%M` | `11:05` |

主な書式指定子：

| 指定子 | 意味 | 例 |
|---|---|---|
| `%Y` | 西暦年（4桁） | `2026` |
| `%m` | 月（2桁） | `03` |
| `%d` | 日（2桁） | `29` |
| `%H` | 時（24時間） | `14` |
| `%M` | 分 | `05` |
| `%S` | 秒 | `42` |
| `%a` | 曜日略称（ロケール依存） | `日` |
| `%A` | 曜日フルネーム | `日曜日` |

## アンインストール

システムインストールの場合：

```bash
sudo make uninstall
```

ユーザーローカルの場合：

```bash
make uninstall-user
```
