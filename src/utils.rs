/****************************************************************************
 **
 ** This file is part of the KAI project.
 **
 ** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
 **
 ** SPDX-License-Identifier: MIT
 **
 ****************************************************************************/
use ansi_term::Colour::{Blue, Green, Red};
use cliclack::multiselect;
use cliclack::select;
use inquire::{Autocomplete, CustomUserError};
use log::debug;
use serde::{Deserialize, Serialize};
use std::{
    env,
    fs::{self, create_dir_all},
    io,
    path::{Path, PathBuf},
};
use walkdir::WalkDir;
use yaml_front_matter::YamlFrontMatter;

use crate::{
    config,
    deploytype::DeployType,
    repo::Repo,
    tooltype,
    traits::{Displayable, SelectableItem},
};

// ---------------------------------------------------------------------------
// Filesystem path completer for inquire prompts
// ---------------------------------------------------------------------------

#[derive(Clone, Default)]
pub struct FilePathCompleter {
    input: String,
    suggestions: Vec<String>,
}

fn longest_common_prefix(paths: &[String]) -> Option<String> {
    let mut iter = paths.iter();
    let first = iter.next()?;
    let mut lcp = first.clone();
    for path in iter {
        lcp = lcp
            .chars()
            .zip(path.chars())
            .take_while(|(a, b)| a == b)
            .map(|(c, _)| c)
            .collect();
        if lcp.is_empty() {
            return None;
        }
    }
    Some(lcp)
}

impl FilePathCompleter {
    fn refresh(&mut self, input: &str) {
        if input == self.input {
            return;
        }
        self.input = input.to_owned();
        self.suggestions.clear();

        let input_path = PathBuf::from(input);
        let scan_dir = if input.ends_with('/') {
            input_path.clone()
        } else {
            input_path
                .parent()
                .map(|p| {
                    if p.as_os_str().is_empty() {
                        Path::new(".")
                    } else {
                        p
                    }
                })
                .unwrap_or_else(|| Path::new("."))
                .to_path_buf()
        };

        let entries = match std::fs::read_dir(&scan_dir) {
            Ok(entries) => entries,
            Err(_) => return,
        };

        let mut matches: Vec<String> = entries
            .filter_map(|e| e.ok())
            .filter(|e| e.path().is_dir())
            .map(|e| {
                let mut s = e.path().to_string_lossy().into_owned();
                s.push('/');
                s
            })
            .filter(|s| s.starts_with(input))
            .collect();

        matches.sort();
        self.suggestions = matches;
    }
}

impl Autocomplete for FilePathCompleter {
    fn get_suggestions(&mut self, input: &str) -> Result<Vec<String>, CustomUserError> {
        self.refresh(input);
        Ok(self.suggestions.clone())
    }

    fn get_completion(
        &mut self,
        input: &str,
        highlighted_suggestion: Option<String>,
    ) -> Result<Option<String>, CustomUserError> {
        self.refresh(input);
        if let Some(suggestion) = highlighted_suggestion {
            return Ok(Some(suggestion));
        }
        Ok(longest_common_prefix(&self.suggestions).filter(|lcp| lcp.as_str() != input))
    }
}

/// Prompt for a filesystem path with Tab-completion.
/// Optionally pre-fill a default value.
pub fn input_path(prompt: &str, default: Option<&str>) -> Result<String, anyhow::Error> {
    let builder = inquire::Text::new(prompt).with_autocomplete(FilePathCompleter::default());
    let result = if let Some(d) = default {
        Ok(builder.with_default(d).prompt()?)
    } else {
        Ok(builder.prompt()?)
    };
    result.map_err(|e: inquire::error::InquireError| anyhow::anyhow!(e))
}

// Add generated file which contains OUT_DIR info from build.rs
include!(concat!(env!("OUT_DIR"), "/pwd.rs"));

