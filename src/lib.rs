// SPDX-License-Identifier: GPL-3.0-or-later
//! SigmaOS install-scripts - SigmaOS install scripts management and execution.
#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallScriptError {
    EmptyName,
    EmptyContent,
    ScriptNotFound(String),
}

impl fmt::Display for InstallScriptError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyName => write!(f, "script name must not be empty"),
            Self::EmptyContent => write!(f, "script content must not be empty"),
            Self::ScriptNotFound(s) => write!(f, "script not found: {s}"),
        }
    }
}

impl std::error::Error for InstallScriptError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScriptPhase {
    PreInstall,
    PostInstall,
    PreRemove,
    PostRemove,
    Upgrade,
}

impl ScriptPhase {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::PreInstall => "pre-install",
            Self::PostInstall => "post-install",
            Self::PreRemove => "pre-remove",
            Self::PostRemove => "post-remove",
            Self::Upgrade => "upgrade",
        }
    }
}

impl std::str::FromStr for ScriptPhase {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "pre-install" => Ok(Self::PreInstall),
            "post-install" => Ok(Self::PostInstall),
            "pre-remove" => Ok(Self::PreRemove),
            "post-remove" => Ok(Self::PostRemove),
            "upgrade" => Ok(Self::Upgrade),
            _ => Err(format!("invalid phase: {s}")),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallScript {
    pub name: String,
    pub phase: ScriptPhase,
    pub content: String,
    pub description: String,
}

impl InstallScript {
    pub fn new(
        name: impl Into<String>,
        phase: ScriptPhase,
        content: impl Into<String>,
    ) -> Result<Self, InstallScriptError> {
        let name = name.into();
        let content = content.into();
        if name.is_empty() {
            return Err(InstallScriptError::EmptyName);
        }
        if content.is_empty() {
            return Err(InstallScriptError::EmptyContent);
        }
        Ok(Self {
            name,
            phase,
            content,
            description: String::new(),
        })
    }

    pub fn with_description(mut self, description: impl Into<String>) -> Self {
        self.description = description.into();
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScriptRegistry {
    pub scripts: BTreeMap<String, InstallScript>,
}

impl ScriptRegistry {
    pub fn new() -> Self {
        Self {
            scripts: BTreeMap::new(),
        }
    }

    pub fn add_script(&mut self, script: InstallScript) -> Result<(), InstallScriptError> {
        self.scripts.insert(script.name.clone(), script);
        Ok(())
    }

    pub fn remove_script(&mut self, name: &str) -> Result<InstallScript, InstallScriptError> {
        self.scripts
            .remove(name)
            .ok_or_else(|| InstallScriptError::ScriptNotFound(name.to_string()))
    }

    pub fn get_script(&self, name: &str) -> Option<&InstallScript> {
        self.scripts.get(name)
    }

    pub fn list_by_phase(&self, phase: ScriptPhase) -> Vec<&InstallScript> {
        self.scripts.values().filter(|s| s.phase == phase).collect()
    }

    pub fn list_all(&self) -> Vec<&InstallScript> {
        self.scripts.values().collect()
    }

    pub fn state_path() -> PathBuf {
        if let Ok(p) = std::env::var("SIGMAOS_ARCH_INSTALLSCRIPTS_FILE") {
            return PathBuf::from(p);
        }
        let base = std::env::var("XDG_STATE_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|_| {
                let mut p = std::env::var("HOME")
                    .map(PathBuf::from)
                    .unwrap_or_else(|_| PathBuf::from("/tmp"));
                p.push(".local/state");
                p
            });
        base.join("sigmaos/install-scripts.json")
    }

    pub fn save_to(&self, path: &PathBuf) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        // Atomic write via sibling temp file + rename; owner-only mode —
        // script registry must not be world-writable state.
        let mut tmp = path.clone().into_os_string();
        tmp.push(".tmp");
        let tmp = PathBuf::from(tmp);
        std::fs::write(&tmp, json).map_err(|e| e.to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600))
                .map_err(|e| e.to_string())?;
        }
        std::fs::rename(&tmp, path).map_err(|e| e.to_string())
    }

    pub fn load_from(path: &PathBuf) -> Result<Self, String> {
        if !path.exists() {
            return Ok(Self::new());
        }
        let json = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        serde_json::from_str(&json).map_err(|e| e.to_string())
    }

    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    pub fn from_json(s: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(s)
    }
}

impl Default for ScriptRegistry {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_registry() {
        let registry = ScriptRegistry::new();
        assert_eq!(registry.scripts.len(), 0);
    }

    #[test]
    fn test_add_script() {
        let mut registry = ScriptRegistry::new();
        let script =
            InstallScript::new("test", ScriptPhase::PostInstall, "#!/bin/bash\necho test").unwrap();
        registry.add_script(script).unwrap();
        assert_eq!(registry.scripts.len(), 1);
    }

    #[test]
    fn test_empty_name_rejected() {
        let script = InstallScript::new("", ScriptPhase::PostInstall, "#!/bin/bash");
        assert!(script.is_err());
    }

    #[test]
    fn test_empty_content_rejected() {
        let script = InstallScript::new("test", ScriptPhase::PostInstall, "");
        assert!(script.is_err());
    }

    #[test]
    fn test_list_by_phase() {
        let mut registry = ScriptRegistry::new();
        let script1 = InstallScript::new("test1", ScriptPhase::PostInstall, "#!/bin/bash").unwrap();
        let script2 = InstallScript::new("test2", ScriptPhase::PreInstall, "#!/bin/bash").unwrap();
        registry.add_script(script1).unwrap();
        registry.add_script(script2).unwrap();
        let post_install = registry.list_by_phase(ScriptPhase::PostInstall);
        assert_eq!(post_install.len(), 1);
    }

    #[test]
    fn test_remove_script() {
        let mut registry = ScriptRegistry::new();
        let script = InstallScript::new("test", ScriptPhase::PostInstall, "#!/bin/bash").unwrap();
        registry.add_script(script).unwrap();
        registry.remove_script("test").unwrap();
        assert_eq!(registry.scripts.len(), 0);
    }

    #[test]
    fn test_persistence() {
        let mut registry = ScriptRegistry::new();
        let script = InstallScript::new("test", ScriptPhase::PostInstall, "#!/bin/bash").unwrap();
        registry.add_script(script).unwrap();
        let path = PathBuf::from("/tmp/test-install-scripts.json");
        registry.save_to(&path).unwrap();
        let registry2 = ScriptRegistry::load_from(&path).unwrap();
        assert_eq!(registry2.scripts.len(), 1);
        std::fs::remove_file(path).ok();
    }
}
