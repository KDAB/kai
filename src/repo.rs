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
use git2::Repository;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use url::Url;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Repo {
    pub path: PathBuf,
    pub url: Url,
    pub name: Option<String>,
    pub enabled: bool,
}

impl Repo {
    #[allow(dead_code)]
    pub fn clone_repository(&self) -> std::io::Result<()> {
        println!(
            "{} {} to {}",
            Green.paint("Cloning repository from"),
            self.url,
            self.path.display()
        );
        match Repository::clone(self.url.as_str(), &self.path) {
            Ok(_) => Ok(()),
            Err(e) => panic!("failed to clone: {}", e),
        }
    }

    #[allow(dead_code)]
    pub fn update_repository(&self) -> std::io::Result<()> {
        // TODO update it.

        Ok(())
    }
}
