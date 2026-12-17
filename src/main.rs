// SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
//
// SPDX-License-Identifier: MIT

use clap::Parser;
use clap::{CommandFactory, error::ErrorKind};
use kai::kaicore::commandlineoptions::{Cli, Commands, SourceSubCommands};
use kai::kaicore::config::KaiConfig;
use kai::kaicore::installtool::{self, InstallOptions};
use kai::kaicore::utils::{self, InstallType};
use kai::kaicore::{
    addrepository, catalog, changerepositoriesfolder, converttool, enablerepository, prompt,
    removerepositories, removetool, settings, tools, updaterepositories, updatetool,
};
use log::debug;
use nu_ansi_term::Color::{Blue, Green, Purple, Red};
use std::env;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
const MAX_PROJECT_HISTORY: usize = 10;

/// Commands that manage kai itself (sources, tools, settings, catalog) work without
/// any source repository, so only the other commands ask for one on first run.
fn should_run_bootstrap(command: Option<&Commands>, current_config: &KaiConfig) -> bool {
    command.is_some_and(|command| {
        !matches!(
            command,
            Commands::Source { .. }
                | Commands::Tools {}
                | Commands::Settings {}
                | Commands::Catalog { .. }
        )
    }) && current_config.repositories().is_empty()
}

/// Without a subcommand and without any source repository there is nothing to list,
/// so the first run shows the help instead of asking for a repository.
fn should_show_help(command: Option<&Commands>, current_config: &KaiConfig) -> bool {
    command.is_none() && current_config.repositories().is_empty()
}

/// The deployment location when the command line already determines it: `--global`
/// means the HOME folder, a project path means that project. `None` means ask.
fn known_deployment_location(args: &Cli) -> Option<InstallType> {
    if args.global {
        Some(InstallType::Global)
    } else if args.path.is_some() {
        Some(InstallType::Local)
    } else {
        None
    }
}

