/****************************************************************************
**
** This file is part of the KAI project.
**
** SPDX-FileCopyrightText: 2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
**
** SPDX-License-Identifier: MIT
**
****************************************************************************/
use crate::kaicore::prompt::text::{Input, Password};
use crate::kaicore::utils;

use git2::{Cred, CredentialType, FetchOptions, RemoteCallbacks, Repository, build::RepoBuilder};
use nu_ansi_term::Color::Green;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use url::Url;

/// The repository type with implications on cache and ownership of the files on disk.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum RepoType {
    /// Added via a git URL. Kai caches the repository in a local clone that it keeps
    /// up-to-date and removes when the user removes the source from Kai.
    GitClone,
    /// Added via a local path. Kai never clones or owns this directory — it references it
    /// in place and must never delete it or treat it as its own copy.
    LocalLink,
}

impl RepoType {
    pub fn owns_local_source_dir(&self) -> bool {
        *self == RepoType::GitClone
    }
}

/// `git@host:user/repo.git` : We need to parse if it's a git url
fn is_scp_like(input: &str) -> bool {
    match input.split_once(':') {
        Some((before, _)) => before.contains('@') && !before.contains('/'),
        None => false,
    }
}

pub fn classify_url(input: &str) -> RepoType {
    match Url::parse(input) {
        // On windows we have a letter.
        Ok(url) if url.scheme() == "file" || url.scheme().len() == 1 => RepoType::LocalLink,
        Ok(_) => RepoType::GitClone,
        Err(_) if is_scp_like(input) => RepoType::GitClone,
        Err(_) => RepoType::LocalLink,
    }
}

