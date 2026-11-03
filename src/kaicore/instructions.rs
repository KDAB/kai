/****************************************************************************
**
** This file is part of the KAI project.
**
** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
**
** SPDX-License-Identifier: MIT
**
****************************************************************************/

use crate::kaicore::deploytype::DeployType;
use crate::kaicore::manifest::ManifestEntry;
use crate::kaicore::repo;
use crate::kaicore::tooltype::ToolType;
use crate::kaicore::traits::{Deployable, Displayable, Loadable, Selectable, SelectableItem};
use crate::kaicore::utils;
use ansi_term::Colour::{Green, Red};
use serde::Deserialize;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use yaml_front_matter::YamlFrontMatter;

#[derive(Deserialize, Debug)]
pub(crate) struct InstructionFrontMatter {
    pub name: String,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Instructions {
    pub list_instructions: Vec<Instruction>,
}

impl Deployable for Instructions {
    fn deploy(
        &self,
        destination_file_path: &Path,
        _: &Path,
        tool_type: ToolType,
    ) -> Vec<ManifestEntry> {
        match self.deploy_to_file(destination_file_path) {
            Ok(()) => self.manifest_entries(tool_type),
            Err(e) => {
                eprintln!(
                    "{} {}: {e}",
                    Red.paint("Failed to deploy instructions to"),
                    destination_file_path.display()
                );
                Vec::new()
            }
        }
    }
}

impl Selectable for Instructions {
    fn select(repositories: &[repo::Repo]) -> Option<Self> {
        utils::select_items(repositories)
            .map(|list_instructions| Instructions { list_instructions })
    }
}

impl Instructions {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn load_from_repositories(repositories: &[repo::Repo]) -> Self {
        Instructions {
            list_instructions: utils::load_enabled_items(repositories),
        }
    }

    fn load_instruction(file_path: &Path, repo_name: String) -> io::Result<Instruction> {
        let raw = fs::read_to_string(file_path)?;
        let (name, description, content) = Self::parse_instruction_content(&raw, file_path)?;
        Ok(Instruction {
            name,
            description,
            content,
            path: file_path.to_path_buf(),
            repo_name,
        })
    }

    fn parse_instruction_content(
        raw: &str,
        file_path: &Path,
    ) -> io::Result<(String, String, String)> {
        // 1. Try parsing YAML frontmatter first
        if let Ok(doc) = YamlFrontMatter::parse::<InstructionFrontMatter>(raw) {
            return Ok((
                doc.metadata.name,
                doc.metadata.description,
                doc.content.trim().to_string(),
            ));
        }

        let default_name = file_path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "instruction".to_string());

        // Without valid frontmatter, preserve the entire Markdown document.
        let mut description = String::new();
        for line in raw.lines() {
            let trimmed = line.trim();
            if !trimmed.starts_with('#') && !trimmed.is_empty() {
                description = trimmed.to_string();
                break;
            }
        }
        Ok((default_name, description, raw.trim().to_string()))
    }

    /// One entry per instruction: they are all merged into the tool's
    /// instruction file, so the entry names the instruction, not a file.
    pub fn manifest_entries(&self, tool_type: ToolType) -> Vec<ManifestEntry> {
        self.list_instructions
            .iter()
            .map(|inst| {
                ManifestEntry::new(
                    inst.name.clone(),
                    inst.repo_name.clone(),
                    tool_type,
                    DeployType::Instruction,
                )
            })
            .collect()
    }

    pub fn deploy_to_file(&self, target_file: &Path) -> io::Result<()> {
        if let Some(parent) = target_file.parent() {
            fs::create_dir_all(parent)?;
        }

        let mut existing_content = if target_file.exists() {
            fs::read_to_string(target_file)?
        } else {
            String::new()
        };

        for inst in &self.list_instructions {
            existing_content = inst.apply_to_content(&existing_content);
        }

        fs::write(target_file, existing_content)?;
        for inst in &self.list_instructions {
            println!(
                "{} '{}' in {}",
                Green.paint("✓ deployed instruction"),
                inst.name,
                target_file.display()
            );
        }
        Ok(())
    }

