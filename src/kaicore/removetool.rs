// SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
//
// SPDX-License-Identifier: MIT

use log::debug;
use nu_ansi_term::Color::{Blue, Green, Red, Yellow};
use std::fs;
use std::io;
use std::path::{Component, Path};
use std::process::ExitCode;

use crate::kaicore::deploytype::DeployType;
use crate::kaicore::instructions::Instructions;
use crate::kaicore::manifest::{Manifest, ManifestEntry};
use crate::kaicore::prompt::{self, confirm::Confirm, multiselect::MultiSelect};
use crate::kaicore::tooltype::ToolType;
use crate::kaicore::utils;

/// Directories kai deploys into under a tool root. `instructions/` is not one of them:
/// instructions are merged into the tool's instruction file, and `.github/instructions/`
/// belongs to the user.
const DEPLOYED_DIRECTORIES: [DeployType; 3] =
    [DeployType::Agent, DeployType::Skill, DeployType::Command];

/// Removes only what kai deploys under `tool_path`, never the tool root itself: it may hold
/// unrelated data (`.github/workflows`, `~/.claude/settings.json`, credentials...).
/// The root is removed afterwards only if it ends up empty.
fn remove_deployed_directories(tool_path: &Path) -> io::Result<()> {
    for deploy_type in DEPLOYED_DIRECTORIES {
        let folder = tool_path.join(deploy_type.path_str());
        if folder.is_dir() {
            fs::remove_dir_all(&folder)?;
        }
    }
    // Fails when the root still holds other files, which must be kept.
    let _ = fs::remove_dir(tool_path);
    Ok(())
}

/// Remove what kai installed for `tool`, as listed in the manifest of its folder.
/// Files kai did not install are left alone. Returns `false` when there is no
/// manifest, so nothing was removed.
fn uninstall_tool(project_path: &Path, tool: ToolType, global: bool) -> io::Result<bool> {
    let tool_path = tool.tool_dir(project_path, global);
    let Some(mut manifest) = Manifest::load(&tool_path)? else {
        return Ok(false);
    };

    // `.claude` is shared by Claude and OpenCode: keep what the other tool still uses.
    let (owned, mut remaining): (Vec<_>, Vec<_>) = manifest
        .files
        .into_iter()
        .partition(|entry| entry.tool_type == tool);
    let still_used = |entry: &ManifestEntry, remaining: &[ManifestEntry]| {
        remaining
            .iter()
            .any(|e| e.name == entry.name && e.kind == entry.kind)
    };

    let mut first_error = None;
    let mut instruction_names = Vec::new();
    for entry in owned {
        if still_used(&entry, &remaining) {
            debug!("Keeping {} still used by another tool", entry.name);
            continue;
        }
        // The manifest may come from a checked-out project: never follow a name
        // out of the deploy folder.
        if !matches!(
            Path::new(&entry.name).components().collect::<Vec<_>>()[..],
            [Component::Normal(_)]
        ) {
            println!(
                "{} {}",
                Yellow.paint("Ignoring invalid manifest entry:"),
                entry.name
            );
            continue;
        }
        let path = tool_path.join(entry.kind.path_str()).join(&entry.name);
        let result = match entry.kind {
            DeployType::Instruction => {
                instruction_names.push(entry.name);
                continue;
            }
            DeployType::Skill => fs::remove_dir_all(&path),
            DeployType::Agent | DeployType::Command => fs::remove_file(&path),
        };
        match result {
            Ok(()) => debug!("Removed {}", path.display()),
            Err(err) if err.kind() == io::ErrorKind::NotFound => {}
            Err(err) => {
                first_error.get_or_insert(io::Error::new(
                    err.kind(),
                    format!("{}: {err}", path.display()),
                ));
                remaining.push(entry);
            }
        }
    }

    if !instruction_names.is_empty()
        && let Some(target_file) = tool.instruction_file_path(project_path, global)
        && let Err(err) = Instructions::remove_from_file(&instruction_names, &target_file)
    {
        first_error.get_or_insert(io::Error::new(
            err.kind(),
            format!("{}: {err}", target_file.display()),
        ));
    }

    manifest.files = remaining;
    if manifest.files.is_empty() {
        fs::remove_file(Manifest::path(&tool_path))?;
    } else {
        manifest.save(&tool_path)?;
    }
    // Drop the folders left empty; `remove_dir` refuses to remove anything else.
    for kind in DeployType::all() {
        let _ = fs::remove_dir(tool_path.join(kind.path_str()));
    }
    let _ = fs::remove_dir(&tool_path);

    first_error.map_or(Ok(true), Err)
}

