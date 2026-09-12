/****************************************************************************
 **
 ** This file is part of the KAI project.
 **
 ** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
 **
 ** SPDX-License-Identifier: MIT
 **
 ****************************************************************************/

use crate::kaicore::traits::{Displayable, Selectable};
use crate::kaicore::{
    agents, commands, deploy, deploytype, instructions, repo, skills, tooltype::ToolType, utils,
};
use ansi_term::Colour::{Blue, Green, Red};
use cliclack::multiselect;
use std::io::IsTerminal;
use std::path::Path;

#[derive(Debug, Clone, Default)]
pub struct InstallOptions {
    pub agents: Vec<String>,
    pub skills: Vec<String>,
    pub commands: Vec<String>,
    pub instructions: Vec<String>,
    pub tools: Vec<ToolType>,
    pub all: bool,
}

impl InstallOptions {
    pub fn is_empty(&self) -> bool {
        !self.all
            && self.agents.is_empty()
            && self.skills.is_empty()
            && self.commands.is_empty()
            && self.instructions.is_empty()
            && self.tools.is_empty()
    }
}

pub fn run(
    repositories: &[repo::Repo],
    project_path: &Path,
    global: bool,
    options: &InstallOptions,
) -> anyhow::Result<()> {
    if options.is_empty() {
        run_interactive(repositories, project_path, global)
    } else {
        run_non_interactive(repositories, project_path, global, options)
    }
}

fn run_interactive(
    repositories: &[repo::Repo],
    project_path: &Path,
    global: bool,
) -> anyhow::Result<()> {
    anyhow::ensure!(
        std::io::stdin().is_terminal(),
        "Specify elements and --tool for unattended installation."
    );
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
                anyhow::bail!("No elements selected for deployment.");
            }
            let tool_selected = utils::select_multi_tool(None, None)?;
            deploy_elements(&tool_selected, &element_selected, project_path, global)
        }
        Err(error) => Err(error.into()),
    }
}

fn select_requested<T: Displayable>(
    items: Vec<T>,
    requested: &[String],
    all: bool,
    suffixes: &[&str],
) -> anyhow::Result<Vec<T>> {
    let matches = |item: &T, name: &str| {
        item.name().eq_ignore_ascii_case(name)
            || suffixes.iter().any(|suffix| {
                item.name()
                    .strip_suffix(suffix)
                    .is_some_and(|stem| stem.eq_ignore_ascii_case(name))
            })
    };
    let missing: Vec<_> = requested
        .iter()
        .filter(|name| !items.iter().any(|item| matches(item, name)))
        .map(String::as_str)
        .collect();
    anyhow::ensure!(
        missing.is_empty(),
        "Unknown {}: {}",
        T::type_name(),
        missing.join(", ")
    );
    Ok(items
        .into_iter()
        .filter(|item| all || requested.iter().any(|name| matches(item, name)))
        .collect())
}

