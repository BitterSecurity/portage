<!-- One drawing in adjoining slices, made by art/projects.js in BitterSecurity/.github. Keep the tags touching: whitespace between slices shows up as gaps. -->
<p align="center"
><a href="#install"><picture><source media="(max-width: 760px)" srcset="assets/readme/portage-hero-compact.webp"><img align="top" src="assets/readme/portage-hero.webp" width="100%" alt="portage by Bitter Security. Released. Move an AI coding session from one tool to another, and resume it there."></picture></a
><a href="#install"><picture><source media="(max-width: 760px)" srcset="assets/readme/portage-nav-install-compact.webp"><img align="top" src="assets/readme/portage-nav-install.webp" width="20%" alt="Install"></picture></a
><a href="https://github.com/BitterSecurity/portage/releases/latest"><picture><source media="(max-width: 760px)" srcset="assets/readme/portage-nav-releases-compact.webp"><img align="top" src="assets/readme/portage-nav-releases.webp" width="20%" alt="Releases"></picture></a
><a href="docs/superpowers/specs"><picture><source media="(max-width: 760px)" srcset="assets/readme/portage-nav-design-compact.webp"><img align="top" src="assets/readme/portage-nav-design.webp" width="20%" alt="Design"></picture></a
><a href="skill/portage/SKILL.md"><picture><source media="(max-width: 760px)" srcset="assets/readme/portage-nav-skill-compact.webp"><img align="top" src="assets/readme/portage-nav-skill.webp" width="20%" alt="Skill"></picture></a
><a href="https://discord.gg/TZUYsZgrRG"><picture><source media="(max-width: 760px)" srcset="assets/readme/portage-nav-discord-compact.webp"><img align="top" src="assets/readme/portage-nav-discord.webp" width="20%" alt="Discord"></picture></a
><a href="#why-its-not-just-a-file-copy"><picture><source media="(max-width: 760px)" srcset="assets/readme/portage-about-compact.webp"><img align="top" src="assets/readme/portage-about.webp" width="100%" alt="Hit a limit in one tool? Continue in another. portage finds the session, converts it and writes it into the other tool. One static binary, no API keys, and nothing leaves your machine."></picture></a
><a href="#quick-start"><picture><source media="(max-width: 760px)" srcset="assets/readme/portage-start-compact.webp"><img align="top" src="assets/readme/portage-start.webp" width="100%" alt="Two commands: find the session, then convert it. They can be copied from the text below."></picture></a
><a href="#status"><picture><source media="(max-width: 760px)" srcset="assets/readme/portage-tools-compact.webp"><img align="top" src="assets/readme/portage-tools.webp" width="100%" alt="Reads from and writes to Claude Code, Codex CLI, opencode, Qwen Code and Kimi Code. Reads from Copilot CLI and OMP. Verification differs per tool."></picture></a
><a href="#why-its-not-just-a-file-copy"><picture><source media="(max-width: 760px)" srcset="assets/readme/portage-how-compact.webp"><img align="top" src="assets/readme/portage-how.webp" width="100%" alt="More than a copy"></picture></a
><a href="#modes"><picture><source media="(max-width: 760px)" srcset="assets/readme/portage-handoff-compact.webp"><img align="top" src="assets/readme/portage-handoff.webp" width="50%" alt="A short handoff: by default the next agent gets the task, files touched, commands run and recent turns"></picture></a
><a href="#modes"><picture><source media="(max-width: 760px)" srcset="assets/readme/portage-replay-compact.webp"><img align="top" src="assets/readme/portage-replay.webp" width="50%" alt="Or the full replay: carry every message one to one, for archives and debugging"></picture></a
><a href="#workspace-context"><picture><source media="(max-width: 760px)" srcset="assets/readme/portage-workspace-compact.webp"><img align="top" src="assets/readme/portage-workspace.webp" width="50%" alt="Workspace included: the branch, uncommitted files and recent commits travel with the session"></picture></a
><a href="#what-doesnt-transfer"><picture><source media="(max-width: 760px)" srcset="assets/readme/portage-losses-compact.webp"><img align="top" src="assets/readme/portage-losses.webp" width="50%" alt="Losses are reported: anything that cannot be carried over is listed, not silently dropped"></picture></a
><a href="https://github.com/BitterSecurity/.github/blob/main/CONTRIBUTING.md"><picture><source media="(max-width: 760px)" srcset="assets/readme/portage-contribute-compact.webp"><img align="top" src="assets/readme/portage-contribute.webp" width="33.333%" alt="Contribute"></picture></a
><a href="https://github.com/BitterSecurity/portage/security/policy"><picture><source media="(max-width: 760px)" srcset="assets/readme/portage-report-compact.webp"><img align="top" src="assets/readme/portage-report.webp" width="33.333%" alt="Report a vulnerability"></picture></a
><a href="https://github.com/BitterSecurity/portage/releases/latest"><picture><source media="(max-width: 760px)" srcset="assets/readme/portage-releases-compact.webp"><img align="top" src="assets/readme/portage-releases.webp" width="33.333%" alt="Releases"></picture></a
><a href="LICENSE-MIT"><picture><source media="(max-width: 760px)" srcset="assets/readme/portage-legal-compact.webp"><img align="top" src="assets/readme/portage-legal.webp" width="100%" alt="Sessions can contain secrets. Handle converted files and backups with care. MIT or Apache-2.0."></picture></a
></p>

