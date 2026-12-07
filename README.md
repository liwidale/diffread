<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset=".github/assets/logo.png">
    <source media="(prefers-color-scheme: light)" srcset=".github/assets/logo-light.png">
    <img src=".github/assets/logo.png" width="420" alt="DiffRead">
  </picture>
</p>

<h1 align="center">DiffRead</h1>

<p align="center">
  Cut duplicate file-read tokens by up to 80% in Claude Code, Cursor &amp; Codex without breaking provider KV cache.
</p>

<p align="center">
  <a href="https://github.com/liwidale/diffread/releases/latest"><img src="https://shieldcn.dev/github/release/liwidale/diffread.svg?color=9df0f5&labelTextColor=000000&valueColor=000000&logoColor=000000" alt="Release"></a>
  <a href="https://github.com/liwidale/diffread/actions/workflows/ci.yml"><img src="https://shieldcn.dev/github/ci/liwidale/diffread.svg?workflow=ci.yml&color=0a0a0a&labelTextColor=8f8f8f&valueColor=ffffff&logoColor=9df0f5" alt="CI"></a>
  <img src="https://shieldcn.dev/badge/stack-Rust-0a0a0a.svg?labelTextColor=8f8f8f&valueColor=ffffff&logoColor=9df0f5" alt="Rust">
  <img src="https://shieldcn.dev/badge/platform-macOS%20%7C%20Windows%20%7C%20Linux-0a0a0a.svg?labelTextColor=8f8f8f&valueColor=ffffff&logoColor=9df0f5" alt="Platform">
  <a href="LICENSE"><img src="https://shieldcn.dev/github/license/liwidale/diffread.svg?color=0a0a0a&labelTextColor=8f8f8f&valueColor=ffffff&logoColor=9df0f5" alt="License"></a>
</p>

<p align="center">
  <img src=".github/assets/preview.png" width="800" alt="DiffRead live inspector">
</p>

Coding agents re-read the same source files across turns after running formatters, linters, tests or branch switches. Each repeated read injects thousands of duplicate tokens into the prompt and pushes sessions toward compaction. DiffRead sits locally between your coding agent and its model API, replacing repeated reads with a compact unchanged stub or a line-numbered unified diff while keeping every prior turn byte-identical so the provider KV cache stays intact.

## Contents