/// Fallback for installations made before the manifest existed: remove the folders
/// kai deploys into, including files kai did not install, once the user confirms it,
/// and the kai blocks of the tool's instruction file.
fn remove_whole_tool_folder(project_path: &Path, tool: ToolType, global: bool) -> bool {
    let tool_path = tool.tool_dir(project_path, global);
    let instructions = utils::managed_instructions(project_path, tool, global);
    if !tool_path.exists() && instructions.is_none() {
        eprintln!(
            "{} {}",
            Red.paint("Tool path does not exist:"),
            tool_path.display()
        );
        return false;
    }
    if tool_path.exists() {
        println!(
            "{} {}",
            Yellow.paint("No kai manifest found in"),
            tool_path.display()
        );
        let confirmed = Confirm::new(format!(
            "Remove the agents, skills and commands folders of {}, including files not installed by kai?",
            tool_path.display()
        ))
        .interact()
        .unwrap_or(false);
        if !confirmed {
            println!("{} {}", Red.paint("Nothing removed for"), tool.as_str());
            return false;
        }
        if let Err(err) = remove_deployed_directories(&tool_path) {
            eprintln!("{} {err}", Red.paint("Error removing tool directory:"));
            return false;
        }
    }
    if let Some((target_file, names)) = instructions
        && let Err(err) = Instructions::remove_from_file(&names, &target_file)
    {
        eprintln!(
            "{} {}: {err}",
            Red.paint("Error removing instructions from"),
            target_file.display()
        );
        return false;
    }
    println!("{} {}", Green.paint("✓ tool removed:"), tool.as_str());
    true
}

/// Tools that can be removed. `check_current_tool` reports a shared folder once
/// (`.claude` as Claude), so the tools listed in its manifest are added.
fn removable_tools(project_path: &Path, global: bool) -> Vec<ToolType> {
    let mut tools = Vec::new();
    for tool in utils::check_current_tool(project_path, global) {
        let tool_path = tool.tool_dir(project_path, global);
        let in_manifest = Manifest::load(&tool_path)
            .ok()
            .flatten()
            .map(|manifest| manifest.tools())
            .unwrap_or_default();
        let found = if !in_manifest.is_empty() {
            in_manifest
        } else if utils::unmanifested_deployment(project_path, tool, global)
            .is_ok_and(|files| files.is_empty())
        {
            Vec::new()
        } else {
            vec![tool]
        };
        for tool in found {
            if !tools.contains(&tool) {
                tools.push(tool);
            }
        }
    }
    tools
}