fn main() -> ExitCode {
    // Initialize logging
    env_logger::Builder::from_default_env()
        .format_timestamp(None)
        .init();
    debug!("KAI application started");
    // Parse command line.
    let args = Cli::parse();

    if args.global
        && matches!(
            args.command,
            Some(
                Commands::Source { .. }
                    | Commands::Tools {}
                    | Commands::Settings {}
                    | Commands::ChangeRepositoriesFolder {}
                    | Commands::Catalog { .. }
            )
        )
    {
        Cli::command()
            .error(
                ErrorKind::ArgumentConflict,
                "'--global' cannot be used with this subcommand",
            )
            .exit();
    }

    // The completion script is meant to be evaluated by the shell, so it
    // must be printed alone (no banner, no config bootstrap).
    if let Some(Commands::Completions { shell }) = &args.command {
        kai::completions::completion::run(shell);
        return ExitCode::SUCCESS;
    }
    utils::show_banner();

    // Load default config file.
    let config_path = KaiConfig::config_file_path();
    if config_path.is_none() {
        eprintln!(
            "{}",
            Red.paint("Unable to determine config file path. Aborting.")
        );
        return ExitCode::from(1);
    }
    let mut current_config = KaiConfig::load(&config_path);
    if should_show_help(args.command.as_ref(), &current_config) {
        if let Err(e) = Cli::command().print_help() {
            eprintln!("{}", Red.paint(format!("Failed to print help: {e}")));
            return ExitCode::from(1);
        }
        return ExitCode::SUCCESS;
    }
    if should_run_bootstrap(args.command.as_ref(), &current_config) {
        if !prompt::is_interactive() {
            eprintln!(
                "{}",
                Red.paint("No source repositories configured. Run kai source add first.")
            );
            return ExitCode::from(1);
        }
        println!(
            "{}",
            Red.paint("No source repositories found in config. Create one now.")
        );
        current_config = match check_existing_repository_path(&current_config, &config_path) {
            Ok(updated_config) => updated_config,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {
                prompt::report_error(&e);
                return ExitCode::from(1);
            }
            Err(e) => {
                eprintln!(
                    "{}",
                    Red.paint(format!("Failed to add a source repository. Aborting: {e}"))
                );
                return ExitCode::from(1);
            }
        };
        if let Err(error) = addrepository::run(&current_config, &config_path, "", &None) {
            eprintln!(
                "{} {error}",
                Red.paint("Failed to add a source repository. Aborting.")
            );
            return ExitCode::from(1);
        }
    }
    let current_config = &KaiConfig::load(&config_path);
    let parse_commandline_and_process_global = || {
        let Some(global_path) = dirs::home_dir() else {
            eprintln!(
                "{}",
                Red.paint("Unable to determine the HOME folder. Aborting.")
            );
            return false;
        };
        debug!(
            "{} {}",
            Green.paint("Global path selected:"),
            global_path.display()
        );
        parse_commandline_and_process(&args, current_config, &config_path, &global_path, true)
    };

    match args.command.as_ref() {
        // Listing the repositories (no subcommand) and managing them (source) are the
        // same for local and global, so neither needs a deployment location.
        None | Some(Commands::Source { .. }) => {
            // A project path still only makes sense without a subcommand, where it is
            // checked and remembered as the default for later runs.
            if args.command.is_none()
                && args.path.is_some()
                && check_project_path(&config_path, current_config, &args).is_none()
            {
                return ExitCode::from(1);
            }
            if !parse_commandline_and_process(
                &args,
                current_config,
                &config_path,
                &PathBuf::new(),
                false,
            ) {
                return ExitCode::from(1);
            }
        }
        Some(Commands::Tools {}) => {
            return tools::run();
        }
        Some(Commands::Settings {}) => {
            return settings::run(current_config);
        }
        Some(Commands::ChangeRepositoriesFolder {}) => {
            return changerepositoriesfolder::run(current_config, &config_path);
        }
        Some(Commands::Catalog { custom_catalog }) => {
            return match catalog::run(current_config, &config_path, custom_catalog) {
                Ok(()) => ExitCode::SUCCESS,
                Err(_) => ExitCode::from(1),
            };
        }
        _ => {
            let install_type = match known_deployment_location(&args) {
                Some(install_type) => install_type,
                None if !prompt::is_interactive() => {
                    eprintln!(
                        "{}",
                        Red.paint("Specify a project path or --global for unattended deployment.")
                    );
                    return ExitCode::from(1);
                }
                None => match utils::define_deployment_location() {
                    Ok(install_type) => install_type,
                    Err(error) => {
                        prompt::report_error(&error);
                        return ExitCode::from(1);
                    }
                },
            };
            if install_type == InstallType::Global {
                if !parse_commandline_and_process_global() {
                    return ExitCode::from(1);
                }
            } else {
                let Some(project_path) = check_project_path(&config_path, current_config, &args)
                else {
                    return ExitCode::from(1);
                };
                if !parse_commandline_and_process(
                    &args,
                    current_config,
                    &config_path,
                    &project_path,
                    false,
                ) {
                    return ExitCode::from(1);
                }
            }
        }
    }
    ExitCode::SUCCESS
}

fn check_project_path(
    config_path: &Option<PathBuf>,
    current_config: &KaiConfig,
    args: &Cli,
) -> Option<PathBuf> {
    let project_path =
        match extract_current_project_path(args, current_config.last_project_path.clone()) {
            Ok(path) => path,
            Err(error) => {
                if let Some(prompt_error) = cancelled_prompt(&error) {
                    prompt::report_error(prompt_error);
                    return None;
                }
                eprintln!(
                    "{} {}",
                    Red.paint("Failed to determine the project path:"),
                    Red.paint(error.to_string())
                );
                return None;
            }
        };

    match project_path.exists() {
        true => {
            println!(
                "{} {}",
                Green.paint("✓ project path:"),
                project_path.display()
            );
            let mut history = current_config
                .project_history_paths
                .clone()
                .unwrap_or_default();
            history.retain(|p| p != &project_path);
            history.insert(0, project_path.clone());
            history.truncate(MAX_PROJECT_HISTORY);

            let updated_config = KaiConfig {
                last_project_path: Some(project_path.clone()),
                project_history_paths: Some(history),
                ..current_config.clone()
            };
            if let Err(error) = updated_config.save(config_path.as_deref()) {
                eprintln!(
                    "{} {}",
                    Red.paint("Failed to save config:"),
                    Red.paint(error.to_string())
                );
            }
            Some(project_path)
        }
        false => {
            eprintln!(
                "{} {}",
                Red.paint("Path doesn't exist. Please provide a valid path."),
                project_path.display()
            );
            None
        }
    }
}

