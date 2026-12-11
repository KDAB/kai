/****************************************************************************
 **
 ** This file is part of the KAI project.
 **
 ** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
 **
 ** SPDX-License-Identifier: MIT
 **
 ****************************************************************************/
use nu_ansi_term::Color::{Blue, Green, Purple};

use crate::kaicore::tooltype;
use std::process::ExitCode;

pub fn run() -> ExitCode {
    println!("{}", Green.paint("Available tools:"));
    for deploy_type in tooltype::ToolType::all() {
        println!(
            " - {}: {}",
            Blue.paint(deploy_type.as_str()),
            Purple.italic().paint(deploy_type.description())
        );
    }
    ExitCode::SUCCESS
}
