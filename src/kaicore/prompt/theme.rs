/****************************************************************************
 **
 ** This file is part of the KAI project.
 **
 ** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
 **
 ** SPDX-License-Identifier: MIT
 **
 ****************************************************************************/

use ratatui::style::{Color, Modifier, Style};

/// The question line shown at the top of every prompt.
pub const TITLE: Style = Style::new().fg(Color::Blue).add_modifier(Modifier::BOLD);
/// The item under the cursor in select and multi-select lists.
pub const SELECTION: Style = Style::new().fg(Color::Cyan).add_modifier(Modifier::BOLD);
/// Hints, placeholders and key help lines; dimmed so they stand apart from the input.
pub const INFO: Style = Style::new().fg(Color::DarkGray);
/// Validation error messages shown below the input.
pub const ERROR: Style = Style::new().fg(Color::Red);
/// The summary line left behind by an answered prompt.
pub const SUCCESS: Style = Style::new().fg(Color::Green);
/// The summary line left behind by a cancelled prompt.
pub const CANCELLED: Style = Style::new().fg(Color::Red);
