/****************************************************************************
**
** This file is part of the KAI project.
**
** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
**
** SPDX-License-Identifier: MIT
**
****************************************************************************/

use ansi_term::Colour::{Blue, Green, Purple, Red};
use cliclack::{confirm, input, multiselect, select};
use log::debug;
use std::{
    env, fs,
    path::{Path, PathBuf},
};
use url::Url;
mod agents;
mod commandlineoptions;
mod commands;
mod config;
mod convert;
mod deploy;
mod deploytype;
mod repo;
mod settings;
mod skills;
mod tooltype;
mod traits;
mod update;
mod utils;
use crate::{commandlineoptions::Cli, traits::Selectable};
use clap::Parser;

fn main() {
    // Initialize logging
    env_logger::Builder::from_default_env()
        .format_timestamp(None)
        .init();
    debug!("KAI application started");
    utils::show_banner();

    // Load default config file.
    let config_path = config::KaiConfig::config_file_path();
    if config_path.is_none() {
        println!(
            "{}",
            Red.paint("Unable to determine config file path. Aborting.")
        );
        return;
    }
    let current_config = &config::KaiConfig::load(&config_path);

    // Verify if user has set the KAI_SOURCE_PATH environment variable.
    let source_path = utils::get_source_path(None);
    if source_path.as_os_str().is_empty() {
        return;
    }
    println!(
        "{} {}",
        Blue.paint("✓ KAI_SOURCE_PATH:"),
        Purple
            .italic()
            .paint(format!("{}", source_path.display()))
    );

    if current_config.repositories_folder.is_none()
        || current_config
            .repositories_folder
            .as_ref()
            .unwrap()
            .as_os_str()
            .is_empty()
    {
        let repository_name: String = input("Define repository folder:")
            .interact()
            .expect("Failed to read input");
        let repository_path = PathBuf::from(repository_name.clone());
        let updated_config = config::KaiConfig {
            repositories_folder: Some(repository_path.clone()),
            ..current_config.clone()
        };
        if let Err(error) = updated_config.save(&config_path) {
            println!(
                "{} {}",
                Red.paint("Failed to save config:"),
                Red.paint(error.to_string())
            );
            return;
        } else {
            println!(
                "{} {} ({})",
                Green.paint("Repository folder added:"),
                repository_path.display(),
                repository_name
            );
            fs::create_dir_all(repository_path).unwrap_or_else(|error| {
                println!(
                    "{} {}",
                    Red.paint("Failed to create repository folder:"),
                    Red.paint(error.to_string())
                );
            });
        }
    } else {
        println!(
            "{} {}",
            Blue.paint("✓ Repositories folder:"),
            Purple.italic().paint(
                current_config
                    .repositories_folder
                    .as_ref()
                    .map_or("".to_string(), |p| p.display().to_string())
            )
        );
    }

    // Parse command line.
    let args = Cli::parse();
    if args.global {
        let global_path = dirs::home_dir().unwrap_or_else(|| std::path::PathBuf::from("/"));
        debug!(
            "{} {}",
            Green.paint("Global path selected:"),
            global_path.display()
        );
        parse_commandline_and_process(
            source_path,
            &args,
            current_config,
            &config_path,
            &global_path,
            true,
        )
    } else if args.command.is_some()
        && matches!(
            args.command,
            Some(commandlineoptions::Commands::Source { .. })
        )
    {
        parse_commandline_and_process(
            source_path,
            &args,
            current_config,
            &config_path,
            &std::path::PathBuf::new(),
            false,
        )
    } else if args.command.is_some()
        && matches!(
            args.command,
            Some(commandlineoptions::Commands::Settings { .. })
        )
    {
        settings::run(&source_path, current_config);
    } else if let Some(project_path) = check_project_path(&config_path, current_config, &args) {
        parse_commandline_and_process(
            source_path,
            &args,
            current_config,
            &config_path,
            &project_path,
            false,
        )
    }
}

