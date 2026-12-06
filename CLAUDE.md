<!-- このファイルはプロジェクト固有ルールのみを書く。個人/グローバル AI ルール
（言語・確認スタイル・出力フォーマット等）は各 AI ツールのグローバル設定へ。
fresh public clone でも有効な内容に保つこと。 -->

# many-ai-time 開発ガイド

## プロジェクト概要

複数 AI エージェント（Claude Code / Codex CLI 等）のローカルログを入力に、**プロジェクト別の稼働時間**を中立に算出する OSS。解釈はせず、決定論的な gap 分割で稼働分を合算し JSON/CSV で出す。ccusage の「時間版」ポジション。設計の正本は `docs/local/master-plan.md`。

## やらないこと（スコープ外）

- LLM 解釈（振り返り・要約・タグ付け）— 姉妹プロジェクト `many-ai-retro` の責務
- 多源シグナル統合（PC/git/SSH 等）— `worklog-bridge` の責務（本ツールはその入力源の 1 つ）
- GUI / 常駐デーモン / 多言語 UI
- Sheets 連携・勤怠 API 連携（`worklog-bridge` 側）
- トークン/コスト集計（ccusage が既にやっている）

## 技術スタック

| 種別 | 採用 |
|---|---|
| 言語 | Rust 2021 edition |
| ビルド | Cargo |
| 配布 | crates.io (`cargo install`) |
| 出力 | JSON / CSV（機械可読・解釈ゼロ） |
| secrets 防御 | doxguard 0.2.0 + gitleaks（4 層配線） |

## ディレクトリ構成

- `src/` — Rust ソース
- `tests/` — 統合テスト（`fixtures/` は合成データのみ）
- `docs/` — 公開ドキュメント
- `docs/local/` — ローカル作業メモ・設計確定版（gitignored）
- `scripts/` — 補助スクリプト（CI の doxguard 実行ラッパー等）
- `.githooks/` — git pre-commit hook
- `.github/workflows/` — CI（`secrets-scan.yml`・`gitleaks.yml`）

## 主要コマンド

- ビルド: `cargo build`
- テスト: `cargo test`
- フォーマット: `cargo fmt`
- lint: `cargo clippy`
- secrets-scan 手動: `npx doxguard scan --staged --block --strict`

## AI 作業共通ルール

ビルド・コミット禁止、secrets-scan 責務、plan/bugfix/pending md の作成ルール等の AI 作業共通ルールは、各利用者のグローバル AI 設定に従う（作者環境の例: `~/.claude/CLAUDE.md` および `~/.claude/guides/`）。

## 運用ルール（このプロジェクト固有）

- **「集計（決定論）」と「解釈（LLM）」を混ぜない**。LLM 呼び出しは本リポジトリには入れない。怪しいログの解釈は `many-ai-retro` 側で行う
- **ccusage は clean-room の学習素材**。フォークは読んで構造を理解する用で、コードは画面に出して書き写さない。アイデア・構造は著作権の対象外、ゼロ実装なら表記義務も無し
- **イベント単位 timestamp を捨てない**（gap 分割に必須・ccusage はコスト目的で捨てている可能性あり）

## secrets-scan（このリポの配線）

層 1（公開ファイルを書く瞬間の一般化・合成データ責務）の内容はグローバル `~/.claude/CLAUDE.md` の secrets-scan 節に従う。本リポ固有の配線:

- 手動スキャン: `npx doxguard scan --staged --block --strict`（旧 `scripts/secrets-scan.mjs` は撤去済み）
- layer 2: pre-commit hook（`.githooks/pre-commit`）/ layer 3: GitHub Actions `secrets-scan.yml`（doxguard strict、`doxguard.ci.json`）・`gitleaks.yml` / layer 4: release ゲート
- CI は監視語リストを持たないため構造パターン（絶対パス・private IP・メール）のみ。監視語は作者のローカル環境で layer 2 が検査する
- 参照実装・設計詳細: `worklog-bridge` リポの `docs/local/secrets-scan-design/`（gitignored・公開しない）

## 関連ドキュメント

| 項目 | パス |
|---|---|
| ユーザー向け README | `README.md` |
| Codex/他 AI 用入口 | `AGENTS.md` |
| ローカル作業ノート（非公開） | `docs/local/`（存在する場合） |
| マスタープラン（設計確定版） | `docs/local/master-plan.md` |
