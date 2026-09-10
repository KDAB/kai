/****************************************************************************
**
** This file is part of the KAI project.
**
** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
**
** SPDX-License-Identifier: MIT
**
****************************************************************************/
use crate::kaicore::{config, utils};
use ansi_term::Colour::{Blue, Red};
use cliclack::confirm;
use std::process::ExitCode;
pub fn run(
    current_config: &config::KaiConfig,
    config_path: &Option<std::path::PathBuf>,
) -> ExitCode {
    let should_continue = confirm(Blue.paint("Do you want change the repository folder?"))
        .interact()
        .unwrap_or(false);
    if !should_continue {
        println!("{}", Red.paint("Update cancelled by user."));
        return ExitCode::from(1);
    }
    println!("Changing repositories folder...");
    if let Err(error) = utils::define_repository_folder(current_config, config_path) {
        println!("{}", Red.paint(error.to_string()));
        return ExitCode::from(1);
    }
    ExitCode::SUCCESS
}
