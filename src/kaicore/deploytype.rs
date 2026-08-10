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
pub enum DeployType {
    Agent,
    Skill,
    Command,
}

impl DeployType {
    pub fn path_str(&self) -> &'static str {
        match self {
            DeployType::Agent => "agents",
            DeployType::Skill => "skills",
            DeployType::Command => "commands",
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            DeployType::Agent => "agent",
            DeployType::Skill => "skill",
            DeployType::Command => "command",
        }
    }

    pub fn description(&self) -> &'static str {
        match self {
            DeployType::Agent => "Agents",
            DeployType::Skill => "Skills",
            DeployType::Command => "Commands",
        }
    }

    pub fn all() -> &'static [DeployType] {
        &[DeployType::Agent, DeployType::Skill, DeployType::Command]
    }
}

#[cfg(test)]
mod tests {
    use crate::kaicore::deploytype::DeployType;

    #[test]
    fn test_deploy_type_as_str() {
        assert_eq!(DeployType::Agent.as_str(), "agent");
        assert_eq!(DeployType::Skill.as_str(), "skill");
        assert_eq!(DeployType::Command.as_str(), "command");
    }

    #[test]
    fn test_deploy_type_path_str() {
        assert_eq!(DeployType::Agent.path_str(), "agents");
        assert_eq!(DeployType::Skill.path_str(), "skills");
        assert_eq!(DeployType::Command.path_str(), "commands");
    }

    #[test]
    fn test_deploy_type_as_description() {
        assert_eq!(DeployType::Agent.description(), "Agents");
        assert_eq!(DeployType::Skill.description(), "Skills");
        assert_eq!(DeployType::Command.description(), "Commands");
    }
}
