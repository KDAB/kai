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
pub enum ImportType {
    Agent,
    Skill,
    Command,
}

impl ImportType {
    pub fn path_str(&self) -> &'static str {
        match self {
            ImportType::Agent => "agents",
            ImportType::Skill => "skills",
            ImportType::Command => "commands",
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            ImportType::Agent => "agent",
            ImportType::Skill => "skill",
            ImportType::Command => "command",
        }
    }

    pub fn description(&self) -> &'static str {
        match self {
            ImportType::Agent => "Agents Import",
            ImportType::Skill => "Skills Import",
            ImportType::Command => "Commands Import",
        }
    }

    pub fn all() -> &'static [ImportType] {
        &[ImportType::Agent, ImportType::Skill, ImportType::Command]
    }
}

#[cfg(test)]
mod tests {
    use crate::importtype::ImportType;

    #[test]
    fn test_import_type_as_str() {
        assert_eq!(ImportType::Agent.as_str(), "agent");
        assert_eq!(ImportType::Skill.as_str(), "skill");
        assert_eq!(ImportType::Command.as_str(), "command");
    }

    #[test]
    fn test_import_type_path_str() {
        assert_eq!(ImportType::Agent.path_str(), "agents");
        assert_eq!(ImportType::Skill.path_str(), "skills");
        assert_eq!(ImportType::Command.path_str(), "commands");
    }

    #[test]
    fn test_import_type_as_decription() {
        assert_eq!(ImportType::Agent.description(), "Agents Import");
        assert_eq!(ImportType::Skill.description(), "Skills Import");
        assert_eq!(ImportType::Command.description(), "Commands Import");
    }
}
