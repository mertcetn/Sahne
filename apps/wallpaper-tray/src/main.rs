mod ui_state;

use std::path::PathBuf;
use std::process::ExitCode;
use ui_state::TrayAppState;

fn default_settings_path() -> PathBuf {
    if let Some(local_app_data) = std::env::var_os("LOCALAPPDATA") {
        return PathBuf::from(local_app_data)
            .join("Sahne")
            .join("settings.json");
    }
    PathBuf::from("sahne-settings.json")
}

#[cfg(windows)]
struct PlatformTrayBackend(TrayAppState);

#[cfg(windows)]
impl wallpaper_platform::tray_ui::TrayBackend for PlatformTrayBackend {
    fn snapshot(&self) -> wallpaper_platform::tray_ui::TraySnapshot {
        let preview_running = self.0.has_preview_children();
        wallpaper_platform::tray_ui::TraySnapshot {
            library_labels: self.0.library_labels(),
            selected_index: self.0.selected_index(),
            span_mode: self.0.settings().multi_monitor_mode
                == wallpaper_format::MultiMonitorMode::Span,
            budget_summary: self.0.budget_summary(),
            status_line: self.0.status_line().to_owned(),
            preview_running,
        }
    }

    fn select_wallpaper(&mut self, index: Option<usize>) -> String {
        self.0.select_by_index(index)
    }

    fn set_multi_monitor_mode(&mut self, span: bool) -> String {
        self.0.set_multi_monitor_mode(span)
    }

    fn start_preview(&mut self) -> String {
        self.0.start_preview()
    }

    fn stop_preview(&mut self) -> String {
        self.0.stop_preview()
    }

    fn reload(&mut self) -> String {
        self.0.reload()
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut settings_path = None;
    let mut smoke_test = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--help" | "-h" => {
                println!(
                    "Usage: wallpaper-tray [--settings <file>] [--smoke-test]\nLightweight Windows system tray and wallpaper library/settings UI."
                );
                return ExitCode::SUCCESS;
            }
            "--smoke-test" => {
                smoke_test = true;
                i += 1;
            }
            "--settings" => {
                let Some(path) = args.get(i + 1) else {
                    eprintln!("--settings requires a file path");
                    return ExitCode::from(2);
                };
                settings_path = Some(PathBuf::from(path));
                i += 2;
            }
            other => {
                eprintln!("Unknown argument: {other}");
                return ExitCode::from(2);
            }
        }
    }

    let path = settings_path.unwrap_or_else(default_settings_path);
    let state = TrayAppState::load_or_init(path);

    #[cfg(windows)]
    {
        let mut backend = PlatformTrayBackend(state);
        match wallpaper_platform::tray_ui::run_tray_window(&mut backend, smoke_test) {
            Ok(()) => {
                if smoke_test {
                    println!("Tray UI smoke test passed.");
                }
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("Tray UI failed: {err}");
                ExitCode::from(1)
            }
        }
    }

    #[cfg(not(windows))]
    {
        let _ = (state, smoke_test);
        eprintln!("wallpaper-tray UI is currently supported on Windows only.");
        ExitCode::from(1)
    }
}
