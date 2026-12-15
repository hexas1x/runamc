//! Build the Java command line from a version JSON.

use std::collections::HashMap;
use std::path::PathBuf;

use anyhow::Result;

use crate::meta::rules::Features;
use crate::meta::version::VersionJson;
use crate::paths::RootPaths;

/// Everything the command builder needs.
pub struct LaunchOptions {
    pub java: PathBuf,
    pub version: VersionJson,
    pub root: RootPaths,
    pub instance_dir: PathBuf,
    pub username: String,
    pub uuid: String,
    pub access_token: String,
    pub classpath: Vec<PathBuf>,
    pub natives_dir: PathBuf,
    pub assets_index: String,
    pub features: Features,
    /// Window size for `--width`/`--height`; defaults to 854x480.
    pub resolution: Option<(u32, u32)>,
    /// Extra JVM flags appended after the ones from the version JSON
    /// (e.g. `-Xmx4G`). Later flags win, so memory goes here.
    pub jvm_args: Vec<String>,
}

/// A ready-to-spawn command.
pub struct LaunchCommand {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub game_dir: PathBuf,
}

impl LaunchCommand {
    pub fn build(options: &LaunchOptions) -> Result<Self> {
        let separator = if cfg!(windows) { ";" } else { ":" };
        let classpath = options
            .classpath
            .iter()
            .map(|path| path.to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join(separator);

        let vars = variables(options, &classpath, separator);

        let mut args = Vec::new();

        match &options.version.arguments {
            Some(arguments) => {
                for argument in &arguments.jvm {
                    for value in argument.expand(&options.features) {
                        args.push(substitute(&value, &vars));
                    }
                }
            }
            None => {
                args.push(format!(
                    "-Djava.library.path={}",
                    options.natives_dir.display()
                ));
                args.push("-cp".to_string());
                args.push(classpath.clone());
            }
        }

        for extra in &options.jvm_args {
            args.push(extra.clone());
        }

        args.push(options.version.main_class.clone());

        match &options.version.arguments {
            Some(arguments) => {
                for argument in &arguments.game {
                    for value in argument.expand(&options.features) {
                        args.push(substitute(&value, &vars));
                    }
                }
            }
            None => {
                if let Some(legacy) = &options.version.minecraft_arguments {
                    for token in legacy.split_whitespace() {
                        args.push(substitute(token, &vars));
                    }
                }
            }
        }

        Ok(Self {
            program: options.java.clone(),
            args,
            game_dir: options.instance_dir.clone(),
        })
    }
}

fn variables(
    options: &LaunchOptions,
    classpath: &str,
    separator: &str,
) -> HashMap<&'static str, String> {
    let mut vars = HashMap::new();
    vars.insert("auth_player_name", options.username.clone());
    vars.insert("auth_uuid", options.uuid.clone());
    vars.insert("auth_access_token", options.access_token.clone());
    vars.insert("user_type", "legacy".to_string());
    vars.insert("version_name", options.version.id.clone());
    vars.insert("version_type", options.version.kind.clone());
    vars.insert("game_directory", options.instance_dir.display().to_string());
    vars.insert(
        "assets_root",
        options.root.assets_dir().display().to_string(),
    );
    vars.insert("assets_index_name", options.assets_index.clone());
    vars.insert(
        "natives_directory",
        options.natives_dir.display().to_string(),
    );
    vars.insert("classpath", classpath.to_string());
    vars.insert("classpath_separator", separator.to_string());
    vars.insert(
        "library_directory",
        options.root.libraries_dir().display().to_string(),
    );
    vars.insert("launcher_name", "Runa".to_string());
    vars.insert("launcher_version", crate::VERSION.to_string());
    let (width, height) = options.resolution.unwrap_or((854, 480));
    vars.insert("resolution_width", width.to_string());
    vars.insert("resolution_height", height.to_string());
    vars.insert("userProperties", "{}".to_string());
    vars.insert(
        "clientid",
        crate::auth::offline::offline_uuid(&format!("client:{}", options.username)),
    );
    vars.insert("auth_xuid", String::new());
    vars.insert(
        "game_assets",
        options.root.assets_dir().display().to_string(),
    );
    vars.insert(
        "auth_session",
        format!("token:{}:{}", options.access_token, options.uuid),
    );
    vars
}

fn substitute(value: &str, vars: &HashMap<&str, String>) -> String {
    let mut out = value.to_string();
    for (key, replacement) in vars {
        let needle = format!("${{{key}}}");
        if out.contains(&needle) {
            out = out.replace(&needle, replacement);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn substitutes_known_placeholders() {
        let mut vars = HashMap::new();
        vars.insert("auth_player_name", "Steve".to_string());
        assert_eq!(
            substitute("--username ${auth_player_name}", &vars),
            "--username Steve"
        );
        assert_eq!(substitute("plain", &vars), "plain");
    }
}