fn parse_commandline_and_process(
    args: &Cli,
    current_config: &KaiConfig,
    config_path: &Option<PathBuf>,
    project_path: &Path,
    global: bool,
) -> bool {
    let current_config = &match check_existing_repository_path(current_config, config_path) {
        Ok(updated_config) => updated_config,
        Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {
            prompt::report_error(&error);
            return false;
        }
        Err(error) => {
            eprintln!("{}", Red.paint(error.to_string()));
            return false;
        }
    };

    match &args.command {
        Some(Commands::Remove {}) => {
            return removetool::run(project_path, global) == ExitCode::SUCCESS;
        }
        Some(Commands::Convert { from, to }) => {
            return converttool::run(project_path, global, *from, *to) == ExitCode::SUCCESS;
        }
        Some(Commands::ChangeRepositoriesFolder {}) => { /*nothing */ }
        Some(Commands::Update { agent, autoconfirm }) => {
            return updatetool::run(
                current_config.repositories(),
                project_path,
                global,
                *agent,
                *autoconfirm,
            ) == ExitCode::SUCCESS;
        }
        Some(Commands::List {}) => {
            utils::list_installed_deployments(project_path, global);
            return true;
        }
        Some(Commands::Settings {}) => { /*nothing */ }
        Some(Commands::Completions { .. }) => { /*nothing */ }
        Some(Commands::Tools {}) => { /*nothing */ }
        Some(Commands::Source { sub_command }) => match sub_command {
            SourceSubCommands::Add { url, name } => {
                if addrepository::run(current_config, config_path, url, name).is_err() {
                    return false;
                }
            }
            SourceSubCommands::Remove {} => {
                return removerepositories::run(current_config, config_path) == ExitCode::SUCCESS;
            }
            SourceSubCommands::List {} => {
                utils::list_repositories(current_config.repositories());
                return true;
            }
            SourceSubCommands::Enable {} => {
                return enablerepository::run(current_config, config_path.as_deref()).is_ok();
            }
            SourceSubCommands::Update {} => {
                return updaterepositories::run(current_config) == ExitCode::SUCCESS;
            }
        },
        Some(Commands::Install {
            agents,
            skills,
            commands,
            instructions,
            tools,
            all,
        }) => {
            if check_existing_repository_enabled(current_config, config_path).is_err() {
                return false;
            }
            let updated_config = KaiConfig::load(config_path);
            let options = InstallOptions {
                agents: agents.clone(),
                skills: skills.clone(),
                commands: commands.clone(),
                instructions: instructions.clone(),
                tools: tools.clone(),
                all: *all,
            };
            if let Err(error) = installtool::run(
                updated_config.repositories(),
                project_path,
                global,
                &options,
            ) {
                if let Some(prompt_error) = cancelled_prompt(&error) {
                    prompt::report_error(prompt_error);
                } else {
                    eprintln!("{} {error}", Red.paint("Installation failed:"));
                }
                return false;
            }
        }
        Some(Commands::Catalog { .. }) => { /*nothing */ }
        None => {
            utils::list_repositories(current_config.repositories());
            return true;
        }
    }
    true
}

/// The prompt error inside `error` if it is a cancelled prompt.
fn cancelled_prompt(error: &anyhow::Error) -> Option<&std::io::Error> {
    error
        .downcast_ref::<std::io::Error>()
        .filter(|prompt_error| prompt_error.kind() == std::io::ErrorKind::Interrupted)
}