    /// Remove the managed blocks named `names` from `target_file`. The file is
    /// deleted when nothing but whitespace is left in it.
    pub fn remove_from_file(names: &[String], target_file: &Path) -> io::Result<()> {
        let mut content = match fs::read_to_string(target_file) {
            Ok(content) => content,
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(err) => return Err(err),
        };
        for name in names {
            content = Instruction {
                name: name.clone(),
                ..Default::default()
            }
            .remove_from_content(&content);
        }
        if content.trim().is_empty() {
            fs::remove_file(target_file)
        } else {
            fs::write(target_file, content)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Instruction {
    pub name: String,
    pub description: String,
    pub content: String,
    pub path: PathBuf,
    pub repo_name: String,
}

impl Instruction {
    pub fn new() -> Self {
        Self::default()
    }

    fn marker_start(&self) -> String {
        format!("<!-- kai:start:{} -->", self.name)
    }

    fn marker_end(&self) -> String {
        format!("<!-- kai:end:{} -->", self.name)
    }

    /// Remove this instruction's managed block, with the blank line
    /// `apply_to_content` put before it. Content without the block is kept as is.
    fn remove_from_content(&self, current: &str) -> String {
        let start_marker = self.marker_start();
        let end_marker = self.marker_end();
        let Some(start_idx) = current.find(&start_marker) else {
            return current.to_string();
        };
        let Some(end_rel_idx) = current[start_idx..].find(&end_marker) else {
            return current.to_string();
        };
        let mut end_idx = start_idx + end_rel_idx + end_marker.len();
        if current[end_idx..].starts_with('\n') {
            end_idx += 1;
        }
        let mut before = &current[..start_idx];
        let mut after = &current[end_idx..];
        if before.ends_with("\n\n") {
            before = &before[..before.len() - 1];
        } else if before.is_empty() {
            after = after.trim_start_matches('\n');
        }
        format!("{before}{after}")
    }

    fn apply_to_content(&self, current: &str) -> String {
        let start_marker = self.marker_start();
        let end_marker = self.marker_end();
        let new_block = format!("{}\n{}\n{}", start_marker, self.content, end_marker);

        // Case 1: Markers already present -> update in place
        if let Some(start_idx) = current.find(&start_marker)
            && let Some(end_rel_idx) = current[start_idx..].find(&end_marker)
        {
            let end_idx = start_idx + end_rel_idx + end_marker.len();
            let mut updated = String::with_capacity(current.len() + new_block.len());
            updated.push_str(&current[..start_idx]);
            updated.push_str(&new_block);
            updated.push_str(&current[end_idx..]);
            return updated;
        }

        // An unmanaged copy is a duplicate only when the entire block matches.
        // Headings alone are not unique identifiers for instruction content.
        if !self.content.is_empty() && current.contains(&self.content) {
            return current.to_string();
        }

        // Case 3: Fresh append with markers
        let mut res = current.to_string();
        if !res.is_empty() && !res.ends_with("\n\n") {
            if !res.ends_with('\n') {
                res.push('\n');
            }
            res.push('\n');
        }
        res.push_str(&new_block);
        res.push('\n');
        res
    }
}

impl Displayable for Instruction {
    fn name(&self) -> &str {
        &self.name
    }

    fn type_name() -> &'static str {
        "instructions"
    }
}

impl SelectableItem for Instruction {
    fn format_label(&self, name_width: usize, term_width: usize) -> String {
        utils::format_label(&self.name, name_width, &self.description, term_width)
    }

    fn empty() -> Self {
        Instruction::new()
    }
}

impl Loadable for Instruction {
    fn deploy_type() -> DeployType {
        DeployType::Instruction
    }

    fn load(item_path: &Path, _name: std::ffi::OsString, repo: &repo::Repo) -> io::Result<Self> {
        if !item_path.is_file() || item_path.extension().is_none_or(|ext| ext != "md") {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "not a Markdown file",
            ));
        }
        Instructions::load_instruction(item_path, repo.name.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_instruction_value() {
        let inst = Instruction::new();
        assert!(inst.name.is_empty());
        assert!(inst.description.is_empty());
        assert!(inst.content.is_empty());
        assert!(inst.path.as_os_str().is_empty());
    }

    #[test]
    fn test_default_instructions_value() {
        let insts = Instructions::new();
        assert!(insts.list_instructions.is_empty());
    }

    #[test]
    fn test_parse_frontmatter_instruction() {
        let raw = r#"---
name: learn-from-mistakes
description: Negative-knowledge loop
---
## Learn from mistakes
Capture failures in bummer.md.
"#;
        let (name, desc, content) =
            Instructions::parse_instruction_content(raw, Path::new("dummy.md")).unwrap();
        assert_eq!(name, "learn-from-mistakes");
        assert_eq!(desc, "Negative-knowledge loop");
        assert_eq!(
            content,
            "## Learn from mistakes\nCapture failures in bummer.md."
        );
    }

    #[test]
    fn raw_markdown_preserves_horizontal_rules() {
        let raw = "# Rules\nKeep this essential rule.\n\n---\n\n## More rules\nAlso keep this.";
        for raw in [raw.to_string(), raw.replace('\n', "\r\n")] {
            let (name, description, content) =
                Instructions::parse_instruction_content(&raw, Path::new("rules.md")).unwrap();
            assert_eq!(name, "rules");
            assert_eq!(description, "Keep this essential rule.");
            assert_eq!(content, raw);
        }
    }

    #[test]
    fn remove_from_content_reverts_apply_to_content() {
        let rules = Instruction {
            name: "rules".to_string(),
            content: "Rules".to_string(),
            ..Default::default()
        };
        let style = Instruction {
            name: "style".to_string(),
            content: "Style".to_string(),
            ..Default::default()
        };
        let original = "# Project\n\nSome text.\n";
        let deployed = style.apply_to_content(&rules.apply_to_content(original));

        assert_eq!(
            rules.remove_from_content(&deployed),
            style.apply_to_content(original)
        );
        assert_eq!(
            style.remove_from_content(&rules.remove_from_content(&deployed)),
            original
        );
        // Removing a block that is not there leaves the content untouched.
        assert_eq!(rules.remove_from_content(original), original);
    }

    #[test]
    fn remove_from_content_of_a_leading_block() {
        let rules = Instruction {
            name: "rules".to_string(),
            content: "Rules".to_string(),
            ..Default::default()
        };
        let deployed = format!("{}\n# Notes\n", rules.apply_to_content(""));
        assert_eq!(rules.remove_from_content(&deployed), "# Notes\n");
    }

    #[test]
    fn test_apply_to_content_fresh() {
        let inst = Instruction {
            name: "test-inst".to_string(),
            description: "Test".to_string(),
            content: "## Test Instruction\nDo things right.".to_string(),
            path: PathBuf::new(),
            repo_name: String::new(),
        };

        let result = inst.apply_to_content("Initial content.\n");
        assert!(result.contains("<!-- kai:start:test-inst -->"));
        assert!(result.contains("## Test Instruction"));
        assert!(result.contains("<!-- kai:end:test-inst -->"));
        assert!(result.starts_with("Initial content.\n\n"));
    }

    #[test]
    fn test_apply_to_content_update_existing() {
        let inst_v1 = Instruction {
            name: "my-inst".to_string(),
            description: "V1".to_string(),
            content: "Version 1".to_string(),
            path: PathBuf::new(),
            repo_name: String::new(),
        };
        let applied_v1 = inst_v1.apply_to_content("");

        let inst_v2 = Instruction {
            name: "my-inst".to_string(),
            description: "V2".to_string(),
            content: "Version 2".to_string(),
            path: PathBuf::new(),
            repo_name: String::new(),
        };
        let applied_v2 = inst_v2.apply_to_content(&applied_v1);

        assert!(!applied_v2.contains("Version 1"));
        assert!(applied_v2.contains("Version 2"));
        assert_eq!(applied_v2.matches("<!-- kai:start:my-inst -->").count(), 1);
        assert_eq!(applied_v2.matches("<!-- kai:end:my-inst -->").count(), 1);
    }

    #[test]
    fn test_apply_to_content_avoids_duplicate_without_markers() {
        let inst = Instruction {
            name: "duplicate-check".to_string(),
            description: "Check".to_string(),
            content: "## Unique Heading\nSome content.".to_string(),
            path: PathBuf::new(),
            repo_name: String::new(),
        };

        let existing = "Preamble.\n\n## Unique Heading\nSome content.\n";
        let result = inst.apply_to_content(existing);
        assert_eq!(result, existing);
    }

    #[test]
    fn heading_collision_does_not_suppress_new_rules() {
        let inst = Instruction {
            name: "new-rules".into(),
            content: "## Rules\nCritical new requirement.".into(),
            ..Instruction::new()
        };
        for existing in [
            "## Rules for testing\nOld guidance.",
            "## Rules\nOld guidance.",
        ] {
            let result = inst.apply_to_content(existing);
            assert!(result.starts_with(existing));
            assert!(result.contains(&inst.content));
            assert!(result.contains(&inst.marker_start()));
            assert_eq!(inst.apply_to_content(&result), result);
        }
    }

    #[test]
    fn test_deploy_to_file() {
        let temp = tempfile::tempdir().unwrap();
        let target = temp.path().join("sub/AGENTS.md");

        let inst = Instruction {
            name: "inst1".to_string(),
            description: "Desc".to_string(),
            content: "## Rules\nRule 1.".to_string(),
            path: PathBuf::new(),
            repo_name: String::new(),
        };
        let instructions = Instructions {
            list_instructions: vec![inst],
        };

        instructions.deploy_to_file(&target).unwrap();
        assert!(target.exists());
        let content = fs::read_to_string(&target).unwrap();
        assert!(content.contains("<!-- kai:start:inst1 -->"));
        assert!(content.contains("## Rules\nRule 1."));
        assert!(content.contains("<!-- kai:end:inst1 -->"));
    }

    #[test]
    fn test_load_instruction_from_file() {
        let mut instruction_path = PathBuf::from("src/kaicore/testdata/");
        instruction_path.push(DeployType::Instruction.path_str());
        instruction_path.push("learn-from-mistakes.md");

        let result = Instructions::load_instruction(&instruction_path, String::new())
            .expect("Failed to load instruction");
        assert_eq!(result.name, "learn-from-mistakes");
        assert_eq!(
            result.description,
            "Negative-knowledge capture loop (bummer.md) for global AGENTS.md / CLAUDE.md"
        );
        assert!(result.content.contains("## Learn from mistakes"));
        assert_eq!(result.path, instruction_path);
    }

    #[test]
    fn load_items_reads_instruction_folder() {
        let instructions = utils::load_items::<Instruction>(&repo::Repo::local_link(Path::new(
            "src/kaicore/testdata/",
        )));
        let names: Vec<&str> = instructions.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, vec!["learn-from-mistakes"]);
    }
}
