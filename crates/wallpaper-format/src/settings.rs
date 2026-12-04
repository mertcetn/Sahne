use std::collections::BTreeSet;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::manifest::{is_valid_fps, is_valid_id, is_valid_name};
use crate::{MAX_ENTRIES, MAX_PACKAGE_BYTES, Package, RelativePath};

pub const SETTINGS_FORMAT_VERSION: u32 = 1;
pub const MAX_SETTINGS_BYTES: usize = 256 * 1024;
pub const MAX_LIBRARY_ENTRIES: usize = 512;
pub const DEFAULT_DECODED_IMAGE_BYTES: usize = 128 * 1024 * 1024;
pub const MAX_DECODED_IMAGE_BYTES_CAP: usize = 256 * 1024 * 1024;
pub const MIN_WORKER_MEMORY_MIB: u32 = 64;
pub const DEFAULT_WORKER_MEMORY_MIB: u32 = 512;
pub const MAX_WORKER_MEMORY_MIB: u32 = 2048;
pub const MIN_WORKER_CPU_PERCENT: u8 = 5;
pub const DEFAULT_WORKER_CPU_PERCENT: u8 = 25;
pub const MAX_WORKER_CPU_PERCENT: u8 = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsErrorCode {
    SettingsTooLarge,
    InvalidJson,
    UnsupportedVersion,
    InvalidId,
    InvalidName,
    InvalidPath,
    InvalidFps,
    InvalidBudget,
    DuplicateWallpaperId,
    UnknownSelectedWallpaper,
    LibraryFull,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsError {
    pub code: SettingsErrorCode,
    pub field: Option<&'static str>,
    pub line_column: Option<(usize, usize)>,
}

impl SettingsError {
    fn new(code: SettingsErrorCode, field: Option<&'static str>) -> Self {
        Self {
            code,
            field,
            line_column: None,
        }
    }

    fn with_line_column(code: SettingsErrorCode, line_column: (usize, usize)) -> Self {
        Self {
            code,
            field: None,
            line_column: Some(line_column),
        }
    }
}

impl fmt::Display for SettingsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self.code)?;
        if let Some(field) = self.field {
            write!(f, " (field: {field})")?;
        }
        if let Some((line, column)) = self.line_column {
            write!(f, " at {line}:{column}")?;
        }
        Ok(())
    }
}

impl std::error::Error for SettingsError {}

/// Multi-monitor layout mode for active wallpapers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MultiMonitorMode {
    #[default]
    Repeat,
    Span,
}

/// User-adjustable resource limits enforced across intake and rendering workers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ResourceBudget {
    pub max_package_bytes: usize,
    pub max_decoded_image_bytes: usize,
    pub max_worker_memory_mib: u32,
    pub max_worker_cpu_percent: u8,
    pub max_fps: u16,
}

impl Default for ResourceBudget {
    fn default() -> Self {
        Self {
            max_package_bytes: MAX_PACKAGE_BYTES,
            max_decoded_image_bytes: DEFAULT_DECODED_IMAGE_BYTES,
            max_worker_memory_mib: DEFAULT_WORKER_MEMORY_MIB,
            max_worker_cpu_percent: DEFAULT_WORKER_CPU_PERCENT,
            max_fps: 60,
        }
    }
}

impl ResourceBudget {
    /// Validates all budget bounds without mutating or clamping values.
    pub fn validate(&self) -> Result<(), SettingsError> {
        if self.max_package_bytes == 0 || self.max_package_bytes > MAX_PACKAGE_BYTES {
            return Err(SettingsError::new(
                SettingsErrorCode::InvalidBudget,
                Some("maxPackageBytes"),
            ));
        }
        if self.max_decoded_image_bytes == 0
            || self.max_decoded_image_bytes > MAX_DECODED_IMAGE_BYTES_CAP
        {
            return Err(SettingsError::new(
                SettingsErrorCode::InvalidBudget,
                Some("maxDecodedImageBytes"),
            ));
        }
        if !(MIN_WORKER_MEMORY_MIB..=MAX_WORKER_MEMORY_MIB).contains(&self.max_worker_memory_mib) {
            return Err(SettingsError::new(
                SettingsErrorCode::InvalidBudget,
                Some("maxWorkerMemoryMib"),
            ));
        }
        if !(MIN_WORKER_CPU_PERCENT..=MAX_WORKER_CPU_PERCENT).contains(&self.max_worker_cpu_percent)
        {
            return Err(SettingsError::new(
                SettingsErrorCode::InvalidBudget,
                Some("maxWorkerCpuPercent"),
            ));
        }
        if !is_valid_fps(self.max_fps) {
            return Err(SettingsError::new(
                SettingsErrorCode::InvalidFps,
                Some("maxFps"),
            ));
        }
        Ok(())
    }
}

