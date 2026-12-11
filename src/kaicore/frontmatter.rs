/****************************************************************************
 **
 ** This file is part of the KAI project.
 **
 ** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
 **
 ** SPDX-License-Identifier: MIT
 **
 ****************************************************************************/

//! YAML front matter parsing for skill, agent and instruction files.

use serde::de::DeserializeOwned;

/// A Markdown document split into its parsed front matter and its body.
pub struct Document<T> {
    pub metadata: T,
    pub content: String,
}

/// Parses the YAML block between the first two `---` lines of `markdown`.
///
/// Everything before the opening `---` is ignored; the body is what follows
/// the closing `---`.
pub fn parse<T: DeserializeOwned>(markdown: &str) -> Result<Document<T>, serde_saphyr::Error> {
    let (yaml, content) = split(markdown);
    let metadata = serde_saphyr::from_str::<T>(&yaml)?;
    Ok(Document { metadata, content })
}

fn split(markdown: &str) -> (String, String) {
    let mut front_matter = String::new();
    let mut inside = false;
    let mut front_matter_lines = 0;

    for line in markdown.lines() {
        front_matter_lines += 1;
        if line.trim() == "---" {
            if inside {
                break;
            }
            inside = true;
            continue;
        }
        if inside {
            front_matter.push_str(line);
            front_matter.push('\n');
        }
    }

    let content = markdown
        .lines()
        .skip(front_matter_lines)
        .collect::<Vec<_>>()
        .join("\n");
    (front_matter, content)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[derive(Deserialize)]
    struct Header {
        name: String,
        description: String,
    }

    #[test]
    fn parses_metadata_and_body() {
        let doc =
            parse::<Header>("---\nname: foo\ndescription: \"bar: baz\"\n---\n# Title\n\nBody\n")
                .expect("valid front matter");
        assert_eq!(doc.metadata.name, "foo");
        assert_eq!(doc.metadata.description, "bar: baz");
        assert_eq!(doc.content, "# Title\n\nBody");
    }

    #[test]
    fn ignores_text_before_the_opening_marker() {
        let doc = parse::<Header>("\n---\nname: a\ndescription: b\n---\nbody")
            .expect("valid front matter");
        assert_eq!(doc.metadata.name, "a");
        assert_eq!(doc.content, "body");
    }

    #[test]
    fn missing_front_matter_is_an_error() {
        assert!(parse::<Header>("# Just markdown\n").is_err());
    }
}
