/****************************************************************************
**
** This file is part of the KAI project.
**
** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
**
** SPDX-License-Identifier: MIT
**
****************************************************************************/

use ansi_term::Colour::{Blue, Green, Red};
use cliclack::{input, multiselect, select};
use log::debug;
use std::{env, path::Path};
mod agents;
mod commandlineoptions;
mod commands;
mod import;
mod importtype;
mod modeltype;
mod skills;
mod utils;
use crate::commandlineoptions::Cli;
use clap::Parser;

fn main() {
    // Initialize logging
    env_logger::Builder::from_default_env()
        .format_timestamp(None)
        .init();

    debug!("KAI application started");
    utils::show_banner();

    // Verify if user has set the KAI_SOURCE_PATH environment variable.
    let source_path = env::var("KAI_SOURCE_PATH");
    if source_path.is_err() {
        println!(
            "{}",
            Red.paint(
                "KAI_SOURCE_PATH is not defined. Please set this environment variable."
            )
        );
        return;
    }
    let source_path = source_path.unwrap();
    println!(
        "{} {}",
        Blue.paint("✓ KAI_SOURCE_PATH:"),
        &source_path
    );
    // Parse command line.
    let args = Cli::parse();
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
    match &args.command {
        Some(commandlineoptions::Commands::Convert {}) => {
            select_model();
        }
        None => {
            // We can select import type.
            let mut selector = select("Which type of element do you want to import:");
            for import_type in importtype::ImportType::all() {
                selector = selector.item(*import_type, import_type.description(), "");
            }
            match selector.interact() {
                Ok(selected) => {
                    println!("{} {}", Blue.paint("✓ type selected:"), selected.as_str());
                    let element_selected = match selected {
                        importtype::ImportType::Agent => select_agents(&source_path),
                        importtype::ImportType::Skill => select_skills(&source_path),
                        importtype::ImportType::Command => {
                            select_commands(source_path.clone())
                        }
                    };
                    let model_selected = select_model();
                    println!(
                        "{} {} with model {}",
                        Green.paint("Importing"),
                        element_selected.join(", "),
                        model_selected.as_str()
                    );
                    let import_element = import::Context {
                        source_path: source_path.clone(),
                        import_type: selected,
                        model_type: model_selected,
                        element_selected,
                    };
                    debug!("Import element: {:?}", import_element);
                }
                Err(_) => {
                    println!("{}", Red.paint("Failed to read input"));
                }
            };
        }
    }
}

fn select_commands(source_path: String) -> Vec<String> {
    let mut commands = commands::Commands::new();
    if let Err(e) = commands.load_commands(&source_path) {
        println!(
            "{} {}: {}",
            Red.paint("Failed to load commands from path"),
            &source_path,
            e
        );
        Vec::new()
    } else {
        println!(
            "{} {} ({} commands)",
            Blue.paint("✓ commands loaded from path"),
            &source_path,
            commands.list_commands.len()
        );
        debug!("{:?}", commands.list_commands);

        let mut selector = multiselect("Which commands do you want to import:");
        for command in &commands.list_commands {
            selector = selector.item(
                command.name.as_str(),
                format!("{} ({})", command.description, command.name),
                "",
            );
        }
        match selector.interact() {
            Ok(selected) => {
                println!(
                    "{} {}",
                    Blue.paint("✓ commands selected:"),
                    selected.join(", ")
                );
                selected.iter().map(|s| s.to_string()).collect()
            }
            Err(_) => {
                println!("{}", Red.paint("Failed to read input"));
                Vec::new()
            }
        }
    }
}

fn select_skills(source_path: &String) -> Vec<String> {
    let mut skills = skills::Skills::new();
    if let Err(e) = skills.load_skills(source_path) {
        println!(
            "{} {}: {}",
            Red.paint("Failed to load skills from path"),
            &source_path,
            e
        );
        Vec::new()
    } else {
        println!(
            "{} {} ({} skills)",
            Blue.paint("✓ skills loaded from path"),
            &source_path,
            skills.list_skills.len()
        );
        debug!("{:?}", skills.list_skills);

        let mut selector = multiselect("Which skills do you want to import:");
        for skill in &skills.list_skills {
            selector = selector.item(
                skill.name.as_str(),
                format!("{} ({})", skill.description, skill.name),
                "",
            );
        }
        match selector.interact() {
            Ok(selected) => {
                println!(
                    "{} {}",
                    Blue.paint("✓ skills selected:"),
                    selected.join(", ")
                );
                selected.iter().map(|s| s.to_string()).collect()
            }
            Err(_) => {
                println!("{}", Red.paint("Failed to read input"));
                Vec::new()
            }
        }
    }
}

fn select_agents(source_path: &String) -> Vec<String> {
    debug!("Loading agents from: {}", &source_path);
    let mut agents = agents::Agents::new();
    if let Err(e) = agents.load_agents(source_path) {
        println!(
            "{} {}: {}",
            Red.paint("Failed to load agents from path"),
            &source_path,
            e
        );
        Vec::new()
    } else {
        println!(
            "{} {} ({} agents)",
            Blue.paint("✓ agents loaded from path"),
            &source_path,
            agents.list_agents.len()
        );
        debug!("{:?}", agents.list_agents);
        let mut selector = multiselect("Which agents do you want to import:");
        for agent in &agents.list_agents {
            selector = selector.item(
                agent.name.as_str(),
                format!(
                    "{} ({}) [skill: {}]",
                    agent.description,
                    agent.name,
                    agent
                        .skills
                        .as_ref()
                        .unwrap_or(&vec!["No Skills".to_string()])
                        .join(", ")
                ),
                "",
            );
        }
        match selector.interact() {
            Ok(selected) => {
                println!(
                    "{} {}",
                    Blue.paint("✓ agents selected:"),
                    selected.join(", ")
                );
                selected.iter().map(|s| s.to_string()).collect()
            }
            Err(_) => {
                println!("{}", Red.paint("Failed to read input"));
                Vec::new()
            }
        }
    }
}

pub fn extract_current_project_path(args: &Cli) -> String {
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

pub fn select_model() -> modeltype::ModelType {
    let mut selector = select("Pick a model type:");
    for model in modeltype::ModelType::all() {
        selector = selector.item(*model, model.description(), "");
    }
    match selector.interact() {
        Ok(selected) => {
            println!("{} {}", Blue.paint("✓ model selected:"), selected.as_str());
            selected
        }
        Err(_) => {
            println!("{}", Red.paint("Failed to read input"));
            modeltype::ModelType::Claude // default value
        }
    }
}
