<h1 align="center">DiffRead</h1>

<p align="center">
  KV-cache-safe diff deduplicator for local file reads across coding agents.
</p>

<p align="center">
  <a href="https://github.com/liwidale/diffread/releases/latest"><img src="https://shieldcn.dev/github/release/liwidale/diffread.svg?color=a87855&labelTextColor=000000&valueColor=000000&logoColor=000000" alt="Release"></a>
  <a href="https://github.com/liwidale/diffread/actions/workflows/ci.yml"><img src="https://shieldcn.dev/github/ci/liwidale/diffread.svg?color=0a0a0a&labelTextColor=8f8f8f&valueColor=ffffff&logoColor=a87855" alt="CI"></a>
  <img src="https://shieldcn.dev/badge/stack-Rust-0a0a0a.svg?labelTextColor=8f8f8f&valueColor=ffffff&logoColor=a87855" alt="Rust">
  <img src="https://shieldcn.dev/badge/platform-macOS%20%7C%20Windows%20%7C%20Linux-0a0a0a.svg?labelTextColor=8f8f8f&valueColor=ffffff&logoColor=a87855" alt="Platform">
  <a href="LICENSE"><img src="https://shieldcn.dev/github/license/liwidale/diffread.svg?color=0a0a0a&labelTextColor=8f8f8f&valueColor=ffffff&logoColor=a87855" alt="License"></a>
</p>

Coding agents re-read the same source files across turns after running formatters, linters, tests or branch switches. Each repeated read injects thousands of duplicate tokens into the prompt and pushes sessions toward compaction. DiffRead sits locally between your coding agent and its model API, replacing repeated reads with a compact unchanged stub or a line-numbered unified diff while keeping every prior turn byte-identical so the provider KV cache stays intact.

## Contents

