use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::core::{normalize_config, validate_app_path, validate_config};
use crate::types::{CodexProxyConfig, CollaborationDirection, CollaborationFlags, GuiClient};

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

#[derive(Clone)]
pub struct SettingsStore {
    file_path: PathBuf,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct StoredSettings {
    config: CodexProxyConfig,
    #[serde(skip_serializing_if = "Option::is_none")]
    selected_app_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    selected_antigravity_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    selected_devin_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    selected_agy_path: Option<String>,
    #[serde(default)]
    collaboration_enabled: bool,
    #[serde(default)]
    collaboration_direction: CollaborationDirection,
    #[serde(default)]
    collaboration_codex_to_agy: bool,
    #[serde(default)]
    collaboration_agy_to_codex: bool,
}

impl SettingsStore {
    pub fn new(app_data_dir: &Path) -> Self {
        Self {
            file_path: app_data_dir.join("codex-proxy-settings.json"),
        }
    }

    pub fn get_config(&self) -> CodexProxyConfig {
        self.read()
            .map(|settings| settings.config)
            .unwrap_or_default()
    }

    pub fn save_config(&self, mut config: CodexProxyConfig) -> Result<CodexProxyConfig, String> {
        normalize_config(&mut config)?;
        let current = self.read();
        self.write(&StoredSettings {
            config: config.clone(),
            selected_app_path: current
                .as_ref()
                .and_then(|settings| settings.selected_app_path.clone()),
            selected_antigravity_path: current
                .as_ref()
                .and_then(|settings| settings.selected_antigravity_path.clone()),
            selected_devin_path: current
                .as_ref()
                .and_then(|settings| settings.selected_devin_path.clone()),
            selected_agy_path: current
                .as_ref()
                .and_then(|settings| settings.selected_agy_path.clone()),
            collaboration_enabled: current
                .as_ref()
                .is_some_and(|settings| settings.resolved_flags().enabled()),
            collaboration_direction: current
                .as_ref()
                .map(StoredSettings::resolved_direction)
                .unwrap_or_default(),
            collaboration_codex_to_agy: current
                .as_ref()
                .is_some_and(|settings| settings.resolved_flags().codex_to_agy),
            collaboration_agy_to_codex: current
                .as_ref()
                .is_some_and(|settings| settings.resolved_flags().agy_to_codex),
        })?;
        Ok(config)
    }

    pub fn selected_app_path(&self) -> Option<String> {
        self.read().and_then(|settings| settings.selected_app_path)
    }

    pub fn selected_antigravity_path(&self) -> Option<String> {
        self.read()
            .and_then(|settings| settings.selected_antigravity_path)
    }

    pub fn selected_devin_path(&self) -> Option<String> {
        self.read()
            .and_then(|settings| settings.selected_devin_path)
    }

    pub fn selected_agy_path(&self) -> Option<String> {
        self.read().and_then(|settings| settings.selected_agy_path)
    }

    pub fn collaboration_flags(&self) -> CollaborationFlags {
        self.read()
            .map(|settings| settings.resolved_flags())
            .unwrap_or_default()
    }

    pub fn save_selected_agy_path(&self, value: &Path) -> Result<(), String> {
        if !value.is_absolute() {
            return Err("agy 路径必须是绝对路径。".into());
        }
        let mut settings = self.snapshot();
        settings.selected_agy_path = Some(value.to_string_lossy().into_owned());
        self.write(&settings)
    }

    pub fn set_collaboration_flags(&self, flags: CollaborationFlags) -> Result<(), String> {
        let mut settings = self.snapshot();
        settings.collaboration_codex_to_agy = flags.codex_to_agy;
        settings.collaboration_agy_to_codex = flags.agy_to_codex;
        settings.collaboration_enabled = flags.enabled();
        settings.collaboration_direction = if flags.codex_to_agy {
            CollaborationDirection::CodexToAgy
        } else if flags.agy_to_codex {
            CollaborationDirection::AgyToCodex
        } else {
            CollaborationDirection::Off
        };
        self.write(&settings)
    }

