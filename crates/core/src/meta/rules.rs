//! Rule evaluation for libraries and arguments (`rules` blocks).

use std::collections::HashMap;

use serde::Deserialize;

/// Runtime facts used to evaluate rules.
#[derive(Debug, Clone)]
pub struct Env {
    pub os_name: &'static str,
    pub os_arch: &'static str,
}

impl Env {
    /// The host platform, mapped to Mojang's naming (`osx` for macOS).
    pub fn current() -> Self {
        let os_name = match std::env::consts::OS {
            "macos" => "osx",
            other => other,
        };
        Self {
            os_name,
            os_arch: std::env::consts::ARCH,
        }
    }

    /// `32` or `64`, for `${arch}` substitution in native classifiers.
    pub fn arch_bits(&self) -> &'static str {
        match self.os_arch {
            "x86" | "arm" | "x86_32" => "32",
            _ => "64",
        }
    }
}

/// The set of `features` flags (all false by default for a plain launch).
#[derive(Debug, Clone, Default)]
pub struct Features {
    values: HashMap<String, bool>,
}

impl Features {
    /// No special features enabled.
    pub fn none() -> Self {
        Self::default()
    }

    pub fn get(&self, key: &str) -> bool {
        self.values.get(key).copied().unwrap_or(false)
    }

    pub fn set(&mut self, key: impl Into<String>, value: bool) {
        self.values.insert(key.into(), value);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RuleAction {
    Allow,
    Disallow,
}

#[derive(Debug, Clone, Deserialize)]
pub struct OsRule {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub arch: Option<String>,
    #[serde(default)]
    pub version: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Rule {
    pub action: RuleAction,
    #[serde(default)]
    pub os: Option<OsRule>,
    #[serde(default)]
    pub features: Option<HashMap<String, bool>>,
}

impl Rule {
    fn matches(&self, env: &Env, features: &Features) -> bool {
        if let Some(os) = &self.os {
            if let Some(name) = &os.name
                && name != env.os_name
            {
                return false;
            }
            if let Some(arch) = &os.arch
                && arch != env.os_arch
            {
                return false;
            }
            // `os.version` is a regex; ignored for now (no OS version source).
        }

        if let Some(required) = &self.features {
            for (key, expected) in required {
                if features.get(key) != *expected {
                    return false;
                }
            }
        }

        true
    }
}

/// A list of rules, deserialized transparently from a JSON array.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(transparent)]
pub struct Rules(pub Vec<Rule>);

impl Rules {
    /// An empty rule list allows everything; otherwise the last matching rule wins.
    pub fn allows(&self, env: &Env, features: &Features) -> bool {
        if self.0.is_empty() {
            return true;
        }

        let mut allowed = false;
        for rule in &self.0 {
            if rule.matches(env, features) {
                allowed = rule.action == RuleAction::Allow;
            }
        }
        allowed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn linux() -> Env {
        Env {
            os_name: "linux",
            os_arch: "x86_64",
        }
    }

    #[test]
    fn empty_rules_allow_everything() {
        let rules = Rules::default();
        assert!(rules.allows(&linux(), &Features::none()));
    }

    #[test]
    fn last_matching_rule_wins() {
        let rules: Rules = serde_json::from_str(
            r#"[{"action":"allow"},{"action":"disallow","os":{"name":"linux"}}]"#,
        )
        .unwrap();

        assert!(!rules.allows(&linux(), &Features::none()));
        assert!(rules.allows(
            &Env {
                os_name: "windows",
                os_arch: "x86_64"
            },
            &Features::none()
        ));
    }

    #[test]
    fn feature_gate_is_respected() {
        let rules: Rules =
            serde_json::from_str(r#"[{"action":"allow","features":{"is_demo_user":true}}]"#)
                .unwrap();

        assert!(!rules.allows(&linux(), &Features::none()));

        let mut features = Features::none();
        features.set("is_demo_user", true);
        assert!(rules.allows(&linux(), &features));
    }
}
