/****************************************************************************
**
** This file is part of the KAI project.
**
** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
**
** SPDX-License-Identifier: MIT
**
****************************************************************************/
use crate::{config, utils};

pub fn run(current_config: &config::KaiConfig, config_path: &Option<std::path::PathBuf>) {
    println!("Changing repositories folder...");
    utils::define_repository_folder(current_config, config_path);
}
