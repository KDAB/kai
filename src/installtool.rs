/****************************************************************************
 **
 ** This file is part of the KAI project.
 **
 ** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
 **
 ** SPDX-License-Identifier: MIT
 **
 ****************************************************************************/

use crate::traits::Selectable;
use crate::{agents, commands, deploy, deploytype, skills, utils};
use ansi_term::Colour::{Blue, Green, Red};
use cliclack::multiselect;
use std::path::Path;

pub fn run(source_path: &Path, project_path: &Path, global: bool) {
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

            let tool_selected = utils::select_multi_tool(None, None);
            if tool_selected.is_err() {
                return;
            }

            let deployed_any = tool_selected
                .unwrap()
                .iter()
                .fold(false, |deployed_any, tool| {
                    let import_element = deploy::Context {
                        source_path: source_path.to_path_buf(),
                        tool_type: *tool,
                        element_selected: element_selected.clone(),
                        project_path: project_path.to_path_buf(),
                    };
                    import_element.deploy_elements_from_tool(global) || deployed_any
                });
            if deployed_any {
                println!("{}", Green.paint("Deploying Done."));
            } else {
                println!("{}", Green.paint("No files deployed."));
            }
        }
        Err(error) => {
            println!("{} {}", Red.paint("Failed to read input:"), error);
        }
    };
}
