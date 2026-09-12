/****************************************************************************
**
** This file is part of the KAI project.
**
** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
**
** SPDX-License-Identifier: MIT
**
****************************************************************************/
use std::str::FromStr;

#[derive(Debug, Clone, Copy, Hash, PartialEq, Eq, Default)]
pub enum ToolType {
    #[default]
    Claude,
    Gemini,
    Copilot,
    OpenCode,
    Codex,
}

impl FromStr for ToolType {
    type Err = ();

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.to_ascii_lowercase().as_str() {
            "claude" => Ok(ToolType::Claude),
            "gemini" => Ok(ToolType::Gemini),
            "copilot" => Ok(ToolType::Copilot),
            "opencode" => Ok(ToolType::OpenCode),
            "codex" => Ok(ToolType::Codex),
            _ => Err(()),
        }
    }
}

/// Lets clap parse `--from`/`--to` directly into a `ToolType`, reusing [`ToolType::all`]
/// for the accepted values and [`ToolType::description`] for their help text.
impl clap::ValueEnum for ToolType {
    fn value_variants<'a>() -> &'a [Self] {
        ToolType::all()
    }

    fn to_possible_value(&self) -> Option<clap::builder::PossibleValue> {
        Some(clap::builder::PossibleValue::new(self.as_str()).help(self.description()))
    }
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
            ToolType::Codex => ".codex",
        }
    }

    pub fn instruction_file_path(
        &self,
        project_path: &std::path::Path,
        global: bool,
    ) -> Option<std::path::PathBuf> {
        let file_path = match self {
            ToolType::Claude | ToolType::OpenCode => {
                if global {
                    project_path.join(".claude").join("CLAUDE.md")
                } else {
                    project_path.join("CLAUDE.md")
                }
            }
            ToolType::Codex => {
                if global {
                    project_path.join(".codex").join("AGENTS.md")
                } else {
                    project_path.join("AGENTS.md")
                }
            }
            ToolType::Gemini => {
                if global {
                    project_path.join(".gemini").join("GEMINI.md")
                } else {
                    project_path.join("GEMINI.md")
                }
            }
            ToolType::Copilot => {
                if global {
                    return None;
                } else {
                    project_path.join(".github").join("copilot-instructions.md")
                }
            }
        };
        Some(file_path)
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
    use std::path::Path;

    #[test]
    fn test_tool_type_instruction_file_path() {
        let home = Path::new("/home/user");
        let project = Path::new("/workspace/project");

        assert_eq!(
            tooltype::ToolType::Claude.instruction_file_path(home, true),
            Some(home.join(".claude/CLAUDE.md"))
        );
        assert_eq!(
            tooltype::ToolType::Claude.instruction_file_path(project, false),
            Some(project.join("CLAUDE.md"))
        );

        assert_eq!(
            tooltype::ToolType::Codex.instruction_file_path(home, true),
            Some(home.join(".codex/AGENTS.md"))
        );
        assert_eq!(
            tooltype::ToolType::Codex.instruction_file_path(project, false),
            Some(project.join("AGENTS.md"))
        );

        assert_eq!(
            tooltype::ToolType::OpenCode.instruction_file_path(home, true),
            Some(home.join(".claude/CLAUDE.md"))
        );
        assert_eq!(
            tooltype::ToolType::OpenCode.instruction_file_path(project, false),
            Some(project.join("CLAUDE.md"))
        );

        assert_eq!(
            tooltype::ToolType::Gemini.instruction_file_path(home, true),
            Some(home.join(".gemini/GEMINI.md"))
        );
        assert_eq!(
            tooltype::ToolType::Gemini.instruction_file_path(project, false),
            Some(project.join("GEMINI.md"))
        );

        assert_eq!(
            tooltype::ToolType::Copilot.instruction_file_path(home, true),
            None
        );
        assert_eq!(
            tooltype::ToolType::Copilot.instruction_file_path(project, false),
            Some(project.join(".github/copilot-instructions.md"))
        );
    }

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
    fn test_tool_type_value_enum() {
        use clap::ValueEnum;

        for tool_type in tooltype::ToolType::all() {
            let possible_value = tool_type
                .to_possible_value()
                .expect("every deployment must be selectable on the command line");
            assert_eq!(possible_value.get_name(), tool_type.as_str());
        }
        assert_eq!(
            tooltype::ToolType::from_str("opencode", true).unwrap(),
            tooltype::ToolType::OpenCode
        );
        assert_eq!(
            tooltype::ToolType::from_str("CoPiLoT", true).unwrap(),
            tooltype::ToolType::Copilot
        );
        assert!(tooltype::ToolType::from_str("unknown", true).is_err());
    }

    #[test]
    fn test_tool_type_from_str() {
        assert_eq!(
            "claude".parse::<tooltype::ToolType>().unwrap(),
            tooltype::ToolType::Claude
        );
        assert_eq!(
            "gemini".parse::<tooltype::ToolType>().unwrap(),
            tooltype::ToolType::Gemini
        );
        assert_eq!(
            "copilot".parse::<tooltype::ToolType>().unwrap(),
            tooltype::ToolType::Copilot
        );
        assert_eq!(
            "opencode".parse::<tooltype::ToolType>().unwrap(),
            tooltype::ToolType::OpenCode
        );
        assert_eq!(
            "codex".parse::<tooltype::ToolType>().unwrap(),
            tooltype::ToolType::Codex
        );
        assert_eq!(
            "CoPiLoT".parse::<tooltype::ToolType>().unwrap(),
            tooltype::ToolType::Copilot
        );
        assert!("unknown".parse::<tooltype::ToolType>().is_err());
    }
}
