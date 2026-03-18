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
use cliclack::select;
use log::debug;
use std::{
    env,
    fs::{self, create_dir_all},
    io,
};
use walkdir::WalkDir;

use crate::{repo::Repo, tooltype};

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
    path: &std::path::PathBuf,
    destination_path: &std::path::PathBuf,
    type_name: &str,
) -> std::io::Result<()> {
    match fs::copy(path, destination_path) {
        Ok(_f) => {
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
    for tool in tooltype::ToolType::all() {
        let mut tool_path = project_path.to_path_buf();
        tool_path.push(tool.tool_path(global));
        if tool_path.exists() {
            println!("- {} ({})", Green.paint(tool.description()), tool.as_str());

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

pub fn copy_item_files_with_subfolder(
    dest_file: &std::path::Path,
    items: &[(std::path::PathBuf, String)],
    item_type: &str,
) {
    let dest_file_clone = dest_file.to_path_buf();
    items.iter().for_each(|(path, subfolder)| {
        debug!("Copying {}: {}", item_type, path.display());
        let mut item_dest_file = dest_file_clone.clone();
        item_dest_file.push(subfolder);

        if create_folder(&item_dest_file).is_err() {
            return;
        }

        item_dest_file.push(path.file_name().unwrap());
        copy_file(path, &item_dest_file, item_type).unwrap_or_else(|err| {
            println!(
                "{} {:?} {}",
                Red.paint("Impossible to copy"),
                item_type,
                err
            );
        });
    });
}

pub fn check_current_tool(project_path: &std::path::Path, global: bool) -> Vec<tooltype::ToolType> {
    let mut existing_tools = Vec::new();
    for tool in tooltype::ToolType::all() {
        let mut destination_path = std::path::PathBuf::from(project_path);
        destination_path.push(tool.tool_path(global));
        if destination_path.exists() {
            existing_tools.push(*tool);
        }
    }
    existing_tools
}

pub fn select_tool(
    existing_tools: Option<Vec<tooltype::ToolType>>,
    list_tools: Option<Vec<tooltype::ToolType>>,
) -> tooltype::ToolType {
    let mut selector = select("Pick a deployment type:");
    let current_list_tools = list_tools.unwrap_or_else(|| tooltype::ToolType::all().to_vec());
    for tool in current_list_tools {
        if existing_tools
            .as_ref()
            .is_some_and(|tools| tools.contains(&tool))
        {
            continue;
        }
        selector = selector.item(tool, tool.description(), "");
    }
    match selector.interact() {
        Ok(selected) => {
            println!(
                "{} {}",
                Blue.paint("✓ deployment selected:"),
                selected.as_str()
            );
            selected
        }
        Err(error) => {
            println!("{} {}", Red.paint("Failed to read input:"), error);
            tooltype::ToolType::Claude // default value
        }
    }
}
