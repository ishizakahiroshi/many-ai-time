# Agent Entry Point (many-ai-time)

このリポジトリの運用ガイダンスは `CLAUDE.md` を正本とする。Codex / 他 AI もここから入る。

- プロジェクト概要・house ルール: `./CLAUDE.md`
- ユーザー向けドキュメント: `./README.md`
- ローカル/プライベート追記（存在する場合・コミットしない）: `./CLAUDE.local.md` / `./AGENTS.local.md` / `./docs/local/`

個人/グローバル AI ルールは意図的にこのリポジトリの外に置く。本ファイルは fresh public clone でも有効に保つ。

## 読む順（新セッション開始時）

1. `./CLAUDE.md` — house ルール（命名・フッター・ビルド/コミット抑制）
2. `./README.md` — 公開向け仕様（CLI 引数・JSON/CSV スキーマ）
3. `./docs/local/master-plan.md` §0/§4/§9.5 — 役割・集計式・既決事項（存在する場合）
4. `./docs/local/plan_c3-implementation.md` — 初版実装の章立てと完了状況（存在する場合）

`docs/local/` は gitignored。public clone では存在しない。その場合は README と本ファイルだけで進める。

## 既決事項（蒸し返さない）

- 集計式は `max(ts) - min(ts)`。gap 閾値による分割・離席判定は v0.1 では実装しない
- 並行セッションは区間 union で 1 回だけカウント（プロジェクト別に独立 union）
- 日付バケットは UTC 固定。local TZ は v0.2
- 古い Codex 形式（≤2025 初頭 / 0.44 未満）は `project=None` (unknown) で fallback
- 出力スキーマは many-ai-time が先発。下流（worklog-bridge 等）は後で合わせる
- LLM 解釈は本リポジトリに入れない（姉妹リポ `many-ai-retro` の責務）

## 最低限の動作確認

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo run -- --help
cargo run --release -- --format csv | Select-Object -First 30   # PowerShell
cargo run --release -- --format csv | head -n 30                # bash
```

`cargo test` が緑で `--help` が 7 オプション以上を出せば、最小サニティは OK。

## Non-negotiables

- 「集計（決定論）」と「解釈（LLM）」を混ぜない。LLM 呼び出しを本リポジトリに入れない
- ccusage は clean-room の学習素材。コードは画面に出して書き写さず、構造メモから自作する（ローカルの ccusage 実装フォルダは開かない）
- 公開 fixture は実値ではなく **最初から合成データで書く**。動作確認の実値を fixture に化石化しない
- 公開ファイル（`README` / `CLAUDE.md` / `AGENTS.md` / `src/**`）の新規作成・大改訂時は、コミット前に外部 KB の表示名列で grep し、ヒットがあればマスク or 一般化する。手動チェック: `npx doxguard scan --staged --block --strict`。pre-commit hook（layer 2）が自動で走るが、**書く瞬間の自問が一次防御**
- 本リポジトリへのコミット・ビルド・公開はユーザー指示があるまで実行しない（house 標準）

ガイダンス間で矛盾が出たら `CLAUDE.md` を優先する。

<!-- many-ai-cli の承認マーカーブロックはここに自動注入される。本ファイルでは持たない。 -->

## AI 作業共通ルール

- ビルド・コミット禁止、secrets-scan 責務、plan/bugfix/pending md の作成ルール等の AI 作業共通ルールは、各利用者のグローバル AI 設定に従う（作者環境の例: `~/.claude/CLAUDE.md` および `~/.claude/guides/`）