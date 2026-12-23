// SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
//
// SPDX-License-Identifier: MIT

use inquire::{Autocomplete, CustomUserError, InquireError};
use log::debug;
use nu_ansi_term::Color::{Blue, Green, Red};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::cmp::Ordering;
use std::{
    env,
    fs::{self, create_dir_all},
    io,
    path::{Path, PathBuf},
};
use walkdir::WalkDir;

use crate::kaicore::frontmatter;
use crate::kaicore::{
    config,
    deploytype::DeployType,
    manifest::{Manifest, ManifestEntry},
    repo::{self, Repo},
    tooltype,
    traits::{Displayable, Loadable, SelectableItem},
};

use crate::kaicore::prompt;
use crate::kaicore::prompt::spinner;

use crate::kaicore::prompt::{
    confirm::Confirm,
    multiselect::{MultiSelect, MultiSelectLayout},
    select::Select,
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
/// Cancelling (Esc, Ctrl-C) returns `ErrorKind::Interrupted`.
pub fn input_path(prompt: &str, default: Option<&str>) -> io::Result<String> {
    // if spinner running it will pause and resume on drop of the _guard
    let _guard = spinner::pause_active();
    let builder = inquire::Text::new(prompt).with_autocomplete(FilePathCompleter::default());
    let answer = match default {
        Some(d) => builder.with_default(d).prompt(),
        None => builder.prompt(),
    }
    .map_err(inquire_error_to_io)?;
    Ok(expand_tilde_path(&answer).to_string_lossy().into_owned())
}

fn inquire_error_to_io(error: InquireError) -> io::Error {
    match error {
        InquireError::OperationCanceled | InquireError::OperationInterrupted => {
            io::ErrorKind::Interrupted.into()
        }
        InquireError::IO(error) => error,
        error => io::Error::other(error),
    }
}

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
        Green.italic().paint("Welcome to KDAB AI resources!\n")
    );
}

pub fn create_folder(destination_path: &Path) -> std::io::Result<()> {
    match create_dir_all(destination_path) {
        Ok(_f) => {
            debug!("Folder {} created", destination_path.display());
            Ok(())
        }
        Err(err) => {
            eprintln!("Impossible to create folder {err}");
            Err(err)
        }
    }
}

/// Returns `<destination_path>/<deploy_type>` (e.g. `.claude/skills`), creating it if needed.
pub fn deploy_destination_folder(
    destination_path: &Path,
    deploy_type: DeployType,
) -> Option<PathBuf> {
    let mut dest_folder = PathBuf::from(destination_path);
    dest_folder.push(deploy_type.path_str());

    if create_folder(&dest_folder).is_err() {
        return None;
    }
    Some(dest_folder)
}

/// Lists every file under `path`, as paths relative to `path`.
fn get_files_in_directory(path: &Path) -> io::Result<Vec<PathBuf>> {
    collect_files(path, false)
}

/// Same as [`get_files_in_directory`], but keeps only the files living in one of the
/// deploy directories (`agents/`, `skills/`, `commands/`), so unrelated project files
/// are never reported as deployed resources.
///
/// `path` must be the tool root (e.g. `.claude`), not one of the deploy directories
/// themselves, otherwise nothing matches.
pub fn get_deploy_files_in_directory(path: &Path) -> io::Result<Vec<PathBuf>> {
    collect_files(path, true)
}

/// Checks whether the first component of `relative_path` is a deploy directory.
fn is_in_deploy_directory(relative_path: &Path) -> bool {
    relative_path.components().next().is_some_and(|component| {
        DeployType::all()
            .iter()
            .any(|deploy_type| component.as_os_str() == deploy_type.path_str())
    })
}

fn collect_files(path: &Path, deploy_only: bool) -> io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    debug!("Reading files in directory: {}", path.display());
    for entry in WalkDir::new(path) {
        let entry = match entry {
            Ok(entry) => entry,
            // The root itself cannot be read (missing, permission denied...): report it.
            Err(err) if err.depth() == 0 => return Err(err.into()),
            Err(err) => {
                debug!("Skipping unreadable entry: {err}");
                continue;
            }
        };
        if !entry.file_type().is_file() {
            continue;
        }
        let Ok(relative_path) = entry.path().strip_prefix(path) else {
            debug!(
                "Path {} is not below {}",
                entry.path().display(),
                path.display()
            );
            continue;
        };
        if deploy_only && !is_in_deploy_directory(relative_path) {
            continue;
        }
        if entry.path().to_str().is_none() {
            debug!(
                "Failed to convert path to string: {}",
                entry.path().display()
            );
            continue;
        }
        files.push(relative_path.to_path_buf());
    }

    files.sort();
    Ok(files)
}

fn copy_file(path: &Path, destination_path: &Path, type_name: &str) -> std::io::Result<()> {
    copy_file_with_transform(path, destination_path, type_name, None)
}

fn remove_destination_symlink(path: &Path) -> std::io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() => fs::remove_file(path),
        Ok(_) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

pub fn copy_file_with_transform(
    path: &Path,
    destination_path: &Path,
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
            eprintln!(
                "{} {type_name} {err} to {}",
                Red.paint("Impossible to copy"),
                destination_path.display()
            );
            Err(err)
        }
    }
}

