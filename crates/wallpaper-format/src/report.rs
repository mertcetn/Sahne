use std::fmt;

use crate::settings::{SettingsError, SettingsErrorCode};
use crate::{Diagnostic, ErrorCode};

/// High-level classification for user-facing error reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorCategory {
    PackageStructure,
    ManifestValidation,
    ResourceBudget,
    SettingsValidation,
    Selection,
}

impl fmt::Display for ErrorCategory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PackageStructure => write!(f, "Package structure"),
            Self::ManifestValidation => write!(f, "Manifest validation"),
            Self::ResourceBudget => write!(f, "Resource budget"),
            Self::SettingsValidation => write!(f, "Settings validation"),
            Self::Selection => write!(f, "Wallpaper selection"),
        }
    }
}

/// Structured, actionable error report that avoids echoing untrusted input text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionableReport {
    pub category: ErrorCategory,
    pub code: &'static str,
    pub summary: &'static str,
    pub location: Option<String>,
    pub remediation: &'static str,
}

impl ActionableReport {
    pub fn from_diagnostic(diagnostic: &Diagnostic) -> Self {
        let (category, code, summary, remediation) = match diagnostic.code {
            ErrorCode::BudgetExceeded => (
                ErrorCategory::ResourceBudget,
                "BudgetExceeded",
                "The wallpaper package exceeds the allowed file count, file size, or total size budget.",
                "Reduce package size or entry count within the active limits (64 MiB total, 16 MiB per file, 1024 entries).",
            ),
            ErrorCode::InvalidPath => (
                ErrorCategory::PackageStructure,
                "InvalidPath",
                "A package entry or manifest reference uses an invalid relative path.",
                "Use slash-separated ASCII relative paths without '..', trailing dots, or reserved Windows device names.",
            ),
            ErrorCode::CaseCollision => (
                ErrorCategory::PackageStructure,
                "CaseCollision",
                "Two package entries differ only by ASCII letter case.",
                "Rename one of the colliding entries so every path is unique even on case-insensitive filesystems.",
            ),
            ErrorCode::PathConflict => (
                ErrorCategory::PackageStructure,
                "PathConflict",
                "A file path conflicts with a directory prefix or duplicate entry in the package.",
                "Ensure every entry has a unique path and no file shares the exact path of a parent directory.",
            ),
            ErrorCode::MissingManifest => (
                ErrorCategory::PackageStructure,
                "MissingManifest",
                "The package does not contain a top-level manifest.json file.",
                "Add a valid manifest.json file at the root of the wallpaper package.",
            ),
            ErrorCode::ManifestSyntax => (
                ErrorCategory::ManifestValidation,
                "ManifestSyntax",
                "manifest.json is not valid JSON.",
                "Fix the JSON syntax error at the reported line and column.",
            ),
            ErrorCode::ManifestSchema => (
                ErrorCategory::ManifestValidation,
                "ManifestSchema",
                "manifest.json contains an unknown field, missing required field, or wrong value type.",
                "Check manifest.json against the v1 schema (formatVersion, apiVersion, id, name, entry, optional script, preferredFps).",
            ),
            ErrorCode::InvalidUtf8 => (
                ErrorCategory::PackageStructure,
                "InvalidUtf8",
                "A text file or manifest in the package is not valid UTF-8.",
                "Re-save manifest.json, HTML, CSS, and script files using UTF-8 encoding without invalid byte sequences.",
            ),
            ErrorCode::UnsupportedVersion => (
                ErrorCategory::ManifestValidation,
                "UnsupportedVersion",
                "manifest.json specifies an unsupported formatVersion or apiVersion.",
                "Set formatVersion and apiVersion to 1.",
            ),
            ErrorCode::InvalidId => (
                ErrorCategory::ManifestValidation,
                "InvalidId",
                "The wallpaper id in manifest.json does not meet identifier rules.",
                "Use 1-128 lowercase ASCII letters, digits, '.', '_', or '-', starting with an alphanumeric character.",
            ),
            ErrorCode::InvalidName => (
                ErrorCategory::ManifestValidation,
                "InvalidName",
                "The wallpaper name in manifest.json is empty, too long, or contains control characters.",
                "Provide a non-empty display name up to 256 characters with no control characters.",
            ),
            ErrorCode::InvalidFps => (
                ErrorCategory::ManifestValidation,
                "InvalidFps",
                "preferredFps in manifest.json is outside the supported range.",
                "Set preferredFps to an integer between 1 and 60.",
            ),
            ErrorCode::MissingSource => (
                ErrorCategory::PackageStructure,
                "MissingSource",
                "manifest.json references an entry or script file that is missing from the package.",
                "Verify that the 'entry' (and optional 'script') path exists inside the package with exact matching case.",
            ),
            ErrorCode::SourceType => (
                ErrorCategory::PackageStructure,
                "SourceType",
                "A referenced source file has an unsupported file extension or role.",
                "Ensure 'entry' points to a .html file and optional 'script' points to a .js file.",
            ),
        };

        Self {
            category,
            code,
            summary,
            location: format_location(
                diagnostic.entry_index,
                diagnostic.line_column,
                diagnostic.field,
            ),
            remediation,
        }
    }

