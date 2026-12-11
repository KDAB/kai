/****************************************************************************
**
** This file is part of the KAI project.
**
** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
**
** SPDX-License-Identifier: MIT
**
****************************************************************************/

use log::debug;
use nu_ansi_term::Color::{Blue, Green, Red};
use std::fs;
use std::process::ExitCode;

use crate::kaicore::tooltype;
use crate::kaicore::utils;
use std::path::{Path, PathBuf};
#[derive(Debug, Clone, Default)]
pub struct Context {
    pub project_path: PathBuf,
    pub from_type: tooltype::ToolType,
    pub to_type: tooltype::ToolType,
}

impl Context {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn convert_to_tool(&self, global: bool) -> ExitCode {
        let dest_file = self.to_type.tool_dir(&self.project_path, global);
        if utils::create_folder(&dest_file).is_err() {
            return ExitCode::from(1);
        }
        debug!(
            "Converting from {} to {} in path {}",
            self.from_type.as_str(),
            self.to_type.as_str(),
            dest_file.display()
        );
        let project_folder = self.from_type.tool_dir(&self.project_path, global);

        if project_folder == dest_file {
            println!(
                "{}",
                Red.paint(format!(
                    "{} and {} used same folder. We don't need to migrate.",
                    self.from_type.as_str(),
                    self.to_type.as_str()
                ))
            );
            return ExitCode::from(1);
        }

        match Context::copy_recursively(&project_folder, &dest_file) {
            Ok(_) => {
                println!("{}", Green.paint("Conversion completed successfully."));
                println!(
                    "{} : {}",
                    Blue.paint("You can remove old files if needed."),
                    project_folder.display()
                );
            }
            Err(err) => {
                eprintln!("{} {err}", Red.paint("Error during conversion:"));
                return ExitCode::from(1);
            }
        }
        ExitCode::SUCCESS
    }
    // Copy from https://nick.groenen.me/notes/recursively-copy-files-in-rust/
    fn copy_recursively(
        source: impl AsRef<Path>,
        destination: impl AsRef<Path>,
    ) -> std::io::Result<()> {
        fs::create_dir_all(&destination)?;
        for entry in fs::read_dir(source)? {
            let entry = entry?;
            let filetype = entry.file_type()?;
            if filetype.is_dir() {
                Context::copy_recursively(
                    entry.path(),
                    destination.as_ref().join(entry.file_name()),
                )?;
            } else {
                fs::copy(entry.path(), destination.as_ref().join(entry.file_name()))?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::Context;
    use crate::kaicore::tooltype;

    #[test]
    fn test_default_context_value() {
        let context = Context::new();
        assert!(context.project_path.as_os_str().is_empty());
        assert_eq!(context.from_type, tooltype::ToolType::Claude);
        assert_eq!(context.to_type, tooltype::ToolType::Claude);
    }
}
