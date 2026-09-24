/****************************************************************************
**
** This file is part of the KAI project.
**
** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
**
** SPDX-License-Identifier: MIT
**
****************************************************************************/

use std::process::ExitCode;

use crate::kaicore::{repo, tooltype, update, utils};
use ansi_term::Colour::{Blue, Green, Red};
use cliclack::{confirm, multiselect};
pub fn run(
    repositories: &[repo::Repo],
    project_path: &std::path::Path,
    global: bool,
    agent: Option<String>,
    autoconfirm: bool,
) -> ExitCode {
    let existing_tools = utils::check_current_tool(project_path, global);
    if existing_tools.is_empty() {
        println!(
            "{}",
            Green.paint("No deployments are present in the project. Nothing to update.")
        );
        return ExitCode::SUCCESS;
    }
    println!(
        "{}",
        Green.paint("Updating your deployment to the latest version...")
    );
    println!(
        "{}",
        Blue.paint(format!(
            "Existing deployments found: {}.",
            utils::join_info_tool_type(&existing_tools)
        ))
    );
    let selected_tools = if let Some(agent_name) = &agent {
        match agent_name.parse::<tooltype::ToolType>() {
            Err(_) => {
                println!(
                    "{} {}",
                    Red.paint("Invalid agent name provided for update:"),
                    agent_name
                );
                return ExitCode::from(1);
            }
            Ok(tool) => {
                if !existing_tools.contains(&tool) {
                    println!(
                        "{} {}",
                        Red.paint(
                            "The specified agent is not present in the existing deployments:"
                        ),
                        agent_name
                    );
                    return ExitCode::from(1);
                }
                println!("{} {}", Blue.paint("Updating specific agent:"), agent_name);
                vec![tool]
            }
        }
    } else {
        let selected_tools = update_to_latest_tool(&existing_tools);
        if selected_tools.is_empty() {
            println!(
                "{}",
                Red.paint("No deployments selected for updating. Operation cancelled.")
            );
            return ExitCode::from(1);
        }
        selected_tools
    };
    let context = update::Update {
        tool_type: selected_tools,
        project_path: project_path.to_path_buf(),
        repositories: repositories.to_vec(),
    };
    let files_to_update = context.list_files_in_tool(global);
    files_to_update.iter().for_each(|(tool, files)| {
        println!(
            "{} {}",
            Blue.paint("These files will be deployed:"),
            Green.paint(tool.description()),
        );
        let mut tool_path = project_path.to_path_buf();
        tool_path.push(tool.tool_path(global));

        files.update_files.iter().for_each(|f| {
            println!("{}", tool_path.join(f).display());
        });
        if files.update_skills.is_empty() {
            return;
        }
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
    let should_continue = if autoconfirm {
        true
    } else {
        confirm(Blue.paint("Do you want to continue?"))
            .interact()
            .unwrap_or(false)
    };
    if !should_continue {
        println!("{}", Red.paint("Update cancelled by user."));
        return ExitCode::from(1);
    }
    if context.update_tools(&files_to_update, global) {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

fn update_to_latest_tool(existing_tools: &[tooltype::ToolType]) -> Vec<tooltype::ToolType> {
    let mut selector = multiselect("Which deployment do you want to update:");
    let name_width = existing_tools
        .iter()
        .map(|tool| tool.as_str().len())
        .max()
        .unwrap_or(0);
    let term_width = utils::term_width();
    for tool in existing_tools {
        selector = selector.item(
            tool,
            utils::format_label(tool.as_str(), name_width, tool.description(), term_width),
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
                            format!("{acc}, {}", s.as_str())
                        })
                ))
            );
            selected.iter().map(|m| **m).collect()
        }
        Err(error) => {
            println!("{} {error}", Red.paint("Failed to read input:"));
            Vec::new()
        }
    }
}