fn check_project_path(
    config_path: &Option<std::path::PathBuf>,
    current_config: &config::KaiConfig,
    args: &Cli,
) -> Option<std::path::PathBuf> {
    let project_path = extract_current_project_path(args, current_config.last_project_path.clone());
    match Path::new(&project_path).exists() {
        true => {
            println!(
                "{} {}",
                Green.paint("✓ project path:"),
                project_path.display()
            );

            let updated_config = config::KaiConfig {
                last_project_path: Some(project_path.clone()),
                ..current_config.clone()
            };
            if let Err(error) = updated_config.save(config_path) {
                println!(
                    "{} {}",
                    Red.paint("Failed to save config:"),
                    Red.paint(error.to_string())
                );
            }
            Some(project_path)
        }
        false => {
            println!(
                "{} {}",
                Red.paint("Path doesn't exist. Please provide a valid path."),
                project_path.display()
            );
            None
        }
    }
}

fn parse_commandline_and_process(
    source_path: std::path::PathBuf,
    args: &Cli,
    current_config: &config::KaiConfig,
    config_path: &Option<std::path::PathBuf>,
    project_path: &std::path::PathBuf,
    global: bool,
) {
    match &args.command {
        Some(commandlineoptions::Commands::Remove {}) => {
            let existing_tools = check_current_tool(project_path, global);
            if existing_tools.is_empty() {
                println!(
                    "{}",
                    Green.paint("No tools are present in the project. Nothing to remove.")
                );
                return;
            }
            println!(
                "{} {}.",
                Blue.paint("Existing tools found:"),
                existing_tools
                    .iter()
                    .fold(String::new(), |acc, s| if acc.is_empty() {
                        s.as_str().to_string()
                    } else {
                        format!("{}, {}", acc, s.as_str())
                    })
            );
            utils::list_installed_deployments(project_path, global);
            let should_continue =
                confirm(Blue.paint("Do you want removing these tools?").to_string())
                    .interact()
                    .unwrap_or(false);
            if !should_continue {
                println!("{}", Red.paint("Update cancelled by user."));
                return;
            }

            let mut selector = select("Pick a tool type:");
            for tool in existing_tools {
                selector = selector.item(tool, tool.description(), "");
            }
            match selector.interact() {
                Ok(selected) => {
                    println!("{} {}", Blue.paint("✓ tool selected:"), selected.as_str());
                    let mut tool_path = std::path::PathBuf::from(&project_path);
                    tool_path.push(selected.tool_path(global));
                    if tool_path.exists() {
                        match std::fs::remove_dir_all(&tool_path) {
                            Ok(_) => {
                                println!(
                                    "{} {}",
                                    Green.paint("✓ tool removed:"),
                                    selected.as_str()
                                );
                            }
                            Err(err) => {
                                println!("{} {}", Red.paint("Error removing tool directory:"), err);
                            }
                        }
                    } else {
                        println!(
                            "{} {}",
                            Red.paint("Tool path does not exist:"),
                            tool_path.display()
                        );
                    }
                }
                Err(error) => {
                    println!("{} {}", Red.paint("Failed to read input:"), error);
                }
            }
        }

        Some(commandlineoptions::Commands::Convert {}) => {
            let existing_tools = check_current_tool(project_path, global);
            if existing_tools.len() == tooltype::ToolType::all().len() {
                println!(
                    "{}",
                    Green.paint(
                        "All deployments are already present in the project. No conversion needed."
                    )
                );
                return;
            } else if !existing_tools.is_empty() {
                println!(
                    "{}",
                    Blue.paint(format!(
                        "Existing deployments found: {}.",
                        existing_tools
                            .iter()
                            .fold(String::new(), |acc, s| if acc.is_empty() {
                                s.as_str().to_string()
                            } else {
                                format!("{}, {}", acc, s.as_str())
                            })
                    ))
                );
            }
            convert_items(Some(existing_tools), project_path, global);
        }
        Some(commandlineoptions::Commands::Update {}) => {
            let existing_tools = check_current_tool(project_path, global);
            if existing_tools.is_empty() {
                println!(
                    "{}",
                    Green.paint("No deployments are present in the project. Nothing to update.")
                );
                return;
            }
            println!(
                "{}",
                Green.paint("Updating your deployment to the latest version...")
            );
            println!(
                "{}",
                Blue.paint(format!(
                    "Existing deployments found: {}.",
                    existing_tools
                        .iter()
                        .fold(String::new(), |acc, s| if acc.is_empty() {
                            s.as_str().to_string()
                        } else {
                            format!("{}, {}", acc, s.as_str())
                        })
                ))
            );
            let selected_tools = update_to_latest_tool(existing_tools);
            if selected_tools.is_empty() {
                println!(
                    "{}",
                    Red.paint("No deployments selected for updating. Operation cancelled.")
                );
                return;
            }
            let context = update::Update {
                tool_type: selected_tools,
                project_path: project_path.to_path_buf(),
                source_path: source_path.to_path_buf(),
            };
            let files_to_update = context.list_files_in_tool(global);
            files_to_update.iter().for_each(|(tool, files)| {
                println!(
                    "{} {}",
                    Blue.paint("These files will be deployed:"),
                    tool.description()
                );
                let mut tool_path = project_path.to_path_buf();
                tool_path.push(tool.tool_path(global));

                files.update_files.iter().for_each(|f| {
                    println!("{}", tool_path.join(f).display());
                });
                println!("\n");

                files.update_skills.iter().for_each(|skills| {
                    skills.list_skills.iter().for_each(|skill| {
                        println!(
                            "{} {}",
                            Blue.paint("Agents need to update specific skill:"),
                            skill.name,
                        );
                    });
                });
                println!("\n");
            });
            let should_continue = confirm(Blue.paint("Do you want to continue?").to_string())
                .interact()
                .unwrap_or(false);
            if !should_continue {
                println!("{}", Red.paint("Update cancelled by user."));
                return;
            }
            context.update_tools(&files_to_update, global);
        }
        Some(commandlineoptions::Commands::List {}) => {
            utils::list_installed_deployments(project_path, global);
        }
        Some(commandlineoptions::Commands::Settings {}) => { /*nothing */ }
        Some(commandlineoptions::Commands::Source { sub_command }) => match sub_command {
            commandlineoptions::SourceSubCommands::Add { url } => {
                add_repository(current_config, config_path, url);
            }
            commandlineoptions::SourceSubCommands::Remove {} => {
                remove_repositories(current_config, config_path);
            }
            commandlineoptions::SourceSubCommands::List {} => {
                utils::list_repositories(&current_config.source_repositories);
            }
            commandlineoptions::SourceSubCommands::Enable {} => {
                enable_repository(current_config, config_path);
            }
        },
        None => {
            install_elements(&source_path, project_path, global);
        }
    }
}

