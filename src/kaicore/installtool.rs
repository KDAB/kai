/****************************************************************************
 **
 ** This file is part of the KAI project.
 **
 ** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
 **
 ** SPDX-License-Identifier: MIT
 **
 ****************************************************************************/

use crate::kaicore::traits::Selectable;
use crate::kaicore::{
    agents, commands, deploy, deploytype, instructions, repo, skills, utils,
};
use ansi_term::Colour::{Blue, Green, Red};
use cliclack::multiselect;
use std::path::Path;
use std::process::ExitCode;

pub fn run(repositories: &[repo::Repo], project_path: &Path, global: bool) -> ExitCode {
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
                        element_selected.agents = agents::Agents::select(repositories);
                    }
                    deploytype::DeployType::Skill => {
                        element_selected.skills = skills::Skills::select(repositories);
                    }
                    deploytype::DeployType::Command => {
                        element_selected.commands = commands::Commands::select(repositories);
                    }
                    deploytype::DeployType::Instruction => {
                        element_selected.instructions =
                            instructions::Instructions::select(repositories);
                    }
                }
            }
            if element_selected.is_empty() {
                println!(
                    "{}",
                    Red.paint("No elements selected for deployment. Operation cancelled.")
                );
                return ExitCode::from(1);
            }
            let tool_selected = utils::select_multi_tool(None, None);
            if tool_selected.is_err() {
                return ExitCode::from(1);
            }
            let deployed_any = tool_selected
                .unwrap()
                .iter()
                .fold(false, |deployed_any, tool| {
                    let import_element = deploy::Context {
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
            println!("{} {error}", Red.paint("Failed to read input:"));
            return ExitCode::from(1);
        }
    }
    ExitCode::SUCCESS
}