## Quick start

```sh
# From Claude Code, continue a Codex session you described from memory:
portage find    --from codex "login page password encryption"   # ranked + summaries
portage convert --from codex --to claude-code --match "login encryption" --cwd "$PWD"
# → cd <cwd> && claude --resume <id>
```

Single static binary. Local-first — no network, no API keys, nothing leaves
your machine.

## Install

```sh
cargo install --locked --path .
```

For a published build, download the ZIP for your OS and CPU plus `SHA256SUMS`
and `provenance.jsonl` from the same GitHub release. Obtain the reviewed commit
from the release tag independently. Before extracting, use a recent GitHub CLI:

```sh
gh attestation verify "$ARCHIVE" --bundle provenance.jsonl --repo BitterSecurity/portage \
  --source-ref refs/heads/main --source-digest "$REVIEWED_COMMIT" \
  --signer-workflow BitterSecurity/portage/.github/workflows/distribution.yml
```

Extract into a new directory. On Unix, run `chmod +x portage`. Place the binary
on PATH and run `portage doctor`. The distribution workflow tests an isolated
install, uninstall and extraction on Linux, Windows and macOS. Only an explicit
dispatch on the reviewed main commit can publish a new GitHub version. Native
checks must pass first. These are not Apple notarization or Windows code signatures.

<details open>
<summary><b>Why it's not just a file copy</b></summary>
<br>

**Carry an AI coding-agent session from one harness to another — and resume it
natively on the other side.**

You hit a wall in one tool: a quota limit, a bug the other model debugs better,
a teammate on a different agent. Today you re-explain everything. `portage`
finds the session you mean, converts it, and writes it into the target tool's
own store so its `--resume` lists and continues it.

> The name is the act of carrying a canoe overland between two rivers.

### Why it's not just a file copy

Two different problems, and portage handles both:

1. **Format** — every harness stores sessions in its own private, versioned,
   usually-SQLite-or-JSONL shape. The hard part is writing a session the target
   will actually *resume* (e.g. Claude Code needs a `uuid`/`parentUuid` chain
   and the right `encoded-cwd` directory; Codex needs a SQLite index row).
2. **Context** — blindly replaying hundreds of messages is the wrong way to
   *continue work*: it is bulky, carries stale tool output as if current, and
   injects another model's reasoning. portage's default `handoff` mode distills
   an **action-preserving briefing** (task · files touched · commands run ·
   recent exchange) and lets the target agent re-read the live files itself.

Both are backed by research and real-install validation — see
[`docs/superpowers/specs/`](docs/superpowers/specs/).

</details>

<details open>
<summary><b>Supported tools and verification</b></summary>
<br>

### Status

| harness      | source | target | verification |
|--------------|:------:|:------:|--------------|
| Claude Code  | ✅ | ✅ | **real** — read + `claude --resume` round-trip verified |
| Codex CLI    | ✅ | ✅ | **real** — read verified incl. function/custom tool calls, reasoning |
| opencode     | ✅ | ✅ | **real** — read verified on a 57k-part live session; write verified on a live opencode-compatible store: converted session listed and resumed natively |
| Qwen Code    | ✅ | ✅ | synthetic round-trip |
| Kimi Code    | ✅ | ✅ | synthetic round-trip |
| Copilot CLI  | ✅ | —  | tolerant reader, unverified |
| OMP          | ✅ | —  | v3 JSONL reader; synthetic fixtures |

