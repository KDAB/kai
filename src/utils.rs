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
