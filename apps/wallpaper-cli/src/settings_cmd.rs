use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::Path;
use std::process::ExitCode;

use wallpaper_format::{
    ActionableReport, MAX_SETTINGS_BYTES, Package, SettingsError, SettingsErrorCode, UserSettings,
    WallpaperEntry,
};

pub fn init(path: &str) -> ExitCode {
    let settings = UserSettings::default();
    let json = match settings.to_json_pretty() {
        Ok(json) => json,
        Err(err) => {
            eprintln!("{}", ActionableReport::from(&err));
            return ExitCode::from(1);
        }
    };
    let result = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .and_then(|mut file| file.write_all(json.as_bytes()));
    match result {
        Ok(()) => {
            println!("Initialized settings at {path}");
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("Failed to initialize settings file: {err}");
            ExitCode::from(1)
        }
    }
}

pub fn check(path: &str) -> ExitCode {
    match load_settings(Path::new(path)) {
        Ok(settings) => {
            let selected = settings.selected_wallpaper_id.as_deref().unwrap_or("none");
            println!(
                "Settings valid: version={}, monitors={:?}, library={}, selected={selected}, maxFps={}",
                settings.format_version,
                settings.multi_monitor_mode,
                settings.library.len(),
                settings.resource_budget.max_fps
            );
            ExitCode::SUCCESS
        }
        Err(exit) => exit,
    }
}

pub fn select(path: &str, target: &str) -> ExitCode {
    let file_path = Path::new(path);
    let mut settings = match load_settings(file_path) {
        Ok(settings) => settings,
        Err(exit) => return exit,
    };
    let next_id = if target == "--clear" {
        None
    } else {
        Some(target)
    };
    if let Err(err) = settings.select_wallpaper(next_id) {
        eprintln!("{}", ActionableReport::from(&err));
        return ExitCode::from(1);
    }
    if let Err(exit) = save_settings(file_path, &settings) {
        return exit;
    }
    match next_id {
        Some(id) => println!("Selected wallpaper '{id}'."),
        None => println!("Cleared selected wallpaper."),
    }
    ExitCode::SUCCESS
}

pub fn remove(path: &str, id: &str) -> ExitCode {
    let file_path = Path::new(path);
    let mut settings = match load_settings(file_path) {
        Ok(settings) => settings,
        Err(exit) => return exit,
    };
    match settings.remove_wallpaper(id) {
        Ok(true) => {
            if let Err(exit) = save_settings(file_path, &settings) {
                return exit;
            }
            println!("Removed wallpaper '{id}' from library.");
            ExitCode::SUCCESS
        }
        Ok(false) => {
            eprintln!("Wallpaper '{id}' was not found in the library.");
            ExitCode::from(1)
        }
        Err(err) => {
            eprintln!("{}", ActionableReport::from(&err));
            ExitCode::from(1)
        }
    }
}

#[cfg(windows)]
pub fn import_trusted_package(
    settings_path: &str,
    package_dir: &str,
    library_relative_path: &str,
) -> ExitCode {
    let file_path = Path::new(settings_path);
    let mut settings = match load_settings(file_path) {
        Ok(settings) => settings,
        Err(exit) => return exit,
    };
    let package = match wallpaper_platform::package_directory::collect(package_dir) {
        Ok(package) => package,
        Err(error) => {
            eprintln!("Trusted package import failed: {error}");
            return ExitCode::from(1);
        }
    };
    let viewport = wallpaper_compiler::Viewport {
        width: 1920,
        height: 1080,
        background: wallpaper_scene::Color([12, 17, 22, 255]),
    };
    let compiled = match wallpaper_compiler::compile(&package, viewport) {
        Ok(compiled) => compiled,
        Err(error) => {
            eprintln!("Trusted package compile failed: {error}");
            return ExitCode::from(1);
        }
    };
    if let Err(error) = wallpaper_media::validate_assets(compiled.scene(), compiled.images()) {
        eprintln!("Trusted package media validation failed: {error}");
        return ExitCode::from(1);
    }
    let decoded_image_bytes: usize = compiled
        .images()
        .values()
        .map(|image| image.pixels().len())
        .sum();
    if let Err(err) = apply_package_import(
        &mut settings,
        &package,
        library_relative_path,
        decoded_image_bytes,
    ) {
        eprintln!("{}", ActionableReport::from(&err));
        return ExitCode::from(1);
    }
    if let Err(exit) = save_settings(file_path, &settings) {
        return exit;
    }
    println!(
        "Imported wallpaper '{}' into library at '{}'.",
        package.manifest().id(),
        library_relative_path
    );
    ExitCode::SUCCESS
}

