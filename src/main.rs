/****************************************************************************
**
** This file is part of the KAI project.
**
** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
**
** SPDX-License-Identifier: MIT
**
****************************************************************************/

use ansi_term::Colour::{Green, Red};
use cliclack::input;
use std::env;
mod commandlineoptions;
use crate::commandlineoptions::Cli;
use clap::Parser;

fn main() {
    let banner = format!(
        "{}",
        Red.bold().paint(
            r#"
╔═════════════════════════════════════════╗
║  ____  __.  _____  .___                 ║
║ |    |/ _| /  _  \ |   |                ║
║ |      <  /  /_\  \|   |                ║
║ |    |  \/    |    \   |                ║
║ |____|__ \____|__  /___|                ║
║         \/       \/                     ║
╚═════════════════════════════════════════╝
            "#
        )
    );
    println!("{}", banner);
    println!(
        "{}",
        Green.paint("Welcome to our KDAB AI resources!")
    );

    let args = Cli::parse();
    match args.command {
        Some(_) => todo!(),
        None => {
            let current_dir = env::current_dir().ok();
            let default_path = current_dir.as_ref().and_then(|p| p.to_str()).unwrap_or(".");

            let path: String = input("What is your current path?")
                .default_input(default_path)
                .interact()
                .expect("Failed to read input");

            println!("{} {}", Green.paint("✓ Path:"), path);
        }
    }
}
