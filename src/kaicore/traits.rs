/****************************************************************************
 **
 ** This file is part of the KAI project.
 **
 ** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
 **
 ** SPDX-License-Identifier: MIT
 **
 ****************************************************************************/
use crate::kaicore::repo;
pub trait Selectable {
    fn select(repositories: &[repo::Repo]) -> Option<Self>
    where
        Self: Sized;
}

pub trait Deployable {
    fn deploy(&self, destination_file_path: &std::path::Path, destination_path: &std::path::Path);
}

pub trait Displayable {
    fn name(&self) -> &str;
    fn type_name() -> &'static str;
}

pub trait SelectableItem: Clone + PartialEq + Eq + Displayable {
    fn format_label(&self, name_width: usize) -> String;
    fn empty() -> Self;
}