/// Errors, those of `enablerepository::run` included, are already reported to the user.
fn check_existing_repository_enabled(
    current_config: &KaiConfig,
    config_path: &Option<PathBuf>,
) -> std::io::Result<()> {
    let mut enabled_repositories = current_config
        .repositories()
        .iter()
        .filter(|repo| repo.enabled)
        .collect::<Vec<_>>();
    if enabled_repositories.is_empty() {
        if !prompt::is_interactive() {
            let error = std::io::Error::other(
                "No enabled source repositories. Enable a source before unattended installation.",
            );
            eprintln!("{}", Red.paint(error.to_string()));
            return Err(error);
        }
        println!(
            "{}",
            Red.paint("No enabled source repositories found. Enable one now.")
        );
        enablerepository::run(current_config, config_path.as_deref())?;
        // Reload config after enabling repository.
        let updated_config = KaiConfig::load(config_path);
        enabled_repositories = updated_config
            .repositories()
            .iter()
            .filter(|repo| repo.enabled)
            .collect::<Vec<_>>();
        if enabled_repositories.is_empty() {
            let error =
                std::io::Error::other("No enabled source repositories found after enabling.");
            eprintln!("{}", Red.paint(error.to_string()));
            return Err(error);
        }
    }

    Ok(())
}

fn check_existing_repository_path(
    current_config: &KaiConfig,
    config_path: &Option<PathBuf>,
) -> std::io::Result<KaiConfig> {
    if current_config.repository_folder.is_none()
        || current_config
            .repository_folder
            .as_ref()
            .unwrap()
            .as_os_str()
            .is_empty()
    {
        if !prompt::is_interactive() {
            return Err(std::io::Error::other(
                "No repository folder configured. Configure it before unattended installation.",
            ));
        }
        utils::define_repository_folder(current_config, config_path).map_err(|error| {
            if error.kind() == std::io::ErrorKind::Interrupted {
                return error;
            }
            std::io::Error::other(format!("Failed to define repository folder: {error}"))
        })
    } else {
        println!(
            "{} {}",
            Blue.paint("✓ Repositories folder:"),
            Purple.italic().paint(
                current_config
                    .repository_folder
                    .as_ref()
                    .map_or("".to_string(), |p| p.display().to_string())
            )
        );
        Ok(current_config.clone())
    }
}