    pub fn from_settings_error(error: &SettingsError) -> Self {
        let (category, code, summary, remediation) = match error.code {
            SettingsErrorCode::SettingsTooLarge => (
                ErrorCategory::SettingsValidation,
                "SettingsTooLarge",
                "The settings file exceeds the 256 KiB safety limit.",
                "Reduce the settings file size or remove unused wallpaper library entries.",
            ),
            SettingsErrorCode::InvalidJson => (
                ErrorCategory::SettingsValidation,
                "InvalidJson",
                "The settings file is not valid JSON or contains an unexpected field.",
                "Fix the JSON syntax or schema mismatch at the reported location.",
            ),
            SettingsErrorCode::UnsupportedVersion => (
                ErrorCategory::SettingsValidation,
                "UnsupportedVersion",
                "The settings file uses an unsupported formatVersion.",
                "Set formatVersion to 1 or re-initialize the settings file.",
            ),
            SettingsErrorCode::InvalidId => (
                ErrorCategory::SettingsValidation,
                "InvalidId",
                "A wallpaper identifier in settings does not meet identifier rules.",
                "Use 1-128 lowercase ASCII letters, digits, '.', '_', or '-', starting with an alphanumeric character.",
            ),
            SettingsErrorCode::InvalidName => (
                ErrorCategory::SettingsValidation,
                "InvalidName",
                "A wallpaper display name in settings is empty, too long, or contains control characters.",
                "Provide a non-empty name up to 256 characters with no control characters.",
            ),
            SettingsErrorCode::InvalidPath => (
                ErrorCategory::SettingsValidation,
                "InvalidPath",
                "A wallpaper packagePath in settings is not a safe relative path.",
                "Store a slash-separated relative path inside the wallpaper library without '..' or drive prefixes.",
            ),
            SettingsErrorCode::InvalidFps => (
                ErrorCategory::ResourceBudget,
                "InvalidFps",
                "An FPS limit in settings is outside the supported 1-60 range.",
                "Set maxFps and preferredFps between 1 and 60.",
            ),
            SettingsErrorCode::InvalidBudget => (
                ErrorCategory::ResourceBudget,
                "InvalidBudget",
                "One of the resource budget limits is zero or outside the supported bounds.",
                "Adjust resourceBudget values within allowed bounds (memory 64-2048 MiB, CPU 5-100%, package <= 64 MiB, decoded images <= 256 MiB).",
            ),
            SettingsErrorCode::DuplicateWallpaperId => (
                ErrorCategory::SettingsValidation,
                "DuplicateWallpaperId",
                "The wallpaper library contains duplicate entries with the same id.",
                "Remove duplicate wallpaper entries so each library item has a unique id.",
            ),
            SettingsErrorCode::UnknownSelectedWallpaper => (
                ErrorCategory::Selection,
                "UnknownSelectedWallpaper",
                "The selected wallpaper id does not match any entry in the library.",
                "Select an installed wallpaper id from the library or clear selectedWallpaperId.",
            ),
            SettingsErrorCode::LibraryFull => (
                ErrorCategory::SettingsValidation,
                "LibraryFull",
                "The wallpaper library has reached its maximum capacity of 512 entries.",
                "Remove unused wallpapers from the library before importing new ones.",
            ),
        };

        Self {
            category,
            code,
            summary,
            location: format_location(None, error.line_column, error.field),
            remediation,
        }
    }
}

