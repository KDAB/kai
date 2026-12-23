# kai

This application enables the deployment of agents, skills, commands, and instructions directly into your project. You can configure and specify which AI tools to integrate, such as:
- Claude CLI
- Gemini CLI
- Copilot
- OpenCode (deploys to `.claude/`, compatible with the Claude CLI layout)
- OpenAI Codex (see [Codex support](#codex-support) for what is and isn't deployed)

To list the supported tools, run:

```bash
kai tools
```

## Requirements

Rust environment (ensure cargo and rustc are installed and configured).

## How to build kai

To build the project, run:

```bash
cargo b
```

Before contributing, install the [pre-commit](https://pre-commit.com) hooks that CI runs:

```bash
pre-commit install
```

CI also checks dependencies (known vulnerabilities, licenses, sources) with
[cargo-deny](https://github.com/EmbarkStudios/cargo-deny), configured in `deny.toml`. To run it locally:

```bash
cargo install --locked cargo-deny
cargo deny check
```

## How to install kai

Prebuilt binaries for Linux (x86_64, aarch64), macOS (Apple silicon) and Windows (x86_64) are
attached to each [release](https://github.com/KDAB/kai/releases); they are built when a `v*` tag
is pushed. The Linux binaries need glibc 2.35 or newer (Ubuntu 22.04, Debian 12).

To install the project in ~/.cargo/bin

```bash
cargo install --path .
```

To build libgit2 and OpenSSL from source and link them statically, as the release binaries do,
add `--features vendored`.

If kai is built manually in source, replace in each command `kai` with `cargo r --`

### Shell completion

kai provides shell completions for bash, zsh and PowerShell: pressing <kbd>Tab</kbd> completes
the subcommands (`convert`, `source`, `install`, …), their options, and the tool names
(`claude`, `gemini`, `copilot`, `opencode`, `codex`) expected by `--from`, `--to` and `--agent`.

`kai completions <shell>` prints the completion script on the standard output. The script is not
installed anywhere: your shell evaluates it at startup, so it is always in sync with the installed
kai. `kai` must therefore be in your `PATH` (see `cargo install` above).

#### Bash

Add to `~/.bashrc`:

```bash
eval "$(kai completions bash)"
```

Then open a new terminal, or reload the file in the current one with `source ~/.bashrc`.

Bash never completes through an alias: an alias for `kai` gets completion only if you register it
too, after the `eval` line, e.g. `complete -F _kai k` for `alias k=kai`.

#### Zsh

Add to `~/.zshrc`, after `compinit`:

```zsh
eval "$(kai completions zsh)"
```

Then open a new terminal, or run `source ~/.zshrc`. If your `~/.zshrc` does not call `compinit`
yet (frameworks such as Oh My Zsh already do), add `autoload -Uz compinit && compinit` before
the `eval` line.

#### PowerShell

Add to your PowerShell profile (`$PROFILE`):

```powershell
Invoke-Expression (&kai completions powershell | Out-String)
```

To find your profile path, run `echo $PROFILE` in PowerShell.

## Setup kai

### External Repositories

Since version 0.3, KAI relies exclusively on external repositories.
It fetches agents/commands/skills/instructions from external repositories, instead of assuming they are part of the same repository.

Each repository is expected to have the following folders (though not all are required):

- agents
- commands
- skills
- instructions


To get started, you need to add a new repository.

For example, to add the agent-skills repository from The Qt Company:

```bash
kai source add https://github.com/TheQtCompanyRnD/agent-skills
```

After adding the repository, KAI will allow you to install Agents, Skills, Commands, or Instructions from it.

### Local Repositories

For adding local repository (without cloning):

```bash
kai source add <local path>
```

Kai will directly reference the local repository, so edits in <local path> will be visible to Kai and will be synced.

### Repositories folder

Kai clones remote repositories into a folder that it asks for on first use (the current directory
is proposed). To change it later, run:

```bash
kai change-repositories-folder
```

### Settings

Kai also stores your settings in a local configuration file:

- `~/.config/kai/config.toml` (or `$XDG_CONFIG_HOME/kai/config.toml`) on linux, `$HOME/Library/Application Support/kai/config.toml` on macOS or `{FOLDERID_RoamingAppData}/kai/config.toml` on Windows

Stored values:

- `last_project_path`
- `source_repositories`
- `project_history_paths`
- `repository_folder`

To display them, run:

```bash
kai settings
```


### Installation
To install agents, skills, commands, and/or instructions interactively, run:

```bash
kai <project_path> install
```

To install into your global directory (`$HOME/`) instead of a project path:

```bash
kai --global install

or

kai -g install
```

Without `<project_path>` or `--global`, kai asks where to install.

You can also install non-interactively by specifying the elements and target tool(s):

```bash
kai --global install --skill bummer --skill adversarial-review --instruction learn-from-mistakes --tool claude --tool codex
```

Supported options for `install`:
- `--agent <NAME>`: Agent to install (can be specified multiple times).
- `--skill <NAME>`: Skill to install (can be specified multiple times).
- `--command <NAME>`: Command to install (can be specified multiple times).
- `--instruction <NAME>`: Instruction to install (can be specified multiple times).
- `--tool <TOOL>`: Target tool(s): `claude`, `codex`, `gemini`, `copilot`, `opencode`.
- `--all`: Install all available elements.

Without a terminal (in CI, for instance), kai cannot ask anything: give a project path or
`--global`, and configure the repositories folder beforehand, or kai stops with an error.

## Codex support

OpenAI Codex does not use the same on-disk layout as the Claude CLI, so kai
treats deployment types accordingly for the Codex target:

- **Skills** are deployed natively to `.codex/skills/<name>/` (globally
  `~/.codex/skills/`). Codex discovers them automatically; they appear in the
  interactive TUI under the `/skills` entry and the model can load them on its
  own. Bundled skill files (for example a skill's `scripts/` folder) are copied
  alongside `SKILL.md`. Skills that shell out to such files should resolve them
  via an absolute `SKILL_DIR`, because the session's working directory is the
  target project, not the skill folder.
- **Instructions** are deployed directly into `.codex/AGENTS.md` (globally
  `~/.codex/AGENTS.md` or `<project>/AGENTS.md`), enclosed in `<!-- kai:start:<name> -->`
  markers for idempotent merging and updates.
- **Commands** are **not** deployed. Codex has no equivalent of Claude's custom
  slash commands, so command deployment is skipped for the Codex target.
- **Agents** are installed in `.codex/agents/` for a project or
  `~/.codex/agents/` globally. For example, `reviewer.agent.md` becomes
  `reviewer.agent.toml`. kai turns the name into a lowercase slug, copies
  the description and uses the Markdown body as `developer_instructions`.
  It deploys the agent's skills alongside it. `kai update` refreshes the
  TOML file from the original Markdown.
  Without a manifest, kai matches existing TOML files by filename. For
  example, an update can replace a hand-written `reviewer.toml` when an
  enabled repository provides `agents/reviewer.md`. Check the proposed
  paths before confirming the update.

To install the strict reviewer for your user account, run
`kai --global install --agent code-review-strict --tool codex`.
Start a new Codex session and ask it to delegate a review to
`code-review-strict`. The agent picker shows active threads. See the
[Codex subagent documentation](https://developers.openai.com/codex/subagents/)
for details on custom roles.

## How to show debug information

For kai developers, additional debugging information can be obtained by running:

```
RUST_LOG=debug cargo r
```

## Switching to another AI tool

To convert the installed skills/agents/commands from the current AI tool to a new one (e.g. from Claude CLI to copilot, or vice-versa), use:

```bash
kai <project_path> convert
```

or

```bash
kai <project_path> convert --from <tool type> --to <tool type>
```

This will copy all installed files, whether they come from kai or not, into the appropriate directory structure for the chosen AI tool.

Use `kai --global convert` to convert the deployment in your global directory (`$HOME/`).

## Update agents/skills/commands

To update existing agents, skills, or/and commands, run:

```bash
kai <project_path> update
```

It will only update the agents/skills/commands that were previously installed, including their dependencies, but it will not install new agents.

The items to update come from the tool folder's [installation manifest](#installation-manifest):
each one is taken from the repository it was installed from, or from another enabled
repository providing it. Instruction blocks are updated too, and your own files are
never overwritten, even when a repository has a file with the same name. Items that
no enabled repository provides any more are reported and left as they are. A folder
deployed by an older kai, without a manifest, is updated as before: every deployed
file found in an enabled repository is rewritten.

```bash
kai <project_path> update -y
```

It will not ask confirm as last step.

To update only the deployment of one tool:

```bash
kai <project_path> update --agent <tool type>
```

Use `kai --global update` to update the deployment in your global directory (`$HOME/`).

### Renamed skills

A repository that renames a skill can say so in the front matter of the new
`SKILL.md`, with the folder name of the skill it replaces:

```yaml
---
name: writing-qt
description: Qt coding rules
replaces: [review-qt]
---
```

`replaces` takes one folder name or a list of them. When an update finds an
installed skill that no enabled repository provides any more, and another skill
names it in `replaces`, it installs that skill, removes the folder of the old
one and lists the new one in the manifest for every tool that had the old one.
The update shows this before it asks for confirmation:

```
Replaced skills, the old folder will be removed:
  - review-qt -> writing-qt
```

A folder deployed by an older kai, without a manifest, is handled the same way:
there, every folder in `skills/` that holds a `SKILL.md`, that no enabled
repository provides and that another skill replaces is taken as installed by
kai. A skill that still exists under its old name is never replaced, even when
it cannot be loaded, and the old folder stays when its replacement could not be
installed; the update then fails.

### Skills that need an instruction

Some skills only work together with an instruction: the skill holds the
procedure, the instruction tells the assistant when to use it. Such a skill names
its instructions in its front matter:

```yaml
---
name: bummer
description: ...
instructions: [learn-from-mistakes]
---
```

kai does not install these instructions with the skill, because the instruction
file (`CLAUDE.md`, `AGENTS.md`, ...) is yours. After `kai install` and
`kai update` it tells you when one is missing, and how to install it:

```text
Skill 'bummer' needs the instruction 'learn-from-mistakes', which is not installed for Claude CLI.
Install with: kai --global install --instruction learn-from-mistakes --tool claude
```

An instruction counts as installed when its block, as kai writes it, is in the
instruction file of the deployment or, for a project, in the global one. If you
wrote your own version of the instruction instead, ignore the message.

## Remove deployment

```bash
kai <project_path> remove
```

This command allows to remove deployment in project path.

To remove from your global directory (`$HOME/`):

```bash
kai --global remove
```

Only what kai installed is removed: the agents, commands, skills and instruction
blocks listed in the tool folder's manifest (see [Installation manifest](#installation-manifest)).
Your own files in the tool folder (`settings.json`, your own commands…) are kept,
and the folder itself is only removed when nothing is left in it. When a folder
is shared by several tools (`.claude` by Claude and OpenCode), removing one tool
keeps the items the other one still uses.

A folder deployed by an older kai has no manifest. In that case kai asks before
removing the whole tool folder, including the files it did not install; the
default answer is no.

## List AI tool and files list

To show which deployments are installed in the project directory, run:

```bash
kai <project_path> list
```

To list deployments from your global directory (`$HOME/`):

```bash
kai --global list
```

Each tool lists the items recorded in its manifest, with the repository they come
from. For a folder deployed by an older kai, without a manifest, the deployed
files are listed instead.

## Installation manifest

Every deployment and update records what it installed in a `kai-manifest.toml`
file at the root of the tool folder (`.claude/`, `.gemini/`, `.codex/`,
`.github/`, `~/.copilot/`…). `remove` and `list` rely on it.

```toml
version = 1

[[files]]
name = "example"
repository_name = "KDAB repo"
installed_at = 2026-11-04T09:00:00Z
tool_type = "claude"
kind = "skill"
```

`name` is the file name for agents and commands, the folder name for skills, and
the block name for instructions. The file is managed by kai: do not edit it by hand.

## Add repository

```
kai source add <url> [name]
```
This command allows to add repository. Without `name`, kai asks for one.

`<url>` can also be a local path, see [Local Repositories](#local-repositories).

## Add repository from a catalog

```
kai catalog
```
This command lists the repositories from the catalog shipped with kai, asks you to select one and adds it like `kai source add`.

To use your own catalog instead:

```
kai catalog <path/to/catalog.json>
```

A catalog is a JSON array of repositories, each with a `name` and a `url`:

```json
[
  { "name": "agent-skills", "url": "https://github.com/TheQtCompanyRnD/agent-skills" }
]
```

The builtin catalog is `data/catalogs.json`; it is embedded in the binary at build time.

## Remove repositories

```
kai source remove
```
This command allows to remove repositories.

## List repositories

```
kai source list
```
This command allows to list repositories

## Enable/disable repositories

```
kai source enable
```
This command allows to enable or disable repositories

## Update repositories

```
kai source update
```
This command allows to update repositories