"real" = run against actual sessions on a live install, parsed block counts
matched ground truth, and (Codex→Claude Code) `claude --resume` loaded the
converted session and restated the task. On-disk formats are vendor-private and
reverse-engineered; confirm a real resume with `portage inspect` against your
installed version.

opencode's store is a live multi-table SQLite database, so the writer
registers rows the same way the app itself does — one transaction, session +
message chain + parts, tool results merged into their call's `tool` part. No
event rows are needed (the materialized tables are the source of truth).
opencode-compatible forks that keep their own data dir work via
`PORTAGE_OPENCODE_DB`.

Not yet implemented (no local install to validate against, and speculative
writes into a live store risk corruption): Goose, Hermes, OpenClaw. Amp
(cloud-authoritative) and Aider (no session/resume) can only ever be read
sources. Adding a harness is one `reader` + `writer` (+ `registrar`).

</details>

<details open>
<summary><b>Usage, modes, history and reports</b></summary>
<br>

### Usage

```sh
portage doctor                         # offline installation report (JSON)
portage harnesses                      # what's supported, and read/write caps
portage list    --from codex           # sessions, newest first, with summaries
portage find    --from codex "<words>" # ranked candidates for a description
portage find    --from codex --latest  # the most recent session
portage inspect <path>   --from codex  # parsed structure of one session
portage diagnose <path> --from omp --format json # shareable offline diagnostics
portage integrity <original> <converted> --from codex --to claude-code # JSON comparison
portage convert <path>   --from codex --to claude-code --cwd "$PWD"
```

#### Installation diagnostics

`portage doctor` prints a versioned, sanitized JSON report without accessing
sessions, creating directories or database files, using the network, or running
any discovered program. It reports the package version, build OS and
architecture, SQLite version and an in-memory SQLite check. Its checks cover
the running binary and the first executable `portage` found in PATH; paths and
environment values are never printed. Duplicate PATH entries, an absent/empty
PATH, a missing binary, or a PATH binary different from the running executable
produce a warning. An inaccessible running binary or failing SQLite check
produces a failure. Exit status is zero for pass or warning and nonzero for
failure. The report's `schema_version` is 1; overall and per-check statuses are
`pass`, `warn`, or `fail`.

PATH selection is an approximation, not a shell lookup: it uses PATH order,
Unix executable permission bits, and on Windows PATHEXT (or the standard
defaults), without testing execution, shell aliases, platform execution policy,
or Windows' other search locations. File permissions do not guarantee that the
current user can execute a file. The report cannot prove harness availability,
session compatibility, or a native resume.

#### Shareable diagnostics

Run `portage diagnose <session-path> --from omp --format json` to produce an
offline support report on stdout without writing, fetching, or sending anything.
It reads the selected session through the source adapter; it never includes
session content, identifiers, paths, timestamps, tool arguments or results,
or adapter error messages. The opencode SQLite source is not supported by
`diagnose`: its adapter may create database files or sidecars while reading,
which would violate the no-writes contract. The report has `schema_version: 1` and a fixed
`status`. Successful reports count messages, blocks, failed tool results,
unmatched calls and results (matched by nonempty ID and multiplicity), queued inputs,
and adapter-reported loss categories. `lossy_input` means the adapter reported
at least one loss, not that every possible loss was detected. `media_present`
is based on OMP's reported omitted images on the imported active branch; it is
`null` for other adapters, where media presence is unknown. Inactive branches
and content the adapter cannot recognize are not inspected for media.

Failures also produce a sanitized report on stdout, with status
`unsupported_source`, `source_error`, or `invalid_arguments`, and exit nonzero.
The usual `--format toon|json|text` and `PORTAGE_FORMAT` apply; invalid format
or unparseable format selection falls back to JSON. These reports omit details
needed to identify an offending input, so investigate locally with `inspect`
only when it is safe to expose the session.

#### Local conversation history