pub fn list_installed_deployments(project_path: &Path, global: bool) {
    println!("{}", Green.paint("Installed deployments:"));
    let mut listed = false;
    for tool in check_current_tool(project_path, global) {
        let tool_path = tool.tool_dir(project_path, global);
        // The manifest lists what kai installed, for each tool sharing the folder.
        match Manifest::load(&tool_path) {
            Ok(Some(manifest)) if !manifest.files.is_empty() => {
                listed = true;
                for tool in manifest.tools() {
                    println!("- {} ({})", Green.paint(tool.description()), tool.as_str());
                    for entry in manifest.files.iter().filter(|e| e.tool_type == tool) {
                        if entry.repository_name.is_empty() {
                            println!("  - {}", entry.display_path());
                        } else {
                            println!(
                                "  - {} (from {})",
                                entry.display_path(),
                                entry.repository_name
                            );
                        }
                    }
                }
                continue;
            }
            Ok(_) => {}
            Err(err) => eprintln!("{} {err}", Red.paint("Error reading manifest:")),
        }
        // No manifest: installed by an older kai, list the folder content.
        match unmanifested_deployment(project_path, tool, global) {
            Ok(files) if files.is_empty() => {}
            Ok(files) => {
                listed = true;
                println!("- {} ({})", Green.paint(tool.description()), tool.as_str());
                for file in &files {
                    println!("  - {}", file.display());
                }
            }
            Err(err) => {
                listed = true;
                println!("- {} ({})", Green.paint(tool.description()), tool.as_str());
                eprintln!("{} {}", Red.paint("Error reading tool directory:"), err);
            }
        }
    }
    if !listed {
        println!("- {}", Green.paint("None"));
    }
}

/// Files of `tool` deployed without a manifest (by an older kai): the deploy
/// files of its folder, then its managed instruction file.
pub fn unmanifested_deployment(
    project_path: &Path,
    tool: tooltype::ToolType,
    global: bool,
) -> io::Result<Vec<PathBuf>> {
    let tool_path = tool.tool_dir(project_path, global);
    let mut files = if tool_path.is_dir() {
        get_deploy_files_in_directory(&tool_path)?
    } else {
        Vec::new()
    };
    files.extend(managed_instruction_path(project_path, tool, global));
    Ok(files)
}

fn managed_instruction_path(
    project_path: &Path,
    tool: tooltype::ToolType,
    global: bool,
) -> Option<PathBuf> {
    managed_instructions(project_path, tool, global).map(|(path, _)| path)
}

/// The instruction file of `tool` and the names of the complete kai blocks it
/// holds, or `None` when it holds none.
pub fn managed_instructions(
    project_path: &Path,
    tool: tooltype::ToolType,
    global: bool,
) -> Option<(PathBuf, Vec<String>)> {
    let path = tool.instruction_file_path(project_path, global)?;
    let content = fs::read_to_string(&path).ok()?;
    let names: Vec<String> = content
        .lines()
        .filter_map(|line| {
            line.strip_prefix("<!-- kai:start:")
                .and_then(|s| s.strip_suffix(" -->"))
        })
        .filter(|name| {
            !name.is_empty()
                && content
                    .lines()
                    .any(|line| line == format!("<!-- kai:end:{name} -->"))
        })
        .map(str::to_string)
        .collect();
    (!names.is_empty()).then_some((path, names))
}

pub fn list_repositories(repositories: &[Repo]) {
    println!("{}", Blue.paint("Repositories:"));
    if repositories.is_empty() {
        println!("- {}", Green.paint("None"));
    } else {
        repositories.iter().for_each(|f| {
            println!(
                "- {} ({}) ({})",
                repo::display_url(&f.url),
                f.name,
                if f.enabled { "enabled" } else { "disabled" }
            );

            display_lists_files(f, DeployType::Agent, "Agents");
            display_lists_files(f, DeployType::Skill, "Skills");
            display_lists_files(f, DeployType::Command, "Commands");
            display_lists_files(f, DeployType::Instruction, "Instructions");
        });
    }
}

fn display_lists_files(f: &Repo, deploy_type: DeployType, type_str: &str) {
    let mut agents_folder = f.path.clone();
    agents_folder.push(deploy_type.path_str());

    if agents_folder.exists() {
        println!("  - {}", Green.paint(type_str));
        get_files_in_directory(&agents_folder)
            .unwrap_or_else(|err| {
                eprintln!("{} {err}", Red.paint("Error reading repository directory:"));
                Vec::new()
            })
            .iter()
            .for_each(|file| {
                println!("    - {}", file.display());
            });
    }
}

pub fn expand_tilde_path(path: &str) -> PathBuf {
    if path == "~"
        && let Some(home) = dirs::home_dir()
    {
        return home;
    }
    if let Some(stripped) = path.strip_prefix("~/")
        && let Some(home) = dirs::home_dir()
    {
        return home.join(stripped);
    }

    PathBuf::from(path)
}