fn extract_current_project_path(
    args: &Cli,
    default_project_path: Option<PathBuf>,
) -> anyhow::Result<PathBuf> {
    // Use by default current path.
    let current_dir = env::current_dir().ok();
    let mut default_path: PathBuf =
        default_project_path.unwrap_or_else(|| current_dir.unwrap_or_else(|| PathBuf::from(".")));
    match args.path.is_none() {
        true => {
            if !prompt::is_interactive() {
                anyhow::bail!("Specify a project path for unattended deployment.");
            }
            default_path = match utils::input_path(
                "What is your project path?",
                Some(&default_path.to_string_lossy()),
            ) {
                Ok(path) => path.into(),
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {
                    return Err(error.into());
                }
                Err(error) => anyhow::bail!("Failed to read project path: {error}"),
            };
        }
        false => {
            // Get value from command line.
            default_path = utils::expand_tilde_path(args.path.as_deref().unwrap());
        }
    }
    if let Err(error) = utils::ensure_folder_exists(&default_path) {
        return Err(anyhow::anyhow!(error));
    }
    let default_path = default_path.canonicalize()?;
    if let Err(error) = utils::check_folder_is_writable(&default_path) {
        return Err(anyhow::anyhow!(error));
    }
    Ok(default_path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancelled_prompt_finds_an_interrupted_io_error() {
        // GIVEN
        let error = anyhow::Error::from(std::io::Error::from(std::io::ErrorKind::Interrupted));
        // WHEN
        let prompt_error = cancelled_prompt(&error);
        // THEN
        assert!(prompt_error.is_some());
    }

    #[test]
    fn cancelled_prompt_ignores_other_io_errors() {
        // GIVEN
        let error = anyhow::Error::from(std::io::Error::other("no terminal"));
        // WHEN
        let prompt_error = cancelled_prompt(&error);
        // THEN
        assert!(prompt_error.is_none());
    }

    #[test]
    fn cancelled_prompt_ignores_non_io_errors() {
        // GIVEN
        let error = anyhow::anyhow!("No elements selected");
        // WHEN
        let prompt_error = cancelled_prompt(&error);
        // THEN
        assert!(prompt_error.is_none());
    }

    #[test]
    fn explicit_targets_bypass_location_prompt() {
        let local = Cli::try_parse_from([
            "kai",
            "/tmp/project",
            "install",
            "--instruction",
            "rules",
            "--tool",
            "codex",
        ])
        .unwrap();
        assert_eq!(known_deployment_location(&local), Some(InstallType::Local));
        let global = Cli::try_parse_from(["kai", "--global", "install"]).unwrap();
        assert_eq!(
            known_deployment_location(&global),
            Some(InstallType::Global)
        );
    }

    fn source_add_command() -> Commands {
        Commands::Source {
            sub_command: SourceSubCommands::Add {
                url: "/some/local/path".to_string(),
                name: None,
            },
        }
    }

    #[test]
    fn bootstrap_is_skipped_for_source_add_even_on_empty_config() {
        let command = source_add_command();
        let config = KaiConfig::default();
        assert!(!should_run_bootstrap(Some(&command), &config));
    }

    #[test]
    fn bootstrap_is_skipped_for_management_commands_on_empty_config() {
        let config = KaiConfig::default();
        for args in [
            &["kai", "source", "list"][..],
            &["kai", "tools"],
            &["kai", "settings"],
            &["kai", "catalog"],
        ] {
            let command = Cli::parse_from(args).command.unwrap();
            assert!(!should_run_bootstrap(Some(&command), &config), "{args:?}");
        }
    }

    fn install_command() -> Commands {
        Cli::parse_from(["kai", "install"]).command.unwrap()
    }

    #[test]
    fn bootstrap_runs_for_other_commands_on_empty_config() {
        let config = KaiConfig::default();
        assert!(should_run_bootstrap(Some(&install_command()), &config));
    }

    #[test]
    fn help_replaces_bootstrap_without_subcommand_on_empty_config() {
        let config = KaiConfig::default();
        assert!(!should_run_bootstrap(None, &config));
        assert!(should_show_help(None, &config));
    }

    #[test]
    fn help_is_not_forced_when_a_subcommand_is_given() {
        let config = KaiConfig::default();
        assert!(!should_show_help(Some(&install_command()), &config));
    }

    #[test]
    fn global_flag_means_the_home_folder() {
        let args = Cli::parse_from(["kai", "--global", "install"]);
        assert!(args.global);
        assert_eq!(args.path, None);
        assert!(matches!(args.command, Some(Commands::Install { .. })));
        assert_eq!(known_deployment_location(&args), Some(InstallType::Global));
    }

    #[test]
    fn project_path_means_a_local_deployment() {
        let args = Cli::parse_from(["kai", "/some/project", "install"]);
        assert!(!args.global);
        assert_eq!(args.path.as_deref(), Some("/some/project"));
        assert!(matches!(args.command, Some(Commands::Install { .. })));
        assert_eq!(known_deployment_location(&args), Some(InstallType::Local));
    }

    #[test]
    fn global_flag_and_project_path_are_mutually_exclusive() {
        // known_deployment_location() prefers Global, which is only safe because
        // clap rejects the combination outright.
        assert!(Cli::try_parse_from(["kai", "--global", "/some/project", "install"]).is_err());
    }

    #[test]
    fn location_must_be_asked_without_flag_or_path() {
        let args = Cli::parse_from(["kai", "install"]);
        assert!(!args.global);
        assert_eq!(args.path, None);
        assert!(matches!(args.command, Some(Commands::Install { .. })));
        assert!(known_deployment_location(&args).is_none());
    }
}
