/****************************************************************************
**
** This file is part of the KAI project.
**
** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
**
** SPDX-License-Identifier: MIT
**
****************************************************************************/

use ansi_term::Colour::{Blue, Green, Red};
use log::debug;
use std::fs;
use std::process::ExitCode;

use crate::kaicore::tooltype;
use crate::kaicore::utils;
#[derive(Debug, Clone)]
pub struct Context {
    pub project_path: std::path::PathBuf,
    pub from_type: tooltype::ToolType,
    pub to_type: tooltype::ToolType,
}

impl Default for Context {
    fn default() -> Self {
        Context::new()
    }
}

impl Context {
    pub fn new() -> Self {
        Context {
            from_type: tooltype::ToolType::Claude,
            to_type: tooltype::ToolType::Claude,
            project_path: std::path::PathBuf::default(),
        }
    }
    pub fn convert_to_tool(&self, global: bool) -> ExitCode {
        let mut dest_file = std::path::PathBuf::from(&self.project_path);
        dest_file.push(self.to_type.tool_path(global));
        if utils::create_folder(&dest_file).is_err() {
            return ExitCode::from(1);
        }
        debug!(
            "Converting from {} to {} in path {}",
            self.from_type.as_str(),
            self.to_type.as_str(),
            dest_file.display()
        );
        let mut project_folder = std::path::PathBuf::from(&self.project_path);
        project_folder.push(self.from_type.tool_path(global));

        if self.from_type.tool_path(global) == self.to_type.tool_path(global) {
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
                let mut original_tools_path = std::path::PathBuf::from(&self.project_path);
                original_tools_path.push(self.from_type.tool_path(global));
                println!(
                    "{} : {}",
                    Blue.paint("You can remove old files if needed."),
                    original_tools_path.display()
                );
            }
            Err(err) => {
                println!("{} {err}", Red.paint("Error during conversion:"));
                return ExitCode::from(1);
            }
        }
        ExitCode::SUCCESS
    }
    // Copy from https://nick.groenen.me/notes/recursively-copy-files-in-rust/
    pub fn copy_recursively(
        source: impl AsRef<std::path::Path>,
        destination: impl AsRef<std::path::Path>,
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
    use crate::kaicore::{convert::Context, tooltype};

    #[test]
    fn test_default_context_value() {
        let context = Context::new();
        assert!(context.project_path.as_os_str().is_empty());
        assert_eq!(context.from_type, tooltype::ToolType::Claude);
        assert_eq!(context.to_type, tooltype::ToolType::Claude);
    }
}