/// Metadata for an installed/validated wallpaper entry in the user's library.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct WallpaperEntry {
    pub id: String,
    pub name: String,
    pub package_path: String,
    pub has_script: bool,
    pub preferred_fps: u16,
    pub content_bytes: usize,
    pub entry_count: usize,
}

impl WallpaperEntry {
    /// Builds and validates a library entry from a validated in-memory `Package`.
    pub fn from_package(package: &Package, package_path: &str) -> Result<Self, SettingsError> {
        let entry = Self {
            id: package.manifest().id().to_owned(),
            name: package.manifest().name().to_owned(),
            package_path: package_path.to_owned(),
            has_script: package.manifest().script().is_some(),
            preferred_fps: package.manifest().preferred_fps(),
            content_bytes: package.files().map(|file| file.bytes().len()).sum(),
            entry_count: package.files().len(),
        };
        entry.validate()?;
        Ok(entry)
    }

    pub fn validate(&self) -> Result<(), SettingsError> {
        if !is_valid_id(&self.id) {
            return Err(SettingsError::new(SettingsErrorCode::InvalidId, Some("id")));
        }
        if !is_valid_name(&self.name) {
            return Err(SettingsError::new(
                SettingsErrorCode::InvalidName,
                Some("name"),
            ));
        }
        RelativePath::parse(&self.package_path)
            .map_err(|_| SettingsError::new(SettingsErrorCode::InvalidPath, Some("packagePath")))?;
        if !is_valid_fps(self.preferred_fps) {
            return Err(SettingsError::new(
                SettingsErrorCode::InvalidFps,
                Some("preferredFps"),
            ));
        }
        if self.content_bytes == 0 || self.content_bytes > MAX_PACKAGE_BYTES {
            return Err(SettingsError::new(
                SettingsErrorCode::InvalidBudget,
                Some("contentBytes"),
            ));
        }
        if self.entry_count == 0 || self.entry_count > MAX_ENTRIES {
            return Err(SettingsError::new(
                SettingsErrorCode::InvalidBudget,
                Some("entryCount"),
            ));
        }
        Ok(())
    }
}

/// Versioned user settings and wallpaper library index.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct UserSettings {
    pub format_version: u32,
    pub selected_wallpaper_id: Option<String>,
    pub multi_monitor_mode: MultiMonitorMode,
    pub resource_budget: ResourceBudget,
    pub library: Vec<WallpaperEntry>,
}

impl Default for UserSettings {
    fn default() -> Self {
        Self {
            format_version: SETTINGS_FORMAT_VERSION,
            selected_wallpaper_id: None,
            multi_monitor_mode: MultiMonitorMode::default(),
            resource_budget: ResourceBudget::default(),
            library: Vec::new(),
        }
    }
}

impl UserSettings {
    /// Parses and validates a bounded JSON settings document.
    pub fn parse(bytes: &[u8]) -> Result<Self, SettingsError> {
        if bytes.len() > MAX_SETTINGS_BYTES {
            return Err(SettingsError::new(
                SettingsErrorCode::SettingsTooLarge,
                None,
            ));
        }
        let settings: Self = serde_json::from_slice(bytes).map_err(|err| {
            SettingsError::with_line_column(
                SettingsErrorCode::InvalidJson,
                (err.line(), err.column()),
            )
        })?;
        settings.validate()?;
        Ok(settings)
    }

