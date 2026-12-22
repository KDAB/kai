// SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
//
// SPDX-License-Identifier: MIT

use log::debug;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use toml::value::{Date, Datetime, Offset, Time};

use crate::kaicore::deploytype::DeployType;
use crate::kaicore::tooltype::ToolType;
use crate::kaicore::utils;

/// One item kai installed in a tool folder, for one tool.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManifestEntry {
    /// What was installed, depending on `kind`: the file name inside `agents/` or
    /// `commands/` (`reviewer.md`), the folder name inside `skills/` (`example`),
    /// or the name of the managed block in the tool's instruction file (`rules`).
    pub name: String,
    /// Name of the source repository, empty for repositories saved without one.
    pub repository_name: String,
    /// Last time the item was deployed or updated (UTC).
    pub installed_at: Datetime,
    /// Tool the item was installed for. Several tools can share a folder.
    pub tool_type: ToolType,
    pub kind: DeployType,
}

impl ManifestEntry {
    /// Path of the item relative to its tool folder, or the instruction name
    /// for an instruction block.
    pub fn display_path(&self) -> String {
        match self.kind {
            DeployType::Instruction => format!("instruction '{}'", self.name),
            kind => format!("{}/{}", kind.path_str(), self.name),
        }
    }
}

/// Format version written by this build and the only one `Manifest::load` accepts.
const MANIFEST_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Manifest {
    pub version: u32,
    pub files: Vec<ManifestEntry>,
}

impl ManifestEntry {
    pub fn new(
        name: String,
        repository_name: String,
        tool_type: ToolType,
        kind: DeployType,
    ) -> Self {
        ManifestEntry {
            name,
            repository_name,
            installed_at: now_utc(),
            tool_type,
            kind,
        }
    }

    /// Entry for a file deployed at `relative_path` inside a tool folder, such as
    /// `agents/reviewer.md` or `skills/example/SKILL.md`. A skill entry names its
    /// folder, any other entry names the file. `None` when the path is not in a
    /// deploy folder.
    pub fn from_deployed_file(
        relative_path: &Path,
        repository_name: String,
        tool_type: ToolType,
    ) -> Option<Self> {
        let mut components = relative_path.components();
        let folder = components.next()?.as_os_str();
        let kind = *DeployType::all()
            .iter()
            .find(|kind| folder == kind.path_str())?;
        let name = if kind == DeployType::Skill {
            components.next()?.as_os_str()
        } else {
            relative_path.file_name()?
        };
        Some(Self::new(
            name.to_string_lossy().into_owned(),
            repository_name,
            tool_type,
            kind,
        ))
    }
}

/// Current UTC time as a TOML offset date-time (second precision).
fn now_utc() -> Datetime {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default();
    datetime_from_unix(secs)
}

/// Convert seconds since the Unix epoch to a UTC `Datetime`
/// (civil-from-days algorithm by Howard Hinnant).
fn datetime_from_unix(secs: u64) -> Datetime {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;

    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u8;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u8;
    let year = (yoe + era * 400 + i64::from(month <= 2)) as u16;

    Datetime {
        date: Some(Date { year, month, day }),
        time: Some(Time {
            hour: (rem / 3_600) as u8,
            minute: (rem % 3_600 / 60) as u8,
            second: Some((rem % 60) as u8),
            nanosecond: None,
        }),
        offset: Some(Offset::Z),
    }
}

impl Manifest {
    pub fn new() -> Self {
        Manifest {
            version: MANIFEST_VERSION,
            files: Vec::new(),
        }
    }
    pub fn path(destination_path: &Path) -> PathBuf {
        destination_path.join(Self::manifest_name())
    }

