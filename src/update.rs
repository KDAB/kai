/****************************************************************************
 **
 ** This file is part of the KAI project.
 **
 ** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
 **
 ** SPDX-License-Identifier: MIT
 **
****************************************************************************/
use crate::{modeltype, utils};
use log::debug;
use std::fs;

#[derive(Debug, Clone)]
pub struct Update {
    pub source_path: std::path::PathBuf,
    pub project_path: std::path::PathBuf,
    pub model_type: Vec<modeltype::ModelType>,
}

impl Default for Update {
    fn default() -> Self {
        Update::new()
    }
}

impl Update {
    pub fn new() -> Self {
        Update {
            project_path: std::path::PathBuf::new(),
            model_type: Vec::new(),
            source_path: std::path::PathBuf::new(),
        }
    }
    pub fn update_models(&self) {
        debug!("Updating models: {:?}", self.model_type);
        debug!("Original path {}", self.source_path.display());
        self.model_type.iter().for_each(|model| {
            debug!("Updating model: {}", model.as_str());

            let mut model_path = self.project_path.clone();
            model_path.push(model.model_path());

            let files = utils::get_files_in_directory(&model_path).unwrap_or_else(|err| {
                println!("Error reading model directory: {}", err);
                Vec::new()
            });
            println!(
                "Model {} has the following files: {}",
                model.as_str(),
                files
                    .iter()
                    .map(|f| f.display().to_string())
                    .collect::<Vec<String>>()
                    .join(", ")
            );
            files.iter().for_each(|file| {
                debug!("File in model {}: {}", model.as_str(), file.display());
                let original_path = self.source_path.join(file);
                debug!(
                    "Copying file from {} to {}",
                    original_path.display(),
                    model_path.join(file).display()
                );
                fs::copy(original_path, model_path.join(file)).unwrap_or_else(|err| {
                    println!("Error copying file {}: {}", file.display(), err);
                    0
                });
            });
            debug!("Model path: {}", model_path.display());
        });
    }
}

#[cfg(test)]
mod tests {
    use crate::update::Update;

    #[test]
    fn test_default_context_value() {
        let context = Update::new();
        assert!(context.project_path.as_os_str().is_empty());
        assert!(context.model_type.is_empty());
        assert!(context.source_path.as_os_str().is_empty());
    }
}
