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

#[test]
fn test_model_type_as_str() {
    assert_eq!(ModelType::Claude.as_str(), "claude");
    assert_eq!(ModelType::Gemini.as_str(), "gemini");
    assert_eq!(ModelType::Copilot.as_str(), "copilot");
}
