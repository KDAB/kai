/****************************************************************************
**
** This file is part of the KAI project.
**
** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
**
** SPDX-License-Identifier: MIT
**
****************************************************************************/
#[derive(Debug, Clone, Copy, Hash, PartialEq, Eq)]
pub enum ToolType {
    Claude,
    Gemini,
    Copilot,
    OpenCode,
}

impl ToolType {
    pub fn tool_path(&self, global: bool) -> &'static str {
        match self {
            ToolType::Claude => ".claude",
            ToolType::Gemini => ".gemini",
            ToolType::Copilot => {
                if global {
                    ".copilot"
                } else {
                    ".github"
                }
            }
            ToolType::OpenCode => ".claude",
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            ToolType::Claude => "claude",
            ToolType::Gemini => "gemini",
            ToolType::Copilot => "copilot",
            ToolType::OpenCode => "opencode",
        }
    }

    pub fn description(&self) -> &'static str {
        match self {
            ToolType::Claude => "Claude CLI",
            ToolType::Gemini => "Gemini CLI",
            ToolType::Copilot => "GitHub Copilot",
            ToolType::OpenCode => "OpenCode (Claude Code-compatible)",
        }
    }

    pub fn all() -> &'static [ToolType] {
        &[
            ToolType::Claude,
            ToolType::Gemini,
            ToolType::Copilot,
            ToolType::OpenCode,
        ]
    }
}

#[cfg(test)]
mod tests {
    use crate::tooltype;

    #[test]
    fn test_tool_type_path() {
        assert_eq!(tooltype::ToolType::Claude.tool_path(false), ".claude");
        assert_eq!(tooltype::ToolType::Gemini.tool_path(false), ".gemini");
        assert_eq!(tooltype::ToolType::Copilot.tool_path(false), ".github");
        assert_eq!(tooltype::ToolType::Copilot.tool_path(true), ".copilot");
        assert_eq!(tooltype::ToolType::OpenCode.tool_path(false), ".claude");
        assert_eq!(tooltype::ToolType::OpenCode.tool_path(true), ".claude");
    }

    #[test]
    fn test_tool_type_as_str() {
        assert_eq!(tooltype::ToolType::Claude.as_str(), "claude");
        assert_eq!(tooltype::ToolType::Gemini.as_str(), "gemini");
        assert_eq!(tooltype::ToolType::Copilot.as_str(), "copilot");
        assert_eq!(tooltype::ToolType::OpenCode.as_str(), "opencode");
    }
}