    /// Read the manifest stored in `destination_path`, or `None` when nothing
    /// has been installed there yet.
    pub fn load(destination_path: &Path) -> io::Result<Option<Self>> {
        let manifest_path = Self::path(destination_path);
        debug!("Loading manifest from: {}", manifest_path.display());

        let contents = match fs::read_to_string(&manifest_path) {
            Ok(contents) => contents,
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(err) => return Err(err),
        };

        let manifest: Self = toml::from_str(&contents)
            .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err.to_string()))?;

        // for the moment we refuse new version
        if manifest.version > MANIFEST_VERSION {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "unsupported manifest version {} in {} (expected {MANIFEST_VERSION})",
                    manifest.version,
                    manifest_path.display()
                ),
            ));
        }
        Ok(Some(manifest))
    }

    pub fn save(&self, destination_path: &Path) -> io::Result<()> {
        utils::create_folder(destination_path)?;

        let content = toml::to_string_pretty(&self)
            .map_err(|error| io::Error::other(format!("toml serialization error: {error}")))?;

        fs::write(Self::path(destination_path), content)
    }

    /// Tools having at least one item in this manifest, in [`ToolType::all`] order.
    pub fn tools(&self) -> Vec<ToolType> {
        ToolType::all()
            .iter()
            .copied()
            .filter(|tool| self.files.iter().any(|e| e.tool_type == *tool))
            .collect()
    }

    /// Add `entries`, replacing any previous entry with the same name, kind and tool.
    pub fn merge(&mut self, entries: Vec<ManifestEntry>) {
        for entry in entries {
            self.files.retain(|e| {
                !(e.name == entry.name && e.kind == entry.kind && e.tool_type == entry.tool_type)
            });
            self.files.push(entry);
        }
    }

    /// Record items rewritten by an update. A tool folder can be shared (`.claude`
    /// by Claude and OpenCode), so an item already listed keeps the tools it was
    /// installed for and only gets a new date and repository. An unknown item is
    /// added as is.
    pub fn refresh(&mut self, entries: Vec<ManifestEntry>) {
        for entry in entries {
            let mut known = false;
            for existing in self
                .files
                .iter_mut()
                .filter(|e| e.name == entry.name && e.kind == entry.kind)
            {
                existing.installed_at = entry.installed_at;
                existing.repository_name = entry.repository_name.clone();
                known = true;
            }
            if !known {
                self.files.push(entry);
            }
        }
    }

    /// Record that the skill folder `old` was replaced by the skill folder `new`:
    /// every tool that listed `old` lists `new` instead.
    pub fn rename_skill(&mut self, old: &str, new: &str) {
        let is_skill =
            |e: &ManifestEntry, name: &str| e.kind == DeployType::Skill && e.name == name;
        let already_listed: Vec<ToolType> = self
            .files
            .iter()
            .filter(|e| is_skill(e, new))
            .map(|e| e.tool_type)
            .collect();
        self.files.retain_mut(|e| {
            if !is_skill(e, old) {
                return true;
            }
            if already_listed.contains(&e.tool_type) {
                return false;
            }
            e.name = new.to_string();
            true
        });
    }

    /// Load the manifest of `destination_path` (or start a new one), merge
    /// `entries` into it and write it back. Does nothing when `entries` is empty.
    pub fn record(destination_path: &Path, entries: Vec<ManifestEntry>) -> io::Result<()> {
        if entries.is_empty() {
            return Ok(());
        }
        Self::apply_on_disk(destination_path, |manifest| manifest.merge(entries))
    }

    /// Like [`Manifest::record`], for an update: `renamed_skills` lists the
    /// `(old, new)` folder names of replaced skills, see
    /// [`Manifest::rename_skill`], and `entries` the items rewritten, see
    /// [`Manifest::refresh`].
    pub fn record_update(
        destination_path: &Path,
        entries: Vec<ManifestEntry>,
        renamed_skills: &[(String, String)],
    ) -> io::Result<()> {
        if entries.is_empty() && renamed_skills.is_empty() {
            return Ok(());
        }
        Self::apply_on_disk(destination_path, |manifest| {
            for (old, new) in renamed_skills {
                manifest.rename_skill(old, new);
            }
            manifest.refresh(entries);
        })
    }

    fn apply_on_disk(destination_path: &Path, apply: impl FnOnce(&mut Self)) -> io::Result<()> {
        let mut manifest = Self::load(destination_path)?.unwrap_or_else(Self::new);
        apply(&mut manifest);
        manifest.save(destination_path)
    }

    fn manifest_name() -> &'static str {
        "kai-manifest.toml"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_toml_round_trip() {
        let mut manifest = Manifest::new();
        assert_eq!(manifest.version, 1);
        manifest.files.push(ManifestEntry {
            name: "SKILL.md".to_string(),
            repository_name: "kdab".to_string(),
            installed_at: "2026-11-03T10:00:00Z".parse().unwrap(),
            tool_type: ToolType::OpenCode,
            kind: DeployType::Skill,
        });

        let serialized = toml::to_string(&manifest).unwrap();
        assert!(serialized.contains("tool_type = \"opencode\""));
        assert!(serialized.contains("kind = \"skill\""));

        let deserialized: Manifest = toml::from_str(&serialized).unwrap();
        assert_eq!(deserialized, manifest);
    }

    #[test]
    fn load_missing_manifest_returns_none() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(Manifest::load(dir.path()).unwrap(), None);
    }

    #[test]
    fn save_then_load() {
        let dir = tempfile::tempdir().unwrap();
        let destination = dir.path().join(".claude");
        let mut manifest = Manifest::new();
        manifest.files.push(ManifestEntry {
            name: "review.toml".to_string(),
            repository_name: "kdab".to_string(),
            installed_at: "2026-11-03T10:00:00Z".parse().unwrap(),
            tool_type: ToolType::Claude,
            kind: DeployType::Command,
        });

        manifest.save(&destination).unwrap();
        assert!(Manifest::path(&destination).is_file());
        assert_eq!(Manifest::load(&destination).unwrap(), Some(manifest));
    }

    #[test]
    fn datetime_from_unix_epoch_and_known_date() {
        assert_eq!(
            datetime_from_unix(0),
            "1970-01-01T00:00:00Z".parse::<Datetime>().unwrap()
        );
        assert_eq!(
            datetime_from_unix(1_793_786_400),
            "2026-11-04T10:00:00Z".parse::<Datetime>().unwrap()
        );
        assert_eq!(
            datetime_from_unix(951_825_599),
            "2000-02-29T11:59:59Z".parse::<Datetime>().unwrap()
        );
    }

    #[test]
    fn merge_replaces_same_entry() {
        let mut manifest = Manifest::new();
        let entry = ManifestEntry::new(
            "review.md".to_string(),
            "kdab".to_string(),
            ToolType::Claude,
            DeployType::Agent,
        );
        manifest.merge(vec![entry.clone()]);
        let mut other_repo = entry.clone();
        other_repo.repository_name = "other".to_string();
        manifest.merge(vec![other_repo.clone()]);
        assert_eq!(manifest.files, vec![other_repo]);

        let mut gemini = entry;
        gemini.tool_type = ToolType::Gemini;
        manifest.merge(vec![gemini]);
        assert_eq!(manifest.files.len(), 2);
    }

    #[test]
    fn record_creates_then_updates_manifest() {
        let dir = tempfile::tempdir().unwrap();
        Manifest::record(dir.path(), Vec::new()).unwrap();
        assert!(!Manifest::path(dir.path()).exists());

        let entry = |name: &str| {
            ManifestEntry::new(
                name.to_string(),
                "kdab".to_string(),
                ToolType::Claude,
                DeployType::Skill,
            )
        };
        Manifest::record(dir.path(), vec![entry("a")]).unwrap();
        Manifest::record(dir.path(), vec![entry("b"), entry("a")]).unwrap();
        let names: Vec<_> = Manifest::load(dir.path())
            .unwrap()
            .unwrap()
            .files
            .into_iter()
            .map(|e| e.name)
            .collect();
        assert_eq!(names, vec!["b", "a"]);
    }

    #[test]
    fn load_invalid_manifest_fails() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(Manifest::path(dir.path()), "version = \"not a number\"").unwrap();
        let err = Manifest::load(dir.path()).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
    }

    #[test]
    fn load_unsupported_version_fails() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(Manifest::path(dir.path()), "version = 2\nfiles = []\n").unwrap();
        let err = Manifest::load(dir.path()).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
        assert!(err.to_string().contains("unsupported manifest version 2"));
    }

    #[test]
    fn refresh_keeps_the_tools_an_item_was_installed_for() {
        let entry = |name: &str, tool_type, date: &str| ManifestEntry {
            name: name.to_string(),
            repository_name: "old".to_string(),
            installed_at: date.parse().unwrap(),
            tool_type,
            kind: DeployType::Skill,
        };
        let mut manifest = Manifest::new();
        manifest.files = vec![entry("shared", ToolType::OpenCode, "2026-01-01T00:00:00Z")];

        // An update of `.claude` runs as Claude, the folder's first tool.
        let mut updated = entry("shared", ToolType::Claude, "2026-11-04T00:00:00Z");
        updated.repository_name = "kdab".to_string();
        manifest.refresh(vec![
            updated,
            entry("new", ToolType::Claude, "2026-11-04T00:00:00Z"),
        ]);

        assert_eq!(manifest.files.len(), 2);
        assert_eq!(manifest.files[0].tool_type, ToolType::OpenCode);
        assert_eq!(manifest.files[0].repository_name, "kdab");
        assert_eq!(
            manifest.files[0].installed_at,
            "2026-11-04T00:00:00Z".parse().unwrap()
        );
        assert_eq!(manifest.files[1].name, "new");
        assert_eq!(manifest.tools(), vec![ToolType::Claude, ToolType::OpenCode]);
    }

    #[test]
    fn display_path_by_kind() {
        let entry = |name: &str, kind| {
            ManifestEntry::new(name.into(), String::new(), ToolType::Claude, kind)
        };
        assert_eq!(
            entry("reviewer.md", DeployType::Agent).display_path(),
            "agents/reviewer.md"
        );
        assert_eq!(
            entry("example", DeployType::Skill).display_path(),
            "skills/example"
        );
        assert_eq!(
            entry("rules", DeployType::Instruction).display_path(),
            "instruction 'rules'"
        );
    }

    #[test]
    fn entry_from_deployed_file() {
        let entry = |path: &str| {
            ManifestEntry::from_deployed_file(Path::new(path), "kdab".into(), ToolType::Claude)
                .map(|e| (e.name, e.kind))
        };
        assert_eq!(
            entry("agents/reviewer.md"),
            Some(("reviewer.md".into(), DeployType::Agent))
        );
        assert_eq!(
            entry("commands/push.toml"),
            Some(("push.toml".into(), DeployType::Command))
        );
        assert_eq!(
            entry("skills/example/scripts/run.sh"),
            Some(("example".into(), DeployType::Skill))
        );
        assert_eq!(entry("settings.json"), None);
        assert_eq!(entry("skills"), None);
    }
}
