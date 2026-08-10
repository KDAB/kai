/****************************************************************************
**
** This file is part of the KAI project.
**
** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
**
** SPDX-License-Identifier: MIT
**
****************************************************************************/

use ansi_term::Colour::{Blue, Green, Purple, Red};
use clap::Parser;
use kai::kaicore;
use kai::kaicore::commandlineoptions::Cli;
use log::debug;
use std::env;

fn main() {
    // Initialize logging
    env_logger::Builder::from_default_env()
        .format_timestamp(None)
        .init();
    debug!("KAI application started");
    kaicore::utils::show_banner();

    // Load default config file.
    let config_path = kaicore::config::KaiConfig::config_file_path();
    if config_path.is_none() {
        println!(
            "{}",
            Red.paint("Unable to determine config file path. Aborting.")
        );
        return;
    }
    let mut current_config = kaicore::config::KaiConfig::load(&config_path);
    if current_config.source_repositories.is_none()
        || current_config
            .source_repositories
            .as_ref()
            .unwrap()
            .is_empty()
    {
        println!(
            "{}",
            Red.paint("No source repositories found in config. Create one now.")
        );
        if check_existing_repository_path(&current_config, &config_path).is_err() {
            return;
        } else {
            // Reload config after defining repository folder.
            current_config = kaicore::config::KaiConfig::load(&config_path);
        }
        if kaicore::addrepository::run(
            &current_config,
            &config_path,
            "",
            kaicore::repo::RepoType::External,
        )
        .is_err()
        {
            println!(
                "{}",
                Red.paint("Failed to add a source repository. Aborting.")
            );
            return;
        }
        current_config = kaicore::config::KaiConfig::load(&config_path);
    }
    let repositories = current_config.source_repositories.as_ref().unwrap();

    // Parse command line.
    let args = Cli::parse();

    let current_config = &kaicore::config::KaiConfig::load(&config_path);
    let parse_commandline_and_process_global = || {
        let global_path = dirs::home_dir().unwrap_or_else(|| std::path::PathBuf::from("/"));
        debug!(
            "{} {}",
            Green.paint("Global path selected:"),
            global_path.display()
        );
        parse_commandline_and_process(
            repositories,
            &args,
            current_config,
            &config_path,
            &global_path,
            true,
        )
    };

    if args.global {
        parse_commandline_and_process_global();
        return;
    }
    match args.command.as_ref() {
        Some(kaicore::commandlineoptions::Commands::Source { .. }) => {
            parse_commandline_and_process(
                repositories,
                &args,
                current_config,
                &config_path,
                &std::path::PathBuf::new(),
                false,
            )
        }
        Some(kaicore::commandlineoptions::Commands::Tools { .. }) => {
            kaicore::tools::run();
        }
        Some(kaicore::commandlineoptions::Commands::Settings { .. }) => {
            kaicore::settings::run(current_config);
        }
        Some(kaicore::commandlineoptions::Commands::ChangeRepositoriesFolder { .. }) => {
            kaicore::changerepositoriesfolder::run(current_config, &config_path);
        }
        _ => {
            if let Ok(install_type) = kaicore::utils::define_deployment_location() {
                if install_type == kaicore::utils::InstallType::Global {
                    parse_commandline_and_process_global();
                } else if let Some(project_path) =
                    check_project_path(&config_path, current_config, &args)
                {
                    parse_commandline_and_process(
                        repositories,
                        &args,
                        current_config,
                        &config_path,
                        &project_path,
                        false,
                    )
                }
            }
        }
    }
}

fn check_project_path(
    config_path: &Option<std::path::PathBuf>,
    current_config: &kaicore::config::KaiConfig,
    args: &Cli,
) -> Option<std::path::PathBuf> {
    let project_path =
        match extract_current_project_path(args, current_config.last_project_path.clone()) {
            Ok(path) => path,
            Err(_) => return None,
        };

    match project_path.exists() {
        true => {
            println!(
                "{} {}",
                Green.paint("✓ project path:"),
                project_path.display()
            );

            let updated_config = kaicore::config::KaiConfig {
                last_project_path: Some(project_path.clone()),
                ..current_config.clone()
            };
            if let Err(error) = updated_config.save(config_path) {
                println!(
                    "{} {}",
                    Red.paint("Failed to save config:"),
                    Red.paint(error.to_string())
                );
            }
            Some(project_path)
        }
        false => {
            println!(
                "{} {}",
                Red.paint("Path doesn't exist. Please provide a valid path."),
                project_path.display()
            );
            None
        }
    }
}

