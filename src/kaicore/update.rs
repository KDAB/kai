// SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
//
// SPDX-License-Identifier: MIT

use crate::kaicore::traits::Deployable;
use crate::kaicore::{
    agents::Agent,
    deploytype::DeployType,
    instructions::{Instruction, Instructions, MissingInstruction},
    manifest::{Manifest, ManifestEntry},
    repo,
    skills::{Skill, Skills},
    tooltype, utils,
};
use log::debug;
use nu_ansi_term::Color::{Green, Red};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Codex installs Markdown agents as TOML, but the manifest tracks the deployed name.
fn codex_agent_source(tool: tooltype::ToolType, deployed: &Path) -> Option<PathBuf> {
    if tool == tooltype::ToolType::Codex
        && deployed.parent() == Some(Path::new(DeployType::Agent.path_str()))
        && deployed.extension().is_some_and(|ext| ext == "toml")
    {
        Some(deployed.with_extension("md"))
    } else {
        None
    }
}

/// A file to update, named by its path relative to the tool folder.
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
    /// Installed skills no enabled repository provides any more, but which
    /// another skill declares to replace. The replacing skill is listed in
    /// `update_skills`; the old folder is removed once it is deployed.
    pub replaced: Vec<ReplacedSkill>,
}

/// An installed skill and the skill that replaces it, by folder name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplacedSkill {
    pub old_name: String,
    pub new_name: String,
    /// Repository the replacing skill comes from: another repository can
    /// provide a skill folder of the same name.
    pub repository_name: String,
}

impl ReplacedSkill {
    fn new(old_name: String, replacement: &Skill) -> Self {
        ReplacedSkill {
            old_name,
            new_name: replacement.sub_folder_name.clone(),
            repository_name: replacement.repo_name.clone(),
        }
    }
}

/// Whether one of `repositories` has a skill folder `name`, loadable or not.
fn provides_skill_folder<'a>(
    name: impl AsRef<Path>,
    mut repositories: impl Iterator<Item = &'a repo::Repo>,
) -> bool {
    let folder = Path::new(DeployType::Skill.path_str()).join(name);
    repositories.any(|repo| repo.path.join(&folder).exists())
}

