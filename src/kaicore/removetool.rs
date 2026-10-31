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
use std::process::ExitCode;

use crate::kaicore::deploytype::DeployType;
use crate::kaicore::prompt::{confirm::Confirm, multiselect::MultiSelect};
use crate::kaicore::utils;

/// Directories kai deploys into under a tool root. `instructions/` is not one of them:
/// instructions are merged into the tool's instruction file, and `.github/instructions/`
/// belongs to the user.
const DEPLOYED_DIRECTORIES: [DeployType; 3] =
    [DeployType::Agent, DeployType::Skill, DeployType::Command];

/// Removes only what kai deploys under `tool_path`, never the tool root itself: it may hold
/// unrelated data (`.github/workflows`, `~/.claude/settings.json`, credentials...).
/// The root is removed afterwards only if it ends up empty.
fn remove_deployed_directories(tool_path: &std::path::Path) -> std::io::Result<()> {
    for deploy_type in DEPLOYED_DIRECTORIES {
        let folder = tool_path.join(deploy_type.path_str());
        if folder.is_dir() {
            std::fs::remove_dir_all(&folder)?;
        }
    }
    // Fails when the root still holds other files, which must be kept.
    let _ = std::fs::remove_dir(tool_path);
    Ok(())
}

pub fn run(project_path: &std::path::Path, global: bool) -> ExitCode {
    let existing_tools = utils::check_current_tool(project_path, global);
    if existing_tools.is_empty() {
        println!(
            "{}",
            Green.paint("No tools are present in the project. Nothing to remove.")
        );
        return ExitCode::SUCCESS;
    }
    println!(
        "{} {}.",
        Blue.paint("Existing tools found:"),
        utils::join_info_tool_type(&existing_tools)
    );
    utils::list_installed_deployments(project_path, global);
    let should_continue = Confirm::new("Do you want removing these tools?")
        .interact()
        .unwrap_or(false);
    if !should_continue {
        println!("{}", Red.paint("Remove cancelled by user."));
        return ExitCode::from(1);
    }

    let mut selector = MultiSelect::new("Pick a tool type:");
    for tool in existing_tools {
        selector = selector.item(tool, tool.description(), "");
    }
    match selector.interact() {
        Ok(selected) => {
            println!(
                "{} {}",
                Blue.paint("✓ tool selected:"),
                utils::join_info_tool_type(&selected)
            );
            for deploy_type in selected {
                let tool_path = project_path.join(deploy_type.tool_path(global));
                if tool_path.exists() {
                    match remove_deployed_directories(&tool_path) {
                        Ok(_) => {
                            println!(
                                "{} {}",
                                Green.paint("✓ tool removed:"),
                                deploy_type.as_str()
                            );
                        }
                        Err(err) => {
                            println!("{} {err}", Red.paint("Error removing tool directory:"));
                            return ExitCode::from(1);
                        }
                    }
                } else {
                    println!(
                        "{} {}",
                        Red.paint("Tool path does not exist:"),
                        tool_path.display()
                    );
                    return ExitCode::from(1);
                }
            }
        }
        Err(error) => {
            println!("{} {error}", Red.paint("Failed to read input:"));
            return ExitCode::from(1);
        }
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::remove_deployed_directories;
    use std::fs;

    #[test]
    fn test_remove_deployed_directories_keeps_unrelated_files() {
        let temp = tempfile::tempdir().unwrap();
        let github = temp.path().join(".github");
        for dir in [
            "agents",
            "skills/my-skill",
            "commands",
            "workflows",
            "instructions",
        ] {
            fs::create_dir_all(github.join(dir)).unwrap();
        }
        fs::write(github.join("agents/a.md"), "agent").unwrap();
        fs::write(github.join("skills/my-skill/SKILL.md"), "skill").unwrap();
        fs::write(github.join("workflows/ci.yml"), "ci").unwrap();
        fs::write(github.join("instructions/rust.instructions.md"), "rules").unwrap();
        fs::write(github.join("copilot-instructions.md"), "copilot").unwrap();

        remove_deployed_directories(&github).unwrap();

        assert!(!github.join("agents").exists());
        assert!(!github.join("skills").exists());
        assert!(!github.join("commands").exists());
        assert!(github.join("workflows/ci.yml").exists());
        assert!(github.join("instructions/rust.instructions.md").exists());
        assert!(github.join("copilot-instructions.md").exists());
    }

    #[test]
    fn test_remove_deployed_directories_removes_empty_root() {
        let temp = tempfile::tempdir().unwrap();
        let codex = temp.path().join(".codex");
        fs::create_dir_all(codex.join("skills/my-skill")).unwrap();
        fs::write(codex.join("skills/my-skill/SKILL.md"), "skill").unwrap();

        remove_deployed_directories(&codex).unwrap();

        assert!(!codex.exists());
    }
}