fn enable_repository(current_config: &config::KaiConfig, config_path: &Option<PathBuf>) {
    let list_repositories = &current_config.source_repositories;
    if list_repositories.is_none() || list_repositories.as_ref().unwrap().is_empty() {
        println!("{}", Red.paint("No repositories found. Nothing to enable."));
        return;
    }
    let mut selector = multiselect("Which repositories do you want to enable:");
    let mut selected_repositories = Vec::new();
    for repo in list_repositories.as_ref().unwrap() {
        selector = selector.item(repo, repo.url.as_str(), "");
        if repo.enabled {
            selected_repositories.push(repo);
        }
    }
    selector = selector.initial_values(selected_repositories);
    match selector.interact() {
        Ok(selected) => {
            println!(
                "{}",
                Blue.paint(format!(
                    "repository enabled: {}.",
                    selected
                        .iter()
                        .fold(String::new(), |acc, s| if acc.is_empty() {
                            s.url.as_str().to_string()
                        } else {
                            format!("{}, {}", acc, s.url.as_str())
                        })
                ))
            );
            let selected_repositories: Vec<String> =
                selected.iter().map(|m| m.url.to_string()).collect();
            let mut updated_repositories = list_repositories.clone().unwrap_or_default();
            updated_repositories.iter_mut().for_each(|repo| {
                repo.enabled = selected_repositories.contains(&repo.url.to_string());
            });
            let updated_config = config::KaiConfig {
                source_repositories: Some(updated_repositories),
                ..current_config.clone()
            };
            if let Err(error) = updated_config.save(config_path) {
                println!(
                    "{} {}",
                    Red.paint("Failed to save config:"),
                    Red.paint(error.to_string())
                );
            } else {
                println!("{}", Green.paint("Repositories enabled"));
            }
        }
        Err(error) => {
            println!("{} {}", Red.paint("Failed to read input:"), error);
        }
    }
}

