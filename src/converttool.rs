/****************************************************************************
**
** This file is part of the KAI project.
**
** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
**
** SPDX-License-Identifier: MIT
**
****************************************************************************/
use crate::{convert, tooltype, utils};
use ansi_term::Colour::{Blue, Green};
use log::debug;
pub fn run(project_path: &std::path::Path, global: bool) {
    let existing_tools = utils::check_current_tool(project_path, global);
    if existing_tools.len() == tooltype::ToolType::all().len() {
        println!(
            "{}",
            Green
                .paint("All deployments are already present in the project. No conversion needed.")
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

fn convert_items(
    existing_tools: Option<Vec<tooltype::ToolType>>,
    project_path: &std::path::Path,
    global: bool,
) {
    // Define which tool do you will use
    let tool_from_selected = utils::select_tool(None, existing_tools.clone());
    if tool_from_selected.is_err() {
        return;
    }

    println!(
        "{} {}",
        Blue.paint("✓ deployment to convert:"),
        tool_from_selected.as_ref().unwrap().as_str()
    );

    // Define to which tool you want to convert.
    let tool_to_selected = utils::select_tool(existing_tools, None);
    if tool_to_selected.is_err() {
        return;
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
    );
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