fn run_non_interactive(
    repositories: &[repo::Repo],
    project_path: &Path,
    global: bool,
    options: &InstallOptions,
) -> anyhow::Result<()> {
    let mut element_selected = deploy::Items::new();

    // Skills
    if options.all || !options.skills.is_empty() {
        let all_skills = skills::Skills::load_from_repositories(repositories);
        let selected_skills =
            select_requested(all_skills.list_skills, &options.skills, options.all, &[])?;
        if !selected_skills.is_empty() {
            println!(
                "{} {}",
                Blue.paint("✓ skills selected:"),
                selected_skills
                    .iter()
                    .map(|s| s.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            element_selected.skills = Some(skills::Skills {
                list_skills: selected_skills,
            });
        }
    }

    // Instructions
    if options.all || !options.instructions.is_empty() {
        let all_instructions = instructions::Instructions::load_from_repositories(repositories);
        let selected_instructions = select_requested(
            all_instructions.list_instructions,
            &options.instructions,
            options.all,
            &[".md"],
        )?;
        if !selected_instructions.is_empty() {
            println!(
                "{} {}",
                Blue.paint("✓ instructions selected:"),
                selected_instructions
                    .iter()
                    .map(|i| i.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            element_selected.instructions = Some(instructions::Instructions {
                list_instructions: selected_instructions,
            });
        }
    }

    // Agents
    if options.all || !options.agents.is_empty() {
        let all_agents = agents::Agents::load_from_repositories(repositories);
        let selected_agents = select_requested(
            all_agents.list_agents,
            &options.agents,
            options.all,
            &[".agent.md", ".md"],
        )?;
        if !selected_agents.is_empty() {
            println!(
                "{} {}",
                Blue.paint("✓ agents selected:"),
                selected_agents
                    .iter()
                    .map(|a| a.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            element_selected.agents = Some(agents::Agents {
                list_agents: selected_agents,
            });
        }
    }

    // Commands
    if options.all || !options.commands.is_empty() {
        let all_commands = commands::Commands::load_from_repositories(repositories);
        let selected_commands = select_requested(
            all_commands.list_commands,
            &options.commands,
            options.all,
            &[".toml"],
        )?;
        if !selected_commands.is_empty() {
            println!(
                "{} {}",
                Blue.paint("✓ commands selected:"),
                selected_commands
                    .iter()
                    .map(|c| c.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            element_selected.commands = Some(commands::Commands {
                list_commands: selected_commands,
            });
        }
    }

    if element_selected.is_empty() {
        println!(
            "{}",
            Red.paint("No matching elements found for deployment. Operation cancelled.")
        );
        anyhow::bail!("No matching elements found for deployment.");
    }

    let target_tools = if !options.tools.is_empty() {
        options.tools.clone()
    } else {
        let selected = if std::io::stdin().is_terminal() {
            utils::select_multi_tool(None, None)
        } else {
            Err(anyhow::anyhow!("No terminal available"))
        };
        match selected {
            Ok(selected) => selected,
            Err(_) => {
                let existing = utils::check_current_tool(project_path, global);
                if existing.is_empty() {
                    println!(
                        "{}",
                        Red.paint(
                            "No tools specified and no existing deployments found. Use --tool <tool> to specify target tool(s)."
                        )
                    );
                    anyhow::bail!("No target tools found. Use --tool <tool>.");
                }
                println!(
                    "{} {}",
                    Blue.paint("No tools specified, deploying to existing tools:"),
                    utils::join_info_tool_type(&existing)
                );
                existing
            }
        }
    };

    deploy_elements(&target_tools, &element_selected, project_path, global)
}

fn deploy_elements(
    tools: &[ToolType],
    element_selected: &deploy::Items,
    project_path: &Path,
    global: bool,
) -> anyhow::Result<()> {
    let mut deployed_any = false;
    for tool in tools {
        let context = deploy::Context {
            tool_type: *tool,
            element_selected: element_selected.clone(),
            project_path: project_path.to_path_buf(),
        };
        deployed_any |= context.try_deploy_elements_from_tool(global)?;
    }
    anyhow::ensure!(
        deployed_any,
        "No files deployed: selected items are unsupported by the target tools."
    );
    println!("{}", Green.paint("Deploying Done."));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_names_prevent_all_writes() {
        let source =
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/kaicore/testdata");
        let repository = repo::Repo {
            path: source.clone(),
            url: url::Url::from_file_path(source).unwrap(),
            name: None,
            enabled: true,
            repo_type: repo::RepoType::LocalLink,
        };
        for all in [false, true] {
            for category in 0..4 {
                let temp = tempfile::tempdir().unwrap();
                let target = temp.path().join("project");
                let mut options = InstallOptions {
                    instructions: vec!["learn-from-mistakes".into()],
                    tools: vec![ToolType::Claude],
                    all,
                    ..Default::default()
                };
                match category {
                    0 => options.skills = vec!["review-cpp".into(), "missing-skill".into()],
                    1 => options.instructions.push("missing-instruction".into()),
                    2 => options.agents = vec!["missing-agent".into()],
                    _ => options.commands = vec!["gerrit-push".into(), "missing-command".into()],
                }
                let error =
                    run(std::slice::from_ref(&repository), &target, false, &options).unwrap_err();
                assert!(error.to_string().contains("missing-"));
                assert!(
                    !target.exists(),
                    "Validation must precede all deployment writes"
                );
            }
        }
    }

    #[test]
    fn command_aliases_remain_case_insensitive() {
        let items = vec![commands::Command {
            name: "gerrit-push.toml".into(),
            ..Default::default()
        }];
        assert_eq!(
            select_requested(items, &["GERRIT-PUSH".into()], false, &[".toml"])
                .unwrap()
                .len(),
            1
        );
    }

    #[test]
    fn instruction_write_failure_reaches_installer() {
        let temp = tempfile::tempdir().unwrap();
        std::fs::create_dir(temp.path().join("AGENTS.md")).unwrap();
        let items = deploy::Items {
            instructions: Some(instructions::Instructions {
                list_instructions: vec![instructions::Instruction {
                    name: "rules".into(),
                    content: "Rules".into(),
                    ..Default::default()
                }],
            }),
            ..Default::default()
        };
        let error = deploy_elements(&[ToolType::Codex], &items, temp.path(), false).unwrap_err();
        assert!(error.to_string().contains("AGENTS.md"));
        assert!(temp.path().join("AGENTS.md").is_dir());
    }

    #[test]
    fn test_install_options_is_empty() {
        let opts = InstallOptions::default();
        assert!(opts.is_empty());

        let opts_with_skill = InstallOptions {
            skills: vec!["bummer".to_string()],
            ..Default::default()
        };
        assert!(!opts_with_skill.is_empty());

        let opts_with_all = InstallOptions {
            all: true,
            ..Default::default()
        };
        assert!(!opts_with_all.is_empty());
    }
}
