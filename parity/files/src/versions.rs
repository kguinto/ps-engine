//! `parity/versions.toml`: which version of Showdown each game patch is checked against, and
//! the newest regulation played in it.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::{Repo, read};

/// The version of Showdown that a game patch is checked against.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Version {
    /// The full hash of its commit.
    pub commit: String,
    /// The newest regulation played in the patch.
    pub regulation: String,
}

/// The version for each game patch, oldest patch first.
#[derive(Clone, Debug)]
pub struct Versions(Vec<(String, Version)>);

impl Versions {
    /// Reads the file.
    ///
    /// # Errors
    ///
    /// If it can't be read, or has a patch or commit that can't be one.
    pub fn read(repo: &Repo) -> Result<Self, String> {
        Self::parse(&read(&repo.versions())?)
    }

    fn parse(text: &str) -> Result<Self, String> {
        let versions: BTreeMap<String, Version> =
            toml::from_str(text).map_err(|e| format!("versions.toml: {e}"))?;
        let mut versions: Vec<_> = versions.into_iter().collect();
        for (patch, Version { commit, .. }) in &versions {
            if date(patch).is_none() {
                return Err(format!("versions.toml: {patch:?} isn't a patch id"));
            }
            // It becomes part of a path and of a command, so be strict.
            if commit.len() != 40 || !commit.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(format!(
                    "versions.toml: {commit:?} isn't a full commit hash"
                ));
            }
        }
        // As text, 2026.12.2 would come before 2026.4.11.
        versions.sort_by_key(|(patch, _)| date(patch));
        Ok(Self(versions))
    }

    /// Every patch with its version, oldest first.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &Version)> {
        self.0.iter().map(|(patch, version)| (&**patch, version))
    }

    /// The commit for a patch, or for the newest one.
    ///
    /// # Errors
    ///
    /// If there's no such patch.
    pub fn commit(&self, patch: Option<&str>) -> Result<&str, String> {
        let found = match patch {
            None => self.0.last(),
            Some(patch) => self.0.iter().find(|(id, _)| id == patch),
        };
        found
            .map(|(_, version)| version.commit.as_str())
            .ok_or_else(|| {
                let known: Vec<_> = self.0.iter().map(|(id, _)| id.as_str()).collect();
                format!(
                    "no Showdown commit for patch {}; there are {}",
                    patch.unwrap_or("(newest)"),
                    known.join(", ")
                )
            })
    }
}

/// A patch id's year, month and day.
fn date(patch: &str) -> Option<[u16; 3]> {
    let parts: Vec<u16> = patch
        .split('.')
        .map(|part| part.parse().ok())
        .collect::<Option<_>>()?;
    parts.try_into().ok()
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    fn versions() -> Versions {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        Versions::read(&Repo::at(&root)).unwrap()
    }

    #[test]
    fn every_patch_is_listed_with_its_newest_regulation() {
        let patches: Vec<_> = ps_data::data()
            .patches
            .iter()
            .map(|p| {
                (
                    p.id.to_string(),
                    p.regulations.iter().max().unwrap().clone(),
                )
            })
            .collect();
        let versions = versions();
        let listed: Vec<_> = versions
            .iter()
            .map(|(patch, version)| (patch.to_owned(), version.regulation.clone()))
            .collect();
        assert_eq!(listed, patches);
    }

    #[test]
    fn the_newest_patch_uses_the_commit_ps_data_was_made_from() {
        let newest = &*ps_data::data().manifest.commit;
        assert_eq!(versions().commit(None), Ok(newest));
    }

    #[test]
    fn only_full_hashes_are_accepted() {
        let parse = |patch: &str, commit: &str| {
            Versions::parse(&format!(
                "[\"{patch}\"]\ncommit = \"{commit}\"\nregulation = \"M-A\""
            ))
        };
        let hash = "24c80eefdadc02bbcac1d3a3e69c9f89dad244f7";
        assert!(parse("2026.4.11", hash).is_ok());
        assert!(parse("april", hash).is_err());
        for commit in ["24c80ee", "../../../../../../../../../../../../tmp/x", ""] {
            assert!(parse("2026.4.11", commit).is_err());
        }
    }
}