/// Copy each `(source path, repository name)` item into `dest_folder` and return
/// a manifest entry for every file successfully copied. `copy_file` already
/// reports failures, which are skipped.
pub fn copy_item_files(
    dest_folder: &std::path::Path,
    items: &[(&std::path::Path, &str)],
    kind: DeployType,
    tool_type: tooltype::ToolType,
) -> Vec<ManifestEntry> {
    items
        .iter()
        .filter_map(|(path, repo_name)| {
            debug!("Copying {}: {}", kind.as_str(), path.display());
            let file_name = path.file_name()?;
            let mut dest = dest_folder.join(file_name);
            if tool_type == tooltype::ToolType::Codex && kind == DeployType::Agent {
                dest.set_extension("toml");
                if let Err(err) = copy_codex_agent(path, &dest) {
                    eprintln!(
                        "{} {}: {err}",
                        Red.paint("Error deploying Codex agent"),
                        path.display()
                    );
                    return None;
                }
            } else {
                copy_file(path, &dest, kind.as_str()).ok()?;
            }
            let file_name = dest.file_name()?;
            Some(ManifestEntry::new(
                file_name.to_string_lossy().into_owned(),
                repo_name.to_string(),
                tool_type,
                kind,
            ))
        })
        .collect()
}

pub fn check_current_tool(project_path: &Path, global: bool) -> Vec<tooltype::ToolType> {
    let mut existing_tools = Vec::new();
    let mut seen_paths: std::collections::HashSet<PathBuf> = std::collections::HashSet::new();
    for tool in tooltype::ToolType::all() {
        let destination_path = tool.tool_dir(project_path, global);
        if (destination_path.exists()
            || managed_instruction_path(project_path, *tool, global).is_some())
            && seen_paths.insert(destination_path)
        {
            // Path newly seen — first tool in all() that matches it
            existing_tools.push(*tool);
            // If the path was already seen (e.g., .claude shared by Claude and OpenCode),
            // skip to avoid duplicate entries for the same directory.
        }
    }
    existing_tools
}

pub fn select_tool(
    title: &str,
    existing_tools: Option<Vec<tooltype::ToolType>>,
    list_tools: Option<Vec<tooltype::ToolType>>,
) -> anyhow::Result<tooltype::ToolType> {
    let mut selector = Select::new(title);
    let current_list_tools = list_tools.unwrap_or_else(|| tooltype::ToolType::all().to_vec());
    for tool in current_list_tools {
        if existing_tools
            .as_ref()
            .is_some_and(|tools| tools.contains(&tool))
        {
            continue;
        }
        let hint = match tool {
            tooltype::ToolType::OpenCode => {
                "deploys to .claude/ — works with both OpenCode & Claude CLI"
            }
            tooltype::ToolType::Codex => "agents, skills and instructions only",
            _ => "",
        };
        selector = selector.item(tool, tool.description(), hint);
    }
    match selector.interact() {
        Ok(selected) => Ok(selected),
        Err(error) => {
            prompt::report_error(&error);
            Err(error.into())
        }
    }
}

pub fn join_info_tool_type(list_tools: &[tooltype::ToolType]) -> String {
    list_tools.iter().fold(String::new(), |acc, s| {
        if acc.is_empty() {
            s.as_str().to_string()
        } else {
            format!("{acc}, {}", s.as_str())
        }
    })
}

pub fn select_multi_tool(
    existing_tools: Option<Vec<tooltype::ToolType>>,
    list_tools: Option<Vec<tooltype::ToolType>>,
) -> anyhow::Result<Vec<tooltype::ToolType>> {
    let mut selector = MultiSelect::new("Pick a deployment type:");
    let current_list_tools = list_tools.unwrap_or_else(|| tooltype::ToolType::all().to_vec());
    for tool in current_list_tools {
        if existing_tools
            .as_ref()
            .is_some_and(|tools| tools.contains(&tool))
        {
            continue;
        }
        let hint = match tool {
            tooltype::ToolType::OpenCode => {
                "deploys to .claude/ — works with both OpenCode & Claude CLI"
            }
            tooltype::ToolType::Codex => "agents, skills and instructions only",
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
        Err(error) => Err(error.into()),
    }
}

pub fn define_repository_folder(
    current_config: &config::KaiConfig,
    config_path: &Option<PathBuf>,
) -> std::io::Result<config::KaiConfig> {
    let current_dir = env::current_dir().ok();

    let result = match current_config.repository_folder {
        Some(ref path) => path,
        None => &current_dir.unwrap_or_else(|| PathBuf::from(".")),
    };

    let repository_path: PathBuf =
        input_path("Define repository folder:", Some(&result.to_string_lossy()))?.into();

    ensure_folder_exists(&repository_path)?;
    let repository_path = repository_path.canonicalize()?;

    if check_folder_is_writable(&repository_path).is_err() {
        return Err(std::io::Error::other("Repository folder is not writable"));
    }

    // Only a change of an already configured folder can be a no-op: on first run the
    // proposed default is the current directory, and accepting it is valid.
    if current_config.repository_folder.as_ref() == Some(&repository_path) {
        return Err(std::io::Error::other("Same repository folder used."));
    }

    let updated_config = config::KaiConfig {
        repository_folder: Some(repository_path.clone()),
        ..current_config.clone()
    };
    if let Err(error) = updated_config.save(config_path.as_deref()) {
        return Err(std::io::Error::other(error.to_string()));
    } else {
        println!(
            "{} {} ({})",
            Green.paint("Repository folder added:"),
            repository_path.display(),
            repository_path.file_name().map_or_else(
                || repository_path.to_string_lossy(),
                |name| name.to_string_lossy()
            )
        );
    }
    Ok(updated_config)
}

/// Makes sure `folder_path` exists, asking the user whether to create it when it does not.
pub fn ensure_folder_exists(folder_path: &Path) -> std::io::Result<()> {
    if folder_path.exists() {
        return Ok(());
    }
    let should_create = Confirm::new(format!(
        "{} does not exist. Do you want to create it?",
        folder_path.display()
    ))
    .interact()?;
    if !should_create {
        return Err(std::io::Error::other(format!(
            "Folder {} does not exist",
            folder_path.display()
        )));
    }
    fs::create_dir_all(folder_path)
}

pub fn check_folder_is_writable(repository_path: &Path) -> std::io::Result<()> {
    let metadata = repository_path.metadata()?;
    if metadata.permissions().readonly() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "Path is not writable",
        ));
    }
    Ok(())
}

