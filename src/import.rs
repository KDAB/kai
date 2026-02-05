/****************************************************************************
**
** This file is part of the KAI project.
**
** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
**
** SPDX-License-Identifier: MIT
**
****************************************************************************/

use crate::{importtype::ImportType, modeltype::ModelType};

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct Context {
    pub source_path: String,
    pub import_type: ImportType,
    pub model_type: ModelType,
    pub element_selected: Vec<String>,
}

impl Default for Context {
    fn default() -> Self {
        Context::new()
    }
}

impl Context {
    pub fn new() -> Self {
        Context {
            source_path: String::default(),
            import_type: ImportType::Agent,
            model_type: ModelType::Claude,
            element_selected: Vec::<String>::default(),
        }
    }
    #[allow(dead_code)] // TODO remove it in the future.
    pub fn import_elemnts_from_model(&self) {}
}

#[cfg(test)]
mod tests {
    use crate::{import::Context, importtype::ImportType, modeltype::ModelType};

    #[test]
    fn test_default_agent_value() {
        let agent = Context::new();
        assert!(agent.source_path.is_empty());
        assert_eq!(agent.import_type, ImportType::Agent);
        assert_eq!(agent.model_type, ModelType::Claude);
        assert!(agent.element_selected.is_empty());
    }
}
