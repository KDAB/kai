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
    Codex,
}

impl ToolType {
    pub fn from_str(value: &str) -> Option<Self> {
        if value.eq_ignore_ascii_case("claude") {
            Some(ToolType::Claude)
        } else if value.eq_ignore_ascii_case("gemini") {
            Some(ToolType::Gemini)
        } else if value.eq_ignore_ascii_case("copilot") {
            Some(ToolType::Copilot)
        } else if value.eq_ignore_ascii_case("opencode") {
            Some(ToolType::OpenCode)
        } else if value.eq_ignore_ascii_case("codex") {
            Some(ToolType::Codex)
        } else {
            None
        }
    }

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
            ToolType::Codex => ".codex",
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            ToolType::Claude => "claude",
            ToolType::Gemini => "gemini",
            ToolType::Copilot => "copilot",
            ToolType::OpenCode => "opencode",
            ToolType::Codex => "codex",
        }
    }

    pub fn description(&self) -> &'static str {
        match self {
            ToolType::Claude => "Claude CLI",
            ToolType::Gemini => "Gemini CLI",
            ToolType::Copilot => "GitHub Copilot",
            ToolType::OpenCode => "OpenCode (Claude Code-compatible)",
            ToolType::Codex => "OpenAI Codex CLI",
        }
    }

    pub fn all() -> &'static [ToolType] {
        &[
            ToolType::Claude,
            ToolType::Gemini,
            ToolType::Copilot,
            ToolType::OpenCode,
            ToolType::Codex,
        ]
    }
}

#[cfg(test)]
mod tests {
    use crate::kaicore::tooltype;

    #[test]
    fn test_tool_type_path() {
        assert_eq!(tooltype::ToolType::Claude.tool_path(false), ".claude");
        assert_eq!(tooltype::ToolType::Gemini.tool_path(false), ".gemini");
        assert_eq!(tooltype::ToolType::Copilot.tool_path(false), ".github");
        assert_eq!(tooltype::ToolType::Copilot.tool_path(true), ".copilot");
        assert_eq!(tooltype::ToolType::OpenCode.tool_path(false), ".claude");
        assert_eq!(tooltype::ToolType::OpenCode.tool_path(true), ".claude");
        assert_eq!(tooltype::ToolType::Codex.tool_path(false), ".codex");
        assert_eq!(tooltype::ToolType::Codex.tool_path(true), ".codex");
    }

    #[test]
    fn test_tool_type_as_str() {
        assert_eq!(tooltype::ToolType::Claude.as_str(), "claude");
        assert_eq!(tooltype::ToolType::Gemini.as_str(), "gemini");
        assert_eq!(tooltype::ToolType::Copilot.as_str(), "copilot");
        assert_eq!(tooltype::ToolType::OpenCode.as_str(), "opencode");
        assert_eq!(tooltype::ToolType::Codex.as_str(), "codex");
    }

    #[test]
    fn test_tool_type_from_str() {
        assert_eq!(
            tooltype::ToolType::from_str("claude"),
            Some(tooltype::ToolType::Claude)
        );
        assert_eq!(
            tooltype::ToolType::from_str("gemini"),
            Some(tooltype::ToolType::Gemini)
        );
        assert_eq!(
            tooltype::ToolType::from_str("copilot"),
            Some(tooltype::ToolType::Copilot)
        );
        assert_eq!(
            tooltype::ToolType::from_str("opencode"),
            Some(tooltype::ToolType::OpenCode)
        );
        assert_eq!(
            tooltype::ToolType::from_str("codex"),
            Some(tooltype::ToolType::Codex)
        );
        assert_eq!(
            tooltype::ToolType::from_str("CoPiLoT"),
            Some(tooltype::ToolType::Copilot)
        );
        assert_eq!(tooltype::ToolType::from_str("unknown"), None);
    }
}
