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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DeployType {
    Agent,
    Skill,
    Command,
    Instruction,
}

impl DeployType {
    pub fn path_str(&self) -> &'static str {
        match self {
            DeployType::Agent => "agents",
            DeployType::Skill => "skills",
            DeployType::Command => "commands",
            DeployType::Instruction => "instructions",
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            DeployType::Agent => "agent",
            DeployType::Skill => "skill",
            DeployType::Command => "command",
            DeployType::Instruction => "instruction",
        }
    }

    pub fn description(&self) -> &'static str {
        match self {
            DeployType::Agent => "Agents",
            DeployType::Skill => "Skills",
            DeployType::Command => "Commands",
            DeployType::Instruction => "Instructions",
        }
    }

    pub fn all() -> &'static [DeployType] {
        &[
            DeployType::Agent,
            DeployType::Skill,
            DeployType::Command,
            DeployType::Instruction,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::DeployType;

    #[test]
    fn test_deploy_type_as_str() {
        assert_eq!(DeployType::Agent.as_str(), "agent");
        assert_eq!(DeployType::Skill.as_str(), "skill");
        assert_eq!(DeployType::Command.as_str(), "command");
        assert_eq!(DeployType::Instruction.as_str(), "instruction");
    }

    #[test]
    fn test_deploy_type_path_str() {
        assert_eq!(DeployType::Agent.path_str(), "agents");
        assert_eq!(DeployType::Skill.path_str(), "skills");
        assert_eq!(DeployType::Command.path_str(), "commands");
        assert_eq!(DeployType::Instruction.path_str(), "instructions");
    }

    #[test]
    fn test_deploy_type_as_description() {
        assert_eq!(DeployType::Agent.description(), "Agents");
        assert_eq!(DeployType::Skill.description(), "Skills");
        assert_eq!(DeployType::Command.description(), "Commands");
        assert_eq!(DeployType::Instruction.description(), "Instructions");
    }
}
