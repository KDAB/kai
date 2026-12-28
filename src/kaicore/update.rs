// SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
//
// SPDX-License-Identifier: MIT

use crate::kaicore::traits::Deployable;
use crate::kaicore::{
    agents::Agent,
    deploytype::DeployType,
    instructions::{Instruction, Instructions},
    manifest::{Manifest, ManifestEntry},
    repo,
    skills::{Skill, Skills},
    tooltype, utils,
};
use log::debug;
use nu_ansi_term::Color::{Green, Red};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// A file rewritten from `repo`, at the same relative path in the tool folder.
#[derive(Debug, Clone)]
pub struct UpdateFile {
    pub path: PathBuf,
    pub repo: repo::Repo,
}

#[derive(Debug, Clone, Default)]
pub struct UpdateContext {
    pub update_files: Vec<UpdateFile>,
    pub update_skills: Vec<Skills>,
    pub update_instructions: Instructions,
    /// Installed items no enabled repository provides any more. They are left
    /// untouched.
    pub missing: Vec<ManifestEntry>,
}

#[derive(Debug, Clone, Default)]
pub struct Update {
    pub repositories: Vec<repo::Repo>,
    pub project_path: PathBuf,
    pub tool_type: Vec<tooltype::ToolType>,
}

#[derive(Debug, Default)]
pub struct ToolFilesListing {
    pub files: HashMap<tooltype::ToolType, UpdateContext>,
    pub failed_tools: Vec<tooltype::ToolType>,
}

impl Update {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn list_files_in_tool(&self, global: bool) -> ToolFilesListing {
        let mut listing = ToolFilesListing::default();
        self.tool_type.iter().for_each(|tool| {
            debug!("Listing files for tool: {}", tool.as_str());

            let tool_path = tool.tool_dir(&self.project_path, global);

            // The manifest tells what kai installed; a folder deployed by an older
            // kai has none and is scanned instead.
            let context = match Manifest::load(&tool_path) {
                Ok(Some(manifest)) => Ok(self.context_from_manifest(&manifest)),
                Ok(None) => self.context_from_folder(&tool_path),
                Err(err) => Err(err),
            };
            match context {
                Ok(context) => {
                    listing.files.insert(*tool, context);
                }
                Err(err) => {
                    eprintln!(
                        "{} {}: {}",
                        Red.paint("Error reading tool directory"),
                        tool_path.display(),
                        err
                    );
                    listing.failed_tools.push(*tool);
                }
            }
        });
        listing
    }

