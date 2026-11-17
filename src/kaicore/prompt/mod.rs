/****************************************************************************
 **
 ** This file is part of the KAI project.
 **
 ** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
 **
 ** SPDX-License-Identifier: MIT
 **
 ****************************************************************************/

//! Interactive prompts drawn with ratatui in an inline viewport.

mod list;
mod rows;
mod session;

pub mod confirm;
pub mod multiselect;
pub mod runner;
pub mod select;
pub mod spinner;
pub mod text;
pub mod theme;

pub use runner::{Outcome, Prompt, drive, run};
pub use session::is_interactive;
