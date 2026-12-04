use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};

use wallpaper_format::{
    ActionableReport, MAX_SETTINGS_BYTES, MultiMonitorMode, UserSettings, recommended_budget,
};

/// Safe host controller for `wallpaper-tray`, managing `UserSettings` persistence and
/// spawning/stopping the isolated `wallpaper-preview` process.
pub struct TrayAppState {
    settings_path: PathBuf,
    settings: UserSettings,
    status_line: String,
    preview_child: Option<Child>,
}

impl TrayAppState {
    /// Loads settings from `settings_path` or initializes hardware-informed defaults if absent.
    pub fn load_or_init(settings_path: PathBuf) -> Self {
        match read_bounded_settings(&settings_path) {
            Ok(Some(settings)) => {
                let status_line = format!(
                    "Loaded {} wallpaper(s) from settings.",
                    settings.library.len()
                );
                Self {
                    settings_path,
                    settings,
                    status_line,
                    preview_child: None,
                }
            }
            Ok(None) => {
                let settings = default_settings_for_host();
                let status_line = match save_settings_file(&settings_path, &settings) {
                    Ok(()) => "Initialized default settings.".to_owned(),
                    Err(err) => format!("Using in-memory defaults (save failed: {err})"),
                };
                Self {
                    settings_path,
                    settings,
                    status_line,
                    preview_child: None,
                }
            }
            Err(report) => Self {
                settings_path,
                settings: default_settings_for_host(),
                status_line: report,
                preview_child: None,
            },
        }
    }

    pub fn settings(&self) -> &UserSettings {
        &self.settings
    }

    pub fn status_line(&self) -> &str {
        &self.status_line
    }

    pub fn library_labels(&self) -> Vec<String> {
        self.settings
            .library
            .iter()
            .map(|entry| {
                let kind = if entry.has_script { "script" } else { "static" };
                format!(
                    "{} [{}] ({}, {} FPS)",
                    entry.name, entry.id, kind, entry.preferred_fps
                )
            })
            .collect()
    }

    pub fn selected_index(&self) -> Option<usize> {
        let selected_id = self.settings.selected_wallpaper_id.as_deref()?;
        self.settings
            .library
            .iter()
            .position(|entry| entry.id == selected_id)
    }

    pub fn budget_summary(&self) -> String {
        let b = &self.settings.resource_budget;
        format!(
            "Resource Budget: Worker RAM <= {} MiB | Decoded Images <= {} MiB | CPU <= {}% | FPS <= {}",
            b.max_worker_memory_mib,
            b.max_decoded_image_bytes / (1024 * 1024),
            b.max_worker_cpu_percent,
            b.max_fps
        )
    }

    pub fn select_by_index(&mut self, index: Option<usize>) -> String {
        let target_id = match index {
            Some(idx) => match self.settings.library.get(idx) {
                Some(entry) => Some(entry.id.clone()),
                None => {
                    self.status_line = "Selected index is out of range.".to_owned();
                    return self.status_line.clone();
                }
            },
            None => None,
        };
        if let Err(err) = self.settings.select_wallpaper(target_id.as_deref()) {
            self.status_line = ActionableReport::from(&err).to_string();
            return self.status_line.clone();
        }
        match save_settings_file(&self.settings_path, &self.settings) {
            Ok(()) => {
                self.status_line = match target_id {
                    Some(id) => format!("Saved active wallpaper '{id}'."),
                    None => "Cleared active wallpaper selection.".to_owned(),
                };
            }
            Err(err) => {
                self.status_line = format!("Selection failed to save: {err}");
            }
        }
        self.status_line.clone()
    }

    pub fn set_multi_monitor_mode(&mut self, span: bool) -> String {
        self.settings.multi_monitor_mode = if span {
            MultiMonitorMode::Span
        } else {
            MultiMonitorMode::Repeat
        };
        match save_settings_file(&self.settings_path, &self.settings) {
            Ok(()) => {
                self.status_line = format!(
                    "Saved multi-monitor mode: {:?}.",
                    self.settings.multi_monitor_mode
                );
            }
            Err(err) => {
                self.status_line = format!("Failed to save monitor mode: {err}");
            }
        }
        self.status_line.clone()
    }

    pub fn reload(&mut self) -> String {
        match read_bounded_settings(&self.settings_path) {
            Ok(Some(settings)) => {
                self.settings = settings;
                self.status_line = format!(
                    "Reloaded {} wallpaper(s) from settings.",
                    self.settings.library.len()
                );
            }
            Ok(None) => {
                self.status_line = "Settings file does not exist yet.".to_owned();
            }
            Err(report) => {
                self.status_line = report;
            }
        }
        self.status_line.clone()
    }

