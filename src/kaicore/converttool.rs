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

use crate::kaicore::{convert, tooltype, utils};
use ansi_term::Colour::{Blue, Green, Red};
use log::debug;
pub fn run(
    project_path: &std::path::Path,
    global: bool,
    from: Option<tooltype::ToolType>,
    to: Option<tooltype::ToolType>,
) -> ExitCode {
    let existing_tools = utils::check_current_tool(project_path, global);
    // `--from` and `--to` require each other, so clap gives us either both or neither.
    if let (Some(from_type), Some(to_type)) = (from, to) {
        if !existing_tools.contains(&from_type) {
            println!(
                "{} {}",
                from_type.as_str(),
                Red.paint("doesn't exist. No conversion possible.")
            );
            return ExitCode::from(1);
        }

        if existing_tools.contains(&to_type) {
            println!(
                "{} {}",
                to_type.as_str(),
                Red.paint("already exists. No conversion possible.")
            );
            return ExitCode::from(1);
        }
        if (from_type == tooltype::ToolType::Claude && to_type == tooltype::ToolType::OpenCode)
            || (from_type == tooltype::ToolType::OpenCode && to_type == tooltype::ToolType::Claude)
        {
            println!(
                "{} and {} {}",
                from_type.as_str(),
                to_type.as_str(),
                Red.paint("use the same repository. No conversion possible")
            );
            return ExitCode::from(1);
        }

        convert_to_new_tool(from_type, to_type, project_path, global)
    } else {
        if existing_tools.len() == tooltype::ToolType::all().len() {
            println!(
                "{}",
                Green.paint(
                    "All deployments are already present in the project. No conversion needed."
                )
            );
            return ExitCode::SUCCESS;
        } else if !existing_tools.is_empty() {
            println!(
                "{}",
                Blue.paint(format!(
                    "Existing deployments found: {}.",
                    utils::join_info_tool_type(&existing_tools)
                ))
            );
        } else {
            println!(
                "{}",
                Blue.paint("No existing deployments found in the project.")
            );
            return ExitCode::SUCCESS;
        }
        convert_items(Some(existing_tools), project_path, global)
    }
}

fn convert_items(
    existing_tools: Option<Vec<tooltype::ToolType>>,
    project_path: &std::path::Path,
    global: bool,
) -> ExitCode {
    // Define which tool do you will use
    let tool_from_selected = utils::select_tool(None, existing_tools.clone());
    if tool_from_selected.is_err() {
        return ExitCode::from(1);
    }

    println!(
        "{} {}",
        Blue.paint("✓ deployment to convert:"),
        tool_from_selected.as_ref().unwrap().as_str()
    );

    // Define to which tool you want to convert.
    let tool_to_selected = utils::select_tool(existing_tools, None);
    if tool_to_selected.is_err() {
        return ExitCode::from(1);
    }
    let tool_to_selected = tool_to_selected.unwrap();
    println!(
        "{} {}",
        Blue.paint("✓ deployment selected:"),
        tool_to_selected.as_str()
    );
    convert_to_new_tool(
        tool_from_selected.unwrap(),
        tool_to_selected,
        project_path,
        global,
    )
}

fn convert_to_new_tool(
    from: tooltype::ToolType,
    to: tooltype::ToolType,
    project_path: &std::path::Path,
    global: bool,
) -> ExitCode {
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
    context.convert_to_tool(global)
}