pub fn show_banner() {
    let banner = "
\x1b[36m██\x1b[90m╗  \x1b[36m██\x1b[90m╗\x1b[36m██████\x1b[90m╗  \x1b[36m█████\x1b[90m╗ \x1b[36m██████\x1b[90m╗      \x1b[36m█████\x1b[90m╗ \x1b[36m██\x1b[90m╗\x1b[0m\n\
\x1b[36m██\x1b[90m║ \x1b[36m██\x1b[90m╔╝\x1b[36m██\x1b[90m╔══\x1b[36m██\x1b[90m╗\x1b[36m██\x1b[90m╔══\x1b[36m██\x1b[90m╗\x1b[36m██\x1b[90m╔══\x1b[36m██\x1b[90m╗    \x1b[36m██\x1b[90m╔══\x1b[36m██\x1b[90m╗\x1b[36m██\x1b[90m║\x1b[0m\n\
\x1b[36m█████\x1b[90m╔╝ \x1b[36m██\x1b[90m║  \x1b[36m██\x1b[90m║\x1b[36m███████\x1b[90m║\x1b[36m██████\x1b[90m╔╝    \x1b[36m███████\x1b[90m║\x1b[36m██\x1b[90m║\x1b[0m\n\
\x1b[36m██\x1b[90m╔═\x1b[36m██\x1b[90m╗ \x1b[36m██\x1b[90m║  \x1b[36m██\x1b[90m║\x1b[36m██\x1b[90m╔══\x1b[36m██\x1b[90m║\x1b[36m██\x1b[90m╔══\x1b[36m██\x1b[90m╗    \x1b[36m██\x1b[90m╔══\x1b[36m██\x1b[90m║\x1b[36m██\x1b[90m║\x1b[0m\n\
\x1b[36m██\x1b[90m║  \x1b[36m██\x1b[90m╗\x1b[36m██████\x1b[90m╔╝\x1b[36m██\x1b[90m║  \x1b[36m██\x1b[90m║\x1b[36m██████\x1b[90m╔╝    \x1b[36m██\x1b[90m║  \x1b[36m██\x1b[90m║\x1b[36m██\x1b[90m║\x1b[0m\n\
\x1b[90m╚═╝  ╚═╝╚═════╝ ╚═╝  ╚═╝╚═════╝     ╚═╝  ╚═╝╚═╝\x1b[0m";
    println!("{}", banner);
    println!(
        "{}",
        Green
            .italic()
            .paint("Welcome to KDAB AI resources!\n")
    );
}

pub fn create_folder(destination_path: &std::path::Path) -> std::io::Result<()> {
    match create_dir_all(destination_path) {
        Ok(_f) => {
            debug!("Folder {} created", destination_path.display());
            Ok(())
        }
        Err(err) => {
            println!("Impossible to create folder {err}");
            Err(err)
        }
    }
}

pub fn get_files_in_directory(path: &std::path::Path) -> io::Result<Vec<std::path::PathBuf>> {
    let mut files = Vec::new();
    debug!("Reading files in directory: {}", path.display());
    let walker = WalkDir::new(path).into_iter();
    for entry in walker
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
    {
        entry
            .path()
            .to_str()
            .map(|_| {
                files.push(
                    entry
                        .path()
                        .strip_prefix(path)
                        .unwrap_or(entry.path())
                        .to_path_buf(),
                )
            })
            .unwrap_or_else(|| {
                debug!(
                    "Failed to convert path to string: {}",
                    entry.path().display()
                );
            });
    }

    files.sort();
    Ok(files)
}

pub fn get_source_path(config_fallback: Option<&str>) -> std::path::PathBuf {
    debug!("Compile folder is: {}", PWD);

    if let Some(env_path) = env::var_os("KAI_SOURCE_PATH") {
        let path = std::path::PathBuf::from(&env_path);
        if path.exists() {
            return path;
        }
    }

    if let Some(path) = config_fallback {
        let config_path = std::path::PathBuf::from(path);
        if config_path.exists() {
            return config_path;
        }
    }

    let source_path_from_build = std::path::PathBuf::from(PWD);
    if !source_path_from_build.exists() {
        println!(
                "{}",
                Red.paint(
                    "Could not find source path and KAI_SOURCE_PATH is not defined. Please set this environment variable."
                ));
        return std::path::PathBuf::new();
    }

    source_path_from_build
}

pub fn copy_file(
    path: &std::path::Path,
    destination_path: &std::path::Path,
    type_name: &str,
) -> std::io::Result<()> {
    remove_destination_symlink(destination_path)?;
    match fs::copy(path, destination_path) {
        Ok(_) => {
            debug!("Copy of {type_name} {}", destination_path.display());
            Ok(())
        }
        Err(err) => {
            println!(
                "{} {type_name} {err} to {}",
                Red.paint("Impossible to copy"),
                destination_path.display()
            );
            Err(err)
        }
    }
}

fn remove_destination_symlink(path: &std::path::Path) -> std::io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() => fs::remove_file(path),
        Ok(_) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

pub fn copy_file_with_transform(
    path: &std::path::Path,
    destination_path: &std::path::Path,
    type_name: &str,
    transform: Option<&dyn Fn(&str) -> String>,
) -> std::io::Result<()> {
    let result = if let Some(transform_fn) = transform {
        let content = fs::read_to_string(path).map_err(|e| {
            std::io::Error::new(
                e.kind(),
                format!("{}: failed to read as UTF-8: {e}", path.display()),
            )
        })?;
        let transformed = transform_fn(&content);
        remove_destination_symlink(destination_path)?;
        fs::write(destination_path, transformed)
    } else {
        remove_destination_symlink(destination_path)?;
        fs::copy(path, destination_path).map(|_| ())
    };
    match result {
        Ok(()) => {
            debug!("Copy of {type_name} {}", destination_path.display());
            Ok(())
        }
        Err(err) => {
            println!(
                "{} {type_name} {err} to {}",
                Red.paint("Impossible to copy"),
                destination_path.display()
            );
            Err(err)
        }
    }
}

pub fn list_installed_deployments(project_path: &std::path::Path, global: bool) {
    println!("{}", Green.paint("Installed deployments:"));
    let mut seen_paths: std::collections::HashSet<std::path::PathBuf> =
        std::collections::HashSet::new();
    for tool in tooltype::ToolType::all() {
        let mut tool_path = project_path.to_path_buf();
        tool_path.push(tool.tool_path(global));
        if tool_path.exists() {
            if !seen_paths.insert(tool_path.clone()) {
                continue;
            }
            println!("- {} ({})", Green.paint(tool.description()), tool.as_str());
            // If .claude exists and this is OpenCode, also mention Claude
            if *tool == tooltype::ToolType::OpenCode {
                println!(
                    "  {}",
                    Green.paint("Note: deploys to .claude/ — works with both OpenCode and Claude CLI")
                );
            }

            get_files_in_directory(&tool_path)
                .unwrap_or_else(|err| {
                    println!("{} {}", Red.paint("Error reading tool directory:"), err);
                    Vec::new()
                })
                .iter()
                .for_each(|file| {
                    println!("  - {}", file.display());
                });
        }
    }
}

pub fn list_repositories(repositories: &Option<Vec<Repo>>) {
    println!("{}", Blue.paint("Repositories:"));
    if repositories.is_none() {
        println!("- {}", Green.paint("None"));
    } else {
        repositories.as_ref().unwrap().iter().for_each(|f| {
            println!(
                "- {} ({}) ({})",
                f.url,
                f.name.as_deref().unwrap_or("No name defined"),
                if f.enabled { "enabled" } else { "disabled" }
            );
        });
    }
}

pub fn copy_item_files(
    dest_file: &std::path::Path,
    items: &[(std::path::PathBuf, String)],
    item_type: &str,
) {
    let dest_file_clone = dest_file.to_path_buf();
    items.iter().for_each(|(path, _name)| {
        debug!("Copying {}: {}", item_type, path.display());
        let mut item_dest_file = dest_file_clone.clone();
        item_dest_file.push(path.file_name().unwrap());
        copy_file(path, &item_dest_file, item_type).unwrap_or_else(|err| {
            println!("{} {:?} {err}", Red.paint("Impossible to copy"), item_type);
        });
    });
}

pub fn check_current_tool(project_path: &std::path::Path, global: bool) -> Vec<tooltype::ToolType> {
    let mut existing_tools = Vec::new();
    let mut seen_paths: std::collections::HashSet<std::path::PathBuf> =
        std::collections::HashSet::new();
    for tool in tooltype::ToolType::all() {
        let mut destination_path = std::path::PathBuf::from(project_path);
        destination_path.push(tool.tool_path(global));
        if destination_path.exists() {
            if seen_paths.insert(destination_path) {
                // Path newly seen — first tool in all() that matches it
                existing_tools.push(*tool);
            }
            // If the path was already seen (e.g., .claude shared by Claude and OpenCode),
            // skip to avoid duplicate entries for the same directory.
        }
    }
    existing_tools
}

pub fn select_tool(
    existing_tools: Option<Vec<tooltype::ToolType>>,
    list_tools: Option<Vec<tooltype::ToolType>>,
) -> anyhow::Result<tooltype::ToolType> {
    let mut selector = select("Pick a deployment type:");
    let current_list_tools = list_tools.unwrap_or_else(|| tooltype::ToolType::all().to_vec());
    for tool in current_list_tools {
        if existing_tools
            .as_ref()
            .is_some_and(|tools| tools.contains(&tool))
        {
            continue;
        }
        let hint = match tool {
            tooltype::ToolType::OpenCode => "deploys to .claude/ — works with both OpenCode & Claude CLI",
            tooltype::ToolType::Codex => "agents converted to TOML format, commands not supported",
            _ => "",
        };
        selector = selector.item(tool, tool.description(), hint);
    }
    match selector.interact() {
        Ok(selected) => {
            println!(
                "{} {}",
                Blue.paint("✓ deployment selected:"),
                selected.as_str()
            );
            Ok(selected)
        }
        Err(error) => {
            println!("{} {}", Red.paint("Failed to read input:"), error);
            Err(anyhow::anyhow!("Failed to read input: {}", error))
        }
    }
}

pub fn select_multi_tool(
    existing_tools: Option<Vec<tooltype::ToolType>>,
    list_tools: Option<Vec<tooltype::ToolType>>,
) -> anyhow::Result<Vec<tooltype::ToolType>> {
    let mut selector = multiselect("Pick a deployment type:");
    let current_list_tools = list_tools.unwrap_or_else(|| tooltype::ToolType::all().to_vec());
    for tool in current_list_tools {
        if existing_tools
            .as_ref()
            .is_some_and(|tools| tools.contains(&tool))
        {
            continue;
        }
        let hint = match tool {
            tooltype::ToolType::OpenCode => "deploys to .claude/ — works with both OpenCode & Claude CLI",
            tooltype::ToolType::Codex => "agents converted to TOML format, commands not supported",
            _ => "",
        };
        selector = selector.item(tool, tool.description(), hint);
    }
    match selector.interact() {
        Ok(selected) => {
            println!(
                "{} {}",
                Blue.paint("✓ deployment selected:"),
                selected
                    .iter()
                    .map(|t| t.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            Ok(selected)
        }
        Err(error) => {
            println!("{} {}", Red.paint("Failed to read input:"), error);
            Err(anyhow::anyhow!("Failed to read input: {}", error))
        }
    }
}

pub fn define_repository_folder(
    current_config: &config::KaiConfig,
    config_path: &Option<std::path::PathBuf>,
) {
    let current_dir = env::current_dir().ok();

    let result = match current_config.repositories_folder {
        Some(ref path) => path,
        None => {
            let current_dir_str = current_dir
                .as_ref()
                .and_then(|p| p.to_str().map(|s| s.to_string()))
                .unwrap_or(".".to_string());
            &std::path::PathBuf::from(current_dir_str)
        }
    };

    let project_path = input_path("Define repository folder:", Some(&result.to_string_lossy()));
    if project_path.is_err() {
        println!(
            "{} {}",
            Red.paint("Failed to read repository folder path:"),
            Red.paint(project_path.err().unwrap().to_string())
        );
        return;
    }

    let repository_path = std::path::PathBuf::from(project_path.unwrap());

    if !check_folder_is_writable(&repository_path) {
        return;
    }

    let updated_config = config::KaiConfig {
        repositories_folder: Some(repository_path.clone()),
        ..current_config.clone()
    };
    if let Err(error) = updated_config.save(config_path) {
        println!(
            "{} {}",
            Red.paint("Failed to save config:"),
            Red.paint(error.to_string())
        );
    } else {
        println!(
            "{} {} ({})",
            Green.paint("Repository folder added:"),
            repository_path.display(),
            repository_path.file_name().unwrap().to_string_lossy()
        );
        fs::create_dir_all(repository_path).unwrap_or_else(|error| {
            println!(
                "{} {}",
                Red.paint("Failed to create repository folder:"),
                Red.paint(error.to_string())
            );
        });
    }
}

pub fn check_folder_is_writable(repository_path: &std::path::Path) -> bool {
    let metadata = match repository_path.metadata() {
        Ok(p) => p,
        Err(err) => {
            println!(
                "{} {}: {}",
                Red.paint("Failed to get metadata for:"),
                Red.paint(repository_path.display().to_string()),
                err
            );
            return false;
        }
    };
    if metadata.permissions().readonly() {
        println!(
            "{} {}",
            Red.paint("The specified path is not writable:"),
            Red.paint(repository_path.display().to_string())
        );
        return false;
    }
    true
}

#[derive(Debug, PartialEq, Clone, Eq)]
pub enum InstallType {
    Local,
    Global,
}

pub fn define_deployment_location() -> Result<InstallType, anyhow::Error> {
    select(
        Blue.paint("Local or global in your HOME folder?")
            .to_string(),
    )
    .item(InstallType::Local, "Local (project)", "Project folder")
    .item(InstallType::Global, "Global (HOME)", "HOME folder")
    .interact()
    .map_err(|e| anyhow::anyhow!(e))
}

pub fn copy_recursively(
    source: &std::path::Path,
    destination: &std::path::Path,
    type_name: &str,
) -> std::io::Result<()> {
    if source.is_dir() {
        create_dir_all(destination)?;
        for entry in fs::read_dir(source)? {
            let entry = entry?;
            let file_type = entry.file_type()?;
            let dest_path = destination.join(entry.file_name());
            debug!(
                "Copying {} {} to {}",
                type_name,
                entry.path().display(),
                dest_path.display()
            );
            if file_type.is_dir() {
                copy_recursively(&entry.path(), &dest_path, type_name)?;
            } else {
                copy_file(&entry.path(), &dest_path, type_name)?;
            }
        }
    } else {
        copy_file(source, destination, type_name)?;
    }
    Ok(())
}

/// Slugify a string: lowercase, replace non-alphanumeric chars with hyphens,
/// and collapse runs of hyphens (including leading/trailing) into one.
fn slugify(s: &str) -> String {
    let slug: String = s
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    slug.split('-')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

/// Parsed agent/skill frontmatter metadata.
#[derive(Deserialize, Debug)]
pub(crate) struct AgentFrontMatter {
    pub name: String,
    pub description: String,
    #[serde(default)]
    pub skills: Option<Vec<String>>,
}

/// Transform agent frontmatter for Gemini compatibility:
/// - Slugify the `name` field
/// - Remove unrecognized keys (`skills`)
pub fn transform_frontmatter_for_gemini(content: &str) -> String {
    let document = match YamlFrontMatter::parse::<AgentFrontMatter>(content) {
        Ok(doc) => doc,
        Err(e) => {
            debug!("Failed to parse agent frontmatter: {e}");
            return content.to_string();
        }
    };

    let slugified_name = slugify(&document.metadata.name);

    let mut output = format!(
        "---\nname: {slugified_name}\ndescription: {}\n---\n{}",
        document.metadata.description, document.content
    );
    if content.ends_with('\n') && !output.ends_with('\n') {
        output.push('\n');
    }
    output
}

/// Post-process deployed agent files in a directory for Gemini compatibility.
pub fn adapt_agents_for_gemini(dest_agents_dir: &std::path::Path) {
    let Ok(entries) = fs::read_dir(dest_agents_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file()
            && let Ok(content) = fs::read_to_string(&path)
        {
            let transformed = transform_frontmatter_for_gemini(&content);
            if transformed != content {
                debug!("Adapting agent for Gemini: {}", path.display());
                if let Err(err) = fs::write(&path, &transformed) {
                    debug!("Failed to write adapted agent {}: {err}", path.display());
                }
            }
        }
    }
}

/// Whether this tool/path combination requires Gemini agent adaptation.
pub fn is_gemini_agent(tool: &tooltype::ToolType, path: &std::path::Path) -> bool {
    *tool == tooltype::ToolType::Gemini && path.starts_with(DeployType::Agent.path_str())
}

/// Convert an agent markdown file (YAML frontmatter + body) to a Codex TOML agent file.
/// Codex agents are TOML files with name, description, and developer_instructions keys.
fn transform_agent_for_codex(content: &str) -> String {
    #[derive(Serialize)]
    struct CodexAgent<'a> {
        #[serde(skip_serializing_if = "Option::is_none")]
        name: Option<&'a str>,
        #[serde(skip_serializing_if = "Option::is_none")]
        description: Option<&'a str>,
        developer_instructions: &'a str,
    }

    let document = match YamlFrontMatter::parse::<AgentFrontMatter>(content) {
        Ok(doc) => doc,
        Err(e) => {
            debug!("Failed to parse agent frontmatter for Codex: {e}");
            return toml::to_string(&CodexAgent {
                name: None,
                description: None,
                developer_instructions: content,
            })
            .expect("serializing strings to TOML cannot fail");
        }
    };

    let slugified_name = slugify(&document.metadata.name);
    toml::to_string(&CodexAgent {
        name: Some(&slugified_name),
        description: Some(&document.metadata.description),
        developer_instructions: document.content.trim(),
    })
    .expect("serializing strings to TOML cannot fail")
}

/// Post-process deployed agent files in a directory for Codex compatibility:
/// converts each .md agent to a .toml file and removes the original .md file.
pub fn adapt_agents_for_codex(dest_agents_dir: &std::path::Path) {
    let Ok(entries) = fs::read_dir(dest_agents_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file()
            && path.extension().is_some_and(|ext| ext == "md")
            && let Ok(content) = fs::read_to_string(&path)
        {
            let transformed = transform_agent_for_codex(&content);
            let mut toml_path = path.clone();
            toml_path.set_extension("toml");
            debug!(
                "Converting agent to Codex format: {} -> {}",
                path.display(),
                toml_path.display()
            );
            if let Err(err) = fs::write(&toml_path, &transformed) {
                debug!("Failed to write Codex agent {}: {err}", toml_path.display());
            } else {
                let _ = fs::remove_file(&path);
            }
        }
    }
}

/// Whether this tool/path combination requires Codex agent adaptation.
pub fn is_codex_agent(tool: &tooltype::ToolType, path: &std::path::Path) -> bool {
    *tool == tooltype::ToolType::Codex && path.starts_with(DeployType::Agent.path_str())
}

pub fn display_selected_items<T: Displayable>(items: &[T]) {
    println!(
        "{}",
        Blue.paint(format!(
            "✓ {} selected: {}",
            T::type_name(),
            items.iter().fold(String::new(), |acc, item| {
                if acc.is_empty() {
                    item.name().to_string()
                } else {
                    format!("{}, {}", acc, item.name())
                }
            })
        ))
    );
}

pub fn select_from_list<T: SelectableItem>(items: &[T], prompt: &str) -> Result<Vec<T>, String> {
    let mut selector = multiselect(prompt);
    for item in items {
        selector = selector.item(item.clone(), item.format_label(), "");
    }
    selector = selector.item(T::empty(), "All of the above", "");
    match selector.interact() {
        Ok(selected) if selected.contains(&T::empty()) => Ok(items.to_vec()),
        Ok(selected) => Ok(selected),
        Err(error) => Err(error.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_slugify_spaces_and_caps() {
        assert_eq!(slugify("Code Review Strict"), "code-review-strict");
    }

    #[test]
    fn test_slugify_already_slug() {
        assert_eq!(slugify("code-review-strict"), "code-review-strict");
    }

    #[test]
    fn test_transform_frontmatter_slugifies_name_and_strips_skills() {
        let input = "\
---
name: 'Code Review Strict'
description: Highly critical style review for code changes
skills: [review-cpp, review-qt, review-rust]
---

# Body content
";
        let expected = "\
---
name: code-review-strict
description: Highly critical style review for code changes
---

# Body content
";
        assert_eq!(transform_frontmatter_for_gemini(input), expected);
    }

    #[test]
    fn test_transform_frontmatter_no_skills_key() {
        let input = "\
---
name: 'My Agent'
description: A simple agent
---

# Body
";
        let expected = "\
---
name: my-agent
description: A simple agent
---

# Body
";
        assert_eq!(transform_frontmatter_for_gemini(input), expected);
    }

    #[test]
    fn test_transform_frontmatter_already_valid() {
        let input = "\
---
name: my-agent
description: A simple agent
---

# Body
";
        assert_eq!(transform_frontmatter_for_gemini(input), input);
    }

    #[test]
    fn test_transform_frontmatter_multiline_skills() {
        let input = "\
---
name: 'Code Review Strict'
description: A review agent
skills:
  - review-cpp
  - review-qt
---

# Body
";
        let expected = "\
---
name: code-review-strict
description: A review agent
---

# Body
";
        assert_eq!(transform_frontmatter_for_gemini(input), expected);
    }

    #[test]
    fn test_transform_frontmatter_no_frontmatter() {
        let input = "# Just a markdown file\nNo frontmatter here.\n";
        let result = transform_frontmatter_for_gemini(input);
        assert_eq!(result, input);
    }

    #[cfg(unix)]
    #[test]
    fn test_copy_file_replaces_destination_symlink() {
        use std::os::unix::fs::symlink;

        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("source.md");
        let old_target = temp.path().join("missing.md");
        let destination = temp.path().join("destination.md");
        fs::write(&source, "new content").unwrap();
        symlink(&old_target, &destination).unwrap();

        copy_file(&source, &destination, "test file").unwrap();

        assert!(!fs::symlink_metadata(&destination)
            .unwrap()
            .file_type()
            .is_symlink());
        assert_eq!(fs::read_to_string(destination).unwrap(), "new content");
        assert!(!old_target.exists());
    }

    #[test]
    fn test_transform_agent_for_codex() {
        let input = "\
---
name: 'Code Review Strict'
description: Highly critical style review for code changes
skills: [review-cpp, review-qt, review-rust]
---

# Body content
";
        let result = transform_agent_for_codex(input);
        let parsed: toml::Value = toml::from_str(&result).unwrap();
        assert_eq!(parsed["name"].as_str(), Some("code-review-strict"));
        assert_eq!(
            parsed["description"].as_str(),
            Some("Highly critical style review for code changes")
        );
        assert_eq!(
            parsed["developer_instructions"].as_str(),
            Some("# Body content")
        );
    }

    #[test]
    fn test_transform_agent_for_codex_escapes_all_toml_string_characters() {
        let input = r#"---
name: Escape Test
description: |-
  Windows path C:\repo
  second "line"
---

Keep C:\repo and \t literal.
Triple quotes: """
"#;
        let result = transform_agent_for_codex(input);
        let parsed: toml::Value = toml::from_str(&result).unwrap();

        assert_eq!(
            parsed["description"].as_str(),
            Some("Windows path C:\\repo\nsecond \"line\"")
        );
        assert_eq!(
            parsed["developer_instructions"].as_str(),
            Some("Keep C:\\repo and \\t literal.\nTriple quotes: \"\"\"")
        );
    }

    #[test]
    fn test_transform_agent_for_codex_no_frontmatter() {
        let input = "# Just a markdown file\nNo frontmatter here.\n";
        let result = transform_agent_for_codex(input);
        let parsed: toml::Value = toml::from_str(&result).unwrap();
        assert_eq!(parsed["developer_instructions"].as_str(), Some(input));
    }
}
