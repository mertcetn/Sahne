use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::Path;
use std::process::ExitCode;

use wallpaper_format::{ActionableReport, MAX_SETTINGS_BYTES, SettingsError, UserSettings};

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
}
