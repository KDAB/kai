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
        long_about = "Convert your model to another one."
    )]
    Convert {},
    #[command(
        arg_required_else_help = false,
        long_about = "Update your model to the latest version."
    )]
    Update {},
}