impl From<&Diagnostic> for ActionableReport {
    fn from(value: &Diagnostic) -> Self {
        Self::from_diagnostic(value)
    }
}

impl From<&SettingsError> for ActionableReport {
    fn from(value: &SettingsError) -> Self {
        Self::from_settings_error(value)
    }
}

impl fmt::Display for ActionableReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "[{} / {}] {}", self.category, self.code, self.summary)?;
        if let Some(location) = &self.location {
            writeln!(f, "Location: {location}")?;
        }
        write!(f, "Fix: {}", self.remediation)
    }
}

fn format_location(
    entry_index: Option<usize>,
    line_column: Option<(usize, usize)>,
    field: Option<&'static str>,
) -> Option<String> {
    let mut parts = Vec::new();
    if let Some(index) = entry_index {
        parts.push(format!("entry {index}"));
    }
    if let Some((line, column)) = line_column {
        parts.push(format!("line {line}, column {column}"));
    }
    if let Some(field) = field {
        parts.push(format!("field '{field}'"));
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(", "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_all_package_error_codes_to_non_empty_reports() {
        let codes = [
            ErrorCode::BudgetExceeded,
            ErrorCode::InvalidPath,
            ErrorCode::CaseCollision,
            ErrorCode::PathConflict,
            ErrorCode::MissingManifest,
            ErrorCode::ManifestSyntax,
            ErrorCode::ManifestSchema,
            ErrorCode::InvalidUtf8,
            ErrorCode::UnsupportedVersion,
            ErrorCode::InvalidId,
            ErrorCode::InvalidName,
            ErrorCode::InvalidFps,
            ErrorCode::MissingSource,
            ErrorCode::SourceType,
        ];
        for code in codes {
            let diagnostic = Diagnostic {
                code,
                entry_index: Some(1),
                line_column: Some((2, 3)),
                field: Some("entry"),
            };
            let report = ActionableReport::from(&diagnostic);
            assert!(!report.summary.is_empty());
            assert!(!report.remediation.is_empty());
            let rendered = report.to_string();
            assert!(rendered.contains("Location: entry 1, line 2, column 3, field 'entry'"));
            assert!(rendered.contains("Fix: "));
        }
    }

    #[test]
    fn maps_all_settings_error_codes_to_non_empty_reports() {
        let codes = [
            SettingsErrorCode::SettingsTooLarge,
            SettingsErrorCode::InvalidJson,
            SettingsErrorCode::UnsupportedVersion,
            SettingsErrorCode::InvalidId,
            SettingsErrorCode::InvalidName,
            SettingsErrorCode::InvalidPath,
            SettingsErrorCode::InvalidFps,
            SettingsErrorCode::InvalidBudget,
            SettingsErrorCode::DuplicateWallpaperId,
            SettingsErrorCode::UnknownSelectedWallpaper,
            SettingsErrorCode::LibraryFull,
        ];
        for code in codes {
            let error = SettingsError {
                code,
                field: Some("resourceBudget"),
                line_column: None,
            };
            let report = ActionableReport::from(&error);
            assert!(!report.summary.is_empty());
            assert!(!report.remediation.is_empty());
            let rendered = report.to_string();
            assert!(rendered.contains("Location: field 'resourceBudget'"));
            assert!(rendered.contains("Fix: "));
        }
    }
}