    /// Validates all settings, budgets, library entries, and the selected wallpaper reference.
    pub fn validate(&self) -> Result<(), SettingsError> {
        if self.format_version != SETTINGS_FORMAT_VERSION {
            return Err(SettingsError::new(
                SettingsErrorCode::UnsupportedVersion,
                Some("formatVersion"),
            ));
        }
        self.resource_budget.validate()?;
        if self.library.len() > MAX_LIBRARY_ENTRIES {
            return Err(SettingsError::new(
                SettingsErrorCode::LibraryFull,
                Some("library"),
            ));
        }
        let mut seen_ids = BTreeSet::new();
        for entry in &self.library {
            entry.validate()?;
            if !seen_ids.insert(entry.id.as_str()) {
                return Err(SettingsError::new(
                    SettingsErrorCode::DuplicateWallpaperId,
                    Some("id"),
                ));
            }
        }
        if let Some(selected_id) = &self.selected_wallpaper_id {
            if !is_valid_id(selected_id) {
                return Err(SettingsError::new(
                    SettingsErrorCode::InvalidId,
                    Some("selectedWallpaperId"),
                ));
            }
            if !seen_ids.contains(selected_id.as_str()) {
                return Err(SettingsError::new(
                    SettingsErrorCode::UnknownSelectedWallpaper,
                    Some("selectedWallpaperId"),
                ));
            }
        }
        Ok(())
    }

    /// Validates and serializes settings to formatted JSON.
    pub fn to_json_pretty(&self) -> Result<String, SettingsError> {
        self.validate()?;
        let json = serde_json::to_string_pretty(self)
            .map_err(|_| SettingsError::new(SettingsErrorCode::InvalidJson, None))?;
        if json.len() > MAX_SETTINGS_BYTES {
            return Err(SettingsError::new(
                SettingsErrorCode::SettingsTooLarge,
                None,
            ));
        }
        Ok(json)
    }

    /// Adds a new wallpaper entry or updates an existing entry with the same ID.
    pub fn upsert_wallpaper(&mut self, entry: WallpaperEntry) -> Result<(), SettingsError> {
        entry.validate()?;
        if let Some(existing) = self.library.iter_mut().find(|item| item.id == entry.id) {
            *existing = entry;
            return Ok(());
        }
        if self.library.len() >= MAX_LIBRARY_ENTRIES {
            return Err(SettingsError::new(
                SettingsErrorCode::LibraryFull,
                Some("library"),
            ));
        }
        self.library.push(entry);
        Ok(())
    }

    /// Selects an existing wallpaper by ID, or clears the active selection when `None`.
    pub fn select_wallpaper(&mut self, id: Option<&str>) -> Result<(), SettingsError> {
        let Some(id) = id else {
            self.selected_wallpaper_id = None;
            return Ok(());
        };
        if !is_valid_id(id) {
            return Err(SettingsError::new(
                SettingsErrorCode::InvalidId,
                Some("selectedWallpaperId"),
            ));
        }
        if !self.library.iter().any(|entry| entry.id == id) {
            return Err(SettingsError::new(
                SettingsErrorCode::UnknownSelectedWallpaper,
                Some("selectedWallpaperId"),
            ));
        }
        self.selected_wallpaper_id = Some(id.to_owned());
        Ok(())
    }

    /// Removes a wallpaper by ID and clears the selection if it was active.
    pub fn remove_wallpaper(&mut self, id: &str) -> Result<bool, SettingsError> {
        if !is_valid_id(id) {
            return Err(SettingsError::new(SettingsErrorCode::InvalidId, Some("id")));
        }
        let before = self.library.len();
        self.library.retain(|entry| entry.id != id);
        let removed = self.library.len() != before;
        if removed && self.selected_wallpaper_id.as_deref() == Some(id) {
            self.selected_wallpaper_id = None;
        }
        Ok(removed)
    }

