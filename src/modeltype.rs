/****************************************************************************
**
** This file is part of the KAI project.
**
** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
**
** SPDX-License-Identifier: MIT
**
****************************************************************************/
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelType {
    Claude,
    Gemini,
    Copilot,
}

impl ModelType {
    pub fn model_path(&self) -> &'static str {
        match self {
            ModelType::Claude => ".claude",
            ModelType::Gemini => ".gemini",
            ModelType::Copilot => ".github",
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            ModelType::Claude => "claude",
            ModelType::Gemini => "gemini",
            ModelType::Copilot => "copilot",
        }
    }

    pub fn description(&self) -> &'static str {
        match self {
            ModelType::Claude => "Claude Model",
            ModelType::Gemini => "Gemini Model",
            ModelType::Copilot => "Copilot Model",
        }
    }

    pub fn all() -> &'static [ModelType] {
        &[ModelType::Claude, ModelType::Gemini, ModelType::Copilot]
    }
}

#[cfg(test)]
mod tests {
    use crate::modeltype;

    #[test]
    fn test_model_type_model_path() {
        assert_eq!(modeltype::ModelType::Claude.model_path(), ".claude");
        assert_eq!(modeltype::ModelType::Gemini.model_path(), ".gemini");
        assert_eq!(modeltype::ModelType::Copilot.model_path(), ".github");
    }

    #[test]
    fn test_model_type_as_str() {
        assert_eq!(modeltype::ModelType::Claude.as_str(), "claude");
        assert_eq!(modeltype::ModelType::Gemini.as_str(), "gemini");
        assert_eq!(modeltype::ModelType::Copilot.as_str(), "copilot");
    }
}