    /// Enabled repositories, the one `entry` was installed from first.
    fn repositories_for<'a>(
        &'a self,
        entry: &'a ManifestEntry,
    ) -> impl Iterator<Item = &'a repo::Repo> {
        let enabled = self.repositories.iter().filter(|r| r.enabled);
        enabled
            .clone()
            .filter(move |r| r.name == entry.repository_name)
            .chain(enabled.filter(move |r| r.name != entry.repository_name))
    }

    fn context_from_manifest(&self, manifest: &Manifest) -> UpdateContext {
        let mut context = UpdateContext::default();
        let mut seen = Vec::new();
        for entry in &manifest.files {
            // A shared folder lists the same item once per tool.
            if seen.contains(&(&entry.name, entry.kind)) {
                continue;
            }
            seen.push((&entry.name, entry.kind));

            let found = match entry.kind {
                DeployType::Agent | DeployType::Command => {
                    let path = Path::new(entry.kind.path_str()).join(&entry.name);
                    self.repositories_for(entry)
                        .find(|repo| repo.path.join(&path).is_file())
                        .map(|repo| {
                            if entry.kind == DeployType::Agent
                                && let Ok(agent) = Agent::load_agent(&repo.path.join(&path), repo)
                                && let Some(skills) = agent.skills
                            {
                                context.update_skills.push(skills);
                            }
                            context.update_files.push(UpdateFile {
                                path,
                                repo: repo.clone(),
                            });
                        })
                }
                DeployType::Skill => self
                    .repositories_for(entry)
                    .find_map(|repo| {
                        let skill_path = repo.path.join(entry.kind.path_str()).join(&entry.name);
                        Skills::load_skill(
                            &skill_path,
                            std::ffi::OsStr::new(&entry.name),
                            repo.name.clone(),
                        )
                        .ok()
                    })
                    .map(|skill| {
                        context.update_skills.push(Skills {
                            list_skills: vec![skill],
                        })
                    }),
                DeployType::Instruction => self
                    .repositories_for(entry)
                    .find_map(|repo| {
                        utils::load_items::<Instruction>(repo)
                            .into_iter()
                            .find(|instruction| instruction.name == entry.name)
                    })
                    .map(|instruction| {
                        context
                            .update_instructions
                            .list_instructions
                            .push(instruction)
                    }),
            };
            if found.is_none() {
                context.missing.push(entry.clone());
            }
        }
        context
    }

    /// Update context of a folder without manifest: every deployed file found in
    /// an enabled repository.
    fn context_from_folder(&self, tool_path: &Path) -> std::io::Result<UpdateContext> {
        let mut context = UpdateContext::default();
        for file in utils::get_deploy_files_in_directory(tool_path)? {
            for repo in self.repositories.iter().filter(|r| r.enabled) {
                let original_path = repo.path.join(&file);
                // Check if the file is an agent and collect associated skills.
                if file.starts_with(DeployType::Agent.path_str())
                    && let Ok(agent) = Agent::load_agent(&original_path, repo)
                {
                    debug!(
                        "File {} is an agent file and will be updated. {} with skills {:?}",
                        agent.name, agent.description, agent.skills
                    );
                    if let Some(skills) = agent.skills {
                        context.update_skills.push(skills);
                    }
                }
                if original_path.exists() {
                    context.update_files.push(UpdateFile {
                        path: file,
                        repo: repo.clone(),
                    });
                    break;
                }
            }
        }
        Ok(context)
    }

    pub fn update_tools(
        &self,
        files_to_update: &HashMap<tooltype::ToolType, UpdateContext>,
        global: bool,
    ) -> bool {
        debug!("Updating tools: {:?}", self.tool_type);
        let mut success = true;
        for (tool, files) in files_to_update {
            debug!("Updating tool: {}", tool.as_str());
            let tool_path = tool.tool_dir(&self.project_path, global);
            debug!("Tool path: {}", tool_path.display());
            debug!("Number of skills: {}", files.update_skills.len());
            let mut entries = Vec::new();
            // Install skill too. Skills live in the tool's `skills` sub-folder, not at
            // the root of the tool folder.
            if !files.update_skills.is_empty()
                && let Some(skills_path) =
                    utils::deploy_destination_folder(&tool_path, DeployType::Skill)
            {
                files.update_skills.iter().for_each(|skills| {
                    skills.list_skills.iter().for_each(|skill: &Skill| {
                        debug!(
                            "Skill to update for tool {}: {}",
                            tool.as_str(),
                            skill.skill_folder_path.display()
                        );
                        entries.extend(skill.deploy(&skills_path, Path::new(""), *tool));
                    });
                });
            }

            for file in &files.update_files {
                debug!(
                    "File to update in tool {}: {} from {}",
                    tool.as_str(),
                    file.path.display(),
                    file.repo.path.display()
                );
                let original_path = file.repo.path.join(&file.path);
                let dest = tool_path.join(&file.path);
                let transform: Option<&dyn Fn(&str) -> String> =
                    if utils::is_gemini_agent(tool, &file.path) {
                        Some(&utils::transform_frontmatter_for_gemini)
                    } else {
                        None
                    };
                match utils::copy_file_with_transform(&original_path, &dest, "file", transform) {
                    Ok(_) => {
                        debug!("File {} updated successfully", file.path.display());
                        entries.extend(ManifestEntry::from_deployed_file(
                            &file.path,
                            file.repo.name.clone(),
                            *tool,
                        ));
                    }
                    Err(err) => {
                        eprintln!("{} {err}", Red.paint("Error updating file:"));
                        success = false;
                    }
                }
            }

            if !files.update_instructions.list_instructions.is_empty()
                && let Some(target_file) = tool.instruction_file_path(&self.project_path, global)
            {
                match files.update_instructions.deploy_to_file(&target_file) {
                    Ok(()) => entries.extend(files.update_instructions.manifest_entries(*tool)),
                    Err(err) => {
                        eprintln!(
                            "{} {}: {err}",
                            Red.paint("Error updating instructions in"),
                            target_file.display()
                        );
                        success = false;
                    }
                }
            }
            if let Err(err) = Manifest::record_update(&tool_path, entries) {
                eprintln!("{} {err}", Red.paint("Error updating manifest:"));
                success = false;
            }
        }
        if success {
            println!("{}", Green.paint("Tools updated successfully."));
        }
        success
    }
}