- [Supported agents](#supported-agents)
- [Installation](#installation)
- [What you get](#what-you-get)
- [Usage](#usage)
- [Real-world example](#real-world-example)
- [How it works](#how-it-works)
- [Configuration](#configuration)
- [Building from source](#building-from-source)
- [Contributing](#contributing)
- [License](#license)

## Supported agents

<table>
  <tr>
    <td align="center" width="150">
      <img src=".github/assets/agents/claude-code.png" width="48" height="48" alt="Claude Code"><br>
      <b>Claude Code</b><br>
      <img src="https://shieldcn.dev/badge/support-CLI%20%2B%20Desktop-0a0a0a.svg?labelTextColor=8f8f8f&valueColor=ffffff" alt="CLI + Desktop">
    </td>
    <td align="center" width="150">
      <img src=".github/assets/agents/opencode.png" width="48" height="48" alt="OpenCode"><br>
      <b>OpenCode</b><br>
      <img src="https://shieldcn.dev/badge/support-CLI%20%2B%20Desktop-0a0a0a.svg?labelTextColor=8f8f8f&valueColor=ffffff" alt="CLI + Desktop">
    </td>
    <td align="center" width="150">
      <img src=".github/assets/agents/codex.png" width="48" height="48" alt="Codex"><br>
      <b>Codex</b><br>
      <img src="https://shieldcn.dev/badge/support-CLI%20%2B%20IDE%20%2B%20Desktop-0a0a0a.svg?labelTextColor=8f8f8f&valueColor=ffffff" alt="CLI + IDE + Desktop">
    </td>
    <td align="center" width="150">
      <img src=".github/assets/agents/antigravity.png" width="48" height="48" alt="Antigravity"><br>
      <b>Antigravity</b><br>
      <img src="https://shieldcn.dev/badge/support-CLI%20%2B%20IDE%20%2B%20Desktop-0a0a0a.svg?labelTextColor=8f8f8f&valueColor=ffffff" alt="CLI + IDE + Desktop">
    </td>
    <td align="center" width="150">
      <img src=".github/assets/agents/github-copilot.png" width="48" height="48" alt="GitHub Copilot"><br>
      <b>GitHub Copilot</b><br>
      <img src="https://shieldcn.dev/badge/support-CLI%20%2B%20IDE-0a0a0a.svg?labelTextColor=8f8f8f&valueColor=ffffff" alt="CLI + IDE">
    </td>
    <td align="center" width="150">
      <img src=".github/assets/agents/factory-droid.png" width="48" height="48" alt="Factory Droid"><br>
      <b>Factory Droid</b><br>
      <img src="https://shieldcn.dev/badge/support-CLI%20%2B%20IDE-0a0a0a.svg?labelTextColor=8f8f8f&valueColor=ffffff" alt="CLI + IDE">
    </td>
  </tr>
  <tr>
    <td align="center" width="150">
      <img src=".github/assets/agents/pi.jpg" width="48" height="48" alt="Pi"><br>
      <b>Pi</b><br>
      <img src="https://shieldcn.dev/badge/support-CLI-0a0a0a.svg?labelTextColor=8f8f8f&valueColor=ffffff" alt="CLI">
    </td>
    <td align="center" width="150">
      <img src=".github/assets/agents/oh-my-pi.png" width="48" height="48" alt="Oh My Pi"><br>
      <b>Oh My Pi</b><br>
      <img src="https://shieldcn.dev/badge/support-CLI-0a0a0a.svg?labelTextColor=8f8f8f&valueColor=ffffff" alt="CLI">
    </td>
    <td align="center" width="150">
      <img src=".github/assets/agents/cline.png" width="48" height="48" alt="Cline"><br>
      <b>Cline</b><br>
      <img src="https://shieldcn.dev/badge/support-CLI%20%2B%20IDE-0a0a0a.svg?labelTextColor=8f8f8f&valueColor=ffffff" alt="CLI + IDE">
    </td>
    <td align="center" width="150">
      <img src=".github/assets/agents/cursor.png" width="48" height="48" alt="Cursor"><br>
      <b>Cursor</b><br>
      <img src="https://shieldcn.dev/badge/support-CLI%20%2B%20IDE-0a0a0a.svg?labelTextColor=8f8f8f&valueColor=ffffff" alt="CLI + IDE">
    </td>
    <td align="center" width="150">
      <img src=".github/assets/agents/grok-build.png" width="48" height="48" alt="Grok Build"><br>
      <b>Grok Build</b><br>
      <img src="https://shieldcn.dev/badge/support-CLI-0a0a0a.svg?labelTextColor=8f8f8f&valueColor=ffffff" alt="CLI">
    </td>
    <td align="center" width="150">
      <img src=".github/assets/agents/kilo-code.png" width="48" height="48" alt="Kilo Code"><br>
      <b>Kilo Code</b><br>
      <img src="https://shieldcn.dev/badge/support-CLI%20%2B%20IDE-0a0a0a.svg?labelTextColor=8f8f8f&valueColor=ffffff" alt="CLI + IDE">
    </td>
  </tr>
  <tr>
    <td align="center" width="150">
      <img src=".github/assets/agents/amp.png" width="48" height="48" alt="Amp"><br>
      <b>Amp</b><br>
      <img src="https://shieldcn.dev/badge/support-CLI-0a0a0a.svg?labelTextColor=8f8f8f&valueColor=ffffff" alt="CLI">
    </td>
    <td align="center" width="150">
      <img src=".github/assets/agents/kimi-code.jpg" width="48" height="48" alt="Kimi Code"><br>
      <b>Kimi Code</b><br>
      <img src="https://shieldcn.dev/badge/support-CLI-0a0a0a.svg?labelTextColor=8f8f8f&valueColor=ffffff" alt="CLI">
    </td>
    <td align="center" width="150">
      <img src=".github/assets/agents/zcode.png" width="48" height="48" alt="ZCode"><br>
      <b>ZCode</b><br>
      <img src="https://shieldcn.dev/badge/support-CLI%20%2B%20Desktop-0a0a0a.svg?labelTextColor=8f8f8f&valueColor=ffffff" alt="CLI + Desktop">
    </td>
    <td align="center" width="150">
      <img src=".github/assets/agents/deepseek.png" width="48" height="48" alt="DeepSeek"><br>
      <b>DeepSeek</b><br>
      <img src="https://shieldcn.dev/badge/support-CLI-0a0a0a.svg?labelTextColor=8f8f8f&valueColor=ffffff" alt="CLI">
    </td>
    <td></td>
    <td></td>
  </tr>
</table>

<details>
<summary>Proxy routes and hook targets</summary>

| Agent | Surfaces | Mode | Integration target |
| --- | --- | --- | --- |
| `claude-code` | CLI + Desktop | Hook + proxy | `~/.claude/settings.json` (`PreToolUse` `Read`, works with OAuth and API key) |
| `opencode` | CLI + Desktop | Proxy | `~/.config/opencode/opencode.json` (`provider.*.options.baseURL`) |
| `codex` | CLI + IDE + Desktop | Hook + proxy | `~/.codex/hooks.json` (`PreToolUse`, works with OAuth and API key) |
| `antigravity` | CLI + IDE + Desktop | Hook + proxy | `~/.gemini/config/hooks.json` (`PostToolUse` `overwriteResult`, works with OAuth) |
| `github-copilot` | CLI + IDE | Hook + proxy | `~/.copilot/hooks/diffread.json` (`preToolUse`, bash + powershell) |
| `factory-droid` | CLI + IDE | Hook + proxy | `~/.factory/settings.json` (`PreToolUse` `Read`) |
| `pi` | CLI | Extension + proxy | `~/.pi/agent/extensions/diffread.ts` (`tool_result`) |
| `oh-my-pi` | CLI | Extension + proxy | `~/.omp/agent/extensions/diffread.ts` (`tool_result`) |
| `cline` | CLI + IDE | Hook + proxy | `~/Documents/Cline/Hooks/PreToolUse` (`.ps1` on Windows) |
| `cursor` | CLI + IDE | Hook + BYOK proxy | `~/.cursor/hooks.json` (`beforeReadFile`) |
| `grok-build` | CLI | Hook + proxy | `~/.grok/hooks/diffread.json` (`PreToolUse`) |
| `kilo-code` | CLI + IDE | Proxy | `~/.config/kilo/kilo.jsonc` (`provider.*.options.baseURL`) |
| `amp` | CLI | Proxy | `~/.config/amp/settings.json` (`amp.url` custom gateway) |
| `kimi-code` | CLI | Hook + proxy | `~/.kimi-code/config.toml` (`[[hooks]]` `PreToolUse`) |
| `zcode` | CLI + Desktop | Proxy | `~/.zcode/cli/config.json` (`provider.zai.options.baseURL`) |
| `deepseek` | CLI | Proxy | `DEEPSEEK_BASE_URL=http://127.0.0.1:4789/deepseek/v1` |

</details>

## Installation

**macOS / Linux:**

```bash
curl -fsSL https://raw.githubusercontent.com/liwidale/diffread/main/install.sh | bash
```

**Windows (PowerShell):**

```powershell
irm https://raw.githubusercontent.com/liwidale/diffread/main/install.ps1 | iex
```

**Cargo (from source, Rust 1.85+):**

```bash
cargo install --git https://github.com/liwidale/diffread
```

### Uninstall

Revert all configured agents, remove the background service, clear local state and delete the binary in one command:

**macOS / Linux:**

```bash
curl -fsSL https://raw.githubusercontent.com/liwidale/diffread/main/uninstall.sh | bash
```

**Windows (PowerShell):**

```powershell
irm https://raw.githubusercontent.com/liwidale/diffread/main/uninstall.ps1 | iex
```

## What you get

- **KV-cache-safe append-only substitutions.** DiffRead freezes every stub and unified diff in a per-session ledger keyed by `tool_use_id`, reproducing historical turns byte-for-byte on every subsequent request so prompt prefixes never invalidate.
- **Line-numbered unified diffs for edited files.** When Prettier, ESLint, git checkout or a manual edit touches a few lines of a 1,000-line file, DiffRead strips agent line-number prefixes before diffing and returns only the changed hunks with updated line numbers and line-shift notes.
- **Automatic compaction and subagent isolation.** DiffRead detects `/compact` and history rewind directly from active tool call IDs in each request, resetting dropped baselines without blind TTL timers and isolating subagent contexts automatically.
- **Support for 16 coding agents over one local binary.** Routes Anthropic Messages, OpenAI Responses, OpenAI Chat Completions and Google Gemini APIs through a zero-buffering streaming proxy, plus native stdin/stdout hooks for Cursor, Claude Code, GitHub Copilot, Factory Droid and Cline.
- **Built-in guardrails against model confusion.** Skips short or binary files, falls back to full content when a diff exceeds 38% of file size and triggers a loop breaker if an agent re-reads the exact same unchanged hash immediately after a stub or diff.
- **Live web inspector and A/B benchmark.** Inspect intercepted reads, prefix stability, real API cache hit counters and unified diffs at `/_diffread`, or run `diffread bench` to verify savings and zero KV prefix breaks locally.

## Usage

### Interactive control center

Run `diffread` with no arguments to open the arrow-key menu:

```bash
diffread
```

On the first run, DiffRead detects installed agents and offers one-step setup with automatic config backups. From the menu you can configure CLI, IDE and Desktop agents, pause or resume deduplication, run `diffread doctor`, switch presets (`Balanced`, `Safe`, `Max savings`), toggle opt-in auto-updates (disabled by default) or open the live inspector at `http://127.0.0.1:4789/_diffread`.

Direct CLI commands for scripts and quick checks:

```bash
diffread -- claude              # wrap a single session without editing configs
diffread service install        # background login service for Desktop and IDE apps
diffread doctor --fix           # verify proxy, autostart and agent routing
diffread pause                  # temporary passthrough without stopping the proxy
diffread resume                 # re-enable deduplication
diffread update --auto-on       # opt in to automatic updates (off by default)
diffread update --auto-off      # disable automatic updates
diffread bench                  # deterministic 6-read A/B benchmark
diffread replay session.jsonl   # audit token savings and KV stability on a trace
```

## Real-world example

Consider a normal feature cycle on a web storefront: editing a 1,000-line React component (`src/components/DataGrid.tsx`) while adding virtualized rows, running Prettier, fixing lint rules and verifying tests. During a single task, a coding agent typically reads the main file 6 times.

| Turn | Step in development cycle | Without DiffRead | With DiffRead | Action | Reduction | KV prefix |
| --- | --- | --- | --- | --- | --- | --- |
| `#1` | Initial read of `DataGrid.tsx` (1,000 lines) | `34,399 tok` | `34,399 tok` | `full` | `0%` | baseline |
| `#2` | Re-read before editing (file unchanged) | `34,399 tok` | `56 tok` | `stub` | `-99.8%` | intact |
| `#3` | Re-read after Prettier reformats 4 lines | `34,419 tok` | `1,004 tok` | `diff +4/-4` | `-97.1%` | intact |
| `#4` | Re-read after virtual-row refactor (+10/-3 lines) | `34,500 tok` | `1,521 tok` | `diff +10/-3` | `-95.6%` | intact |
| `#5` | Re-read after ESLint fixes 2 hook calls | `34,503 tok` | `2,085 tok` | `diff +2/-2` | `-94.0%` | intact |
| `#6` | Verification read after `npm test` passes | `34,503 tok` | `57 tok` | `stub` | `-99.8%` | intact |
| **Total** | **6 file reads across one feature cycle** | **`206,723 tok`** | **`39,122 tok`** | **3 diffs · 2 stubs** | **`-81.1%`** | **`0 breaks`** |

What the model actually receives on turn `#4` instead of 1,000 repeated lines:

```diff
[DiffRead: unified diff] src/components/DataGrid.tsx (lines 1-1007, +10/-3 vs turn #1, sha256:4c8e91a2)
Base snapshot: turn #1 (call_id: toolu_bench_01). Apply this delta to the turn #1 snapshot.
Line shift note: lines after line 230 shifted by +7.

--- a/src/components/DataGrid.tsx (turn #1)
+++ b/src/components/DataGrid.tsx (current)
@@ -218,8 +218,15 @@
   218 |   const metric_218 = useMemo(() => computeCellMetric(rows, columns, 218, sortBy, direction), [rows, columns, sortBy, direction]);
-  221 |   const metric_221 = useMemo(() => computeCellMetric(rows, columns, 221, sortBy, direction), [rows, columns, sortBy, direction]);
+  221 |   const virtualRow_0 = computeVirtualOffset(rows, 0, direction);
+  222 |   const virtualRow_1 = computeVirtualOffset(rows, 1, direction);
```

You can reproduce this exact benchmark locally on the built-in component or on any file in your own project:

```bash
diffread bench
diffread bench --file src/pages/CatalogPage.tsx --reads 6
```

## How it works

<details>
<summary>Request path and KV-cache preservation</summary>

```mermaid
flowchart LR
  A["Coding agent<br/>(Claude Code, Codex, Cursor...)"] -->|"Full messages[0..N]"| B["DiffRead Proxy<br/>127.0.0.1:4789"]
  B --> C{"tool_use_id<br/>in SubstitutionLedger?"}
  C -->|"Yes (old turn 0..N-1)"| D["Replay frozen bytes<br/>KV prefix stays 100% identical"]
  C -->|"No (new turn N)"| E["Normalize line numbers<br/>and run Patience diff"]
  E --> F["Freeze result in ledger"]
  D --> G["Upstream LLM API<br/>(Anthropic / OpenAI / Gemini)"]
  F --> G
  G -->|"Zero-buffer SSE stream + usage tap"| A
```

</details>

<details>
<summary>Per-read decision pipeline</summary>

```mermaid
flowchart TD
  R["Intercepted file read"] --> S{"File >= 35 lines<br/>and non-binary?"}
  S -->|"No"| P1["Pass full file"]
  S -->|"Yes"| B{"Baseline call_id still<br/>active in messages?"}
  B -->|"No (first read or /compact)"| P2["Pass full file<br/>Store new baseline"]
  B -->|"Yes"| L{"Same hash re-read<br/>within 2 turns?"}
  L -->|"Yes (LoopBreaker)"| P2
  L -->|"No"| U{"Hash matches baseline<br/>or latest diff?"}
  U -->|"Yes"| ST["Return 56-token<br/>unchanged stub"]
  U -->|"No"| DF["Compute Patience diff<br/>with line-shift notes"]
  DF --> G{"Diff size <= 38%<br/>of full file?"}
  G -->|"Yes"| OUT["Return unified diff"]
  G -->|"No"| P2
```

</details>

## Configuration

DiffRead works with default settings out of the box. To customize defaults, edit `~/.diffread/config.toml` or use the Settings screen inside `diffread`:

```toml
bind = "127.0.0.1"
port = 4789
dry_run = false
auto_update = false
min_lines = 35
min_bytes = 1024
max_diff_ratio = 0.38
context_lines = 3
loop_breaker_turns = 2
ignore_globs = ["AGENTS.md", "CLAUDE.md"]

[upstreams]
anthropic = "https://api.anthropic.com"
openai = "https://api.openai.com"
gemini = "https://generativelanguage.googleapis.com"
xai = "https://api.x.ai"
deepseek = "https://api.deepseek.com"
moonshot = "https://api.moonshot.ai"
zai = "https://api.z.ai/api/paas"
openrouter = "https://openrouter.ai/api"
copilot = "https://api.githubcopilot.com"
```

Environment overrides are supported via `DIFFREAD_BIND`, `DIFFREAD_PORT`, `DIFFREAD_DRY_RUN`, `DIFFREAD_AUTO_UPDATE`, `DIFFREAD_MIN_LINES`, `DIFFREAD_MAX_DIFF_RATIO` and `DIFFREAD_UPSTREAM_<PROVIDER>`.

## Building from source

```bash
git clone https://github.com/liwidale/diffread.git
cd diffread
cargo test --all-targets
cargo build --release
```

The release binary is written to `target/release/diffread` (`target/release/diffread.exe` on Windows).

## Contributing

Issues and pull requests are welcome. Run `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test --all-targets` before opening a pull request. Keep new protocol adapters deterministic and covered by an integration test that asserts byte-for-byte prefix stability across consecutive turns.

## License

[MIT](LICENSE) © 2026 Liwidale

DiffRead is an independent project and is not affiliated with Anthropic, OpenAI, Google, Cursor, GitHub, xAI, DeepSeek or any other listed agent vendor.

<p align="center"><sub>ゝ made by <a href="https://github.com/liwidale">liwidale</a></sub></p>
