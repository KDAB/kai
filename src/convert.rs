/****************************************************************************
**
** This file is part of the KAI project.
**
** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
**
** SPDX-License-Identifier: MIT
**
****************************************************************************/

use std::fs;

use log::debug;

use crate::modeltype;
use crate::utils;
#[derive(Debug, Clone)]
pub struct Context {
    pub project_path: std::path::PathBuf,
    pub from_type: modeltype::ModelType,
    pub to_type: modeltype::ModelType,
}

impl Default for Context {
    fn default() -> Self {
        Context::new()
    }
}

impl Context {
    pub fn new() -> Self {
        Context {
            from_type: modeltype::ModelType::Claude,
            to_type: modeltype::ModelType::Claude,
            project_path: std::path::PathBuf::default(),
        }
    }
    pub fn convert_to_model(&self) {
        let mut dest_file = std::path::PathBuf::from(&self.project_path);
        dest_file.push(self.to_type.model_path());
        if utils::create_folder(&dest_file).is_err() {
            return;
        }
        debug!(
            "Converting from {} to {} in path {}",
            self.from_type.as_str(),
            self.to_type.as_str(),
            dest_file.display()
        );
        let mut project_folder = std::path::PathBuf::from(&self.project_path);
        project_folder.push(self.from_type.model_path());

        Context::copy_recursively(&project_folder, &dest_file).unwrap_or_else(|err| {
            debug!("Error copying files: {}", err);
        });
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
    use crate::{convert::Context, modeltype};

    #[test]
    fn test_default_context_value() {
        let context = Context::new();
        assert!(context.project_path.as_os_str().is_empty());
        assert_eq!(context.from_type, modeltype::ModelType::Claude);
        assert_eq!(context.to_type, modeltype::ModelType::Claude);
    }
}