- [Installation](#installation)
- [What you get](#what-you-get)
- [Usage](#usage)
- [Configuration](#configuration)
- [How it works](#how-it-works)
- [Building from source](#building-from-source)
- [Contributing](#contributing)
- [License](#license)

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

From the menu you can run the first-time quick setup for detected CLI, IDE and Desktop agents, pause or resume deduplication in one click, run `diffread doctor` self-checks, switch between `Balanced`, `Safe` and `Max savings` presets, open the live web dashboard (with a built-in 6-step demo) or update and uninstall DiffRead without memorizing flags.

Quick diagnostic and control commands are also available directly:

```bash
diffread doctor --fix
diffread pause
diffread resume
diffread update
diffread uninstall
```

### Wrap any single agent session

Run an agent behind an ephemeral local proxy without editing any config files:

```bash
diffread -- claude
diffread -- codex
diffread -- opencode
diffread -- deepseek
```

DiffRead binds a free localhost port, injects the routed provider environment variables into the child process, prints the live inspector URL and outputs a token summary when the session exits.

### Run a persistent multi-agent daemon or background service

Start one local proxy in the foreground on `127.0.0.1:4789`:

```bash
diffread proxy
```

For Desktop and IDE apps launched from your OS launcher, install the background login service (Windows Registry startup, macOS LaunchAgent or Linux systemd user unit):

```bash
diffread service install
diffread service status
diffread service uninstall
```

Open `http://127.0.0.1:4789/_diffread` to view live token savings, prefix timeline bars and diff payloads. Query current metrics from another terminal with `diffread stats`.

### Configure agents automatically

Use the interactive selector to configure installed agents or target specific ones non-interactively. Native Desktop configs are patched with automatic backups for Claude Code (`~/.claude/settings.json`), OpenCode (`~/.config/opencode/opencode.json`), Codex (`~/.codex/config.toml`), ZCode (`~/.zcode/settings.json`), Cursor (`~/.cursor/hooks.json`), Factory Droid and GitHub Copilot:

```bash
diffread setup
diffread setup opencode --with-service
diffread setup codex --with-service
diffread setup cursor
diffread setup --all --desktop-env --with-service --non-interactive
diffread setup opencode --uninstall
```

Pass `--desktop-env` to also export user-level OS GUI environment variables (`HKCU\Environment` on Windows, `launchctl` on macOS, `~/.config/environment.d/90-diffread.conf` on Linux) for GUI apps that rely on environment routing.

List all 16 supported agents, transport modes and detection status:

```bash
diffread agents
```

<table>
  <tr>
    <td align="center" width="150">
      <img src=".github/assets/agents/claude-code.png" width="48" height="48" alt="Claude Code"><br>
      <b>Claude Code</b><br>
      <img src="https://shieldcn.dev/badge/support-CLI%20%2B%20IDE%20%2B%20Desktop-0a0a0a.svg?labelTextColor=8f8f8f&valueColor=ffffff" alt="CLI + IDE + Desktop">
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
      <img src="https://shieldcn.dev/badge/support-CLI%20%2B%20IDE-0a0a0a.svg?labelTextColor=8f8f8f&valueColor=ffffff" alt="CLI + IDE">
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

| Agent | Surfaces | Mode | Primary route |
| --- | --- | --- | --- |
| `claude-code` | CLI + IDE + Desktop | Proxy + hook | `ANTHROPIC_BASE_URL=http://127.0.0.1:4789/anthropic` |
| `opencode` | CLI + Desktop | Proxy | `ANTHROPIC_BASE_URL=http://127.0.0.1:4789/anthropic` |
| `codex` | CLI + IDE + Desktop | Proxy | `OPENAI_BASE_URL=http://127.0.0.1:4789/openai/v1` |
| `antigravity` | CLI + IDE | Proxy | `GOOGLE_GEMINI_BASE_URL=http://127.0.0.1:4789/gemini` |
| `github-copilot` | CLI + IDE | Proxy + hook | `OPENAI_BASE_URL=http://127.0.0.1:4789/copilot` |
| `factory-droid` | CLI + IDE | Proxy + hook | `ANTHROPIC_BASE_URL=http://127.0.0.1:4789/anthropic` |
| `pi` | CLI | Proxy | `ANTHROPIC_BASE_URL=http://127.0.0.1:4789/anthropic` |
| `oh-my-pi` | CLI | Proxy | `ANTHROPIC_BASE_URL=http://127.0.0.1:4789/anthropic` |
| `cline` | CLI + IDE | Proxy + hook | `ANTHROPIC_BASE_URL=http://127.0.0.1:4789/anthropic` |
| `cursor` | CLI + IDE | Hook + BYOK proxy | `~/.cursor/hooks.json` (`beforeReadFile`) |
| `grok-build` | CLI | Proxy | `XAI_BASE_URL=http://127.0.0.1:4789/xai/v1` |
| `kilo-code` | CLI + IDE | Proxy | `OPENROUTER_BASE_URL=http://127.0.0.1:4789/openrouter/v1` |
| `amp` | CLI | Proxy | `ANTHROPIC_BASE_URL=http://127.0.0.1:4789/anthropic` |
| `kimi-code` | CLI | Proxy | `KIMI_BASE_URL=http://127.0.0.1:4789/moonshot/v1` |
| `zcode` | CLI + Desktop | Proxy | `ZAI_BASE_URL=http://127.0.0.1:4789/zai/v4` |
| `deepseek` | CLI | Proxy | `DEEPSEEK_BASE_URL=http://127.0.0.1:4789/deepseek/v1` |

</details>

### Benchmark and trace replay

Run the deterministic 6-read benchmark on a 1,000-line TypeScript component or on any local file:

```bash
diffread bench
diffread bench --file src/app.ts --reads 6 --json
diffread replay session.jsonl
```

## Configuration

DiffRead works with zero configuration. To customize defaults, create `~/.diffread/config.toml`:

```toml
bind = "127.0.0.1"
port = 4789
dry_run = false
min_lines = 35
min_bytes = 1024
max_diff_ratio = 0.38
context_lines = 3
loop_breaker_turns = 2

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

Environment overrides are supported via `DIFFREAD_BIND`, `DIFFREAD_PORT`, `DIFFREAD_DRY_RUN`, `DIFFREAD_MIN_LINES`, `DIFFREAD_MAX_DIFF_RATIO` and `DIFFREAD_UPSTREAM_<PROVIDER>`.

## How it works

1. **Route resolution.** Incoming requests are routed by path prefix (`/anthropic`, `/openai`, `/gemini`, `/xai`, `/deepseek`, `/moonshot`, `/zai`, `/openrouter`, `/copilot`) or protocol auto-detection with zero upstream TLS MITM.
2. **Session fingerprinting.** Each request is mapped to a session key derived from its system prompt and first user message, isolating parallel sessions and subagents automatically.
3. **Compaction detection.** Active tool call IDs in the request are compared against cached baseline call IDs. Dropped baselines are evicted immediately so post-compaction reads pass through cleanly.
4. **Frozen replay and delta generation.** Historical tool results replay their exact frozen substitution from `SubstitutionLedger` so prior prompt bytes never drift. Newly appended file reads are stripped of `cat -n` or pipe line numbers, compared against the baseline with Patience diff and replaced with a stub or unified diff when within guardrails.
5. **Streaming telemetry.** Provider SSE responses stream directly to the agent without buffering while a background tap extracts `cache_read_input_tokens`, `cached_tokens`, `prompt_cache_hit_tokens` or `cachedContentTokenCount`.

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