#[derive(Debug, PartialEq, Clone, Eq)]
pub enum InstallType {
    Local,
    Global,
}

pub fn define_deployment_location() -> std::io::Result<InstallType> {
    Select::new("Local or global in your HOME folder?")
        .item(InstallType::Local, "Local (project)", "Project folder")
        .item(InstallType::Global, "Global (HOME)", "HOME folder")
        .interact()
}

pub fn copy_recursively(source: &Path, destination: &Path, type_name: &str) -> std::io::Result<()> {
    if source.is_dir() {
        create_dir_all(destination)?;
        for entry in fs::read_dir(source)? {
            let entry = entry?;
            let file_type = entry.file_type()?;
            let dest_path = destination.join(entry.file_name());
            debug!(
                "Copying {type_name} {} to {}",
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

#[derive(Deserialize, Debug)]
pub(crate) struct SkillFrontMatter {
    pub name: String,
    pub description: String,
    pub category: Option<String>,
    /// Folder names of the skills this one replaces: `replaces: old-name` or
    /// `replaces: [old-name, older-name]`.
    #[serde(default, deserialize_with = "deserialize_one_or_many")]
    pub replaces: Vec<String>,
    /// Names of the instructions this skill needs: `instructions: name` or
    /// `instructions: [name, other-name]`.
    #[serde(default, deserialize_with = "deserialize_one_or_many")]
    pub instructions: Vec<String>,
}

/// Accept a single string as well as a list of strings; a key without value
/// gives an empty list.
fn deserialize_one_or_many<'de, D>(deserializer: D) -> Result<Vec<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum OneOrMany {
        One(String),
        Many(Vec<String>),
    }
    Ok(match Option::<OneOrMany>::deserialize(deserializer)? {
        Some(OneOrMany::One(name)) => vec![name],
        Some(OneOrMany::Many(names)) => names,
        None => Vec::new(),
    })
}

/// `argument` as one argument on a shell command line that is shown to the
/// user: quoted when a shell would otherwise split or interpret it.
pub(crate) fn shell_argument(argument: &str) -> String {
    let plain =
        |c: char| c.is_alphanumeric() || "-_./:@+,".contains(c) || (cfg!(windows) && c == '\\');
    if !argument.is_empty() && argument.chars().all(plain) {
        argument.to_string()
    } else if cfg!(windows) {
        format!("\"{}\"", argument.replace('"', "\\\""))
    } else {
        format!("'{}'", argument.replace('\'', "'\\''"))
    }
}

/// Whether `name` is a single plain path component, so that joining it to a
/// deploy folder cannot lead out of that folder.
pub(crate) fn is_plain_name(name: &str) -> bool {
    matches!(
        Path::new(name).components().collect::<Vec<_>>()[..],
        [std::path::Component::Normal(_)]
    )
}

/// Parsed agent/skill frontmatter metadata.
#[derive(Deserialize, Debug)]
pub(crate) struct AgentFrontMatter {
    pub name: String,
    pub description: String,
    #[serde(default)]
    pub skills: Option<Vec<String>>,
}

pub(crate) fn copy_codex_agent(source: &Path, destination: &Path) -> io::Result<()> {
    #[derive(Serialize)]
    struct CodexAgent<'a> {
        name: String,
        description: &'a str,
        developer_instructions: &'a str,
    }

    let document = frontmatter::parse::<AgentFrontMatter>(&fs::read_to_string(source)?)
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err.to_string()))?;
    let role = CodexAgent {
        name: slugify(&document.metadata.name),
        description: document.metadata.description.trim(),
        developer_instructions: document.content.trim(),
    };
    if role.name.is_empty() || role.description.is_empty() || role.developer_instructions.is_empty()
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Codex agents require a name, description and instructions",
        ));
    }
    let toml = toml::to_string(&role).map_err(io::Error::other)?;
    remove_destination_symlink(destination)?;
    fs::write(destination, toml)
}

/// Frontmatter written back for Gemini: field order matches the declaration order.
#[derive(Serialize)]
struct GeminiFrontMatter {
    name: String,
    description: String,
}

/// Transform agent frontmatter for Gemini compatibility:
/// - Slugify the `name` field
/// - Remove unrecognized keys (`skills`)
pub fn transform_frontmatter_for_gemini(content: &str) -> String {
    let document = match frontmatter::parse::<AgentFrontMatter>(content) {
        Ok(doc) => doc,
        Err(e) => {
            debug!("Failed to parse agent frontmatter: {e}");
            return content.to_string();
        }
    };

    let front_matter = GeminiFrontMatter {
        name: slugify(&document.metadata.name),
        description: document.metadata.description,
    };

    let yaml = match serde_saphyr::to_string(&front_matter) {
        Ok(yaml) => yaml,
        Err(e) => {
            debug!("Failed to serialize agent frontmatter: {e}");
            return content.to_string();
        }
    };

    let mut output = format!("---\n{yaml}---\n{}", document.content);
    if content.ends_with('\n') && !output.ends_with('\n') {
        output.push('\n');
    }
    output
}

