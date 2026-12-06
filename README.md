# many-ai-time

Reconstruct **per-project working time** from local logs left behind by multiple AI coding agents (Claude Code, Codex CLI, ...). Deterministic. No LLM. Output is JSON or CSV.

> Status: WIP (early). The crate name is reserved on crates.io; published versions are placeholders until the v0.1 surface stabilizes.

## What it does

- Scans each agent's local jsonl session logs (`~/.claude/projects/`, `~/.codex/sessions/`).
- Treats one jsonl file as one session. Duration = `max(timestamp) - min(timestamp)`.
- Unions overlapping intervals per project so concurrent sessions are counted once, not double.
- Aggregates by project x UTC date and emits JSON or CSV.

## What it does NOT do (by design)

- No LLM interpretation (no summarizing, tagging, judging). That lives in a sibling project.
- No gap-threshold splitting / idle detection. Long midday gaps inside one jsonl are the user's call to subtract separately.
- No multi-source aggregation (PC activity, git, SSH, etc.) — that is the job of a downstream consumer.
- No GUI, no daemon, no token/cost accounting.

## Install

```sh
cargo install many-ai-time
```

(Pre-built binaries will appear once the API is stable.)

## Usage

```sh
many-ai-time                                 # all sources, JSON to stdout
many-ai-time --format csv                    # CSV: project,date,seconds
many-ai-time --from 2026-06-16 --to 2026-06-22
many-ai-time --source claude                 # only Claude Code logs
many-ai-time --claude-dir /custom/.claude    # override scan root
```

Options:

- `--from YYYY-MM-DD`, `--to YYYY-MM-DD` — filter by UTC date inclusive.
- `--format json|csv` — default `json`.
- `--source claude,codex` — comma-separated subset; default both.
- `--claude-dir DIR`, `--codex-dir DIR` — override log root (else uses `CLAUDE_CONFIG_DIR` / `CODEX_HOME` env, else default home paths).
- `--tz UTC` — only UTC is supported in v0.1. Local-time bucketing is a follow-up.

## JSON shape

```json
{
  "generated_at": "2026-06-23T09:00:00Z",
  "range": { "from": null, "to": null },
  "projects": [
    {
      "project": "my-repo",
      "total_seconds": 7320,
      "by_date": [{ "date": "2026-06-22", "seconds": 7320 }]
    }
  ]
}
```

Unknown projects (rare — e.g. legacy Codex sessions without `session_meta`) appear with `"project": null` in JSON and `(unknown)` in CSV.

## License

MIT — see [`LICENSE`](LICENSE).

## Acknowledgments

Inspired by [ccusage](https://github.com/ccusage/ccusage) (MIT, Copyright 2025 ryoppippi), which solves the same shape of problem for token / cost accounting across AI agents. The architecture here is reimplemented from scratch (clean-room): ccusage was studied for structural reference only and no code was transcribed.