pub fn run(project_path: &Path, global: bool) -> ExitCode {
    let existing_tools = removable_tools(project_path, global);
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
    let should_continue = Confirm::new("Do you want to remove these tools?")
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
            for tool in selected {
                match uninstall_tool(project_path, tool, global) {
                    Ok(true) => {
                        println!("{} {}", Green.paint("✓ tool removed:"), tool.as_str());
                    }
                    Ok(false) => {
                        if !remove_whole_tool_folder(project_path, tool, global) {
                            return ExitCode::from(1);
                        }
                    }
                    Err(err) => {
                        eprintln!("{} {err}", Red.paint("Error removing tool:"));
                        return ExitCode::from(1);
                    }
                }
            }
        }
        Err(error) => {
            prompt::report_error(&error);
            return ExitCode::from(1);
        }
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, kind: DeployType, tool_type: ToolType) -> ManifestEntry {
        ManifestEntry::new(name.to_string(), "kdab".to_string(), tool_type, kind)
    }

    fn write(path: &Path, content: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    #[test]
    fn removes_only_installed_items() {
        let temp = tempfile::tempdir().unwrap();
        let tool_path = temp.path().join(".claude");
        write(&tool_path.join("agents/reviewer.md"), "agent");
        write(&tool_path.join("commands/push.toml"), "command");
        write(&tool_path.join("skills/example/SKILL.md"), "skill");
        write(&tool_path.join("commands/mine.toml"), "user command");
        write(&tool_path.join("settings.json"), "{}");
        Manifest::record(
            &tool_path,
            vec![
                entry("reviewer.md", DeployType::Agent, ToolType::Claude),
                entry("push.toml", DeployType::Command, ToolType::Claude),
                entry("example", DeployType::Skill, ToolType::Claude),
            ],
        )
        .unwrap();

        assert!(uninstall_tool(temp.path(), ToolType::Claude, false).unwrap());

        assert!(!tool_path.join("agents").exists());
        assert!(!tool_path.join("skills").exists());
        assert!(!tool_path.join("commands/push.toml").exists());
        assert!(tool_path.join("commands/mine.toml").exists());
        assert!(tool_path.join("settings.json").exists());
        assert!(!Manifest::path(&tool_path).exists());
    }

    #[test]
    fn removes_empty_tool_folder() {
        let temp = tempfile::tempdir().unwrap();
        let tool_path = temp.path().join(".gemini");
        write(&tool_path.join("commands/push.toml"), "command");
        Manifest::record(
            &tool_path,
            vec![entry("push.toml", DeployType::Command, ToolType::Gemini)],
        )
        .unwrap();

        assert!(uninstall_tool(temp.path(), ToolType::Gemini, false).unwrap());
        assert!(!tool_path.exists());
    }

    #[test]
    fn keeps_items_still_used_by_the_other_tool_of_the_folder() {
        let temp = tempfile::tempdir().unwrap();
        let tool_path = temp.path().join(".claude");
        write(&tool_path.join("skills/shared/SKILL.md"), "skill");
        write(&tool_path.join("skills/own/SKILL.md"), "skill");
        Manifest::record(
            &tool_path,
            vec![
                entry("shared", DeployType::Skill, ToolType::Claude),
                entry("shared", DeployType::Skill, ToolType::OpenCode),
                entry("own", DeployType::Skill, ToolType::OpenCode),
            ],
        )
        .unwrap();

        assert!(uninstall_tool(temp.path(), ToolType::OpenCode, false).unwrap());

        assert!(tool_path.join("skills/shared/SKILL.md").exists());
        assert!(!tool_path.join("skills/own").exists());
        let manifest = Manifest::load(&tool_path).unwrap().unwrap();
        assert_eq!(manifest.files.len(), 1);
        assert_eq!(manifest.files[0].tool_type, ToolType::Claude);
    }

    #[test]
    fn removes_instruction_blocks() {
        let temp = tempfile::tempdir().unwrap();
        let tool_path = temp.path().join(".claude");
        let claude_md = temp.path().join("CLAUDE.md");
        write(
            &claude_md,
            "# Project\n\n<!-- kai:start:rules -->\nRules\n<!-- kai:end:rules -->\n",
        );
        Manifest::record(
            &tool_path,
            vec![entry("rules", DeployType::Instruction, ToolType::Claude)],
        )
        .unwrap();

        assert!(uninstall_tool(temp.path(), ToolType::Claude, false).unwrap());
        assert_eq!(fs::read_to_string(&claude_md).unwrap(), "# Project\n");
    }

    #[test]
    fn ignores_names_leaving_the_deploy_folder() {
        let temp = tempfile::tempdir().unwrap();
        let tool_path = temp.path().join(".claude");
        let outside = temp.path().join("precious");
        write(&outside.join("data.txt"), "keep me");
        Manifest::record(
            &tool_path,
            vec![entry("../../precious", DeployType::Skill, ToolType::Claude)],
        )
        .unwrap();

        assert!(uninstall_tool(temp.path(), ToolType::Claude, false).unwrap());
        assert!(outside.join("data.txt").exists());
    }

    #[test]
    fn removable_tools_include_every_tool_of_a_shared_folder() {
        let temp = tempfile::tempdir().unwrap();
        let tool_path = temp.path().join(".claude");
        write(&tool_path.join("skills/own/SKILL.md"), "skill");
        Manifest::record(
            &tool_path,
            vec![entry("own", DeployType::Skill, ToolType::OpenCode)],
        )
        .unwrap();

        assert_eq!(
            removable_tools(temp.path(), false),
            vec![ToolType::OpenCode]
        );

        Manifest::record(
            &tool_path,
            vec![entry("own", DeployType::Skill, ToolType::Claude)],
        )
        .unwrap();
        assert_eq!(
            removable_tools(temp.path(), false),
            vec![ToolType::Claude, ToolType::OpenCode]
        );
    }

    #[test]
    fn without_manifest_nothing_is_removed() {
        let temp = tempfile::tempdir().unwrap();
        let tool_path = temp.path().join(".claude");
        write(&tool_path.join("agents/reviewer.md"), "agent");

        assert!(!uninstall_tool(temp.path(), ToolType::Claude, false).unwrap());
        assert!(tool_path.join("agents/reviewer.md").exists());
    }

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

    #[test]
    fn removable_tools_skips_folder_without_deployment() {
        // GIVEN
        let temp = tempfile::tempdir().unwrap();
        write(&temp.path().join(".gemini/settings.json"), "{}");

        // WHEN
        let tools = removable_tools(temp.path(), false);

        // THEN
        assert!(tools.is_empty());
    }

    #[test]
    fn removable_tools_keeps_tool_with_only_instruction_file() {
        // GIVEN
        let temp = tempfile::tempdir().unwrap();
        write(
            &temp.path().join("AGENTS.md"),
            "<!-- kai:start:rules -->\nRules\n<!-- kai:end:rules -->\n",
        );

        // WHEN
        let tools = removable_tools(temp.path(), false);

        // THEN
        assert_eq!(tools, vec![ToolType::Codex]);
    }

    #[test]
    fn remove_whole_tool_folder_strips_kai_blocks_from_instruction_file() {
        // GIVEN
        let temp = tempfile::tempdir().unwrap();
        let instruction = temp.path().join("AGENTS.md");
        write(
            &instruction,
            "## Mine\n\n<!-- kai:start:rules -->\nRules\n<!-- kai:end:rules -->\n",
        );

        // WHEN
        let removed = remove_whole_tool_folder(temp.path(), ToolType::Codex, false);

        // THEN
        assert!(removed);
        let content = fs::read_to_string(&instruction).unwrap();
        assert!(content.contains("## Mine"));
        assert!(!content.contains("kai:start"));
        assert!(removable_tools(temp.path(), false).is_empty());
    }

    #[test]
    fn vibe_uninstall_removes_only_its_own_blocks_from_shared_agents_md() {
        // Codex and Vibe share the project-root AGENTS.md: removing the Vibe
        // deployment must leave the Codex blocks untouched.
        let temp = tempfile::tempdir().unwrap();
        let vibe_path = temp.path().join(".vibe");
        let agents_md = temp.path().join("AGENTS.md");
        write(&vibe_path.join("skills/example/SKILL.md"), "skill");
        write(
            &agents_md,
            "<!-- kai:start:codex-rules -->\nCodex rules\n<!-- kai:end:codex-rules -->\n<!-- kai:start:vibe-rules -->\nVibe rules\n<!-- kai:end:vibe-rules -->\n",
        );
        Manifest::record(
            &vibe_path,
            vec![
                entry("example", DeployType::Skill, ToolType::Vibe),
                entry("vibe-rules", DeployType::Instruction, ToolType::Vibe),
            ],
        )
        .unwrap();

        assert!(uninstall_tool(temp.path(), ToolType::Vibe, false).unwrap());

        assert!(!vibe_path.join("skills").exists());
        let content = fs::read_to_string(&agents_md).unwrap();
        assert!(content.contains("<!-- kai:start:codex-rules -->"));
        assert!(content.contains("Codex rules"));
        assert!(!content.contains("vibe-rules"));
        assert!(!Manifest::path(&vibe_path).exists());
    }
}