fn remove_repositories(current_config: &config::KaiConfig, config_path: &Option<PathBuf>) {
    let list_repositories = &current_config.source_repositories;
    if list_repositories.is_none() || list_repositories.as_ref().unwrap().is_empty() {
        println!("{}", Red.paint("No repositories found. Nothing to remove."));
        return;
    }
    let mut selector = multiselect("Which repositories do you want to remove:");
    for repo in list_repositories.as_ref().unwrap() {
        selector = selector.item(repo, repo.url.as_str(), "");
    }

    match selector.interact() {
        Ok(selected) => {
            println!(
                "{}",
                Blue.paint(format!(
                    "repository selected: {}.",
                    selected
                        .iter()
                        .fold(String::new(), |acc, s| if acc.is_empty() {
                            s.url.as_str().to_string()
                        } else {
                            format!("{}, {}", acc, s.url.as_str())
                        })
                ))
            );
            let selected_repositories: Vec<String> =
                selected.iter().map(|m| m.url.to_string()).collect();
            let mut new_list_repositories = list_repositories.clone().unwrap_or_default();
            new_list_repositories
                .retain(|repository| !selected_repositories.contains(&repository.url.to_string()));

            let updated_config = config::KaiConfig {
                source_repositories: if new_list_repositories.is_empty() {
                    None
                } else {
                    Some(new_list_repositories)
                },
                ..current_config.clone()
            };
            if let Err(error) = updated_config.save(config_path) {
                println!(
                    "{} {}",
                    Red.paint("Failed to save config:"),
                    Red.paint(error.to_string())
                );
            } else {
                println!("{}", Green.paint("Repositories removed"));
            }
        }
        Err(error) => {
            println!("{} {}", Red.paint("Failed to read input:"), error);
        }
    }
}

fn add_repository(current_config: &config::KaiConfig, config_path: &Option<PathBuf>, url: &String) {
    println!("{} {}", Green.paint("Adding repository:"), url);
    let mut list_repositories = if let Some(repositories) = &current_config.source_repositories {
        repositories.clone()
    } else {
        Vec::<repo::Repo>::new()
    };
    let url = Url::parse(url);
    if url.is_err() {
        println!("{} {}", Red.paint("Invalid URL:"), url.err().unwrap());
        return;
    }
    let parsed_url = url.unwrap();
    println!("{} {}", Green.paint("Parsed URL:"), parsed_url);

    if list_repositories.iter().any(|repo| repo.url == parsed_url) {
        println!("{} {}", Red.paint("Repository already exists:"), parsed_url);
    } else {
        let repository_name: String = input("Define repository name:")
            .interact()
            .expect("Failed to read input");
        let repo_name = repository_name.clone();
        let repo_url = repo::Repo {
            url: parsed_url.clone(),
            name: Some(repository_name),
            enabled: true,
            path: PathBuf::from(""), // TODO: define path if needed in the future
        };

        list_repositories.push(repo_url);
        let updated_config = config::KaiConfig {
            source_repositories: Some(list_repositories),
            ..current_config.clone()
        };
        if let Err(error) = updated_config.save(config_path) {
            println!(
                "{} {}",
                Red.paint("Failed to save config:"),
                Red.paint(error.to_string())
            );
        } else {
            println!(
                "{} {} ({})",
                Green.paint("Repository added:"),
                parsed_url,
                repo_name
            );
        }
    }
}

fn update_to_latest_tool(existing_tools: Vec<tooltype::ToolType>) -> Vec<tooltype::ToolType> {
    let mut selector = multiselect("Which deployment do you want to update:");
    for tool in &existing_tools {
        selector = selector.item(
            tool,
            format!("{} ({})", tool.description(), tool.as_str()),
            "",
        );
    }
    match selector.interact() {
        Ok(selected) => {
            println!(
                "{}",
                Blue.paint(format!(
                    "tools selected: {}.",
                    selected
                        .iter()
                        .fold(String::new(), |acc, s| if acc.is_empty() {
                            s.as_str().to_string()
                        } else {
                            format!("{}, {}", acc, s.as_str())
                        })
                ))
            );
            selected.iter().map(|m| **m).collect()
        }
        Err(error) => {
            println!("{} {}", Red.paint("Failed to read input:"), error);
            Vec::new()
        }
    }
}

fn check_current_tool(project_path: &std::path::Path, global: bool) -> Vec<tooltype::ToolType> {
    let mut existing_tools = Vec::new();
    for tool in tooltype::ToolType::all() {
        let mut destination_path = std::path::PathBuf::from(project_path);
        destination_path.push(tool.tool_path(global));
        if destination_path.exists() {
            existing_tools.push(*tool);
        }
    }
    existing_tools
}

