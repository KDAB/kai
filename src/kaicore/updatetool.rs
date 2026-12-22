// SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
//
// SPDX-License-Identifier: MIT

use std::process::ExitCode;

use crate::kaicore::prompt::{self, confirm::Confirm, multiselect::MultiSelect};
use crate::kaicore::{repo, tooltype, update, utils};
use nu_ansi_term::Color::{Blue, Green, Red, Yellow};
use std::path::Path;

pub fn run(
    repositories: &[repo::Repo],
    project_path: &Path,
    global: bool,
    agent: Option<tooltype::ToolType>,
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
    let selected_tools = if let Some(tool_type) = agent {
        if !existing_tools.contains(&tool_type) {
            eprintln!(
                "{} {}",
                Red.paint("The specified agent is not present in the existing deployments:"),
                tool_type.as_str()
            );
            return ExitCode::from(1);
        }
        println!(
            "{} {}",
            Blue.paint("Updating specific agent:"),
            tool_type.as_str()
        );
        vec![tool_type]
    } else {
        let Some(selected_tools) = update_to_latest_tool(&existing_tools) else {
            return ExitCode::from(1);
        };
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
    if files_to_update.files.is_empty() {
        eprintln!(
            "{}",
            Red.paint("No deployment could be read. Update aborted.")
        );
        return ExitCode::from(1);
    }

    files_to_update.files.iter().for_each(|(tool, files)| {
        println!(
            "{} {}",
            Blue.paint("These files will be deployed:"),
            Green.paint(tool.description()),
        );
        let tool_path = tool.tool_dir(project_path, global);

        files.update_files.iter().for_each(|f| {
            println!("{}", tool_path.join(&f.path).display());
        });
        files
            .update_instructions
            .list_instructions
            .iter()
            .for_each(|instruction| {
                println!(
                    "{} {}",
                    Blue.paint("Instruction to update:"),
                    instruction.name
                );
            });
        if !files.missing.is_empty() {
            println!(
                "{}",
                Yellow.paint("No longer provided by an enabled repository, kept as is:")
            );
            files
                .missing
                .iter()
                .for_each(|entry| println!("  - {}", entry.display_path()));
        }
        if !files.replaced.is_empty() {
            println!(
                "{}",
                Yellow.paint("Replaced skills, the old folder will be removed:")
            );
            files.replaced.iter().for_each(|replaced| {
                println!("  - {} -> {}", replaced.old_name, replaced.new_name)
            });
        }
        if files.update_skills.is_empty() {
            return;
        }
        println!("\n");

        files.update_skills.iter().for_each(|skills| {
            skills.list_skills.iter().for_each(|skill| {
                println!("{} {}", Blue.paint("Skill to update:"), skill.name);
            });
        });
        println!("\n");
    });
    let should_continue = if autoconfirm {
        true
    } else {
        Confirm::new("Do you want to continue?")
            .interact()
            .unwrap_or(false)
    };
    if !should_continue {
        println!("{}", Red.paint("Update cancelled by user."));
        return ExitCode::from(1);
    }
    let success = files_to_update.failed_tools.is_empty();
    if context.update_tools(&files_to_update.files, global) && success {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

/// The tools the user picked, or `None` if the prompt failed or was cancelled (already reported).
fn update_to_latest_tool(existing_tools: &[tooltype::ToolType]) -> Option<Vec<tooltype::ToolType>> {
    let mut selector = MultiSelect::new("Which deployment do you want to update:");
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
            let selected: Vec<tooltype::ToolType> = selected.iter().map(|m| **m).collect();
            println!(
                "{}",
                Blue.paint(format!(
                    "tools selected: {}.",
                    utils::join_info_tool_type(&selected)
                ))
            );
            Some(selected)
        }
        Err(error) => {
            prompt::report_error(&error);
            None
        }
    }
}
