# WinSettingsTray

Windows の設定ページ（`ms-settings:`）や `.cpl` / `.msc`、任意のアプリへ素早くアクセスできる軽量・ポータブルなシステムトレイランチャー（Rust 製）です。

## 特徴

- 単一 `.exe`（約 380 KB）・低メモリ常駐（待機時 1 MB 未満）
- 実行ファイルと同階層の `config.json` のみで完結するポータブル構成
- 高 DPI およびタスクバーのライト/ダークテーマに自動追従
- Windows 起動時の自動常駐に対応（フォルダ移動時もスタートアップ先を自動更新）

## 使い方

1. [Releases](https://github.com/Nqruse52/WinSettingsTray/releases) から `WinSettingsTray.exe` をダウンロードして任意のフォルダで起動します（初回起動時に `config.json` が自動生成されます）。
2. タスクトレイの歯車アイコンをクリックしてメニューを開きます。
3. 項目を追加・変更したい場合は、メニューの「config.json を開く」から編集してください（保存後すぐ反映されます）。

## `config.json` の例

```json
{
  "startup_enabled": false,
  "left_click_target": "ms-settings:",
  "pinned": [
    { "label": "ディスプレイ", "target": "ms-settings:display" },
    { "label": "サウンド", "target": "ms-settings:sound" }
  ],
  "categories": [
    {
      "name": "詳細ツール",
      "items": [
        { "label": "デバイスマネージャー", "target": "devmgmt.msc" },
        { "separator": true },
        { "label": "タスクマネージャー", "target": "taskmgr.exe" }
      ]
    }
  ]
}
```

- `left_click_target`（任意）を設定すると、左クリックで指定先を即起動し、右クリックでメニューを表示します。
- 各項目は `args`（任意）も指定可能です。

## ビルド

```powershell
cargo build --release
```