#[cfg(test)]
mod tests {
    use super::{Update, UpdateContext, UpdateFile};
    use crate::kaicore::deploytype::DeployType;
    use crate::kaicore::manifest::{Manifest, ManifestEntry};
    use crate::kaicore::repo::Repo;
    use crate::kaicore::skills::{Skill, Skills};
    use crate::kaicore::tooltype::ToolType;
    use std::collections::HashMap;
    use std::path::{Path, PathBuf};

    #[test]
    fn test_default_context_value() {
        let context = Update::new();
        assert!(context.project_path.as_os_str().is_empty());
        assert!(context.tool_type.is_empty());
        assert!(context.repositories.is_empty());
    }

    #[test]
    fn update_deploys_agent_skills_in_the_skills_sub_folder() {
        let temp = tempfile::tempdir().unwrap();
        let project_path = temp.path().join("project");
        let skill_path = temp.path().join("source/skills/example");
        std::fs::create_dir_all(&skill_path).unwrap();
        std::fs::write(skill_path.join("SKILL.md"), "---\nname: example\n---\n").unwrap();

        let update = Update {
            project_path: project_path.clone(),
            tool_type: vec![ToolType::Claude],
            repositories: Vec::new(),
        };

        let mut files_to_update = HashMap::new();
        files_to_update.insert(
            ToolType::Claude,
            UpdateContext {
                update_files: Vec::new(),
                update_skills: vec![Skills {
                    list_skills: vec![Skill {
                        name: "example".to_string(),
                        sub_folder_name: "example".to_string(),
                        description: "Example".to_string(),
                        skill_folder_path: skill_path,
                        category: String::new(),
                        repo_name: String::new(),
                    }],
                }],
                ..Default::default()
            },
        );

        update.update_tools(&files_to_update, false);

        assert!(
            project_path
                .join(".claude/skills/example/SKILL.md")
                .exists()
        );
        assert!(!project_path.join(".claude/example").exists());

        let manifest = Manifest::load(&project_path.join(".claude"))
            .unwrap()
            .unwrap();
        assert_eq!(manifest.files.len(), 1);
        assert_eq!(manifest.files[0].name, "example");
        assert_eq!(manifest.files[0].kind, DeployType::Skill);
    }

