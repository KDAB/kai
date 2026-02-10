/****************************************************************************
 **
 ** This file is part of the KAI project.
 **
 ** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
 **
 ** SPDX-License-Identifier: MIT
 **
 ****************************************************************************/
use ansi_term::Colour::Green;
use log::debug;
use std::fs::create_dir_all;

pub fn show_banner() {
    let banner = "
\x1b[36m██\x1b[90m╗  \x1b[36m██\x1b[90m╗\x1b[36m██████\x1b[90m╗  \x1b[36m█████\x1b[90m╗ \x1b[36m██████\x1b[90m╗      \x1b[36m█████\x1b[90m╗ \x1b[36m██\x1b[90m╗\x1b[0m\n\
\x1b[36m██\x1b[90m║ \x1b[36m██\x1b[90m╔╝\x1b[36m██\x1b[90m╔══\x1b[36m██\x1b[90m╗\x1b[36m██\x1b[90m╔══\x1b[36m██\x1b[90m╗\x1b[36m██\x1b[90m╔══\x1b[36m██\x1b[90m╗    \x1b[36m██\x1b[90m╔══\x1b[36m██\x1b[90m╗\x1b[36m██\x1b[90m║\x1b[0m\n\
\x1b[36m█████\x1b[90m╔╝ \x1b[36m██\x1b[90m║  \x1b[36m██\x1b[90m║\x1b[36m███████\x1b[90m║\x1b[36m██████\x1b[90m╔╝    \x1b[36m███████\x1b[90m║\x1b[36m██\x1b[90m║\x1b[0m\n\
\x1b[36m██\x1b[90m╔═\x1b[36m██\x1b[90m╗ \x1b[36m██\x1b[90m║  \x1b[36m██\x1b[90m║\x1b[36m██\x1b[90m╔══\x1b[36m██\x1b[90m║\x1b[36m██\x1b[90m╔══\x1b[36m██\x1b[90m╗    \x1b[36m██\x1b[90m╔══\x1b[36m██\x1b[90m║\x1b[36m██\x1b[90m║\x1b[0m\n\
\x1b[36m██\x1b[90m║  \x1b[36m██\x1b[90m╗\x1b[36m██████\x1b[90m╔╝\x1b[36m██\x1b[90m║  \x1b[36m██\x1b[90m║\x1b[36m██████\x1b[90m╔╝    \x1b[36m██\x1b[90m║  \x1b[36m██\x1b[90m║\x1b[36m██\x1b[90m║\x1b[0m\n\
\x1b[90m╚═╝  ╚═╝╚═════╝ ╚═╝  ╚═╝╚═════╝     ╚═╝  ╚═╝╚═╝\x1b[0m";
    println!("{}", banner);
    println!(
        "{}",
        Green
            .italic()
            .paint("Welcome to KDAB AI resources!\n")
    );
}

pub fn create_folder(destination_path: &std::path::Path) -> std::io::Result<()> {
    match create_dir_all(destination_path) {
        Ok(_f) => {
            debug!("Folder {} created", destination_path.display());
            Ok(())
        }
        Err(err) => {
            println!("Impossible to create folder {:?}", err);
            Err(err)
        }
    }
}
