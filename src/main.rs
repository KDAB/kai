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
use cliclack::{confirm, input, multiselect, select};
use log::debug;
use std::{env, path::Path};
mod agents;
mod commandlineoptions;
mod commands;
mod convert;
mod deploy;
mod deploytype;
mod skills;
mod tooltype;
mod update;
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
    let source_path = utils::get_source_path();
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
            parse_commandline_and_process(source_path, args, &project_path)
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

fn parse_commandline_and_process(
    source_path: std::path::PathBuf,
    args: Cli,
    project_path: &std::path::Path,
) {
    match &args.command {
        Some(commandlineoptions::Commands::Remove {}) => {
            let existing_tools = check_current_tool(project_path);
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
            let mut selector = select("Pick a tool type:");
            for tool in existing_tools {
                selector = selector.item(tool, tool.description(), "");
            }
            match selector.interact() {
                Ok(selected) => {
                    println!("{} {}", Blue.paint("✓ tool selected:"), selected.as_str());
                    let mut tool_path = std::path::PathBuf::from(&project_path);
                    tool_path.push(selected.tool_path());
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
                                println!("Error removing tool directory: {}", err);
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
            let existing_tools = check_current_tool(project_path);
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
            convert_items(Some(existing_tools), project_path);
        }
        Some(commandlineoptions::Commands::Update {}) => {
            let existing_tools = check_current_tool(project_path);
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
            let files_to_update = context.list_files_in_tool();
            files_to_update.iter().for_each(|(tool, files)| {
                println!(
                    "{} {}",
                    Blue.paint("These files will be deployed:"),
                    tool.description()
                );
                let mut tool_path = project_path.to_path_buf();
                tool_path.push(tool.tool_path());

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
            context.update_tools(&files_to_update);
        }
        Some(commandlineoptions::Commands::List {}) => {
            list_installed_deployments(project_path.to_path_buf());
        }
        None => {
            install_elements(&source_path, project_path);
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

fn check_current_tool(project_path: &std::path::Path) -> Vec<tooltype::ToolType> {
    let mut existing_tools = Vec::new();
    for tool in tooltype::ToolType::all() {
        let mut destination_path = std::path::PathBuf::from(project_path);
        destination_path.push(tool.tool_path());
        if destination_path.exists() {
            existing_tools.push(*tool);
        }
    }
    existing_tools
}

fn convert_items(existing_tools: Option<Vec<tooltype::ToolType>>, project_path: &std::path::Path) {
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
    convert_to_new_tool(tool_from_selected, tool_to_selected, project_path);
}

fn convert_to_new_tool(
    from: tooltype::ToolType,
    to: tooltype::ToolType,
    project_path: &std::path::Path,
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
    context.convert_to_tool();
}

fn install_elements(source_path: &std::path::Path, project_path: &std::path::Path) {
    // We can select deploy type.
    let mut selector = select("Which type of element do you want to deploy:");
    for deploy_type in deploytype::DeployType::all() {
        selector = selector.item(*deploy_type, deploy_type.description(), "");
    }
    match selector.interact() {
        Ok(selected) => {
            println!("{} {}", Blue.paint("✓ type selected:"), selected.as_str());
            let mut element_selected = deploy::Items::new();
            match selected {
                deploytype::DeployType::Agent => {
                    element_selected.agents = Some(select_agents(source_path));
                }
                deploytype::DeployType::Skill => {
                    element_selected.skills = Some(select_skills(source_path));
                }
                deploytype::DeployType::Command => {
                    element_selected.commands = Some(select_commands(source_path));
                }
            };

            let tool_selected = select_tool(None, None);

            let import_element = deploy::Context {
                source_path: source_path.to_path_buf(),
                deploy_type: selected,
                tool_type: tool_selected,
                element_selected,
                project_path: project_path.to_path_buf(),
            };
            println!("{}", Green.paint("Deploying Done."));
            import_element.deploy_elements_from_tool();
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

            let mut selector = multiselect("Which commands do you want to deploy:");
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
                            .fold(String::new(), |acc, s| if acc.is_empty() {
                                s.name.as_str().to_string()
                            } else {
                                format!("{}, {}", acc, s.name.as_str())
                            })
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

            let mut selector = multiselect("Which skills do you want to deploy:");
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
                            .fold(String::new(), |acc, s| if acc.is_empty() {
                                s.name.as_str().to_string()
                            } else {
                                format!("{}, {}", acc, s.name.as_str())
                            })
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
            let mut selector = multiselect("Which agents do you want to deploy:");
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
                            .fold(String::new(), |acc, a| if acc.is_empty() {
                                a.name.as_str().to_string()
                            } else {
                                format!("{}, {}", acc, a.name.as_str())
                            })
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

fn list_installed_deployments(project_path: std::path::PathBuf) {
    println!("{}", Green.paint("Installed deployments:"));
    for tool in tooltype::ToolType::all() {
        let mut tool_path = project_path.clone();
        tool_path.push(tool.tool_path());
        if tool_path.exists() {
            println!("- {} ({})", Green.paint(tool.description()), tool.as_str());

            utils::get_files_in_directory(&tool_path)
                .unwrap_or_else(|err| {
                    println!("{} {}", Red.paint("Error reading tool directory:"), err);
                    Vec::new()
                })
                .iter()
                .for_each(|file| {
                    println!("  - {}", file.display());
                });
        }
    }
}
