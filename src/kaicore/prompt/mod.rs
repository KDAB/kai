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

pub mod confirm;
mod list;
pub mod runner;
pub mod select;
mod session;
pub mod theme;

pub use runner::{Outcome, Prompt, drive, run};