/// Post-process deployed agent files in a directory for Gemini compatibility.
pub fn adapt_agents_for_gemini(dest_agents_dir: &Path) {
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
pub fn is_gemini_agent(tool: &tooltype::ToolType, path: &Path) -> bool {
    *tool == tooltype::ToolType::Gemini && path.starts_with(DeployType::Agent.path_str())
}

fn display_selected_items<T: Displayable>(items: &[T]) {
    println!(
        "{}",
        Blue.paint(format!(
            "✓ {} selected: {}",
            T::type_name(),
            items.iter().fold(String::new(), |acc, item| {
                if acc.is_empty() {
                    item.name().to_string()
                } else {
                    format!("{acc}, {}", item.name())
                }
            })
        ))
    );
}

/// Columns "◻ " item prefix takes up (checkbox + space).
const ITEM_PREFIX_WIDTH: usize = 2;

/// Columns of the terminal, or 80 when there is no terminal to ask.
pub fn term_width() -> usize {
    ratatui::crossterm::terminal::size().map_or(80, |(columns, _)| usize::from(columns))
}

pub fn format_label(name: &str, name_width: usize, description: &str, term_width: usize) -> String {
    let label = format!("{name:<name_width$}: {description}");
    let max_width = term_width.saturating_sub(ITEM_PREFIX_WIDTH);
    if label.chars().count() <= max_width {
        return label;
    }
    let truncated: String = label.chars().take(max_width.saturating_sub(1)).collect();
    format!("{truncated}…")
}

/// Load every item of `T`'s kind found in `repo`.
///
/// A missing folder is not an error: a repository may hold only some of the
/// item kinds. Entries that cannot be read or loaded are reported and skipped.
/// The items are sorted by name, as `read_dir` returns them in no fixed order.
pub(crate) fn load_items<T: Loadable>(repo: &Repo) -> Vec<T> {
    let items_path = repo.path.join(T::deploy_type().path_str());
    let mut items = Vec::<T>::new();

    match fs::read_dir(&items_path) {
        Ok(entries) => {
            for entry in entries {
                match entry {
                    Ok(entry) => {
                        let name = entry.file_name();
                        let item_path = items_path.join(&name);
                        match T::load(item_path.as_path(), name, repo) {
                            Ok(item) => items.push(item),
                            Err(err) => eprintln!(
                                "{} {}: {err}",
                                Red.paint(format!("Invalid {} file", T::deploy_type().as_str())),
                                item_path.display()
                            ),
                        }
                    }
                    Err(err) => {
                        eprintln!("{}: {err}", Red.paint("Invalid Entry"))
                    }
                }
            }
        }
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            debug!("No {} folder in {}", T::type_name(), items_path.display());
        }
        Err(err) => {
            eprintln!("{} {err}", Red.paint("Impossible to read folder:"))
        }
    }
    items.sort_by(|a, b| a.name().cmp(b.name()));
    items
}

/// Load the items of `T`'s kind from every enabled repository.
pub fn load_enabled_items<T: Loadable>(repositories: &[Repo]) -> Vec<T> {
    repositories
        .iter()
        .filter(|repo| repo.enabled)
        .flat_map(|repo| load_items::<T>(repo))
        .collect()
}

/// Load the items of `T`'s kind from every enabled repository and let the user
/// pick the ones to deploy. `Ok(None)` when there is nothing to pick from.
pub fn select_items<T: Loadable>(repositories: &[Repo]) -> std::io::Result<Option<Vec<T>>> {
    if repositories.is_empty() {
        eprintln!(
            "{}",
            Red.paint("No source repositories found in config. Aborting.")
        );
        return Ok(None);
    }

    let mut items = Vec::<T>::new();
    repositories
        .iter()
        .filter(|repo| repo.enabled)
        .for_each(|repo| {
            debug!("Loading {} from: {}", T::type_name(), repo.path.display());
            let loaded = load_items::<T>(repo);
            if !loaded.is_empty() {
                println!(
                    "{} {} ({} {})",
                    Blue.paint(format!("✓ {} loaded from path", T::type_name())),
                    repo.path.display(),
                    loaded.len(),
                    T::type_name(),
                );
                items.extend(loaded);
            }
        });

    if items.is_empty() {
        eprintln!(
            "{}",
            Red.paint(format!(
                "No {} found in enabled repositories.",
                T::type_name()
            ))
        );
        return Ok(None);
    }

    debug!("{items:?}");

    let selected = select_from_list(
        &items,
        &format!("Which {} do you want to deploy:", T::type_name()),
    )?;
    display_selected_items(&selected);
    Ok(Some(selected))
}

fn sort_items<T: SelectableItem>(items: &[T]) -> Vec<T> {
    let mut items = items.to_vec();
    items.sort_by(|a, b| {
        let group_a = a.group().to_lowercase();
        let group_b = b.group().to_lowercase();
        match group_a.cmp(&group_b) {
            Ordering::Equal if group_a.is_empty() => Ordering::Equal,
            // The tree groups by the exact label, so "Review" and "review" must not
            // interleave: break the tie on the exact spelling before the name.
            Ordering::Equal => a
                .group()
                .cmp(&b.group())
                .then_with(|| a.name().to_lowercase().cmp(&b.name().to_lowercase())),
            other => other,
        }
    });
    items
}

