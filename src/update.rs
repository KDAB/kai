/****************************************************************************
 **
 ** This file is part of the KAI project.
 **
 ** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
 **
 ** SPDX-License-Identifier: MIT
 **
****************************************************************************/
use crate::{tooltype, utils};
use log::debug;
use std::fs;

#[derive(Debug, Clone)]
pub struct Update {
    pub source_path: std::path::PathBuf,
    pub project_path: std::path::PathBuf,
    pub tool_type: Vec<tooltype::ToolType>,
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
            tool_type: Vec::new(),
            source_path: std::path::PathBuf::new(),
        }
    }
    pub fn update_tools(&self) {
        debug!("Updating tools: {:?}", self.tool_type);
        debug!("Original path {}", self.source_path.display());
        self.tool_type.iter().for_each(|tool| {
            debug!("Updating tool: {}", tool.as_str());

            let mut tool_path = self.project_path.clone();
            tool_path.push(tool.tool_path());

            let files = utils::get_files_in_directory(&tool_path).unwrap_or_else(|err| {
                println!("Error reading tool directory: {}", err);
                Vec::new()
            });
            println!(
                "Tool {} has the following files: {}",
                tool.as_str(),
                files
                    .iter()
                    .map(|f| f.display().to_string())
                    .collect::<Vec<String>>()
                    .join(", ")
            );
            files.iter().for_each(|file| {
                debug!("File in tool {}: {}", tool.as_str(), file.display());
                let original_path = self.source_path.join(file);
                debug!(
                    "Copying file from {} to {}",
                    original_path.display(),
                    tool_path.join(file).display()
                );
                fs::copy(original_path, tool_path.join(file)).unwrap_or_else(|err| {
                    println!("Error copying file {}: {}", file.display(), err);
                    0
                });
            });
            debug!("Tool path: {}", tool_path.display());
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
        assert!(context.tool_type.is_empty());
        assert!(context.source_path.as_os_str().is_empty());
    }
}
