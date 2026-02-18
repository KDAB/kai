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
mod convert;
mod import;
mod importtype;
mod modeltype;
mod skills;
mod update;
mod utils;
use crate::commandlineoptions::Cli;
use clap::Parser;
// Add generated file which contains OUT_DIR info from build.rs
include!(concat!(env!("OUT_DIR"), "/pwd.rs"));

fn main() {
    // Initialize logging
    env_logger::Builder::from_default_env()
        .format_timestamp(None)
        .init();
    debug!("Compile folder is : {}", PWD);
    debug!("KAI application started");
    utils::show_banner();

    // Verify if user has set the KAI_SOURCE_PATH environment variable.
    let source_path = get_source_path();
    if source_path.as_os_str().is_empty() {
        return;
    }
    println!(
        "{} {}",
        Blue.paint("✓ KAI_SOURCE_PATH:"),
        source_path.display()
    );
    // Parse command line.
    let args = Cli::parse();
    let project_path = extract_current_project_path(&args);
    match Path::new(&project_path).exists() {
        true => {
            println!(
                "{} {}",
                Green.paint("✓ project path:"),
                project_path.display()
            );
            match &args.command {
                Some(commandlineoptions::Commands::Convert {}) => {
                    let existing_models = check_current_model(&project_path);
                    if existing_models.len() == modeltype::ModelType::all().len() {
                        println!(
                            "{}",
                            Green.paint("All models are already present in the project. No conversion needed.")
                        );
                        return;
                    } else if !existing_models.is_empty() {
                        println!(
                            "{}",
                            Blue.paint(format!(
                                "Existing model found: {}.",
                                existing_models
                                    .iter()
                                    .map(|m| m.as_str())
                                    .collect::<Vec<_>>()
                                    .join(", ")
                            ))
                        );
                    }
                    convert_items(Some(existing_models), &project_path);
                }
                Some(commandlineoptions::Commands::Update {}) => {
                    let existing_models = check_current_model(&project_path);
                    if existing_models.is_empty() {
                        println!(
                            "{}",
                            Green.paint("No models are present in the project. Nothing to update.")
                        );
                        return;
                    }
                    println!(
                        "{}",
                        Green.paint("Updating your model to the latest version...")
                    );
                    println!(
                        "{}",
                        Blue.paint(format!(
                            "Existing model found: {}.",
                            existing_models
                                .iter()
                                .map(|m| m.as_str())
                                .collect::<Vec<_>>()
                                .join(", ")
                        ))
                    );
                    let selected_models = update_to_latest_model(existing_models);
                    if selected_models.is_empty() {
                        println!(
                            "{}",
                            Red.paint("No models selected for update. Operation cancelled.")
                        );
                        return;
                    }
                    let context = update::Update {
                        model_type: selected_models,
                        project_path: project_path.to_path_buf(),
                        source_path: source_path.to_path_buf(),
                    };
                    context.update_models();
                }
                None => {
                    install_elements(&source_path, &project_path);
                }
            }
        }
        false => {
            println!(
                "{} {}",
                Red.paint("Path doesn't exist. Please provide a valid path."),
                project_path.display()
            );
        }
    }
}

fn get_source_path() -> std::path::PathBuf {
    if let Some(env_path) = env::var_os("KAI_SOURCE_PATH") {
        let path = std::path::PathBuf::from(&env_path);
        if path.exists() {
            return path;
        }
    }
    let source_path_from_build = std::path::PathBuf::from(PWD);
    if !source_path_from_build.exists() {
        println!(
                "{}",
                Red.paint(
                    "Could not find source path and KAI_SOURCE_PATH is not defined. Please set this environment variable."
                ));
        return std::path::PathBuf::new();
    }

    source_path_from_build
}