/// The skill that names the folder `old_name` in its `replaces` front matter key.
fn replacement_for<'a>(
    old_name: &str,
    repositories: impl Iterator<Item = &'a repo::Repo>,
) -> Option<Skill> {
    repositories
        .flat_map(utils::load_items::<Skill>)
        .find(|skill| skill.replaces.iter().any(|name| name == old_name))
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
                Ok(None) => self.context_from_folder(&tool_path, *tool),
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
                    let source =
                        codex_agent_source(entry.tool_type, &path).unwrap_or_else(|| path.clone());
                    self.repositories_for(entry)
                        .find(|repo| repo.path.join(&source).is_file())
                        .map(|repo| {
                            if entry.kind == DeployType::Agent
                                && let Ok(agent) = Agent::load_agent(&repo.path.join(source), repo)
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
                    .or_else(|| {
                        // A skill that is still there but cannot be loaded is kept.
                        if provides_skill_folder(&entry.name, self.repositories_for(entry)) {
                            return None;
                        }
                        let skill = replacement_for(&entry.name, self.repositories_for(entry))?;
                        context
                            .replaced
                            .push(ReplacedSkill::new(entry.name.clone(), &skill));
                        Some(skill)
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
    /// an enabled repository, and the replacement of every deployed skill folder
    /// that no enabled repository provides any more.
    fn context_from_folder(
        &self,
        tool_path: &Path,
        tool: tooltype::ToolType,
    ) -> std::io::Result<UpdateContext> {
        let mut context = UpdateContext::default();
        let files = utils::get_deploy_files_in_directory(tool_path)?;
        let enabled = || self.repositories.iter().filter(|r| r.enabled);

        // Only a folder holding a skill file, `skills/<folder>/SKILL.md`, is a
        // deployed skill: any other folder is the user's.
        let skill_folders = files.iter().filter_map(|file| {
            let mut components = file.components().map(|component| component.as_os_str());
            let in_skills = components.next()? == DeployType::Skill.path_str();
            let folder = components.next()?;
            let is_skill_file =
                components.next()? == Skills::skill_file_name() && components.next().is_none();
            (in_skills && is_skill_file).then_some(folder)
        });
        for folder in skill_folders {
            if provides_skill_folder(folder, enabled()) {
                continue;
            }
            let old_name = folder.to_string_lossy();
            if let Some(skill) = replacement_for(&old_name, enabled()) {
                context
                    .replaced
                    .push(ReplacedSkill::new(old_name.into_owned(), &skill));
                context.update_skills.push(Skills {
                    list_skills: vec![skill],
                });
            }
        }

        for file in files {
            let source = codex_agent_source(tool, &file);
            let source = source.as_deref().unwrap_or(&file);
            for repo in enabled() {
                let original_path = repo.path.join(source);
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

    /// The instructions that the skills updated as `entries` need and that
    /// are not installed, neither for this deployment nor, for a project,
    /// globally below `home`.
    fn missing_instructions(
        &self,
        tool: tooltype::ToolType,
        files: &UpdateContext,
        entries: &[ManifestEntry],
        global: bool,
        home: Option<&Path>,
    ) -> Vec<MissingInstruction> {
        Instructions::missing_for(
            files
                .update_skills
                .iter()
                .flat_map(|skills| &skills.list_skills)
                .filter(|skill| skill.is_deployed_in(entries)),
            tool,
            &self.project_path,
            global,
            home,
        )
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

            // A replaced skill goes only once the skill replacing it is in place.
            let mut renamed_skills = Vec::new();
            for replaced in &files.replaced {
                let deployed = entries.iter().any(|e| {
                    e.kind == DeployType::Skill
                        && e.name == replaced.new_name
                        && e.repository_name == replaced.repository_name
                });
                if !deployed {
                    eprintln!(
                        "{} {}: {} was not installed",
                        Red.paint("Keeping replaced skill"),
                        replaced.old_name,
                        replaced.new_name
                    );
                    success = false;
                    continue;
                }
                if !utils::is_plain_name(&replaced.old_name) {
                    continue;
                }
                let old_path = tool_path
                    .join(DeployType::Skill.path_str())
                    .join(&replaced.old_name);
                match std::fs::remove_dir_all(&old_path) {
                    Ok(()) => debug!("Removed replaced skill {}", old_path.display()),
                    Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
                    Err(err) => {
                        eprintln!(
                            "{} {}: {err}",
                            Red.paint("Error removing replaced skill"),
                            old_path.display()
                        );
                        success = false;
                        continue;
                    }
                }
                renamed_skills.push((replaced.old_name.clone(), replaced.new_name.clone()));
            }

            for file in &files.update_files {
                debug!(
                    "File to update in tool {}: {} from {}",
                    tool.as_str(),
                    file.path.display(),
                    file.repo.path.display()
                );
                let dest = tool_path.join(&file.path);
                let result = if let Some(source) = codex_agent_source(*tool, &file.path) {
                    utils::copy_codex_agent(&file.repo.path.join(source), &dest)
                } else {
                    let original_path = file.repo.path.join(&file.path);
                    let transform: Option<&dyn Fn(&str) -> String> =
                        if utils::is_gemini_agent(tool, &file.path) {
                            Some(&utils::transform_frontmatter_for_gemini)
                        } else {
                            None
                        };
                    utils::copy_file_with_transform(&original_path, &dest, "file", transform)
                };
                match result {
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
            Instructions::warn_about_missing(
                &self.missing_instructions(
                    *tool,
                    files,
                    &entries,
                    global,
                    dirs::home_dir().as_deref(),
                ),
                *tool,
                &self.project_path,
                global,
            );
            if let Err(err) = Manifest::record_update(&tool_path, entries, &renamed_skills) {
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
    use super::{ReplacedSkill, Update, UpdateContext, UpdateFile};
    use crate::kaicore::deploytype::DeployType;
    use crate::kaicore::instructions::MissingInstruction;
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
                        replaces: Vec::new(),
                        instructions: Vec::new(),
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

    fn codex_update(root: &Path) -> Update {
        let repo = root.join("source");
        write(
            &repo.join("agents/check.md"),
            "---\nname: check\ndescription: Check\nskills: [helper]\n---\nUpdated",
        );
        write(
            &repo.join("skills/helper/SKILL.md"),
            "---\nname: helper\ndescription: Helper\n---\nHelp",
        );
        write(&root.join(".codex/agents/check.toml"), "old");
        Update {
            project_path: root.into(),
            tool_type: vec![ToolType::Codex],
            repositories: vec![Repo::local_link(&repo)],
        }
    }

    #[test]
    fn codex_manifest_update_refreshes_agent_and_dependencies() {
        let temp = tempfile::tempdir().unwrap();
        let update = codex_update(temp.path());
        let tool = temp.path().join(".codex");
        Manifest::record(
            &tool,
            vec![ManifestEntry::new(
                "check.toml".into(),
                "local".into(),
                ToolType::Codex,
                DeployType::Agent,
            )],
        )
        .unwrap();
        assert!(update.update_tools(&update.list_files_in_tool(false).files, false));
        let text = std::fs::read_to_string(tool.join("agents/check.toml")).unwrap();
        let role: toml::Table = toml::from_str(&text).unwrap();
        assert_eq!(role["developer_instructions"].as_str(), Some("Updated"));
        assert!(tool.join("skills/helper/SKILL.md").is_file());
    }

    #[test]
    fn codex_legacy_update_adopts_the_toml_filename() {
        let temp = tempfile::tempdir().unwrap();
        let update = codex_update(temp.path());
        assert!(update.update_tools(&update.list_files_in_tool(false).files, false));
        let manifest = Manifest::load(&temp.path().join(".codex"))
            .unwrap()
            .unwrap();
        assert!(
            manifest
                .files
                .iter()
                .any(|entry| entry.display_path() == "agents/check.toml")
        );
    }

    #[test]
    fn codex_rejects_empty_instructions_before_overwriting_agent() {
        let temp = tempfile::tempdir().unwrap();
        let update = codex_update(temp.path());
        write(
            &temp.path().join("source/agents/check.md"),
            "---\nname: check\ndescription: Check\n---\n",
        );
        assert!(!update.update_tools(&update.list_files_in_tool(false).files, false));
        assert_eq!(
            std::fs::read_to_string(temp.path().join(".codex/agents/check.toml")).unwrap(),
            "old"
        );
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

    /// An update of the Claude folder of `project_path` from a repository named
    /// `kdab`, whose only skill, `writing-qt`, replaces `review-qt`.
    fn update_from_repo_with_replacing_skill(temp: &tempfile::TempDir) -> Update {
        let repo_path = temp.path().join("source");
        write(
            &repo_path.join("skills/writing-qt/SKILL.md"),
            "---\nname: writing-qt\ndescription: Qt rules\nreplaces: [review-qt]\n---\nv2\n",
        );
        write(&repo_path.join("skills/writing-qt/notes.md"), "notes");
        let mut repo = Repo::local_link(&repo_path);
        repo.name = "kdab".to_string();
        Update {
            project_path: temp.path().join("project"),
            tool_type: vec![ToolType::Claude],
            repositories: vec![repo],
        }
    }

    fn skill_entry(name: &str, tool_type: ToolType) -> ManifestEntry {
        ManifestEntry::new(
            name.to_string(),
            "kdab".to_string(),
            tool_type,
            DeployType::Skill,
        )
    }

    /// The skills listed in the manifest of `tool_path`, sorted.
    fn recorded_skills(tool_path: &Path) -> Vec<(String, ToolType)> {
        let manifest = Manifest::load(tool_path).unwrap().unwrap();
        let mut skills: Vec<_> = manifest
            .files
            .into_iter()
            .filter(|e| e.kind == DeployType::Skill)
            .map(|e| (e.name, e.tool_type))
            .collect();
        skills.sort_by_key(|(name, tool)| (name.clone(), tool.as_str()));
        skills
    }

    #[test]
    fn update_reports_the_instructions_an_updated_skill_needs() {
        let temp = tempfile::tempdir().unwrap();
        let update = update_from_repo_with_replacing_skill(&temp);
        write(
            &temp.path().join("source/skills/bummer/SKILL.md"),
            "---\nname: bummer\ndescription: Lessons\ninstructions: [learn-from-mistakes]\n---\nv2\n",
        );
        let tool_path = update.project_path.join(".claude");
        write(&tool_path.join("skills/bummer/SKILL.md"), "v1");
        Manifest::record(&tool_path, vec![skill_entry("bummer", ToolType::Claude)]).unwrap();

        let listing = update.list_files_in_tool(false);
        let context = &listing.files[&ToolType::Claude];
        let updated = [skill_entry("bummer", ToolType::Claude)];
        let missing = |entries: &[ManifestEntry]| {
            update.missing_instructions(ToolType::Claude, context, entries, false, None)
        };
        assert_eq!(
            missing(&updated),
            vec![MissingInstruction {
                skill: "bummer".to_string(),
                instruction: "learn-from-mistakes".to_string(),
            }]
        );
        // A skill whose copy failed has no entry and is not reported.
        assert!(missing(&[]).is_empty());

        write(
            &update.project_path.join("CLAUDE.md"),
            "<!-- kai:start:learn-from-mistakes -->\nRules\n<!-- kai:end:learn-from-mistakes -->\n",
        );
        assert!(missing(&updated).is_empty());
    }

    #[test]
    fn update_installs_the_replacement_of_a_replaced_skill() {
        let temp = tempfile::tempdir().unwrap();
        let update = update_from_repo_with_replacing_skill(&temp);
        let tool_path = update.project_path.join(".claude");
        write(&tool_path.join("skills/review-qt/SKILL.md"), "v1");
        write(&tool_path.join("skills/review-qt/old-notes.md"), "v1");
        write(&tool_path.join("skills/mine/SKILL.md"), "user skill");
        Manifest::record(
            &tool_path,
            vec![
                skill_entry("review-qt", ToolType::Claude),
                skill_entry("review-qt", ToolType::OpenCode),
            ],
        )
        .unwrap();

        let listing = update.list_files_in_tool(false);
        let context = &listing.files[&ToolType::Claude];
        assert_eq!(
            context.replaced,
            vec![ReplacedSkill {
                old_name: "review-qt".to_string(),
                new_name: "writing-qt".to_string(),
                repository_name: "kdab".to_string(),
            }]
        );
        assert!(context.missing.is_empty());
        assert_eq!(context.update_skills.len(), 1);

        assert!(update.update_tools(&listing.files, false));

        assert!(tool_path.join("skills/writing-qt/SKILL.md").exists());
        assert!(tool_path.join("skills/writing-qt/notes.md").exists());
        assert!(!tool_path.join("skills/review-qt").exists());
        assert!(tool_path.join("skills/mine/SKILL.md").exists());
        // Both tools sharing the folder now list the replacement.
        assert_eq!(
            recorded_skills(&tool_path),
            vec![
                ("writing-qt".to_string(), ToolType::Claude),
                ("writing-qt".to_string(), ToolType::OpenCode),
            ]
        );
    }

    #[test]
    fn update_drops_a_replaced_skill_when_its_replacement_is_installed_too() {
        let temp = tempfile::tempdir().unwrap();
        let update = update_from_repo_with_replacing_skill(&temp);
        let tool_path = update.project_path.join(".claude");
        write(&tool_path.join("skills/review-qt/SKILL.md"), "v1");
        write(&tool_path.join("skills/writing-qt/SKILL.md"), "v1");
        Manifest::record(
            &tool_path,
            vec![
                skill_entry("review-qt", ToolType::Claude),
                skill_entry("writing-qt", ToolType::Claude),
            ],
        )
        .unwrap();

        let listing = update.list_files_in_tool(false);
        assert!(update.update_tools(&listing.files, false));

        assert!(!tool_path.join("skills/review-qt").exists());
        assert_eq!(
            recorded_skills(&tool_path),
            vec![("writing-qt".to_string(), ToolType::Claude)]
        );
    }

    #[test]
    fn update_keeps_a_missing_skill_that_no_skill_replaces() {
        let temp = tempfile::tempdir().unwrap();
        let update = update_from_repo_with_replacing_skill(&temp);
        let tool_path = update.project_path.join(".claude");
        write(&tool_path.join("skills/review-cpp/SKILL.md"), "v1");
        Manifest::record(
            &tool_path,
            vec![skill_entry("review-cpp", ToolType::Claude)],
        )
        .unwrap();

        let listing = update.list_files_in_tool(false);
        let context = &listing.files[&ToolType::Claude];
        assert!(context.replaced.is_empty());
        assert!(context.update_skills.is_empty());
        assert_eq!(context.missing.len(), 1);

        assert!(update.update_tools(&listing.files, false));

        assert!(tool_path.join("skills/review-cpp/SKILL.md").exists());
        assert!(!tool_path.join("skills/writing-qt").exists());
        assert_eq!(
            recorded_skills(&tool_path),
            vec![("review-cpp".to_string(), ToolType::Claude)]
        );
    }

    #[test]
    fn update_leaves_a_replaced_name_that_is_not_in_the_manifest() {
        let temp = tempfile::tempdir().unwrap();
        let update = update_from_repo_with_replacing_skill(&temp);
        let tool_path = update.project_path.join(".claude");
        // The user's own skill, which only shares the name of a replaced one.
        write(&tool_path.join("skills/review-qt/SKILL.md"), "user skill");
        write(&tool_path.join("skills/review-cpp/SKILL.md"), "v1");
        Manifest::record(
            &tool_path,
            vec![skill_entry("review-cpp", ToolType::Claude)],
        )
        .unwrap();

        let listing = update.list_files_in_tool(false);
        assert!(listing.files[&ToolType::Claude].replaced.is_empty());
        assert!(update.update_tools(&listing.files, false));

        assert!(tool_path.join("skills/review-qt/SKILL.md").exists());
        assert!(!tool_path.join("skills/writing-qt").exists());
    }

    #[test]
    fn update_without_manifest_installs_the_replacement_of_a_replaced_skill() {
        let temp = tempfile::tempdir().unwrap();
        let update = update_from_repo_with_replacing_skill(&temp);
        let tool_path = update.project_path.join(".claude");
        write(&tool_path.join("skills/review-qt/SKILL.md"), "v1");
        // Neither provided nor replaced by the repository, and not a skill folder.
        write(&tool_path.join("skills/mine/SKILL.md"), "user skill");
        write(&tool_path.join("skills/review-qt.txt"), "user file");

        let listing = update.list_files_in_tool(false);
        let context = &listing.files[&ToolType::Claude];
        assert_eq!(
            context.replaced,
            vec![ReplacedSkill {
                old_name: "review-qt".to_string(),
                new_name: "writing-qt".to_string(),
                repository_name: "kdab".to_string(),
            }]
        );

        assert!(update.update_tools(&listing.files, false));

        assert!(tool_path.join("skills/writing-qt/SKILL.md").exists());
        assert!(!tool_path.join("skills/review-qt").exists());
        assert!(tool_path.join("skills/mine/SKILL.md").exists());
        assert!(tool_path.join("skills/review-qt.txt").exists());
        assert_eq!(
            recorded_skills(&tool_path),
            vec![("writing-qt".to_string(), ToolType::Claude)]
        );
    }

    #[test]
    fn update_without_manifest_leaves_a_folder_that_holds_no_skill() {
        let temp = tempfile::tempdir().unwrap();
        let update = update_from_repo_with_replacing_skill(&temp);
        let tool_path = update.project_path.join(".claude");
        // Named like a replaced skill, but neither folder holds a skill file.
        write(&tool_path.join("skills/review-qt/notes.txt"), "user file");
        write(
            &tool_path.join("skills/review-qt/sub/SKILL.md"),
            "user file",
        );

        let listing = update.list_files_in_tool(false);
        let context = &listing.files[&ToolType::Claude];
        assert!(context.replaced.is_empty());
        assert!(context.update_skills.is_empty());
        assert!(update.update_tools(&listing.files, false));

        assert!(tool_path.join("skills/review-qt/notes.txt").exists());
        assert!(tool_path.join("skills/review-qt/sub/SKILL.md").exists());
        assert!(!tool_path.join("skills/writing-qt").exists());
    }

    #[test]
    fn update_keeps_a_skill_that_is_still_provided_but_cannot_be_loaded() {
        let temp = tempfile::tempdir().unwrap();
        let update = update_from_repo_with_replacing_skill(&temp);
        let tool_path = update.project_path.join(".claude");
        write(
            &temp.path().join("source/skills/review-qt/SKILL.md"),
            "no front matter",
        );
        write(&tool_path.join("skills/review-qt/SKILL.md"), "v1");
        Manifest::record(&tool_path, vec![skill_entry("review-qt", ToolType::Claude)]).unwrap();

        let listing = update.list_files_in_tool(false);
        let context = &listing.files[&ToolType::Claude];
        assert!(context.replaced.is_empty());
        assert!(context.update_skills.is_empty());
        assert_eq!(context.missing.len(), 1);
        assert!(update.update_tools(&listing.files, false));

        assert_eq!(
            std::fs::read_to_string(tool_path.join("skills/review-qt/SKILL.md")).unwrap(),
            "v1"
        );
        assert!(!tool_path.join("skills/writing-qt").exists());
    }

    #[test]
    fn update_fails_and_keeps_the_replaced_skill_when_its_replacement_is_not_installed() {
        let temp = tempfile::tempdir().unwrap();
        let update = update_from_repo_with_replacing_skill(&temp);
        let tool_path = update.project_path.join(".claude");
        write(&tool_path.join("skills/review-qt/SKILL.md"), "v1");
        // A file where the folder of the replacement belongs: its copy fails.
        write(&tool_path.join("skills/writing-qt"), "in the way");
        Manifest::record(&tool_path, vec![skill_entry("review-qt", ToolType::Claude)]).unwrap();

        let listing = update.list_files_in_tool(false);
        assert_eq!(listing.files[&ToolType::Claude].replaced.len(), 1);

        assert!(!update.update_tools(&listing.files, false));

        assert!(tool_path.join("skills/review-qt/SKILL.md").exists());
        assert_eq!(
            recorded_skills(&tool_path),
            vec![("review-qt".to_string(), ToolType::Claude)]
        );
    }

    #[test]
    fn update_keeps_the_replaced_skill_when_only_a_same_named_skill_is_installed() {
        let temp = tempfile::tempdir().unwrap();
        let project_path = temp.path().join("project");
        let tool_path = project_path.join(".claude");
        write(&tool_path.join("skills/review-qt/SKILL.md"), "v1");
        Manifest::record(&tool_path, vec![skill_entry("review-qt", ToolType::Claude)]).unwrap();
        // Another repository provides a skill folder with the name of the
        // replacement; the replacement itself cannot be copied.
        let other_path = temp.path().join("other/skills/writing-qt");
        write(&other_path.join("SKILL.md"), "from the other repository");
        let skill = |repo_name: &str, skill_folder_path: PathBuf| Skill {
            name: "writing-qt".to_string(),
            sub_folder_name: "writing-qt".to_string(),
            skill_folder_path,
            repo_name: repo_name.to_string(),
            ..Skill::new()
        };
        let update = Update {
            project_path,
            tool_type: vec![ToolType::Claude],
            repositories: Vec::new(),
        };
        let mut files_to_update = HashMap::new();
        files_to_update.insert(
            ToolType::Claude,
            UpdateContext {
                update_skills: vec![Skills {
                    list_skills: vec![
                        skill("kdab", temp.path().join("kdab/skills/writing-qt")),
                        skill("other", other_path),
                    ],
                }],
                replaced: vec![ReplacedSkill {
                    old_name: "review-qt".to_string(),
                    new_name: "writing-qt".to_string(),
                    repository_name: "kdab".to_string(),
                }],
                ..Default::default()
            },
        );

        assert!(!update.update_tools(&files_to_update, false));

        assert!(tool_path.join("skills/review-qt/SKILL.md").exists());
        assert!(recorded_skills(&tool_path).contains(&("review-qt".to_string(), ToolType::Claude)));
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
}
