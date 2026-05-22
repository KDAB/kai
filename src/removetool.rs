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
use cliclack::{confirm, multiselect};

use crate::utils;

pub fn run(project_path: &std::path::PathBuf, global: bool) {
    let existing_tools = utils::check_current_tool(project_path, global);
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
        utils::join_info_tool_type(existing_tools.clone())
    );
    utils::list_installed_deployments(project_path, global);
    let should_continue = confirm(Blue.paint("Do you want removing these tools?").to_string())
        .interact()
        .unwrap_or(false);
    if !should_continue {
        println!("{}", Red.paint("Update cancelled by user."));
        return;
    }

    let mut selector = multiselect("Pick a tool type:");
    for tool in existing_tools {
        selector = selector.item(tool, tool.description(), "");
    }
    match selector.interact() {
        Ok(selected) => {
            println!(
                "{} {}",
                Blue.paint("✓ tool selected:"),
                utils::join_info_tool_type(selected.clone())
            );
            for deploy_type in selected {
                let mut tool_path = std::path::PathBuf::from(&project_path);
                tool_path.push(deploy_type.tool_path(global));
                if tool_path.exists() {
                    match std::fs::remove_dir_all(&tool_path) {
                        Ok(_) => {
                            println!(
                                "{} {}",
                                Green.paint("✓ tool removed:"),
                                deploy_type.as_str()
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
        }
        Err(error) => {
            println!("{} {}", Red.paint("Failed to read input:"), error);
        }
    }
}
