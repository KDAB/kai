/****************************************************************************
**
** This file is part of the KAI project.
**
** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
**
** SPDX-License-Identifier: MIT
**
****************************************************************************/

use clap::{Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(author, version, about, long_about = None)]
pub struct Cli {
    #[command(subcommand)]
    /// Optional => we can use without command
    pub command: Option<Commands>,
    #[arg(help = "Path to your project")]
    pub path: Option<String>,
}

#[derive(Debug, Subcommand)]
#[command(arg_required_else_help = false)]
pub enum Commands {
    #[command(
        arg_required_else_help = false,
        long_about = "Convert the installed agents/skills/commands for use with another tool."
    )]
    Convert {},
    #[command(
        arg_required_else_help = false,
        long_about = "Update installed agents/skills/commands to the latest version."
    )]
    Update {},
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
}
