/****************************************************************************
 **
 ** This file is part of the KAI project.
 **
 ** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
 **
 ** SPDX-License-Identifier: MIT
 **
 ****************************************************************************/
use anyhow::Result;
use std::str::FromStr;
#[derive(Debug, Clone, Copy, Hash, PartialEq, Eq, Default)]
pub enum CompletionType {
    #[default]
    Bash,
    Powershell,
    Zsh,
}

impl FromStr for CompletionType {
    type Err = ();

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.to_ascii_lowercase().as_str() {
            "bash" => Ok(CompletionType::Bash),
            "powershell" | "pwsh" => Ok(CompletionType::Powershell),
            "zsh" => Ok(CompletionType::Zsh),
            _ => Err(()),
        }
    }
}

impl clap::ValueEnum for CompletionType {
    fn value_variants<'a>() -> &'a [Self] {
        CompletionType::all()
    }

    fn to_possible_value(&self) -> Option<clap::builder::PossibleValue> {
        Some(clap::builder::PossibleValue::new(self.as_str()))
    }
}

impl CompletionType {
    pub fn as_str(&self) -> &'static str {
        match self {
            CompletionType::Bash => "bash",
            CompletionType::Powershell => "powershell",
            CompletionType::Zsh => "zsh",
        }
    }
    pub fn all() -> &'static [CompletionType] {
        &[
            CompletionType::Bash,
            CompletionType::Powershell,
            CompletionType::Zsh,
        ]
    }
}

pub fn run(shell: &CompletionType) {
    let script = match shell {
        CompletionType::Bash => include_str!("kai.bash"),
        CompletionType::Zsh => include_str!("kai.zsh"),
        CompletionType::Powershell => include_str!("kai.ps1"),
    };
    print!("{script}");
}

#[cfg(test)]
mod tests {
    use crate::completions::completion::CompletionType;
    use std::str::FromStr;

    #[test]
    fn test_completion_type_from_str() {
        assert_eq!(CompletionType::from_str("bash"), Ok(CompletionType::Bash));
        assert_eq!(
            CompletionType::from_str("powershell"),
            Ok(CompletionType::Powershell)
        );
        assert_eq!(
            CompletionType::from_str("pwsh"),
            Ok(CompletionType::Powershell)
        );
        assert_eq!(CompletionType::from_str("ZSH"), Ok(CompletionType::Zsh));
        assert_eq!(CompletionType::from_str("fish"), Err(()));
    }

    /// The completion scripts copy clap's command and flag tables by hand, so
    /// check that each name appears somewhere in every script.
    #[test]
    fn completion_scripts_cover_the_cli() {
        use crate::kaicore::commandlineoptions::Cli;
        use clap::CommandFactory;

        fn walk(cmd: &clap::Command, path: &str, out: &mut Vec<(String, String)>) {
            for arg in cmd.get_arguments().filter(|a| !a.is_hide_set()) {
                for flag in arg
                    .get_long()
                    .map(|l| format!("--{l}"))
                    .into_iter()
                    .chain(arg.get_short().map(|s| format!("-{s}")))
                {
                    out.push((path.to_string(), flag));
                }
            }
            for sub in cmd
                .get_subcommands()
                .filter(|s| !s.is_hide_set() && s.get_name() != "help")
            {
                out.push((path.to_string(), sub.get_name().to_string()));
                walk(sub, &format!("{path} {}", sub.get_name()), out);
            }
        }
        let mut expected = Vec::new();
        walk(&Cli::command(), "kai", &mut expected);

        let scripts = [
            ("bash", include_str!("kai.bash")),
            ("zsh", include_str!("kai.zsh")),
            ("powershell", include_str!("kai.ps1")),
        ];
        let mut missing = Vec::new();
        for (shell, script) in scripts {
            let words: std::collections::HashSet<&str> = script
                .split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
                .collect();
            for (path, word) in &expected {
                if !words.contains(word.as_str()) {
                    missing.push(format!("{shell}: {path} {word}"));
                }
            }
        }
        assert!(
            missing.is_empty(),
            "missing from completions:\n{}",
            missing.join("\n")
        );
    }
}
