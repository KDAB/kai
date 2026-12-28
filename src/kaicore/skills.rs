// SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
//
// SPDX-License-Identifier: MIT

use crate::kaicore::traits::{Deployable, Displayable, Loadable, Selectable, SelectableItem};
use crate::kaicore::{
    deploytype::DeployType, manifest::ManifestEntry, repo, tooltype::ToolType, utils,
};
use nu_ansi_term::Color::Red;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Skills {
    pub list_skills: Vec<Skill>,
}

impl Deployable for Skills {
    fn deploy(
        &self,
        destination_file_path: &Path,
        _: &Path,
        tool_type: ToolType,
    ) -> Vec<ManifestEntry> {
        self.list_skills
            .iter()
            .flat_map(|skill| skill.deploy(destination_file_path, destination_file_path, tool_type))
            .collect()
    }
}

impl Selectable for Skills {
    fn select(repositories: &[repo::Repo]) -> std::io::Result<Option<Self>> {
        Ok(utils::select_items(repositories)?.map(|list_skills| Skills { list_skills }))
    }
}
impl Skills {
    /// Name of the file that makes a folder a skill.
    pub(crate) fn skill_file_name() -> &'static str {
        "SKILL.md"
    }

    pub fn new() -> Self {
        Self::default()
    }

    pub fn load_from_repositories(repositories: &[repo::Repo]) -> Self {
        Skills {
            list_skills: utils::load_enabled_items(repositories),
        }
    }

    pub fn load_skill(
        skill_path: &Path,
        sub_folder_name: &std::ffi::OsStr,
        repo_name: String,
    ) -> std::io::Result<Skill> {
        let mut skill_md_path = skill_path.to_path_buf();
        skill_md_path.push(Skills::skill_file_name());

        let metadata = utils::parse_header_information::<utils::SkillFrontMatter>(&skill_md_path)?;
        Ok(Skill {
            name: metadata.name,
            description: metadata.description,
            category: metadata
                .category
                .unwrap_or_else(|| format!("Repo: {}", repo_name)),
            sub_folder_name: sub_folder_name.to_string_lossy().to_string(),
            skill_folder_path: skill_path.to_path_buf(),
            repo_name,
            replaces: metadata.replaces,
            instructions: metadata.instructions,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Skill {
    pub name: String,
    pub sub_folder_name: String,
    pub description: String,
    pub skill_folder_path: PathBuf,
    pub category: String,
    pub repo_name: String,
    /// Folder names of the skills this one replaces (`replaces` in the front
    /// matter). An update installs this skill in place of an installed one
    /// that no repository provides any more.
    pub replaces: Vec<String>,
    /// Names of the instructions this skill needs (`instructions` in the
    /// front matter). They are not installed with the skill: kai warns when
    /// one is missing.
    pub instructions: Vec<String>,
}

impl Displayable for Skill {
    fn name(&self) -> &str {
        &self.name
    }

    fn type_name() -> &'static str {
        "skills"
    }
}

impl SelectableItem for Skill {
    const GROUPED: bool = true;

    fn format_label(&self, name_width: usize, term_width: usize) -> String {
        utils::format_label(&self.name, name_width, &self.description, term_width)
    }

    fn empty() -> Self {
        Skill::new()
    }

    fn group(&self) -> String {
        self.category.clone()
    }
}

impl Loadable for Skill {
    fn deploy_type() -> DeployType {
        DeployType::Skill
    }

    fn load(
        item_path: &Path,
        name: std::ffi::OsString,
        repo: &repo::Repo,
    ) -> std::io::Result<Self> {
        Skills::load_skill(item_path, &name, repo.name.clone())
    }
}

impl Skill {
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether `entries`, the result of a deployment, hold this skill: a skill
    /// whose copy failed has no entry.
    pub fn is_deployed_in(&self, entries: &[ManifestEntry]) -> bool {
        entries.iter().any(|entry| {
            entry.kind == DeployType::Skill
                && entry.name == self.sub_folder_name
                && entry.repository_name == self.repo_name
        })
    }
}

impl Deployable for Skill {
    /// The manifest entry names the skill folder: the whole folder is deployed.
    fn deploy(
        &self,
        destination_file_path: &Path,
        _: &Path,
        tool_type: ToolType,
    ) -> Vec<ManifestEntry> {
        let dest_folder = destination_file_path.join(&self.sub_folder_name);
        match utils::copy_recursively(&self.skill_folder_path, &dest_folder, "skill") {
            Ok(()) => vec![ManifestEntry::new(
                self.sub_folder_name.clone(),
                self.repo_name.clone(),
                tool_type,
                DeployType::Skill,
            )],
            Err(err) => {
                eprintln!(
                    "{} {} {err}",
                    Red.paint("Impossible to copy skill folder for skill"),
                    self.name
                );
                Vec::new()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Skill, Skills};
    use crate::kaicore::deploytype::DeployType;
    use crate::kaicore::tooltype::ToolType;
    use std::path::PathBuf;
    #[test]
    fn test_default_skill_value() {
        let skill = Skill::new();
        assert!(skill.name.is_empty());
        assert!(skill.description.is_empty());
        assert!(skill.skill_folder_path.as_os_str().is_empty());
        assert!(skill.sub_folder_name.is_empty());
        assert!(
            skill.category.is_empty(),
            "the default category must stay empty so the sentinel is never grouped"
        );
    }

    #[test]
    fn test_empty_skill_is_an_uncategorized_sentinel() {
        use crate::kaicore::traits::SelectableItem;

        let sentinel = Skill::empty();
        assert!(sentinel.category.is_empty());
        assert!(sentinel.group().is_empty());
        assert_eq!(
            sentinel,
            Skill::empty(),
            "the sentinel must keep comparing equal to itself"
        );
    }

    #[test]
    fn test_group_returns_the_category() {
        use crate::kaicore::traits::SelectableItem;

        let skill = Skill {
            category: "Review".to_string(),
            ..Skill::new()
        };
        assert_eq!(skill.group(), "Review");
    }

    #[test]
    fn test_default_skills_file_name() {
        assert_eq!(Skills::skill_file_name(), "SKILL.md");
    }

    #[test]
    fn test_default_skills_value() {
        let skills = Skills::new();
        assert!(skills.list_skills.is_empty());
    }

    /// Deploy a skill folder holding SKILL.md plus a helper script, and return
    /// the path of the deployed helper.
    fn deploy_skill_with_helper(temp: &tempfile::TempDir) -> PathBuf {
        use crate::kaicore::traits::Deployable;

        let skill_path = temp.path().join("source/skills/example");
        std::fs::create_dir_all(&skill_path).unwrap();
        std::fs::write(skill_path.join("SKILL.md"), "---\nname: example\n---\n").unwrap();
        let script = skill_path.join("helper.sh");
        std::fs::write(&script, "#!/bin/bash\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        }

        let destination = temp.path().join("destination");
        let skill = Skill {
            name: "example".to_string(),
            sub_folder_name: "example".to_string(),
            description: "Example".to_string(),
            skill_folder_path: skill_path,
            category: String::new(),
            repo_name: String::new(),
            replaces: Vec::new(),
            instructions: Vec::new(),
        };
        skill.deploy(&destination, &destination, ToolType::Claude);

        assert!(destination.join("example/SKILL.md").exists());
        destination.join("example/helper.sh")
    }

    #[test]
    fn test_deploy_copies_helper_files() {
        let temp = tempfile::tempdir().unwrap();
        assert!(deploy_skill_with_helper(&temp).exists());
    }

    #[cfg(unix)]
    #[test]
    fn test_deploy_keeps_exec_bit() {
        use std::os::unix::fs::PermissionsExt;

        let temp = tempfile::tempdir().unwrap();
        let deployed_script = deploy_skill_with_helper(&temp);
        let mode = std::fs::metadata(&deployed_script)
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o111, 0o111, "helper script must stay executable");
    }

    #[test]
    fn test_load_skill_from_file() {
        let mut skills_path = PathBuf::from("src/kaicore/testdata/");
        skills_path.push(DeployType::Skill.path_str());
        skills_path.push("review-critical");
        println!("Testing loading skill from file: {}", skills_path.display());
        let result = Skills::load_skill(
            skills_path.as_path(),
            std::ffi::OsStr::new("review-critical"),
            String::new(),
        )
        .expect("Failed to load skills");
        assert_eq!(result.name, "review-critical");
        assert_eq!(result.description, "Review diffs for must-fix issues only.");
        assert_eq!(result.skill_folder_path, skills_path);
    }

    #[test]
    fn test_load_skill_reads_the_declared_category() {
        let mut skills_path = std::path::PathBuf::from("src/kaicore/testdata/");
        skills_path.push(DeployType::Skill.path_str());
        skills_path.push("review-cpp");
        let result = Skills::load_skill(
            skills_path.as_path(),
            std::ffi::OsStr::new("review-cpp"),
            String::new(),
        )
        .expect("Failed to load skill");
        assert_eq!(result.name, "review-cpp");
        assert_eq!(result.category, "Review");
    }

    /// Write a SKILL.md holding `frontmatter` and load it.
    fn load_skill_with_frontmatter(
        temp: &tempfile::TempDir,
        frontmatter: &str,
    ) -> std::io::Result<Skill> {
        let skill_path = temp.path().join("example");
        std::fs::create_dir_all(&skill_path).unwrap();
        std::fs::write(
            skill_path.join("SKILL.md"),
            format!("---\n{frontmatter}---\n\n# Body\n"),
        )
        .unwrap();
        Skills::load_skill(&skill_path, std::ffi::OsStr::new("example"), String::new())
    }

    #[test]
    fn test_load_skill_tolerates_undeclared_frontmatter_keys() {
        let temp = tempfile::tempdir().unwrap();
        let skill = load_skill_with_frontmatter(
            &temp,
            "name: example\ndescription: An example\ncategory: Review\nallowed-tools: Bash\nmodel: opus\n",
        )
        .expect("undeclared keys must not break parsing");
        assert_eq!(skill.name, "example");
        assert_eq!(skill.description, "An example");
        assert_eq!(skill.category, "Review");
    }

    #[test]
    fn test_load_skill_reads_the_replaced_skills() {
        for (frontmatter, expected) in [
            (
                "replaces: [review-qt, qt-review]\n",
                vec!["review-qt", "qt-review"],
            ),
            ("replaces:\n  - review-qt\n", vec!["review-qt"]),
            ("replaces: review-qt\n", vec!["review-qt"]),
            ("replaces:\n", vec![]),
            ("", vec![]),
        ] {
            let temp = tempfile::tempdir().unwrap();
            let skill = load_skill_with_frontmatter(
                &temp,
                &format!("name: example\ndescription: An example\n{frontmatter}"),
            )
            .unwrap_or_else(|err| panic!("{frontmatter:?} must load: {err}"));
            assert_eq!(skill.replaces, expected, "for {frontmatter:?}");
        }
    }

    #[test]
    fn test_load_skill_reads_the_needed_instructions() {
        for (frontmatter, expected) in [
            (
                "instructions: [learn-from-mistakes, qt-code]\n",
                vec!["learn-from-mistakes", "qt-code"],
            ),
            (
                "instructions: learn-from-mistakes\n",
                vec!["learn-from-mistakes"],
            ),
            ("instructions:\n", vec![]),
            ("", vec![]),
        ] {
            let temp = tempfile::tempdir().unwrap();
            let skill = load_skill_with_frontmatter(
                &temp,
                &format!("name: example\ndescription: An example\n{frontmatter}"),
            )
            .unwrap_or_else(|err| panic!("{frontmatter:?} must load: {err}"));
            assert_eq!(skill.instructions, expected, "for {frontmatter:?}");
        }
    }

    #[test]
    fn test_load_skill_falls_back_when_category_is_absent() {
        let temp = tempfile::tempdir().unwrap();
        let skill = load_skill_with_frontmatter(&temp, "name: example\ndescription: An example\n")
            .expect("Failed to load skill");
        assert_eq!(skill.category, "Repo: ".to_string());
    }
}