    #[test]
    fn update_records_updated_files_in_manifest() {
        let temp = tempfile::tempdir().unwrap();
        let project_path = temp.path().join("project");
        let repo_path = temp.path().join("source");
        std::fs::create_dir_all(repo_path.join("commands")).unwrap();
        std::fs::create_dir_all(repo_path.join("skills/example")).unwrap();
        std::fs::write(repo_path.join("commands/push.toml"), "description = \"x\"").unwrap();
        std::fs::write(repo_path.join("skills/example/SKILL.md"), "v2").unwrap();
        std::fs::write(repo_path.join("skills/example/notes.md"), "v2").unwrap();
        // Update only rewrites files that are already deployed.
        std::fs::create_dir_all(project_path.join(".claude/commands")).unwrap();
        std::fs::create_dir_all(project_path.join(".claude/skills/example")).unwrap();

        let mut repo = Repo::local_link(&repo_path);
        repo.name = "kdab".to_string();
        let update = Update {
            project_path: project_path.clone(),
            tool_type: vec![ToolType::Claude],
            repositories: vec![repo.clone()],
        };

        let mut files_to_update = HashMap::new();
        files_to_update.insert(
            ToolType::Claude,
            UpdateContext {
                update_files: [
                    "commands/push.toml",
                    "skills/example/SKILL.md",
                    "skills/example/notes.md",
                ]
                .into_iter()
                .map(|path| UpdateFile {
                    path: PathBuf::from(path),
                    repo: repo.clone(),
                })
                .collect(),
                ..Default::default()
            },
        );

        assert!(update.update_tools(&files_to_update, false));

        let manifest = Manifest::load(&project_path.join(".claude"))
            .unwrap()
            .unwrap();
        let mut recorded: Vec<_> = manifest
            .files
            .iter()
            .map(|e| (e.name.as_str(), e.kind, e.repository_name.as_str()))
            .collect();
        recorded.sort_by_key(|(name, _, _)| *name);
        assert_eq!(
            recorded,
            vec![
                ("example", DeployType::Skill, "kdab"),
                ("push.toml", DeployType::Command, "kdab"),
            ]
        );
    }

    fn write(path: &Path, content: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }

    #[test]
    fn update_follows_the_manifest() {
        let temp = tempfile::tempdir().unwrap();
        let project_path = temp.path().join("project");
        let tool_path = project_path.join(".claude");
        let repo_path = temp.path().join("source");
        write(&repo_path.join("commands/push.toml"), "v2");
        write(&repo_path.join("commands/mine.toml"), "from repo");
        write(
            &repo_path.join("skills/example/SKILL.md"),
            "---\nname: example\ndescription: Example\n---\n",
        );
        write(&repo_path.join("skills/example/new.md"), "added in v2");
        write(
            &repo_path.join("instructions/rules.md"),
            "---\nname: rules\ndescription: Rules\n---\nRules v2\n",
        );

        write(&tool_path.join("commands/push.toml"), "v1");
        write(&tool_path.join("commands/mine.toml"), "user file");
        write(&tool_path.join("skills/example/SKILL.md"), "v1");
        write(
            &project_path.join("CLAUDE.md"),
            "<!-- kai:start:rules -->\nRules v1\n<!-- kai:end:rules -->\n",
        );
        let entry = |name: &str, kind, tool_type| {
            ManifestEntry::new(name.to_string(), "kdab".to_string(), tool_type, kind)
        };
        Manifest::record(
            &tool_path,
            vec![
                entry("push.toml", DeployType::Command, ToolType::Claude),
                entry("example", DeployType::Skill, ToolType::Claude),
                entry("example", DeployType::Skill, ToolType::OpenCode),
                entry("rules", DeployType::Instruction, ToolType::Claude),
                entry("gone.md", DeployType::Agent, ToolType::Claude),
            ],
        )
        .unwrap();

        let mut repo = Repo::local_link(&repo_path);
        repo.name = "kdab".to_string();
        let update = Update {
            project_path: project_path.clone(),
            tool_type: vec![ToolType::Claude],
            repositories: vec![repo],
        };

        let listing = update.list_files_in_tool(false);
        let context = &listing.files[&ToolType::Claude];
        let files: Vec<_> = context.update_files.iter().map(|f| &f.path).collect();
        assert_eq!(files, vec![&PathBuf::from("commands/push.toml")]);
        assert_eq!(context.update_skills.len(), 1);
        assert_eq!(context.update_instructions.list_instructions.len(), 1);
        assert_eq!(context.missing.len(), 1);
        assert_eq!(context.missing[0].name, "gone.md");

        assert!(update.update_tools(&listing.files, false));

        let read = |path: &str| std::fs::read_to_string(project_path.join(path)).unwrap();
        assert_eq!(read(".claude/commands/push.toml"), "v2");
        assert_eq!(read(".claude/commands/mine.toml"), "user file");
        assert_eq!(read(".claude/skills/example/new.md"), "added in v2");
        assert!(read("CLAUDE.md").contains("Rules v2"));

        // The shared skill keeps both tools; the missing agent stays recorded.
        let manifest = Manifest::load(&tool_path).unwrap().unwrap();
        assert_eq!(manifest.files.len(), 5);
        assert_eq!(manifest.tools(), vec![ToolType::Claude, ToolType::OpenCode]);
    }

