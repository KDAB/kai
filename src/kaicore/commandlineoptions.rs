/****************************************************************************
**
** This file is part of the KAI project.
**
** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
**
** SPDX-License-Identifier: MIT
**
****************************************************************************/

use crate::{completions::completion::CompletionType, kaicore::tooltype::ToolType};
use clap::{Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(author, version, about, long_about = None)]
pub struct Cli {
    #[command(subcommand)]
    /// Optional => we can use without command
    pub command: Option<Commands>,
    #[arg(
        long = "global",
        short = 'g',
        help = "Use global path ($HOME/) instead of a project path",
        conflicts_with = "path"
    )]
    pub global: bool,
    #[arg(help = "Path to your project")]
    pub path: Option<String>,
}

#[derive(Debug, Subcommand)]
#[command(author, version, about, long_about = None)]
pub enum SourceSubCommands {
    #[command(arg_required_else_help = false, long_about = "Add source repository.")]
    Add {
        #[arg(help = "The path or URL of the source repository to add.")]
        url: String,
        #[arg(help = "Name of repository")]
        name: Option<String>,
    },
    #[command(
        arg_required_else_help = false,
        long_about = "Remove source repositories."
    )]
    Remove {},
    #[command(
        arg_required_else_help = false,
        long_about = "List source repositories."
    )]
    List {},
    #[command(
        arg_required_else_help = false,
        long_about = "Enable source repositories."
    )]
    Enable {},
    #[command(
        arg_required_else_help = false,
        long_about = "Update source repositories."
    )]
    Update {},
}

#[derive(Debug, Subcommand)]
#[command(arg_required_else_help = false)]
pub enum Commands {
    #[command(
        arg_required_else_help = false,
        long_about = "Convert the installed agents/skills/commands for use with another tool."
    )]
    Convert {
        #[arg(
            long = "from",
            help = "Deployment to convert from.",
            value_enum,
            ignore_case = true,
            requires = "to"
        )]
        from: Option<ToolType>,
        #[arg(
            long = "to",
            help = "Deployment to convert to.",
            value_enum,
            ignore_case = true,
            requires = "from"
        )]
        to: Option<ToolType>,
    },
    #[command(
        arg_required_else_help = false,
        long_about = "Update installed agents/skills/commands to the latest version."
    )]
    Update {
        #[arg(
            long = "agent",
            help = "Specify the agent to update",
            value_enum,
            ignore_case = true
        )]
        agent: Option<ToolType>,
        #[arg(long = "yes", short = 'y', help = "Automatically confirm the update.")]
        autoconfirm: bool,
    },
    #[command(
        arg_required_else_help = false,
        long_about = "Remove the installed agents/skills/commands from your project."
    )]
    Remove {},
    #[command(
        arg_required_else_help = false,
        long_about = "List all deployments that are installed in the project directory."
    )]
    List {},
    #[command(
        arg_required_else_help = false,
        long_about = "Manage source repositories (Add/Remove/List/Enable/Update repositories)."
    )]
    Source {
        #[command(subcommand)]
        sub_command: SourceSubCommands,
    },
    #[command(
        arg_required_else_help = false,
        long_about = "Display the current settings."
    )]
    Settings {},
    #[command(
        arg_required_else_help = false,
        long_about = "Change the folder for repositories."
    )]
    ChangeRepositoriesFolder {},
    #[command(arg_required_else_help = false, long_about = "List all tools.")]
    Tools {},
    #[command(arg_required_else_help = false, long_about = "Install tools.")]
    Install {
        #[arg(
            long = "agent",
            help = "Specify agent(s) to install. Can be specified multiple times."
        )]
        agents: Vec<String>,
        #[arg(
            long = "skill",
            help = "Specify skill(s) to install. Can be specified multiple times."
        )]
        skills: Vec<String>,
        #[arg(
            long = "command",
            help = "Specify command(s) to install. Can be specified multiple times."
        )]
        commands: Vec<String>,
        #[arg(
            long = "instruction",
            help = "Specify instruction(s) to install. Can be specified multiple times."
        )]
        instructions: Vec<String>,
        #[arg(
            long = "tool",
            help = "Specify target tool(s) to deploy to (claude, codex, gemini, copilot, opencode). Can be specified multiple times.",
            value_enum,
            ignore_case = true
        )]
        tools: Vec<ToolType>,
        #[arg(
            long = "all",
            help = "Install all available elements",
            conflicts_with_all = ["agents", "skills", "commands", "instructions"]
        )]
        all: bool,
    },
    #[command(
        hide = true,
        arg_required_else_help = true,
        long_about = "Print the completion script for the given shell (bash, zsh, powershell)."
    )]
    Completions {
        #[arg(
            help = "Shell to generate the completion script for (bash, zsh, powershell).",
            value_enum
        )]
        shell: CompletionType,
    },
}

#[cfg(test)]
mod tests {
    use crate::kaicore::commandlineoptions::*;

    #[test]
    fn test_conflict_all() {
        assert!(Cli::try_parse_from(["kai", "install", "--all", "--agent", "foo"]).is_err());
        assert!(Cli::try_parse_from(["kai", "install", "--all"]).is_ok());
    }
}