History is opt-in: it never discovers or automatically collects sessions. Select
only standalone conversation files, not authentication files, credentials,
databases, or live multi-file stores. The command copies bytes without parsing
or redacting them; conversations themselves can contain secrets. Choose a
secure location with a pre-existing parent directory:

```sh
portage history backup --store /secure/parent/portage-history /path/to/conversation.jsonl
portage history list --store /secure/parent/portage-history
portage history restore --store /secure/parent/portage-history <snapshot-id> /path/to/new-file.jsonl
```

On Linux and macOS, the store is created with owner-only permissions, and an
existing store must be owned by the current user and inaccessible to group and
others. Snapshots and recovered files are owner-only. Path components must not
be symbolic links or `..`; source and snapshot files must be regular files
with no hard links. Restoration creates a new file and refuses to overwrite
anything. Snapshot SHA-256 is verified before a destination is created; it
detects accidental corruption, not malicious edits by someone who can modify
the private store. A failed destination write can leave a partial new file.
Backups are not encrypted; protect and dispose of the store accordingly.
Concurrent changes to the source can produce an inconsistent snapshot; back up
a quiescent file. Files are loaded into memory during backup and recovery.

Windows supports the same commands on local, persistent-ACL volumes. Let
`history backup` create its store. The store, snapshots and restored files use
a protected, current-user-only access list. Inherited or extra permissions,
junctions, other reparse points, alternate streams, network paths and `..`
are rejected. Use an ordinary drive path or a relative path on a local drive.
As on Unix, snapshots are plaintext and restores never overwrite existing files.

Commands output JSON with a status and, on backup/list, opaque snapshot IDs;
they never print file contents or paths. `history_error` is deliberately generic;
invalid arguments exit 2, other failures exit 1. Other operating systems report
`unsupported_os`. There is no deletion or retention policy: manage the private
store yourself.

#### Migration integrity report

`portage integrity <original> <converted> --from <harness> --to <harness>`
reads two existing session files and prints a sanitized, standalone JSON report.
It never converts, writes, runs a target application, or sends data. It does not
include paths, session identifiers, messages, tool arguments or adapter errors.
The `--mode unknown|replay|handoff` option records your claim only; the default
is `unknown` and provenance is not verified.

The report compares each adapter's parsed intermediate representation (IR):
message and block counts, adapter-reported loss counts, and positional role and
content differences. `role_order_equal` means the role sequence is identical;
`content_equal` compares the ordered block types and their text, tool names,
arguments, results and error flags. Tool IDs, timestamps, session metadata and
pending state are not compared. Positional mismatch counts do not align
insertions or identify individual edits, so one inserted message can shift
later comparisons. Neither equality nor an absence of reported loss proves the
original format was fully understood or that a native resume works.

Handoff intentionally summarizes and drops content; replay may add a resume
preamble, and individual formats can omit or transform content. Differences
therefore require interpretation, not automatic failure or a claim that a
conversion is defective. Unrecognized input, format coverage, conversion
provenance and native resume remain unknown or untested. The opencode SQLite
adapter is unsupported on either side because its reader can create database
files or sidecars. Other registered file readers are supported, but their
private formats and platform behavior are not comprehensively verified.

Schema version 1 uses `status: ok` and exit 0 for any completed comparison,
including differences; exit 1 reports `unsupported_source`,
`unsupported_target`, `source_error`, or `target_error`; exit 2 reports
`invalid_arguments`. Errors contain no offending values. The command always
emits JSON, independent of `PORTAGE_FORMAT`.

#### Finding a session (even vaguely)

You rarely remember the file path. Describe the session instead — `find` reads
each candidate and prints a one-line summary (task · files · tools), ranked by
match. You don't need exact keywords; a miss falls back to recent sessions to
browse. Then convert by description, or `--latest`:

```sh
portage convert --from codex --to claude-code --match "login encryption" --cwd "$PWD"
portage convert --from codex --to claude-code --latest --cwd "$PWD"
```

`--cwd` matters for Claude Code: resume only finds the session when the
encoded-cwd directory matches where you launch `claude`.

#### Modes

- `--mode handoff` (default) — compact action-preserving briefing + recent
  turns. Reasoning and stale tool output dropped; secrets redacted. Best for
  *continuing work*.
