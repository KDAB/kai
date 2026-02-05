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
use cliclack::{input, select};
use std::{env, path::Path};
mod commandlineoptions;
mod modeltype;
use crate::commandlineoptions::Cli;
use clap::{CommandFactory, Parser};

fn main() {
let banner = "
\x1b[36m██\x1b[90m╗  \x1b[36m██\x1b[90m╗\x1b[36m██████\x1b[90m╗  \x1b[36m█████\x1b[90m╗ \x1b[36m██████\x1b[90m╗      \x1b[36m█████\x1b[90m╗ \x1b[36m██\x1b[90m╗\x1b[0m\n\
\x1b[36m██\x1b[90m║ \x1b[36m██\x1b[90m╔╝\x1b[36m██\x1b[90m╔══\x1b[36m██\x1b[90m╗\x1b[36m██\x1b[90m╔══\x1b[36m██\x1b[90m╗\x1b[36m██\x1b[90m╔══\x1b[36m██\x1b[90m╗    \x1b[36m██\x1b[90m╔══\x1b[36m██\x1b[90m╗\x1b[36m██\x1b[90m║\x1b[0m\n\
\x1b[36m█████\x1b[90m╔╝ \x1b[36m██\x1b[90m║  \x1b[36m██\x1b[90m║\x1b[36m███████\x1b[90m║\x1b[36m██████\x1b[90m╔╝    \x1b[36m███████\x1b[90m║\x1b[36m██\x1b[90m║\x1b[0m\n\
\x1b[36m██\x1b[90m╔═\x1b[36m██\x1b[90m╗ \x1b[36m██\x1b[90m║  \x1b[36m██\x1b[90m║\x1b[36m██\x1b[90m╔══\x1b[36m██\x1b[90m║\x1b[36m██\x1b[90m╔══\x1b[36m██\x1b[90m╗    \x1b[36m██\x1b[90m╔══\x1b[36m██\x1b[90m║\x1b[36m██\x1b[90m║\x1b[0m\n\
\x1b[36m██\x1b[90m║  \x1b[36m██\x1b[90m╗\x1b[36m██████\x1b[90m╔╝\x1b[36m██\x1b[90m║  \x1b[36m██\x1b[90m║\x1b[36m██████\x1b[90m╔╝    \x1b[36m██\x1b[90m║  \x1b[36m██\x1b[90m║\x1b[36m██\x1b[90m║\x1b[0m\n\
\x1b[90m╚═╝  ╚═╝╚═════╝ ╚═╝  ╚═╝╚═════╝     ╚═╝  ╚═╝╚═╝\x1b[0m";
    println!("{}", banner);
    println!(
        "{}",
        Green.italic().paint("Welcome to KDAB AI resources!\n")
    );

    let args = Cli::parse();
    match &args.command {
        Some(commandlineoptions::Commands::Convert {}) => {
            let current_path = extract_current_project_path(&args);
            if !Path::new(&current_path).exists() {
                println!(
                    "{} {}",
                    Red.paint("Path doesn't exist. Please provide a valid path."),
                    current_path
                );
                return;
            }

            println!("{} {}", Green.paint("✓ current path:"), current_path);
            let mut selector = select("Pick a model type:");
            for model in modeltype::ModelType::all() {
                selector = selector.item(*model, model.description(), "");
            }
            match selector.interact() {
                Ok(selected) => {
                    println!("{} {}", Green.paint("✓ model selected:"), selected.as_str())
                }
                Err(_) => {
                    println!("{}", Red.paint("Failed to read input"));
                }
            };
        }
        None => {
            Cli::command().print_help().unwrap();
        }
    }
}

fn extract_current_project_path(args: &Cli) -> String {
    // Use by default current path.
    let current_dir = env::current_dir().ok();
    let current_dir_str = current_dir.as_ref().and_then(|p| p.to_str()).unwrap_or(".");
    let mut default_path: String = current_dir_str.to_string();
    if args.path.is_none() {
        let project_path: String = input("What is your project path?")
            .default_input(&default_path)
            .interact()
            .expect("Failed to read input");

        default_path = project_path;
    } else {
        // Get value from command line.
        default_path = args.path.clone().unwrap().to_string();
    }
    default_path.to_string()
}
