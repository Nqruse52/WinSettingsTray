# WinSettingsTray

Windows の設定ページ（`ms-settings:`）や `.cpl` / `.msc`、任意のアプリへ素早くアクセスできる軽量・ポータブルなシステムトレイランチャー（Rust 製）です。

## 特徴

- 単一 `.exe`（約 385 KB）・低メモリ常駐（待機時 1 MB 未満）
- 同階層の `config.json` のみで完結するポータブル構成（ZIP 内に `.exe` と `config.json` を同梱）
- 高 DPI およびタスクバーのライト/ダークテーマに自動追従
- 初回起動時にスタートアップ常駐を自動登録（フォルダ移動時もリンク先を自動更新）
- Windows 11 では初回登録時にタスクバー上へ自動表示（手動で `^` に戻した場合はその設定を尊重）

## 使い方

1. [Releases](https://github.com/Nqruse52/WinSettingsTray/releases) から ZIP をダウンロードして展開し、中の `WinSettingsTray.exe` を起動します。
2. タスクトレイの歯車アイコンをクリックしてメニューを開きます。
3. 項目を追加・変更したい場合は、メニューの「config.json を開く」から編集してください（保存後すぐ反映されます）。

## `config.json` の例

```json
{
  "startup_enabled": true,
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