    #[test]
    fn list_files_in_tool_reports_unreadable_tool_directory() {
        let temp = tempfile::tempdir().unwrap();
        let update = Update {
            project_path: temp.path().to_path_buf(),
            tool_type: vec![ToolType::Claude],
            repositories: Vec::new(),
        };

        let listing = update.list_files_in_tool(false);

        assert!(listing.files.is_empty());
        assert_eq!(listing.failed_tools, vec![ToolType::Claude]);
    }

    #[test]
    fn list_files_in_tool_keeps_readable_tools_when_another_fails() {
        let temp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(temp.path().join(".claude")).unwrap();
        let update = Update {
            project_path: temp.path().to_path_buf(),
            tool_type: vec![ToolType::Claude, ToolType::Gemini],
            repositories: Vec::new(),
        };

        let listing = update.list_files_in_tool(false);

        assert!(listing.files.contains_key(&ToolType::Claude));
        assert!(!listing.files.contains_key(&ToolType::Gemini));
        assert_eq!(listing.failed_tools, vec![ToolType::Gemini]);
    }

    #[test]
    fn update_follows_the_manifest_for_vibe() {
        let temp = tempfile::tempdir().unwrap();
        let project_path = temp.path().join("project");
        let tool_path = project_path.join(".vibe");
        let repo_path = temp.path().join("source");
        write(
            &repo_path.join("skills/example/SKILL.md"),
            "---\nname: example\ndescription: Example\n---\n",
        );
        write(&repo_path.join("skills/example/new.md"), "added in v2");
        write(
            &repo_path.join("instructions/rules.md"),
            "---\nname: rules\ndescription: Rules\n---\nRules v2\n",
        );

        write(&tool_path.join("skills/example/SKILL.md"), "v1");
        write(
            &project_path.join("AGENTS.md"),
            "<!-- kai:start:rules -->\nRules v1\n<!-- kai:end:rules -->\n",
        );
        let entry = |name: &str, kind, tool_type| {
            ManifestEntry::new(name.to_string(), "kdab".to_string(), tool_type, kind)
        };
        Manifest::record(
            &tool_path,
            vec![
                entry("example", DeployType::Skill, ToolType::Vibe),
                entry("rules", DeployType::Instruction, ToolType::Vibe),
            ],
        )
        .unwrap();

        let mut repo = Repo::local_link(&repo_path);
        repo.name = "kdab".to_string();
        let update = Update {
            project_path: project_path.clone(),
            tool_type: vec![ToolType::Vibe],
            repositories: vec![repo],
        };

        let listing = update.list_files_in_tool(false);
        let context = &listing.files[&ToolType::Vibe];
        assert_eq!(context.update_skills.len(), 1);
        assert_eq!(context.update_instructions.list_instructions.len(), 1);
        assert!(context.missing.is_empty());

        assert!(update.update_tools(&listing.files, false));

        let read = |path: &str| std::fs::read_to_string(project_path.join(path)).unwrap();
        assert_eq!(read(".vibe/skills/example/new.md"), "added in v2");
        assert!(read("AGENTS.md").contains("Rules v2"));

        let manifest = Manifest::load(&tool_path).unwrap().unwrap();
        assert_eq!(manifest.tools(), vec![ToolType::Vibe]);
    }
}
