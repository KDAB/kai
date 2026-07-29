/****************************************************************************
**
** This file is part of the KAI project.
**
** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
**
** SPDX-License-Identifier: MIT
**
****************************************************************************/

use crate::config;
use ansi_term::Colour::{Green, Purple, Red};
pub fn run(current_config: &config::KaiConfig) {
    if let Some(repositories) = &current_config.source_repositories {
        for repo in repositories {
            if repo.enabled {
                match repo.update_repository() {
                    Ok(_) => {
                        println!(
                            "{} {}",
                            Green.paint("Repository updated successfully:"),
                            repo.url
                        );
                    }
                    Err(e) => {
                        println!(
                            "{} {} ({})",
                            Red.paint("Failed to update repository:"),
                            repo.url,
                            e
                        );
                    }
                }
            } else {
                println!(
                    "{} {}",
                    Purple.paint("Repository is disabled. Skipping update:"),
                    repo.url
                );
            }
        }
    } else {
        println!(
            "{}",
            Red.paint("No source repositories found in the configuration.")
        );
    }
}
