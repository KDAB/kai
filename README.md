# kai

This application enables the deployment of agents, skills, and commands directly into your project. You can configure and specify which AI tools to integrate, such as:
- Claude CLI
- Gemini CLI
- Copilot
- opencode: OpenCode (Claude Code-compatible)
- codex: OpenAI Codex CLI


## Requirements

Rust environment (ensure cargo and rustc are installed and configured).

## How to build kai

To build the project, run:

```bash
cargo b
```

## How to install kai

To install the project in ~/.cargo/bin

```bash
cargo install --path .
```

## Kai: Source Directory Setup

### Directory Location

Kai requires the path to the source directory, which contains:

- Agents
- Commands
- Skills

### Export the Path

Set the environment variable using:


```bash
export KAI_SOURCE_PATH=<path> 
```

Kai also stores your settings in a local configuration file:

- `~/.config/kai/config.toml` (or `$XDG_CONFIG_HOME/kai/config.toml`) on linux, `$HOME/Library/Application Support/kai/config.toml` on macOS or `{FOLDERID_RoamingAppData}/kai/config.toml` on Windows

Stored values:

- `last_project_path`
- `source_repositories`
- `project_history_paths`


### Installation
To install agents, skills, and/or commands, run:

```bash
cargo r <project_path>
```

To install into your global directory (`$HOME/`) instead of a project path:

```bash
cargo r -- --global
```

## How to show debug information

For kai developers, additional debugging information can be obtained by running:

```
RUST_LOG=debug cargo r
```

## Switching to another AI tool

To convert the installed skills/agents/commands from the current AI tool to a new one (e.g. from Claude CLI to copilot, or vice-versa), use:

```bash
cargo r <project_path> convert
```

This will copy all installed files, whether they come from kai or not, into the appropriate directory structure for the chosen AI tool.

## Update agents/skills/commands

To update existing agents, skills, or/and commands, run:

```bash
cargo r <project_path> update
```

It will only update the agents/skills/commands that were previously installed, including their dependencies, but it will not install new agents.

## Remove deployment

```bash
cargo r <project_path> remove
```

This command allows to remove deployment in project path.

To remove from your global directory (`$HOME/`):

```bash
cargo r -- --global remove 
```

## List AI tool and files list

To show which deployments are installed in the project directory, run:

```bash
cargo r <project_path> list
```

## Add repository

```
cargo r add-repository <url>
```
This command allows to add repository.

## Remove repositories

```
cargo r remove-repositories
```
This command allows to remove repositories.

## List repositories

```
cargo r list-repositories
```
This command allows to list repositories

To list deployments from your global directory (`$HOME/`):

```bash
cargo r -- --global list 
```

## Enable/disable repositories

```
cargo r source enable
```

