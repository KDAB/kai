/****************************************************************************
 **
 ** This file is part of the KAI project.
 **
 ** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
 **
 ** SPDX-License-Identifier: MIT
 **
 ****************************************************************************/
use crate::kaicore::deploytype::DeployType;
use crate::kaicore::manifest::ManifestEntry;
use crate::kaicore::repo;
use crate::kaicore::tooltype::ToolType;
use std::path::Path;
pub trait Selectable {
    fn select(repositories: &[repo::Repo]) -> Option<Self>
    where
        Self: Sized;
}

pub trait Deployable {
    /// Deploy the items and return a manifest entry for each one actually written.
    /// Copy failures are reported to the user and left out of the result.
    fn deploy(
        &self,
        destination_file_path: &Path,
        destination_path: &Path,
        tool_type: ToolType,
    ) -> Vec<ManifestEntry>;
}

pub trait Displayable {
    fn name(&self) -> &str;
    fn type_name() -> &'static str;
}

pub trait SelectableItem: Clone + PartialEq + Eq + Displayable {
    /// Whether the selector shows these items as a tree of groups instead of a flat list.
    /// Fixed per type, so a type that does not ask for the tree never gets it.
    const GROUPED: bool = false;

    fn format_label(&self, name_width: usize, term_width: usize) -> String;
    fn empty() -> Self;
    fn group(&self) -> String {
        Default::default()
    }
}

/// An item loaded from one entry of a repository folder: a command file, a
/// skill folder or an agent file.
///
/// It provides the two things that vary between item kinds so that
/// [`crate::kaicore::utils::load_items`] and
/// [`crate::kaicore::utils::select_items`] can stay generic.
pub trait Loadable: SelectableItem + std::fmt::Debug {
    /// Folder holding this kind of item inside a repository.
    fn deploy_type() -> DeployType;

    /// Build one item from an entry of that folder. `repository_path` is the
    /// repository root, needed by items referring to other items (an agent to
    /// its skills).
    fn load(item_path: &Path, name: std::ffi::OsString, repo: &repo::Repo)
    -> std::io::Result<Self>;
}