    pub fn save_selected_gui_path(&self, value: &Path, client: GuiClient) -> Result<(), String> {
        let selected = validate_app_path(value)?.to_string_lossy().into_owned();
        let mut settings = self.snapshot();
        match client {
            GuiClient::Codex => settings.selected_app_path = Some(selected),
            GuiClient::Antigravity => settings.selected_antigravity_path = Some(selected),
            GuiClient::Devin => settings.selected_devin_path = Some(selected),
        }
        self.write(&settings)
    }

    fn snapshot(&self) -> StoredSettings {
        self.read().unwrap_or(StoredSettings {
            config: self.get_config(),
            selected_app_path: None,
            selected_antigravity_path: None,
            selected_devin_path: None,
            selected_agy_path: None,
            collaboration_enabled: false,
            collaboration_direction: CollaborationDirection::Off,
            collaboration_codex_to_agy: false,
            collaboration_agy_to_codex: false,
        })
    }

    fn read(&self) -> Option<StoredSettings> {
        let text = fs::read_to_string(&self.file_path).ok()?;
        let mut settings: StoredSettings = serde_json::from_str(&text).ok()?;
        validate_config(&settings.config).ok()?;
        normalize_config(&mut settings.config).ok()?;
        if let Some(path) = settings.selected_app_path.as_deref() {
            validate_app_path(Path::new(path)).ok()?;
        }
        if let Some(path) = settings.selected_antigravity_path.as_deref() {
            validate_app_path(Path::new(path)).ok()?;
        }
        // A moved or uninstalled Devin app must not invalidate proxy settings.
        if settings
            .selected_devin_path
            .as_deref()
            .is_some_and(|path| validate_app_path(Path::new(path)).is_err())
        {
            settings.selected_devin_path = None;
        }
        if let Some(path) = settings.selected_agy_path.as_deref() {
            if !Path::new(path).is_absolute() {
                return None;
            }
        }
        Some(settings)
    }

    fn write(&self, settings: &StoredSettings) -> Result<(), String> {
        let parent = self
            .file_path
            .parent()
            .ok_or_else(|| "配置目录无效。".to_string())?;
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        #[cfg(unix)]
        fs::set_permissions(parent, fs::Permissions::from_mode(0o700))
            .map_err(|error| error.to_string())?;
        let temporary = self.file_path.with_extension("json.tmp");
        let text = format!(
            "{}\n",
            serde_json::to_string_pretty(settings).map_err(|error| error.to_string())?
        );
        // Create the file as 0600 from the start: it may hold the proxy password.
        let mut options = fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut file = options
            .open(&temporary)
            .map_err(|error| error.to_string())?;
        std::io::Write::write_all(&mut file, text.as_bytes()).map_err(|error| error.to_string())?;
        #[cfg(unix)]
        fs::set_permissions(&temporary, fs::Permissions::from_mode(0o600))
            .map_err(|error| error.to_string())?;
        fs::rename(temporary, &self.file_path).map_err(|error| error.to_string())
    }
}

impl StoredSettings {
    fn resolved_direction(&self) -> CollaborationDirection {
        let flags = self.resolved_flags();
        if flags.codex_to_agy {
            CollaborationDirection::CodexToAgy
        } else if flags.agy_to_codex {
            CollaborationDirection::AgyToCodex
        } else {
            CollaborationDirection::Off
        }
    }

    fn resolved_flags(&self) -> CollaborationFlags {
        if self.collaboration_codex_to_agy || self.collaboration_agy_to_codex {
            CollaborationFlags {
                codex_to_agy: self.collaboration_codex_to_agy,
                agy_to_codex: self.collaboration_agy_to_codex,
            }
        } else if self.collaboration_direction == CollaborationDirection::AgyToCodex {
            CollaborationFlags {
                codex_to_agy: false,
                agy_to_codex: true,
            }
        } else if self.collaboration_direction == CollaborationDirection::CodexToAgy
            || self.collaboration_enabled
        {
            CollaborationFlags {
                codex_to_agy: true,
                agy_to_codex: false,
            }
        } else {
            CollaborationFlags::default()
        }
    }
}