- `--mode replay` — faithful 1:1 of every message, for archival/debugging.

#### Workspace context

Both modes carry a **workspace snapshot** of the source work tree, captured at
convert time: repo/remote, branch @ HEAD, uncommitted files, recent commits.
The target agent resumes knowing which branch it is on and what was in flight —
without stale file contents (files live on disk; the brief points at them).
Non-git directories simply omit the section. `--cwd` overrides the tree
inspected, and doubles as the resume directory.

#### Output format

Commands other than `doctor`, `integrity`, and `history` render the same way by default: **TOON** (Token-Oriented Object
Notation, tab-delimited) — uniform tables at ~30–55% fewer tokens than JSON
with equal retrieval accuracy, plus `[N]`/`{fields}` headers that make
truncation detectable. `--format json` for scripts, `--format text` for plain
lines; set `PORTAGE_FORMAT` to pin a default.

```sh
$ portage find --from claude-code "login encryption" --limit 2
from: claude-code
query: login encryption
latest: false
hits[2	]{terms	modified	title	cwd	summary	locator}:
  2	2026-11-02T10:37:00Z	login page	/home/u/proj	fix login password…	/home/u/.claude/projects/…/a.jsonl
  1	2026-11-01T18:02:00Z	auth refactor	/home/u/proj2	refactor auth flow…	/home/u/.claude/projects/…/b.jsonl
```

`convert` prints `target_session_id`, the exact `resume:` command, artifacts,
and conversion notes in the same format (notes also go to stderr as `•` lines).

</details>

<details>
<summary><b>MCP server and skill</b></summary>
<br>

### Thin wrappers: MCP + skill

The CLI is the whole product; these make it one step from inside an agent.

**MCP** — `portage mcp` is a stdio MCP server exposing `find`, `inspect`, and
`convert`. Register it with your harness:

```json
{ "mcpServers": { "portage": { "command": "portage", "args": ["mcp"] } } }
```

Then just say *"continue my Codex session about the login encryption work"* —
the agent runs `find` (doing the fuzzy, cross-language matching itself from the
summaries), picks the session, and `convert`s it. portage stays model-free; the
model that is already there does the semantic judgment.

**Skill** — copy [`skill/portage/SKILL.md`](skill/portage/SKILL.md) into your
harness's skills directory (e.g. `~/.claude/skills/portage/`) to teach the
find → convert flow.

</details>

<details open>
<summary><b>Platforms and limits</b></summary>
<br>

### Platforms

OMP sessions are discovered under `~/.omp/agent/sessions`; set
`PORTAGE_OMP_SESSIONS_DIR` to the sessions directory for a profile or custom
location, or pass a JSONL path directly to `inspect` or `convert`. OMP is
read-only; attachments and archived compressed sessions are not fetched.
Import follows the recorded active branch and reports unsupported content as
conversion losses. A malformed parent chain is rejected.

Home-relative stores (Codex, Claude Code, Qwen, Kimi) resolve the same on Linux,
WSL, macOS, and Windows via the OS home dir. opencode uses the OS data dir
(`~/.local/share`, `~/Library/Application Support`, or `%APPDATA%`); set
`PORTAGE_OPENCODE_DB` to override. Verified on WSL/Linux; macOS and
native-Windows paths resolve per-OS but are not yet confirmed on-platform.

The native CI matrix runs synthetic installation diagnostics, OMP and conversion integration tests on
Linux, macOS, and Windows. Each completed test job uploads a
`native-result-<runner>` JSON artifact with the checked-out git SHA, runner
platform and architecture, package version, test scope, and outcome. Consult
the artifacts for actual per-commit results; a configured runner is not itself
proof of a passing run or of native resume in an installed harness.

### What doesn't transfer

Reported, never silently dropped: per-turn model switches, sandbox posture,
thread branching (flattened), reasoning (summary text only; dropped entirely in
handoff). Open tool calls and queued input are carried into the resume brief.

</details>

<details>
<summary><b>Development</b></summary>
<br>

### Development

```sh
cargo test        # synthetic fixtures + a real-schema opencode read + find ranking
```

Design and research notes live in
[`docs/superpowers/specs/`](docs/superpowers/specs/).

</details>

## License

MIT OR Apache-2.0.