fn parse_commandline_and_process(
    repositories: &[kaicore::repo::Repo],
    args: &Cli,
    current_config: &kaicore::config::KaiConfig,
    config_path: &Option<std::path::PathBuf>,
    project_path: &std::path::Path,
    global: bool,
) {
    if check_existing_repository_path(current_config, config_path).is_err() {
        return;
    }

    match &args.command {
        Some(kaicore::commandlineoptions::Commands::Remove {}) => {
            kaicore::removetool::run(project_path, global);
        }
        Some(kaicore::commandlineoptions::Commands::Convert {}) => {
            kaicore::converttool::run(project_path, global);
        }
        Some(kaicore::commandlineoptions::Commands::ChangeRepositoriesFolder {}) => { /*nothing */ }
        Some(kaicore::commandlineoptions::Commands::Update { agent, autoconfirm }) => {
            kaicore::updatetool::run(
                repositories,
                project_path,
                global,
                agent.clone(),
                *autoconfirm,
            );
        }
        Some(kaicore::commandlineoptions::Commands::List {}) => {
            kaicore::utils::list_installed_deployments(project_path, global);
        }
        Some(kaicore::commandlineoptions::Commands::Settings {}) => { /*nothing */ }
        Some(kaicore::commandlineoptions::Commands::Tools {}) => { /*nothing */ }
        Some(kaicore::commandlineoptions::Commands::Source { sub_command }) => match sub_command {
            kaicore::commandlineoptions::SourceSubCommands::Add { url, local } => {
                let _ = kaicore::addrepository::run(
                    current_config,
                    config_path,
                    url,
                    if *local {
                        kaicore::repo::RepoType::Local
                    } else {
                        kaicore::repo::RepoType::External
                    },
                );
            }
            kaicore::commandlineoptions::SourceSubCommands::Remove {} => {
                kaicore::removerepositories::run(current_config, config_path);
            }
            kaicore::commandlineoptions::SourceSubCommands::List {} => {
                kaicore::utils::list_repositories(&current_config.source_repositories);
            }
            kaicore::commandlineoptions::SourceSubCommands::Enable {} => {
                kaicore::enablerepository::run(current_config, config_path);
            }
            kaicore::commandlineoptions::SourceSubCommands::Update {} => {
                kaicore::updaterepositories::run(current_config);
            }
        },
        None => {
            if check_existing_repository_enabled(current_config, config_path).is_err() {
                return;
            }
            kaicore::installtool::run(repositories, project_path, global);
        }
    }
}

fn check_existing_repository_enabled(
    current_config: &kaicore::config::KaiConfig,
    config_path: &Option<std::path::PathBuf>,
) -> std::io::Result<()> {
    let repositories = current_config.source_repositories.as_ref().unwrap();
    let mut enabled_repositories = repositories
        .iter()
        .filter(|repo| repo.enabled)
        .collect::<Vec<_>>();
    if enabled_repositories.is_empty() {
        println!(
            "{}",
            Red.paint("No enabled source repositories found. Enable one now.")
        );
        kaicore::enablerepository::run(current_config, config_path);
        // Reload config after enabling repository.
        let updated_config = kaicore::config::KaiConfig::load(config_path);
        enabled_repositories = updated_config
            .source_repositories
            .as_ref()
            .unwrap()
            .iter()
            .filter(|repo| repo.enabled)
            .collect::<Vec<_>>();
        if enabled_repositories.is_empty() {
            return Err(std::io::Error::other(
                "No enabled source repositories found after enabling.",
            ));
        }
    }

    Ok(())
}

fn check_existing_repository_path(
    current_config: &kaicore::config::KaiConfig,
    config_path: &Option<std::path::PathBuf>,
) -> std::io::Result<()> {
    if current_config.repository_folder.is_none()
        || current_config
            .repository_folder
            .as_ref()
            .unwrap()
            .as_os_str()
            .is_empty()
    {
        if kaicore::utils::define_repository_folder(current_config, config_path).is_err() {
            return Err(std::io::Error::other("Failed to define repository folder"));
        }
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
    }
    Ok(())
}

fn extract_current_project_path(
    args: &Cli,
    default_project_path: Option<std::path::PathBuf>,
) -> anyhow::Result<std::path::PathBuf> {
    // Use by default current path.
    let current_dir = env::current_dir().ok();
    let mut default_path: std::path::PathBuf = default_project_path
        .unwrap_or_else(|| current_dir.unwrap_or_else(|| std::path::PathBuf::from(".")));
    match args.path.is_none() {
        true => {
            let project_path = kaicore::utils::input_path(
                "What is your project path?",
                Some(&default_path.to_string_lossy()),
            );
            if project_path.is_err() {
                return Err(anyhow::anyhow!(
                    "Failed to read project path: {}",
                    project_path.err().unwrap()
                ));
            }
            default_path = project_path.unwrap().into();
        }
        false => {
            // Get value from command line.
            default_path = std::path::PathBuf::from(args.path.clone().unwrap());
        }
    }
    if let Err(error) = kaicore::utils::check_folder_is_writable(&default_path) {
        return Err(anyhow::anyhow!(error));
    }
    Ok(default_path)
}