    pub fn is_preview_running(&mut self) -> bool {
        if let Some(child) = &mut self.preview_child {
            match child.try_wait() {
                Ok(None) => true,
                Ok(Some(_)) | Err(_) => {
                    self.preview_child = None;
                    false
                }
            }
        } else {
            false
        }
    }

    pub fn start_preview(&mut self) -> String {
        if self.is_preview_running() {
            self.status_line = "Desktop preview is already running.".to_owned();
            return self.status_line.clone();
        }
        let preview_exe = find_sibling_preview_exe();
        let mut cmd = Command::new(&preview_exe);
        cmd.args(["--desktop", "--example", "groups-effects"]);
        match cmd.spawn() {
            Ok(child) => {
                self.preview_child = Some(child);
                self.status_line = "Started isolated desktop preview.".to_owned();
            }
            Err(err) => {
                self.status_line =
                    format!("Could not start preview ({}): {err}", preview_exe.display());
            }
        }
        self.status_line.clone()
    }

    pub fn stop_preview(&mut self) -> String {
        if let Some(mut child) = self.preview_child.take() {
            let _ = child.kill();
            let _ = child.wait();
            self.status_line = "Stopped desktop preview.".to_owned();
        } else {
            self.status_line = "Desktop preview is not running.".to_owned();
        }
        self.status_line.clone()
    }
}

impl Drop for TrayAppState {
    fn drop(&mut self) {
        if let Some(mut child) = self.preview_child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn find_sibling_preview_exe() -> PathBuf {
    if let Ok(current) = std::env::current_exe()
        && let Some(dir) = current.parent()
    {
        let sibling = dir.join(if cfg!(windows) {
            "wallpaper-preview.exe"
        } else {
            "wallpaper-preview"
        });
        if sibling.exists() {
            return sibling;
        }
    }
    PathBuf::from("wallpaper-preview")
}

fn default_settings_for_host() -> UserSettings {
    #[cfg(windows)]
    let budget = {
        let profile = wallpaper_platform::hardware_info::query_hardware_profile(4096);
        recommended_budget(&profile)
    };
    #[cfg(not(windows))]
    let budget = recommended_budget(&wallpaper_format::HardwareProfile::default());

    UserSettings {
        resource_budget: budget,
        ..UserSettings::default()
    }
}

fn read_bounded_settings(path: &Path) -> Result<Option<UserSettings>, String> {
    if !path.exists() {
        return Ok(None);
    }
    let file = File::open(path).map_err(|err| format!("Failed to open settings: {err}"))?;
    let mut bytes = Vec::new();
    file.take((MAX_SETTINGS_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|err| format!("Failed to read settings: {err}"))?;
    UserSettings::parse(&bytes)
        .map(Some)
        .map_err(|err| ActionableReport::from(&err).to_string())
}

fn save_settings_file(path: &Path, settings: &UserSettings) -> std::io::Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    let json = settings
        .to_json_pretty()
        .map_err(|err| std::io::Error::other(ActionableReport::from(&err).to_string()))?;
    fs::write(path, json.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};
    use wallpaper_format::WallpaperEntry;

    fn temp_settings_path(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        std::env::temp_dir().join(format!(
            "sahne_tray_{tag}_{}_{nanos}.json",
            std::process::id()
        ))
    }

    #[test]
    fn loads_defaults_selects_wallpaper_and_switches_monitor_mode() {
        let path = temp_settings_path("state");
        let mut state = TrayAppState::load_or_init(path.clone());
        assert!(path.exists());
        assert!(state.library_labels().is_empty());

        let mut settings = state.settings().clone();
        settings
            .upsert_wallpaper(WallpaperEntry {
                id: "aurora".to_owned(),
                name: "Aurora".to_owned(),
                package_path: "wallpapers/aurora".to_owned(),
                has_script: false,
                preferred_fps: 60,
                content_bytes: 2048,
                entry_count: 2,
            })
            .expect("upsert");
        save_settings_file(&path, &settings).expect("save");

        state.reload();
        assert_eq!(state.library_labels().len(), 1);
        state.select_by_index(Some(0));
        assert_eq!(state.selected_index(), Some(0));

        state.set_multi_monitor_mode(true);
        assert_eq!(state.settings().multi_monitor_mode, MultiMonitorMode::Span);

        let _ = fs::remove_file(path);
    }
}
