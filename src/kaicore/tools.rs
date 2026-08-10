/****************************************************************************
 **
 ** This file is part of the KAI project.
 **
 ** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
 **
 ** SPDX-License-Identifier: MIT
 **
 ****************************************************************************/
use ansi_term::Colour::{Blue, Green, Purple};

use crate::kaicore::tooltype;

pub fn run() {
    println!("{}", Green.paint("Available tools:"));
    for deploy_type in tooltype::ToolType::all() {
        println!(
            " - {}: {}",
            Blue.paint(deploy_type.as_str()),
            Purple.italic().paint(deploy_type.description())
        );
    }
}
