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
use log::debug;
use std::env;
mod addrepository;
mod agents;
mod changerepositoriesfolder;
mod commandlineoptions;
mod commands;
mod config;
mod convert;
mod converttool;
mod deploy;
mod deploytype;
mod enablerepository;
mod installtool;
mod removerepositories;
mod removetool;
mod repo;
mod settings;
mod skills;
mod tools;
mod tooltype;
mod traits;
mod update;
mod updaterepositories;
mod updatetool;
mod utils;
use crate::commandlineoptions::Cli;
use clap::Parser;

fn main() {
    // Initialize logging
    env_logger::Builder::from_default_env()
        .format_timestamp(None)
        .init();
    debug!("KAI application started");
    utils::show_banner();

    // Load default config file.
    let config_path = config::KaiConfig::config_file_path();
    if config_path.is_none() {
        println!(
            "{}",
            Red.paint("Unable to determine config file path. Aborting.")
        );
        return;
    }
    let mut current_config = config::KaiConfig::load(&config_path);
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
            current_config = config::KaiConfig::load(&config_path);
        }
        if addrepository::run(&current_config, &config_path, "", repo::RepoType::External).is_err()
        {
            println!(
                "{}",
                Red.paint("Failed to add a source repository. Aborting.")
            );
            return;
        }
        current_config = config::KaiConfig::load(&config_path);
    }
    let repositories = current_config.source_repositories.as_ref().unwrap();

    // Parse command line.
    let args = Cli::parse();

    let current_config = &config::KaiConfig::load(&config_path);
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
        Some(commandlineoptions::Commands::Source { .. }) => parse_commandline_and_process(
            repositories,
            &args,
            current_config,
            &config_path,
            &std::path::PathBuf::new(),
            false,
        ),
        Some(commandlineoptions::Commands::Tools { .. }) => {
            tools::run();
        }
        Some(commandlineoptions::Commands::Settings { .. }) => {
            settings::run(current_config);
        }
        Some(commandlineoptions::Commands::ChangeRepositoriesFolder { .. }) => {
            changerepositoriesfolder::run(current_config, &config_path);
        }
        _ => {
            if let Ok(install_type) = utils::define_deployment_location() {
                if install_type == utils::InstallType::Global {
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
    current_config: &config::KaiConfig,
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

            let updated_config = config::KaiConfig {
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
    repositories: &[repo::Repo],
    args: &Cli,
    current_config: &config::KaiConfig,
    config_path: &Option<std::path::PathBuf>,
    project_path: &std::path::PathBuf,
    global: bool,
) {
    if check_existing_repository_path(current_config, config_path).is_err() {
        return;
    }

    match &args.command {
        Some(commandlineoptions::Commands::Remove {}) => {
            removetool::run(project_path, global);
        }
        Some(commandlineoptions::Commands::Convert {}) => {
            converttool::run(project_path, global);
        }
        Some(commandlineoptions::Commands::ChangeRepositoriesFolder {}) => { /*nothing */ }
        Some(commandlineoptions::Commands::Update { agent, autoconfirm }) => {
            updatetool::run(
                repositories,
                project_path,
                global,
                agent.clone(),
                *autoconfirm,
            );
        }
        Some(commandlineoptions::Commands::List {}) => {
            utils::list_installed_deployments(project_path, global);
        }
        Some(commandlineoptions::Commands::Settings {}) => { /*nothing */ }
        Some(commandlineoptions::Commands::Tools {}) => { /*nothing */ }
        Some(commandlineoptions::Commands::Source { sub_command }) => match sub_command {
            commandlineoptions::SourceSubCommands::Add { url, local } => {
                let _ = addrepository::run(
                    current_config,
                    config_path,
                    url,
                    if *local {
                        repo::RepoType::Local
                    } else {
                        repo::RepoType::External
                    },
                );
            }
            commandlineoptions::SourceSubCommands::Remove {} => {
                removerepositories::run(current_config, config_path);
            }
            commandlineoptions::SourceSubCommands::List {} => {
                utils::list_repositories(&current_config.source_repositories);
            }
            commandlineoptions::SourceSubCommands::Enable {} => {
                enablerepository::run(current_config, config_path);
            }
            commandlineoptions::SourceSubCommands::Update {} => {
                updaterepositories::run(current_config);
            }
        },
        None => {
            if check_existing_repository_enabled(current_config, config_path).is_err() {
                return;
            }
            installtool::run(repositories, project_path, global);
        }
    }
}

fn check_existing_repository_enabled(
    current_config: &config::KaiConfig,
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
        enablerepository::run(current_config, config_path);
        // Reload config after enabling repository.
        let updated_config = config::KaiConfig::load(config_path);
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
    current_config: &config::KaiConfig,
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
        if utils::define_repository_folder(current_config, config_path).is_err() {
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
            let project_path = utils::input_path(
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
    if let Err(error) = utils::check_folder_is_writable(&default_path) {
        return Err(anyhow::anyhow!(error));
    }
    Ok(default_path)
}
