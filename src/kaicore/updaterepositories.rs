/****************************************************************************
**
** This file is part of the KAI project.
**
** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
**
** SPDX-License-Identifier: MIT
**
****************************************************************************/

use std::process::ExitCode;

use crate::kaicore::config;
use crate::kaicore::repo as repository;
use nu_ansi_term::Color::{Green, Purple, Red};
pub fn run(current_config: &config::KaiConfig) -> ExitCode {
    let mut success = true;
    if let Some(repositories) = &current_config.source_repositories {
        for repo in repositories {
            if repo.enabled {
                match repo.update_repository() {
                    Ok(_) => {
                        println!(
                            "{} {}",
                            Green.paint("Repository updated successfully:"),
                            repository::display_url(&repo.url)
                        );
                    }
                    Err(e) => {
                        eprintln!(
                            "{} {} ({e})",
                            Red.paint("Failed to update repository:"),
                            repository::display_url(&repo.url)
                        );
                        success = false;
                    }
                }
            } else {
                println!(
                    "{} {}",
                    Purple.paint("Repository is disabled. Skipping update:"),
                    repository::display_url(&repo.url)
                );
            }
        }
    } else {
        eprintln!(
            "{}",
            Red.paint("No source repositories found in the configuration.")
        );
        return ExitCode::from(1);
    }
    if success {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}
