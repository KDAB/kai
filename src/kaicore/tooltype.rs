/****************************************************************************
**
** This file is part of the KAI project.
**
** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
**
** SPDX-License-Identifier: MIT
**
****************************************************************************/
use serde::{Deserialize, Serialize};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::str::FromStr;

#[derive(Debug, Clone, Copy, Hash, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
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
        ToolType::all()
            .iter()
            .copied()
            .find(|t| t.as_str().eq_ignore_ascii_case(value))
            .ok_or(())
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
    /// Folder holding the tool's files. In global mode the tool's own environment variable
    /// (`CLAUDE_CONFIG_DIR`, `CODEX_HOME`, …) wins over `project_path/tool_path`.
    pub fn tool_dir(&self, project_path: &Path, global: bool) -> PathBuf {
        global
            .then(|| self.env_tool_dir(env_var))
            .flatten()
            .unwrap_or_else(|| project_path.join(self.tool_path(global)))
    }

    fn env_tool_dir(&self, var: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
        let path = |name| var(name).filter(|v| !v.is_empty()).map(PathBuf::from);
        match self {
            ToolType::Claude => path("CLAUDE_CONFIG_DIR"),
            ToolType::Codex => path("CODEX_HOME"),
            ToolType::Copilot => path("COPILOT_HOME"),
            // GEMINI_CLI_HOME replaces the home folder, not the `.gemini` folder itself.
            ToolType::Gemini => path("GEMINI_CLI_HOME").map(|home| home.join(".gemini")),
            // OpenCode reads `~/.claude` and ignores CLAUDE_CONFIG_DIR.
            ToolType::OpenCode => None,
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

    pub fn instruction_file_path(&self, project_path: &Path, global: bool) -> Option<PathBuf> {
        let file_name = match self {
            ToolType::Claude | ToolType::OpenCode => "CLAUDE.md",
            ToolType::Codex => "AGENTS.md",
            ToolType::Gemini => "GEMINI.md",
            ToolType::Copilot if global => return None,
            ToolType::Copilot => {
                return Some(project_path.join(".github").join("copilot-instructions.md"));
            }
        };
        Some(if global {
            self.tool_dir(project_path, global).join(file_name)
        } else {
            project_path.join(file_name)
        })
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

/// Tests shouldn't be affected by the developer's environment variables
#[cfg(not(test))]
fn env_var(name: &str) -> Option<OsString> {
    std::env::var_os(name)
}

#[cfg(test)]
fn env_var(_name: &str) -> Option<OsString> {
    None
}

#[cfg(test)]
mod tests {
    use super::ToolType;
    use std::path::Path;

    #[test]
    fn test_tool_type_instruction_file_path() {
        let home = Path::new("/home/user");
        let project = Path::new("/workspace/project");

        assert_eq!(
            ToolType::Claude.instruction_file_path(home, true),
            Some(home.join(".claude/CLAUDE.md"))
        );
        assert_eq!(
            ToolType::Claude.instruction_file_path(project, false),
            Some(project.join("CLAUDE.md"))
        );

        assert_eq!(
            ToolType::Codex.instruction_file_path(home, true),
            Some(home.join(".codex/AGENTS.md"))
        );
        assert_eq!(
            ToolType::Codex.instruction_file_path(project, false),
            Some(project.join("AGENTS.md"))
        );

        assert_eq!(
            ToolType::OpenCode.instruction_file_path(home, true),
            Some(home.join(".claude/CLAUDE.md"))
        );
        assert_eq!(
            ToolType::OpenCode.instruction_file_path(project, false),
            Some(project.join("CLAUDE.md"))
        );

        assert_eq!(
            ToolType::Gemini.instruction_file_path(home, true),
            Some(home.join(".gemini/GEMINI.md"))
        );
        assert_eq!(
            ToolType::Gemini.instruction_file_path(project, false),
            Some(project.join("GEMINI.md"))
        );

        assert_eq!(ToolType::Copilot.instruction_file_path(home, true), None);
        assert_eq!(
            ToolType::Copilot.instruction_file_path(project, false),
            Some(project.join(".github/copilot-instructions.md"))
        );
    }

    #[test]
    fn test_tool_type_env_tool_dir() {
        use std::ffi::OsString;
        let var = |name: &str| match name {
            "CLAUDE_CONFIG_DIR" => Some(OsString::from("/cfg/claude")),
            "CODEX_HOME" => Some(OsString::from("/cfg/codex")),
            "COPILOT_HOME" => Some(OsString::from("")),
            "GEMINI_CLI_HOME" => Some(OsString::from("/cfg/gemini")),
            _ => None,
        };
        let dir = |tool: ToolType| tool.env_tool_dir(var);
        assert_eq!(dir(ToolType::Claude), Some("/cfg/claude".into()));
        assert_eq!(dir(ToolType::Codex), Some("/cfg/codex".into()));
        assert_eq!(dir(ToolType::Copilot), None);
        assert_eq!(dir(ToolType::Gemini), Some("/cfg/gemini/.gemini".into()));
        assert_eq!(dir(ToolType::OpenCode), None);
    }

    #[test]
    fn test_tool_type_path() {
        assert_eq!(ToolType::Claude.tool_path(false), ".claude");
        assert_eq!(ToolType::Gemini.tool_path(false), ".gemini");
        assert_eq!(ToolType::Copilot.tool_path(false), ".github");
        assert_eq!(ToolType::Copilot.tool_path(true), ".copilot");
        assert_eq!(ToolType::OpenCode.tool_path(false), ".claude");
        assert_eq!(ToolType::OpenCode.tool_path(true), ".claude");
        assert_eq!(ToolType::Codex.tool_path(false), ".codex");
        assert_eq!(ToolType::Codex.tool_path(true), ".codex");
    }

    #[test]
    fn test_tool_type_as_str() {
        assert_eq!(ToolType::Claude.as_str(), "claude");
        assert_eq!(ToolType::Gemini.as_str(), "gemini");
        assert_eq!(ToolType::Copilot.as_str(), "copilot");
        assert_eq!(ToolType::OpenCode.as_str(), "opencode");
        assert_eq!(ToolType::Codex.as_str(), "codex");
    }

    #[test]
    fn test_tool_type_value_enum() {
        use clap::ValueEnum;

        for tool_type in ToolType::all() {
            let possible_value = tool_type
                .to_possible_value()
                .expect("every deployment must be selectable on the command line");
            assert_eq!(possible_value.get_name(), tool_type.as_str());
        }
        assert_eq!(
            ToolType::from_str("opencode", true).unwrap(),
            ToolType::OpenCode
        );
        assert_eq!(
            ToolType::from_str("CoPiLoT", true).unwrap(),
            ToolType::Copilot
        );
        assert!(ToolType::from_str("unknown", true).is_err());
    }

    #[test]
    fn test_tool_type_from_str() {
        assert_eq!("claude".parse::<ToolType>().unwrap(), ToolType::Claude);
        assert_eq!("gemini".parse::<ToolType>().unwrap(), ToolType::Gemini);
        assert_eq!("copilot".parse::<ToolType>().unwrap(), ToolType::Copilot);
        assert_eq!("opencode".parse::<ToolType>().unwrap(), ToolType::OpenCode);
        assert_eq!("codex".parse::<ToolType>().unwrap(), ToolType::Codex);
        assert_eq!("CoPiLoT".parse::<ToolType>().unwrap(), ToolType::Copilot);
        assert!("unknown".parse::<ToolType>().is_err());
    }
}