fn update_to_latest_model(existing_models: Vec<modeltype::ModelType>) -> Vec<modeltype::ModelType> {
    let mut selector = multiselect("Which model do you want to update:");
    for model in &existing_models {
        selector = selector.item(
            model,
            format!("{} ({})", model.description(), model.as_str()),
            "",
        );
    }
    match selector.interact() {
        Ok(selected) => {
            println!(
                "{} {}",
                Blue.paint("✓ models selected:"),
                selected
                    .iter()
                    .map(|c| c.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            selected.iter().map(|m| **m).collect()
        }
        Err(error) => {
            println!("{} {}", Red.paint("Failed to read input:"), error);
            Vec::new()
        }
    }
}

fn check_current_model(project_path: &std::path::Path) -> Vec<modeltype::ModelType> {
    let mut existing_models = Vec::new();
    for model in modeltype::ModelType::all() {
        let mut destination_path = std::path::PathBuf::from(project_path);
        destination_path.push(model.model_path());
        if destination_path.exists() {
            existing_models.push(*model);
        }
    }
    existing_models
}

fn convert_items(
    existing_models: Option<Vec<modeltype::ModelType>>,
    project_path: &std::path::Path,
) {
    // Define which model do you will use
    let model_from_selected = select_model(None, existing_models.clone());
    println!(
        "{} {}",
        Blue.paint("✓ model to convert:"),
        model_from_selected.as_str()
    );

    // Define to which model you want to convert.
    let model_to_selected = select_model(existing_models, None);
    println!(
        "{} {}",
        Blue.paint("✓ model selected:"),
        model_to_selected.as_str()
    );
    convert_to_new_model(model_from_selected, model_to_selected, project_path);
}

fn convert_to_new_model(
    from: modeltype::ModelType,
    to: modeltype::ModelType,
    project_path: &std::path::Path,
) {
    println!(
        "{} {} to {}",
        Green.paint("Converting from model:"),
        from.as_str(),
        to.as_str()
    );
    let context = convert::Context {
        from_type: from,
        to_type: to,
        project_path: project_path.to_path_buf(),
    };
    println!("{} {:?}", Green.paint("Conversion context:"), context);
    context.convert_to_model();
}

fn install_elements(source_path: &std::path::Path, project_path: &std::path::Path) {
    // We can select import type.
    let mut selector = select("Which type of element do you want to import:");
    for import_type in importtype::ImportType::all() {
        selector = selector.item(*import_type, import_type.description(), "");
    }
    match selector.interact() {
        Ok(selected) => {
            println!("{} {}", Blue.paint("✓ type selected:"), selected.as_str());
            let mut element_selected = import::Items::new();
            match selected {
                importtype::ImportType::Agent => {
                    element_selected.agents = Some(select_agents(source_path));
                }
                importtype::ImportType::Skill => {
                    element_selected.skills = Some(select_skills(source_path));
                }
                importtype::ImportType::Command => {
                    element_selected.commands = Some(select_commands(source_path));
                }
            };

            let model_selected = select_model(None, None);

            let import_element = import::Context {
                source_path: source_path.to_path_buf(),
                import_type: selected,
                model_type: model_selected,
                element_selected,
                project_path: project_path.to_path_buf(),
            };
            println!("{} {:?}", Green.paint("Importing"), import_element);
            import_element.import_elements_from_model();
        }
        Err(error) => {
            println!("{} {}", Red.paint("Failed to read input:"), error);
        }
    };
}

fn select_commands(source_path: &std::path::Path) -> commands::Commands {
    let mut commands = commands::Commands::new();
    match commands.load_commands(source_path) {
        Err(e) => {
            println!(
                "{} {}: {}",
                Red.paint("Failed to load commands from path"),
                &source_path.display(),
                e
            );
            commands::Commands::new()
        }
        Ok(_) => {
            println!(
                "{} {} ({} commands)",
                Blue.paint("✓ commands loaded from path"),
                &source_path.display(),
                commands.list_commands.len()
            );
            debug!("{:?}", commands.list_commands);

            let mut selector = multiselect("Which commands do you want to import:");
            for command in &commands.list_commands {
                selector = selector.item(
                    command.clone(),
                    format!("{} ({})", command.description, command.name),
                    "",
                );
            }
            match selector.interact() {
                Ok(selected) => {
                    println!(
                        "{} {}",
                        Blue.paint("✓ commands selected:"),
                        selected
                            .iter()
                            .map(|c| c.name.as_str())
                            .collect::<Vec<_>>()
                            .join(", ")
                    );
                    commands::Commands {
                        list_commands: selected,
                    }
                }
                Err(error) => {
                    println!("{} {}", Red.paint("Failed to read input:"), error);
                    commands::Commands::new()
                }
            }
        }
    }
}

fn select_skills(source_path: &std::path::Path) -> skills::Skills {
    let mut skills = skills::Skills::new();
    match skills.load_skills(source_path) {
        Err(e) => {
            println!(
                "{} {}: {}",
                Red.paint("Failed to load skills from path"),
                &source_path.display(),
                e
            );
            skills::Skills::new()
        }
        Ok(_) => {
            println!(
                "{} {} ({} skills)",
                Blue.paint("✓ skills loaded from path"),
                &source_path.display(),
                skills.list_skills.len()
            );
            debug!("{:?}", skills.list_skills);

            let mut selector = multiselect("Which skills do you want to import:");
            for skill in &skills.list_skills {
                selector = selector.item(
                    skill.clone(),
                    format!("{} ({})", skill.description, skill.name),
                    "",
                );
            }
            match selector.interact() {
                Ok(selected) => {
                    println!(
                        "{} {}",
                        Blue.paint("✓ skills selected:"),
                        selected
                            .iter()
                            .map(|s| s.name.as_str())
                            .collect::<Vec<_>>()
                            .join(", ")
                    );
                    skills::Skills {
                        list_skills: selected,
                    }
                }
                Err(error) => {
                    println!("{} {}", Red.paint("Failed to read input:"), error);
                    skills::Skills::new()
                }
            }
        }
    }
}

fn select_agents(source_path: &std::path::Path) -> agents::Agents {
    debug!(
        "Loading agents from: {}",
        &source_path.display()
    );
    let mut agents = agents::Agents::new();
    match agents.load_agents(source_path) {
        Err(e) => {
            println!(
                "{} {}: {}",
                Red.paint("Failed to load agents from path"),
                &source_path.display(),
                e
            );
            agents::Agents::new()
        }
        Ok(_) => {
            println!(
                "{} {} ({} agents)",
                Blue.paint("✓ agents loaded from path"),
                &source_path.display(),
                agents.list_agents.len()
            );
            debug!("{:?}", agents.list_agents);
            let mut selector = multiselect("Which agents do you want to import:");
            for agent in &agents.list_agents {
                selector = selector.item(
                    agent.clone(),
                    format!(
                        "{} ({}) [skill: {}]",
                        agent.description,
                        agent.name,
                        agent
                            .skills
                            .as_ref()
                            .map(|s| s
                                .list_skills
                                .iter()
                                .map(|skill| skill.name.as_str())
                                .collect::<Vec<_>>()
                                .join(", "))
                            .unwrap_or_else(|| "No Skills".to_string())
                    ),
                    "",
                );
            }
            match selector.interact() {
                Ok(selected) => {
                    println!(
                        "{} {}",
                        Blue.paint("✓ agents selected:"),
                        selected
                            .iter()
                            .map(|a| a.name.as_str())
                            .collect::<Vec<_>>()
                            .join(", ")
                    );
                    agents::Agents {
                        list_agents: selected,
                    }
                }
                Err(error) => {
                    println!("{} {}", Red.paint("Failed to read input:"), error);
                    agents::Agents::new()
                }
            }
        }
    }
}

pub fn extract_current_project_path(args: &Cli) -> std::path::PathBuf {
    // Use by default current path.
    let current_dir = env::current_dir().ok();
    let current_dir_str = current_dir.as_ref().and_then(|p| p.to_str()).unwrap_or(".");
    let mut default_path: String = current_dir_str.to_string();
    match args.path.is_none() {
        true => {
            let project_path: String = input("What is your project path?")
                .default_input(&default_path)
                .interact()
                .expect("Failed to read input");

            default_path = project_path;
        }
        false => {
            // Get value from command line.
            default_path = args.path.clone().unwrap().to_string();
        }
    }
    std::path::PathBuf::from(default_path)
}

pub fn select_model(
    existing_models: Option<Vec<modeltype::ModelType>>,
    list_models: Option<Vec<modeltype::ModelType>>,
) -> modeltype::ModelType {
    let mut selector = select("Pick a model type:");
    let current_list_models = list_models.unwrap_or_else(|| modeltype::ModelType::all().to_vec());
    for model in current_list_models {
        if existing_models
            .as_ref()
            .is_some_and(|models| models.contains(&model))
        {
            continue;
        }
        selector = selector.item(model, model.description(), "");
    }
    match selector.interact() {
        Ok(selected) => {
            println!("{} {}", Blue.paint("✓ model selected:"), selected.as_str());
            selected
        }
        Err(error) => {
            println!("{} {}", Red.paint("Failed to read input:"), error);
            modeltype::ModelType::Claude // default value
        }
    }
}