fn apply_package_import(
    settings: &mut UserSettings,
    package: &Package,
    library_relative_path: &str,
    decoded_image_bytes: usize,
) -> Result<(), SettingsError> {
    let entry = WallpaperEntry::from_package(package, library_relative_path)?;
    if entry.content_bytes > settings.resource_budget.max_package_bytes {
        return Err(SettingsError {
            code: SettingsErrorCode::InvalidBudget,
            field: Some("maxPackageBytes"),
            line_column: None,
        });
    }
    if decoded_image_bytes > settings.resource_budget.max_decoded_image_bytes {
        return Err(SettingsError {
            code: SettingsErrorCode::InvalidBudget,
            field: Some("maxDecodedImageBytes"),
            line_column: None,
        });
    }
    settings.upsert_wallpaper(entry)
}

fn read_bounded_bytes(path: &Path) -> io::Result<Vec<u8>> {
    let file = File::open(path)?;
    let mut buf = Vec::new();
    file.take((MAX_SETTINGS_BYTES + 1) as u64)
        .read_to_end(&mut buf)?;
    Ok(buf)
}

fn load_settings(path: &Path) -> Result<UserSettings, ExitCode> {
    let bytes = read_bounded_bytes(path).map_err(|err| {
        eprintln!("Failed to read settings file: {err}");
        ExitCode::from(1)
    })?;
    parse_settings_bytes(&bytes).map_err(|err| {
        eprintln!("{}", ActionableReport::from(&err));
        ExitCode::from(1)
    })
}

fn parse_settings_bytes(bytes: &[u8]) -> Result<UserSettings, SettingsError> {
    UserSettings::parse(bytes)
}

fn save_settings(path: &Path, settings: &UserSettings) -> Result<(), ExitCode> {
    let json = settings.to_json_pretty().map_err(|err| {
        eprintln!("{}", ActionableReport::from(&err));
        ExitCode::from(1)
    })?;
    fs::write(path, json.as_bytes()).map_err(|err| {
        eprintln!("Failed to write settings file: {err}");
        ExitCode::from(1)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};
    use wallpaper_format::{SettingsErrorCode, WallpaperEntry};

    fn temp_settings_path(tag: &str) -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock")
            .as_nanos();
        std::env::temp_dir().join(format!(
            "sahne_settings_{tag}_{}_{nanos}.json",
            std::process::id()
        ))
    }

    #[test]
    fn init_check_select_and_remove_roundtrip() {
        let path = temp_settings_path("roundtrip");
        let path_str = path.to_str().expect("utf8 path");

        assert_eq!(init(path_str), ExitCode::SUCCESS);
        assert_eq!(check(path_str), ExitCode::SUCCESS);

        let mut settings = load_settings(&path).expect("load initialized settings");
        settings
            .upsert_wallpaper(WallpaperEntry {
                id: "aurora".to_owned(),
                name: "Aurora".to_owned(),
                package_path: "wallpapers/aurora".to_owned(),
                has_script: false,
                preferred_fps: 30,
                content_bytes: 1024,
                entry_count: 2,
            })
            .expect("upsert aurora");
        save_settings(&path, &settings).expect("save with entry");

        assert_eq!(select(path_str, "aurora"), ExitCode::SUCCESS);
        let selected = load_settings(&path).expect("reload selected");
        assert_eq!(selected.selected_wallpaper_id.as_deref(), Some("aurora"));

        assert_eq!(remove(path_str, "aurora"), ExitCode::SUCCESS);
        let after_remove = load_settings(&path).expect("reload after remove");
        assert!(after_remove.library.is_empty());
        assert_eq!(after_remove.selected_wallpaper_id, None);

        let _ = fs::remove_file(path);
    }

    #[test]
    fn read_bounded_bytes_caps_oversized_file() {
        let path = temp_settings_path("oversized");
        let oversized = vec![b' '; MAX_SETTINGS_BYTES + 100];
        fs::write(&path, oversized).expect("write oversized");
        let bytes = read_bounded_bytes(&path).expect("read bounded");
        assert_eq!(bytes.len(), MAX_SETTINGS_BYTES + 1);
        let err = parse_settings_bytes(&bytes).expect_err("must reject oversized");
        assert_eq!(err.code, SettingsErrorCode::SettingsTooLarge);
        let _ = fs::remove_file(path);
    }

    #[test]
    fn apply_package_import_enforces_user_budgets_and_upserts() {
        let manifest = br#"{"formatVersion":1,"apiVersion":1,"id":"aurora","name":"Aurora","entry":"index.html","preferredFps":30,"permissions":[]}"#;
        let package = Package::from_entries(vec![
            ("manifest.json".to_owned(), manifest.to_vec()),
            ("index.html".to_owned(), b"<html></html>".to_vec()),
        ])
        .expect("valid package");

        let mut tight_budget = UserSettings::default();
        tight_budget.resource_budget.max_package_bytes = 10;
        let err = apply_package_import(&mut tight_budget, &package, "wallpapers/aurora", 0)
            .expect_err("must reject package exceeding user maxPackageBytes");
        assert_eq!(err.code, SettingsErrorCode::InvalidBudget);

        let mut settings = UserSettings::default();
        apply_package_import(&mut settings, &package, "wallpapers/aurora", 1024)
            .expect("import within budget");
        assert_eq!(settings.library.len(), 1);
        assert_eq!(settings.library[0].id, "aurora");
    }
}
