//! Library entries from a version JSON: maven coordinates, downloads, natives.

use std::collections::HashMap;

use serde::Deserialize;

use super::rules::{Env, Rules};

/// A downloadable file descriptor.
#[derive(Debug, Clone, Deserialize)]
pub struct Artifact {
    #[serde(default)]
    pub path: String,
    pub sha1: String,
    pub size: u64,
    pub url: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LibraryDownloads {
    #[serde(default)]
    pub artifact: Option<Artifact>,
    #[serde(default)]
    pub classifiers: Option<HashMap<String, Artifact>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Extract {
    #[serde(default)]
    pub exclude: Vec<String>,
}

/// One library dependency.
#[derive(Debug, Clone, Deserialize)]
pub struct Library {
    pub name: String,
    #[serde(default)]
    pub rules: Rules,
    #[serde(default)]
    pub downloads: Option<LibraryDownloads>,
    #[serde(default)]
    pub natives: Option<HashMap<String, String>>,
    #[serde(default)]
    pub extract: Option<Extract>,
}

impl Library {
    /// Whether this library applies on the given platform.
    pub fn is_allowed(&self, env: &Env, features: &super::rules::Features) -> bool {
        self.rules.allows(env, features)
    }

    /// `group:artifact:version[:classifier]` → path inside a maven repository.
    pub fn maven_path(&self) -> Option<String> {
        let mut parts = self.name.split(':');
        let group = parts.next()?;
        let artifact = parts.next()?;
        let version = parts.next()?;
        let classifier = parts.next();

        let file = match classifier {
            Some(classifier) => format!("{artifact}-{version}-{classifier}.jar"),
            None => format!("{artifact}-{version}.jar"),
        };

        Some(format!(
            "{}/{artifact}/{version}/{file}",
            group.replace('.', "/")
        ))
    }

    /// The native classifier key for this platform (`natives-linux`, …).
    pub fn native_classifier(&self, env: &Env) -> Option<String> {
        let natives = self.natives.as_ref()?;
        let raw = natives.get(env.os_name)?;
        Some(raw.replace("${arch}", env.arch_bits()))
    }

    /// The native jar download for this platform, if any.
    pub fn native_artifact(&self, env: &Env) -> Option<&Artifact> {
        let classifier = self.native_classifier(env)?;
        self.downloads
            .as_ref()?
            .classifiers
            .as_ref()?
            .get(&classifier)
    }

    /// The main jar download, if the manifest provides one.
    pub fn artifact(&self) -> Option<&Artifact> {
        self.downloads.as_ref()?.artifact.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn library(name: &str) -> Library {
        serde_json::from_str(&format!(r#"{{"name":"{name}"}}"#)).unwrap()
    }

    #[test]
    fn maven_path_matches_coordinates() {
        assert_eq!(
            library("org.lwjgl:lwjgl:3.3.3").maven_path().as_deref(),
            Some("org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3.jar")
        );
    }

    #[test]
    fn maven_path_with_classifier() {
        assert_eq!(
            library("org.lwjgl:lwjgl:3.3.3:natives-linux")
                .maven_path()
                .as_deref(),
            Some("org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3-natives-linux.jar")
        );
    }
}
