# kai

This application allows to copy agents/skills/commands in project.

## Requirements

rust

## Define source environment variable

```bash
export KAI_SOURCE_PATH=<path> 
```

## How to build kai

```bash
cargo run
```

## How to show debug information

```
RUST_LOG=debug cargo r
```

## Install agents/skills/commands

```bash
cargo r <project_path>
```

## Convert to model

```bash
cargo r <project_path> convert
```

It allows to convert from current model to new one.


## Update model

```bash
cargo r <project_path> update
```

This command allows to update agents/skills/commands.