fn convert_items(
    existing_tools: Option<Vec<tooltype::ToolType>>,
    project_path: &std::path::Path,
    global: bool,
) {
    // Define which tool do you will use
    let tool_from_selected = select_tool(None, existing_tools.clone());
    println!(
        "{} {}",
        Blue.paint("✓ deployment to convert:"),
        tool_from_selected.as_str()
    );

    // Define to which tool you want to convert.
    let tool_to_selected = select_tool(existing_tools, None);
    println!(
        "{} {}",
        Blue.paint("✓ deployment selected:"),
        tool_to_selected.as_str()
    );
    convert_to_new_tool(tool_from_selected, tool_to_selected, project_path, global);
}

fn convert_to_new_tool(
    from: tooltype::ToolType,
    to: tooltype::ToolType,
    project_path: &std::path::Path,
    global: bool,
) {
    println!(
        "{} {} to {}",
        Green.paint("Converting from deployment:"),
        from.as_str(),
        to.as_str()
    );
    let context = convert::Context {
        from_type: from,
        to_type: to,
        project_path: project_path.to_path_buf(),
    };
    debug!("{} {:?}", Green.paint("Conversion context:"), context);
    context.convert_to_tool(global);
}

fn install_elements(source_path: &Path, project_path: &Path, global: bool) {
    // We can select deploy type.
    let mut selector = multiselect("Which type of element do you want to deploy:");
    for deploy_type in deploytype::DeployType::all() {
        selector = selector.item(*deploy_type, deploy_type.description(), "");
    }
    match selector.interact() {
        Ok(selected) => {
            let mut element_selected = deploy::Items::new();
            for deploy_type in selected {
                println!(
                    "{} {}",
                    Blue.paint("✓ type selected:"),
                    deploy_type.as_str()
                );
                match deploy_type {
                    deploytype::DeployType::Agent => {
                        element_selected.agents =
                            Some(agents::Agents::select(source_path));
                    }
                    deploytype::DeployType::Skill => {
                        element_selected.skills =
                            Some(skills::Skills::select(source_path));
                    }
                    deploytype::DeployType::Command => {
                        element_selected.commands =
                            Some(commands::Commands::select(source_path));
                    }
                };
            }

            let tool_selected = select_tool(None, None);

            let import_element = deploy::Context {
                source_path: source_path.to_path_buf(),
                tool_type: tool_selected,
                element_selected,
                project_path: project_path.to_path_buf(),
            };
            println!("{}", Green.paint("Deploying Done."));
            import_element.deploy_elements_from_tool(global);
        }
        Err(error) => {
            println!("{} {}", Red.paint("Failed to read input:"), error);
        }
    };
}

pub fn extract_current_project_path(
    args: &Cli,
    default_project_path: Option<std::path::PathBuf>,
) -> std::path::PathBuf {
    // Use by default current path.
    let current_dir = env::current_dir().ok();
    let current_dir_str = current_dir
        .and_then(|p| p.to_str().map(|s| s.to_string()))
        .unwrap_or(".".to_string());
    let mut default_path: std::path::PathBuf =
        default_project_path.unwrap_or_else(|| std::path::PathBuf::from(current_dir_str));
    match args.path.is_none() {
        true => {
            let project_path: String = input("What is your project path?")
                .default_input(&default_path.to_string_lossy())
                .interact()
                .expect("Failed to read input");

            default_path = project_path.into();
        }
        false => {
            // Get value from command line.
            default_path = std::path::PathBuf::from(args.path.clone().unwrap());
        }
    }
    default_path
}

pub fn select_tool(
    existing_tools: Option<Vec<tooltype::ToolType>>,
    list_tools: Option<Vec<tooltype::ToolType>>,
) -> tooltype::ToolType {
    let mut selector = select("Pick a deployment type:");
    let current_list_tools = list_tools.unwrap_or_else(|| tooltype::ToolType::all().to_vec());
    for tool in current_list_tools {
        if existing_tools
            .as_ref()
            .is_some_and(|tools| tools.contains(&tool))
        {
            continue;
        }
        selector = selector.item(tool, tool.description(), "");
    }
    match selector.interact() {
        Ok(selected) => {
            println!(
                "{} {}",
                Blue.paint("✓ deployment selected:"),
                selected.as_str()
            );
            selected
        }
        Err(error) => {
            println!("{} {}", Red.paint("Failed to read input:"), error);
            tooltype::ToolType::Claude // default value
        }
    }
}
