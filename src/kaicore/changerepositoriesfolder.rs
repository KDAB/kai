/****************************************************************************
**
** This file is part of the KAI project.
**
** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
**
** SPDX-License-Identifier: MIT
**
****************************************************************************/
use crate::kaicore::{config, prompt::confirm::Confirm, utils};
use nu_ansi_term::Color::Red;
use std::path::PathBuf;
use std::process::ExitCode;
pub fn run(current_config: &config::KaiConfig, config_path: &Option<PathBuf>) -> ExitCode {
    let should_continue = Confirm::new("Do you want to change the repository folder?")
        .interact()
        .unwrap_or(false);
    if !should_continue {
        println!("{}", Red.paint("Change cancelled by user."));
        return ExitCode::from(1);
    }
    println!("Changing repositories folder...");
    if let Err(error) = utils::define_repository_folder(current_config, config_path) {
        eprintln!("{}", Red.paint(error.to_string()));
        return ExitCode::from(1);
    }
    ExitCode::SUCCESS
}