/// Renders `url` for the user. `file://` URLs are shown as their plain filesystem path,
/// so percent-encoded characters (`%20` for a space, ...) never leak into the output.
pub fn display_url(url: &Url) -> String {
    if url.scheme() == "file"
        && let Ok(path) = url.to_file_path()
    {
        return path.display().to_string();
    }
    url.to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Repo {
    pub path: PathBuf,
    pub url: Url,
    // Older configurations could store an unnamed repository.
    #[serde(default)]
    pub name: String,
    pub enabled: bool,
    pub repo_type: RepoType,
}

impl Repo {
    /// Build an enabled local repository pointing to `path`.
    #[cfg(test)]
    pub fn local_link(path: &std::path::Path) -> Self {
        Repo {
            path: path.to_path_buf(),
            url: Url::from_file_path(path.canonicalize().unwrap_or(path.to_path_buf())).unwrap(),
            name: "local".to_string(),
            enabled: true,
            repo_type: RepoType::LocalLink,
        }
    }

    pub fn clone_repository(&self) -> Result<(), git2::Error> {
        let git_config = git2::Config::open_default()?;
        let path_existed_before_clone = self.path.exists();
        match clone_with_callbacks(self.url.as_str(), &self.path, &git_config, false) {
            Ok(()) => Ok(()),
            Err(error) if error.code() == git2::ErrorCode::Auth => {
                if !path_existed_before_clone && self.path.exists() {
                    let _ = std::fs::remove_dir_all(&self.path);
                }
                clone_with_callbacks(self.url.as_str(), &self.path, &git_config, true)
            }
            Err(error) => Err(error),
        }
    }

    pub fn update_repository(&self) -> std::io::Result<()> {
        let repo = Repository::open(&self.path)
            .map_err(|e| std::io::Error::other(format!("Failed to open repository: {e}")))?;
        let mut remote = repo
            .find_remote("origin")
            .map_err(|e| std::io::Error::other(format!("Failed to find remote: {e}")))?;
        let branches = repo
            .branches(None)
            .map_err(|e| std::io::Error::other(format!("Failed to list branches: {e}")))?;

        // Find the default branch name if it is "main" or "master".
        let main_branch_name = branches
            .filter_map(|b| b.ok())
            .find_map(|(branch, _)| match branch.name().ok().flatten() {
                Some("main") => Some("main"),
                Some("master") => Some("master"),
                _ => None,
            });
        let Some(main_branch_name) = main_branch_name else {
            println!(
                "{} {} does not have a 'main' or 'master' branch. Skipping update.",
                Green.paint("Repository"),
                self.path.display()
            );
            return Err(std::io::Error::other(format!(
                "Repository {} does not have a 'main' or 'master' branch.",
                self.path.display()
            )));
        };
        remote
            .fetch(&[main_branch_name], None, None)
            .map_err(|e| std::io::Error::other(format!("Failed to fetch: {e}")))?;
        Ok(())
    }
}

fn clone_with_callbacks(
    url: &str,
    path: &Path,
    git_config: &git2::Config,
    interactive: bool,
) -> Result<(), git2::Error> {
    let mut prompted_for_username = false;
    let mut prompted_for_ssh_key = false;
    let mut prompted_for_userpass = false;
    let mut cached_username: Option<String> = None;
    let mut cached_ssh_key: Option<(String, PathBuf, Option<String>)> = None;
    let mut cached_userpass: Option<(String, String)> = None;
    let mut callbacks = RemoteCallbacks::new();
    callbacks.credentials(move |url, username_from_url, allowed_types| {
        if !interactive
            && let Ok(cred) = Cred::credential_helper(git_config, url, username_from_url)
        {
            return Ok(cred);
        }

        if allowed_types.contains(CredentialType::USERNAME) {
            if let Some(username) = username_from_url {
                cached_username = Some(username.to_string());
                if let Ok(cred) = Cred::username(username) {
                    return Ok(cred);
                }
            }

            if let Some(username) = &cached_username
                && let Ok(cred) = Cred::username(username)
            {
                return Ok(cred);
            }

            if interactive && !prompted_for_username {
                prompted_for_username = true;
                let username: String = Input::new("Git username:")
                    .default_input(cached_username.as_deref().unwrap_or("git"))
                    .interact()
                    .map_err(|_| git2::Error::from_str("Authentication canceled by user"))?;
                cached_username = Some(username);

                if let Some(username) = &cached_username {
                    return Cred::username(username);
                }
            }
        }

        if allowed_types.contains(CredentialType::SSH_KEY) {
            if let Some((username, private_key_path, passphrase)) = &cached_ssh_key {
                return Cred::ssh_key(
                    username,
                    None,
                    Path::new(private_key_path),
                    passphrase.as_deref(),
                );
            }

            if interactive && !prompted_for_ssh_key {
                prompted_for_ssh_key = true;
                let default_username = cached_username
                    .clone()
                    .or_else(|| username_from_url.map(ToString::to_string))
                    .unwrap_or_else(|| "git".to_string());
                let username = if let Some(username) = &cached_username {
                    username.clone()
                } else {
                    let prompted_username: String = Input::new("Git SSH username:")
                        .default_input(&default_username)
                        .interact()
                        .map_err(|_| git2::Error::from_str("Authentication canceled by user"))?;
                    cached_username = Some(prompted_username.clone());
                    prompted_username
                };
                let private_key_path =
                    utils::input_path("SSH private key path:", Some("~/.ssh/id_rsa"))
                        .map_err(|_| git2::Error::from_str("Authentication canceled by user"))?;
                let passphrase = Password::new("SSH key passphrase (leave empty if none):")
                    .required(false)
                    .interact()
                    .map_err(|_| git2::Error::from_str("Authentication canceled by user"))?;

                let passphrase = if passphrase.is_empty() {
                    None
                } else {
                    Some(passphrase)
                };
                let private_key_path = utils::expand_tilde_path(&private_key_path);
                cached_ssh_key = Some((username, private_key_path, passphrase));

                if let Some((username, private_key_path, passphrase)) = &cached_ssh_key {
                    return Cred::ssh_key(
                        username,
                        None,
                        Path::new(private_key_path),
                        passphrase.as_deref(),
                    );
                }
            }

            let ssh_username = cached_username
                .as_deref()
                .or(username_from_url)
                .unwrap_or("git");
            if let Ok(cred) = Cred::ssh_key_from_agent(ssh_username) {
                return Ok(cred);
            }
        }

        if allowed_types.contains(CredentialType::USER_PASS_PLAINTEXT) {
            if let Some((username, password)) = &cached_userpass {
                return Cred::userpass_plaintext(username, password);
            }

            if interactive && !prompted_for_userpass {
                prompted_for_userpass = true;
                let default_username = cached_username
                    .clone()
                    .or_else(|| username_from_url.map(ToString::to_string))
                    .unwrap_or_else(|| "git".to_string());
                let username = if let Some(username) = &cached_username {
                    username.clone()
                } else {
                    let prompted_username: String = Input::new("Git username:")
                        .default_input(&default_username)
                        .interact()
                        .map_err(|_| git2::Error::from_str("Authentication canceled by user"))?;
                    cached_username = Some(prompted_username.clone());
                    prompted_username
                };
                let password = Password::new("Git password or token:")
                    .interact()
                    .map_err(|_| git2::Error::from_str("Authentication canceled by user"))?;
                cached_userpass = Some((username, password));

                if let Some((username, password)) = &cached_userpass {
                    return Cred::userpass_plaintext(username, password);
                }
            }
        }

        if !interactive
            && allowed_types.contains(CredentialType::DEFAULT)
            && let Ok(cred) = Cred::default()
        {
            return Ok(cred);
        }

        Err(git2::Error::from_str(
            "Authentication failed: no supported credential source found",
        ))
    });

    let mut fetch_options = FetchOptions::new();
    fetch_options.remote_callbacks(callbacks);

    let mut builder = RepoBuilder::new();
    builder.fetch_options(fetch_options);
    builder.clone(url, path).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deserialize_repository_without_name() {
        let repo: Repo = toml::from_str(
            "path = \"/tmp/repo\"\nurl = \"https://example.com/repo.git\"\nenabled = true\nrepo_type = \"GitClone\"\n",
        )
        .expect("an unnamed repository from an older configuration must still load");
        assert!(repo.name.is_empty());
        assert_eq!(repo.repo_type, RepoType::GitClone);
    }

    #[cfg(unix)]
    #[test]
    fn display_url_shows_file_urls_as_plain_paths() {
        let url = Url::from_file_path("/opt/travail/qtc skills").unwrap();
        assert_eq!(url.as_str(), "file:///opt/travail/qtc%20skills");
        assert_eq!(display_url(&url), "/opt/travail/qtc skills");
    }

    #[test]
    fn display_url_leaves_remote_urls_untouched() {
        let url = Url::parse("https://example.com/some%20repo.git").unwrap();
        assert_eq!(display_url(&url), "https://example.com/some%20repo.git");
    }

    #[test]
    fn classify_url_check() {
        let mut str = "/home/kde/foo/";
        assert_eq!(classify_url(str), RepoType::LocalLink);

        str = "file:///home/kde/foo/";
        assert_eq!(classify_url(str), RepoType::LocalLink);

        str = "C:/home/kde/foo/";
        assert_eq!(classify_url(str), RepoType::LocalLink);

        str = "https://github.com/narnaud/git-loom.git";
        assert_eq!(classify_url(str), RepoType::GitClone);

        str = "ssh://git@invent.kde.org/frameworks/kservice.git";
        assert_eq!(classify_url(str), RepoType::GitClone);

        str = "ssh://codereview.qt-project.org/qt/qtbase.git";
        assert_eq!(classify_url(str), RepoType::GitClone);

        str = "github-kde:foo/tunecall.git";
        assert_eq!(classify_url(str), RepoType::GitClone);

        str = "git@host:user/repo.git";
        assert_eq!(classify_url(str), RepoType::GitClone);
    }
}
