/****************************************************************************
**
** This file is part of the KAI project.
**
** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
**
** SPDX-License-Identifier: MIT
**
****************************************************************************/

use std::env;
use std::fs::File;
use std::io::Write;
use std::path::Path;

fn main() {
    // Get parent directory
    let pwd = env::current_dir().unwrap().parent().unwrap().to_path_buf();
    // Get current output directory
    let out_dir = env::var_os("OUT_DIR").unwrap();
    // Define file where we will write the constant
    let dest_path = Path::new(&out_dir).join("pwd.rs");
    let mut f = File::create(&dest_path).unwrap();

    // write the constant to the file
    writeln!(f, "pub const PWD: &str = r\"{}\";", pwd.display()).unwrap();
    // Tell Cargo to rerun this build script if build.rs changes
    println!("cargo:rerun-if-changed=build.rs");
}