    /// Returns the currently selected wallpaper entry, if any.
    pub fn selected_wallpaper(&self) -> Option<&WallpaperEntry> {
        let selected_id = self.selected_wallpaper_id.as_deref()?;
        self.library.iter().find(|entry| entry.id == selected_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_entry(id: &str) -> WallpaperEntry {
        WallpaperEntry {
            id: id.to_owned(),
            name: "Aurora Borealis".to_owned(),
            package_path: format!("wallpapers/{id}"),
            has_script: false,
            preferred_fps: 30,
            content_bytes: 2048,
            entry_count: 3,
        }
    }

    #[test]
    fn default_settings_roundtrip() {
        let settings = UserSettings::default();
        let json = settings
            .to_json_pretty()
            .expect("serialize default settings");
        let parsed = UserSettings::parse(json.as_bytes()).expect("parse default settings");
        assert_eq!(parsed, settings);
    }

    #[test]
    fn upsert_select_and_remove_wallpaper() {
        let mut settings = UserSettings::default();
        settings
            .upsert_wallpaper(sample_entry("aurora"))
            .expect("upsert aurora");
        settings
            .select_wallpaper(Some("aurora"))
            .expect("select aurora");
        assert_eq!(
            settings.selected_wallpaper().map(|entry| entry.id.as_str()),
            Some("aurora")
        );

        assert!(settings.remove_wallpaper("aurora").expect("remove aurora"));
        assert_eq!(settings.selected_wallpaper_id, None);
    }

    #[test]
    fn rejects_unknown_fields_and_bad_versions() {
        let unknown_field = br#"{"formatVersion":1,"selectedWallpaperId":null,"multiMonitorMode":"repeat","resourceBudget":{"maxPackageBytes":1024,"maxDecodedImageBytes":1024,"maxWorkerMemoryMib":256,"maxWorkerCpuPercent":25,"maxFps":30},"library":[],"extra":true}"#;
        let err = UserSettings::parse(unknown_field).expect_err("unknown field must fail");
        assert_eq!(err.code, SettingsErrorCode::InvalidJson);

        let bad_version = UserSettings {
            format_version: 99,
            ..Default::default()
        };
        assert_eq!(
            bad_version.validate().expect_err("bad version").code,
            SettingsErrorCode::UnsupportedVersion
        );
    }

    #[test]
    fn rejects_invalid_budgets_duplicates_and_missing_selection() {
        let mut settings = UserSettings::default();
        settings.resource_budget.max_worker_memory_mib = 16;
        assert_eq!(
            settings.validate().expect_err("low memory budget").code,
            SettingsErrorCode::InvalidBudget
        );

        let mut dup = UserSettings::default();
        dup.library.push(sample_entry("aurora"));
        dup.library.push(sample_entry("aurora"));
        assert_eq!(
            dup.validate().expect_err("duplicate id").code,
            SettingsErrorCode::DuplicateWallpaperId
        );

        let mut missing = UserSettings::default();
        let err = missing
            .select_wallpaper(Some("missing"))
            .expect_err("missing wallpaper");
        assert_eq!(err.code, SettingsErrorCode::UnknownSelectedWallpaper);
    }

    #[test]
    fn rejects_oversized_settings_document() {
        let oversized = vec![b' '; MAX_SETTINGS_BYTES + 1];
        let err = UserSettings::parse(&oversized).expect_err("oversized document");
        assert_eq!(err.code, SettingsErrorCode::SettingsTooLarge);
    }

    #[test]
    fn builds_library_entry_from_validated_package() {
        let manifest = br#"{"formatVersion":1,"apiVersion":1,"id":"aurora","name":"Aurora","entry":"index.html","preferredFps":30,"permissions":[]}"#;
        let package = Package::from_entries(vec![
            ("manifest.json".to_owned(), manifest.to_vec()),
            ("index.html".to_owned(), b"<html></html>".to_vec()),
        ])
        .expect("valid package");
        let entry = WallpaperEntry::from_package(&package, "wallpapers/aurora")
            .expect("entry from package");
        assert_eq!(entry.id, "aurora");
        assert_eq!(entry.entry_count, 2);
        assert_eq!(entry.content_bytes, manifest.len() + b"<html></html>".len());
        assert!(!entry.has_script);
    }
}