fn select_from_list<T: SelectableItem>(items: &[T], prompt: &str) -> std::io::Result<Vec<T>> {
    let name_width = items
        .iter()
        .map(|item| item.name().len())
        .max()
        .unwrap_or(0);
    let layout = if T::GROUPED {
        MultiSelectLayout::Tree
    } else {
        MultiSelectLayout::List
    };
    let mut selector = MultiSelect::new(prompt).layout(layout);
    let term_width = term_width();
    let items = sort_items(items);

    for item in &items {
        selector = selector.item_with_group(
            item.clone(),
            item.format_label(name_width, term_width),
            "",
            item.group(),
        );
    }
    // The sentinel has no group, so the tree draws it as a loose leaf at the end.
    selector = selector.item(T::empty(), "All of the above", "");
    match selector.interact() {
        Ok(selected) if selected.contains(&T::empty()) => Ok(items),
        result => result,
    }
}

pub(crate) fn parse_header_information<T: DeserializeOwned + std::fmt::Debug>(
    path: &Path,
) -> std::io::Result<T> {
    debug!("Parsing description from: {}", path.display());
    // frontmatter::parse uses the file contents not path => we need to read the file content first
    let content = fs::read_to_string(path)?;
    let result = frontmatter::parse::<T>(&content)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e.to_string()))?;

    debug!("Parsed YAML front matter: {:?}", result.metadata);
    Ok(result.metadata)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancelled_input_becomes_interrupted() {
        for error in [
            InquireError::OperationCanceled,
            InquireError::OperationInterrupted,
        ] {
            // WHEN
            let io_error = inquire_error_to_io(error);
            // THEN
            assert_eq!(io_error.kind(), io::ErrorKind::Interrupted);
        }
    }

    #[test]
    fn inquire_io_error_keeps_its_kind() {
        // GIVEN
        let error = InquireError::IO(io::Error::from(io::ErrorKind::BrokenPipe));
        // WHEN
        let io_error = inquire_error_to_io(error);
        // THEN
        assert_eq!(io_error.kind(), io::ErrorKind::BrokenPipe);
    }

    // The ordering tests below drive `sort_items`: the group/name comparator of
    // `select_from_list`, lifted into a function of its own so that it can be
    // reached without running an interactive prompt.

    /// Build a skill carrying only the fields the ordering looks at.
    fn skill(name: &str, category: &str) -> crate::kaicore::skills::Skill {
        crate::kaicore::skills::Skill {
            name: name.to_string(),
            category: category.to_string(),
            ..crate::kaicore::skills::Skill::new()
        }
    }

    #[test]
    fn test_sort_items_keeps_groups_that_differ_only_in_case_apart() {
        let items = vec![
            skill("c", "Review"),
            skill("b", "review"),
            skill("a", "Review"),
        ];

        let sorted: Vec<String> = sort_items(&items)
            .iter()
            .map(|item| format!("{}/{}", item.category, item.name))
            .collect();

        // The tree groups by the exact label: interleaving would draw "Review" twice.
        assert_eq!(sorted, vec!["Review/a", "Review/c", "review/b"]);
    }

    #[test]
    fn test_only_skills_ask_for_the_tree() {
        use crate::kaicore::agents::Agent;
        use crate::kaicore::commands::Command;
        use crate::kaicore::instructions::Instruction;
        use crate::kaicore::skills::Skill;

        const { assert!(Skill::GROUPED) };
        const { assert!(!Command::GROUPED) };
        const { assert!(!Agent::GROUPED) };
        const { assert!(!Instruction::GROUPED) };
    }

    #[test]
    fn test_sort_items_groups_by_category_then_name() {
        let items = vec![
            skill("review-qt", "Review"),
            skill("deploy", "Build"),
            skill("review-cpp", "Review"),
            skill("bundle", "Build"),
        ];

        let sorted: Vec<String> = sort_items(&items)
            .iter()
            .map(|item| format!("{}/{}", item.category, item.name))
            .collect();

        assert_eq!(
            sorted,
            vec![
                "Build/bundle",
                "Build/deploy",
                "Review/review-cpp",
                "Review/review-qt",
            ],
            "skills must come out grouped by category and alphabetical inside a group"
        );
    }

    #[test]
    fn test_sort_items_keeps_each_group_contiguous() {
        // Phase 3 walks the sorted list once to draw its headers, which only
        // works if a category never reappears after another one.
        let items = vec![
            skill("zeta", "Review"),
            skill("alpha", "Repo: kdab"),
            skill("beta", "Review"),
            skill("omega", "Repo: kdab"),
        ];

        let groups: Vec<String> = sort_items(&items)
            .iter()
            .map(|item| item.category.clone())
            .collect();
        let mut seen: Vec<String> = Vec::new();
        for group in &groups {
            if seen.last() != Some(group) {
                assert!(
                    !seen.contains(group),
                    "category {group} appears in two separate runs: {groups:?}"
                );
                seen.push(group.clone());
            }
        }
        assert_eq!(seen, vec!["Repo: kdab", "Review"]);
    }

    #[test]
    fn test_sort_items_leaves_ungrouped_items_in_load_order() {
        // Commands and agents inherit the empty default group, and the plan
        // requires their lists to look exactly as they did before.
        use crate::kaicore::commands::Command;

        let command = |name: &str| Command {
            name: name.to_string(),
            ..Command::new()
        };
        let items = vec![command("zeta"), command("alpha"), command("middle")];

        let sorted: Vec<String> = sort_items(&items)
            .into_iter()
            .map(|item| item.name)
            .collect();

        assert_eq!(
            sorted,
            vec!["zeta", "alpha", "middle"],
            "items without a group must keep the order they were loaded in"
        );
    }

    #[test]
    fn test_sort_items_does_not_reorder_a_single_group() {
        // Same guarantee, stated for a list that is entirely ungrouped but
        // already alphabetical: the sort must be a no-op either way.
        use crate::kaicore::agents::Agent;

        let agent = |name: &str| Agent {
            name: name.to_string(),
            ..Agent::new()
        };
        let items = vec![agent("c-agent"), agent("a-agent"), agent("b-agent")];

        let sorted: Vec<String> = sort_items(&items)
            .into_iter()
            .map(|item| item.name)
            .collect();

        assert_eq!(sorted, vec!["c-agent", "a-agent", "b-agent"]);
    }

    #[test]
    fn test_sort_items_never_introduces_the_sentinel() {
        use crate::kaicore::skills::Skill;
        use crate::kaicore::traits::SelectableItem;

        let items = vec![skill("review-cpp", "Review"), skill("bundle", "Build")];
        let sorted = sort_items(&items);

        assert_eq!(sorted.len(), items.len());
        assert!(
            !sorted.contains(&Skill::empty()),
            "the \"All of the above\" sentinel is appended after sorting, so it stays last"
        );
    }

    #[test]
    fn test_load_items_returns_nothing_when_folder_is_missing() {
        use crate::kaicore::commands::Command;

        let temp = tempfile::tempdir().unwrap();
        let items: Vec<Command> = load_items(&Repo::local_link(temp.path()));
        assert!(items.is_empty());
    }

    #[test]
    fn test_load_items_skips_invalid_entries() {
        use crate::kaicore::commands::Command;

        let temp = tempfile::tempdir().unwrap();
        let commands_path = temp.path().join(DeployType::Command.path_str());
        fs::create_dir_all(&commands_path).unwrap();
        fs::write(
            commands_path.join("valid.toml"),
            "description = \"A valid command\"\n",
        )
        .unwrap();
        fs::write(commands_path.join("broken.toml"), "not = = toml\n").unwrap();

        let items: Vec<Command> = load_items(&Repo::local_link(temp.path()));
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].name, "valid.toml");
        assert_eq!(items[0].description, "A valid command");
    }

    #[test]
    fn test_load_items_sorts_by_name() {
        use crate::kaicore::commands::Command;

        let temp = tempfile::tempdir().unwrap();
        let commands_path = temp.path().join(DeployType::Command.path_str());
        fs::create_dir_all(&commands_path).unwrap();
        for name in ["b.toml", "c.toml", "a.toml"] {
            fs::write(commands_path.join(name), "description = \"d\"\n").unwrap();
        }

        let items: Vec<Command> = load_items(&Repo::local_link(temp.path()));
        let names: Vec<&str> = items.iter().map(|item| item.name.as_str()).collect();
        assert_eq!(names, ["a.toml", "b.toml", "c.toml"]);
    }

    #[test]
    fn discovers_instruction_only_projects_without_duplicate_claude_target() {
        use crate::kaicore::{
            deploy::{Context, Items},
            instructions::{Instruction, Instructions},
            tooltype::ToolType,
        };
        for tool in [
            ToolType::Claude,
            ToolType::Codex,
            ToolType::Gemini,
            ToolType::Copilot,
            ToolType::OpenCode,
        ] {
            let temp = tempfile::tempdir().unwrap();
            let context = Context {
                project_path: temp.path().to_path_buf(),
                tool_type: tool,
                element_selected: Items {
                    instructions: Some(Instructions {
                        list_instructions: vec![Instruction {
                            name: "rules".into(),
                            content: "## Rules\nDo this.".into(),
                            ..Default::default()
                        }],
                    }),
                    ..Default::default()
                },
            };
            assert!(context.deploy_elements_from_tool(false));
            let expected = if tool == ToolType::OpenCode {
                ToolType::Claude
            } else {
                tool
            };
            assert_eq!(check_current_tool(temp.path(), false), vec![expected]);
            assert_eq!(
                managed_instruction_path(temp.path(), tool, false),
                tool.instruction_file_path(temp.path(), false)
            );
            list_installed_deployments(temp.path(), false);
        }
    }

    #[test]
    fn unmanaged_or_incomplete_instruction_files_are_not_deployments() {
        let temp = tempfile::tempdir().unwrap();
        for content in [
            "## User guidance",
            "<!-- kai:start:rules -->\nRules",
            "<!-- kai:start:rules -->\n<!-- kai:end:other -->",
        ] {
            fs::write(temp.path().join("AGENTS.md"), content).unwrap();
            assert!(check_current_tool(temp.path(), false).is_empty());
        }
    }

    #[test]
    fn unmanifested_deployment_ignores_files_kai_does_not_deploy() {
        // GIVEN
        let temp = tempfile::tempdir().unwrap();
        let tool_path = temp.path().join(".gemini");
        fs::create_dir_all(&tool_path).unwrap();
        fs::write(tool_path.join("settings.json"), "{}").unwrap();

        // WHEN
        let files =
            unmanifested_deployment(temp.path(), tooltype::ToolType::Gemini, false).unwrap();

        // THEN
        assert!(files.is_empty());
    }

    #[test]
    fn unmanifested_deployment_lists_managed_instruction_file() {
        // GIVEN
        let temp = tempfile::tempdir().unwrap();
        let instruction = temp.path().join("AGENTS.md");
        fs::write(
            &instruction,
            "<!-- kai:start:rules -->\nRules\n<!-- kai:end:rules -->\n",
        )
        .unwrap();

        // WHEN
        let files = unmanifested_deployment(temp.path(), tooltype::ToolType::Codex, false).unwrap();

        // THEN
        assert_eq!(files, vec![instruction]);
    }

    #[test]
    fn test_format_label_pads_name_and_joins_description() {
        assert_eq!(
            format_label("ab", 4, "some description", 80),
            "ab  : some description"
        );
    }

    #[test]
    fn test_format_label_truncates_when_too_long_for_terminal() {
        let label = format_label("name", 4, "a description far too long to fit", 30);
        assert!(label.ends_with('…'));
        assert!(label.chars().count() + ITEM_PREFIX_WIDTH == 30);
    }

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
    fn test_transform_frontmatter_quotes_description_needing_escaping() {
        let input = "\
---
name: 'My Agent'
description: 'Use when: reviewing code'
---

# Body
";
        let expected = "\
---
name: my-agent
description: \"Use when: reviewing code\"
---

# Body
";
        assert_eq!(transform_frontmatter_for_gemini(input), expected);
    }

    #[test]
    fn test_transform_frontmatter_keeps_multiline_description() {
        let input = "\
---
name: 'My Agent'
description: |
  line one
  line two
---

# Body
";
        let output = transform_frontmatter_for_gemini(input);
        let document =
            frontmatter::parse::<AgentFrontMatter>(&output).expect("output must be valid YAML");
        assert_eq!(document.metadata.name, "my-agent");
        assert_eq!(document.metadata.description, "line one\nline two\n");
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

        assert!(
            !fs::symlink_metadata(&destination)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert_eq!(fs::read_to_string(destination).unwrap(), "new content");
        assert!(!old_target.exists());
    }

    fn make_tool_root() -> tempfile::TempDir {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        for dir in [
            "agents",
            "skills/my-skill",
            "commands",
            "src",
            "agents-backup",
        ] {
            create_dir_all(root.join(dir)).unwrap();
        }
        fs::write(root.join("agents/reviewer.md"), "x").unwrap();
        fs::write(root.join("skills/my-skill/SKILL.md"), "x").unwrap();
        fs::write(root.join("commands/deploy.md"), "x").unwrap();
        fs::write(root.join("src/main.rs"), "x").unwrap();
        fs::write(root.join("agents-backup/old.md"), "x").unwrap();
        fs::write(root.join("settings.json"), "x").unwrap();
        temp
    }

    #[test]
    fn test_get_deploy_files_in_directory_keeps_only_deploy_directories() {
        let temp = make_tool_root();

        let files = get_deploy_files_in_directory(temp.path()).unwrap();

        assert_eq!(
            files,
            vec![
                PathBuf::from("agents/reviewer.md"),
                PathBuf::from("commands/deploy.md"),
                PathBuf::from("skills/my-skill/SKILL.md"),
            ]
        );
    }

    #[test]
    fn test_get_deploy_files_in_directory_fails_on_missing_directory() {
        let temp = tempfile::tempdir().unwrap();

        assert!(get_deploy_files_in_directory(&temp.path().join("missing")).is_err());
    }

    #[test]
    fn test_get_files_in_directory_keeps_every_file() {
        let temp = make_tool_root();

        let files = get_files_in_directory(temp.path()).unwrap();

        assert_eq!(
            files,
            vec![
                PathBuf::from("agents/reviewer.md"),
                PathBuf::from("agents-backup/old.md"),
                PathBuf::from("commands/deploy.md"),
                PathBuf::from("settings.json"),
                PathBuf::from("skills/my-skill/SKILL.md"),
                PathBuf::from("src/main.rs"),
            ]
        );
    }

    #[test]
    fn test_get_files_in_directory_lists_a_deploy_directory_itself() {
        // display_lists_files() passes <repo>/agents, so the relative paths carry no
        // deploy directory of their own and must not be filtered out.
        let temp = make_tool_root();

        let files = get_files_in_directory(&temp.path().join("agents")).unwrap();

        assert_eq!(files, vec![PathBuf::from("reviewer.md")]);
    }

    #[test]
    fn test_is_in_deploy_directory() {
        assert!(is_in_deploy_directory(Path::new("agents/reviewer.md")));
        assert!(is_in_deploy_directory(Path::new(
            "skills/my-skill/SKILL.md"
        )));
        assert!(is_in_deploy_directory(Path::new("commands/deploy.md")));
        // Singular names and look-alike prefixes are not deploy directories.
        assert!(!is_in_deploy_directory(Path::new("agent/reviewer.md")));
        assert!(!is_in_deploy_directory(Path::new("agentic-notes/notes.md")));
        assert!(!is_in_deploy_directory(Path::new("agents-backup/old.md")));
        assert!(!is_in_deploy_directory(Path::new("settings.json")));
        assert!(!is_in_deploy_directory(Path::new("")));
    }
}
