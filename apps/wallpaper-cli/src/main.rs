use std::{ffi::OsString, process::ExitCode};

#[cfg(windows)]
mod local_package;
mod settings_cmd;

const SETTINGS_HELP: &str = "\
--init-settings <file> writes a default version-1 user settings JSON file.\n\
--check-settings <file> validates a user settings file and prints an actionable report on error.\n\
--select-wallpaper <file> <id|--clear> selects an installed wallpaper by id or clears the selection.\n\
--remove-wallpaper <file> <id> removes an installed wallpaper entry from the library.\n\
--import-trusted-package <settings-file> <absolute-folder> <library-relative-path> validates, compiles, and imports a local package into the settings library on Windows.";

const LOCAL_PACKAGE_HELP: &str = "\
--check-trusted-package <absolute-folder> <flat|groups> validates and compiles a local native package on Windows.
--export-trusted-package <absolute-folder> <flat|groups> also writes its binary version 2 provenance record to stdout.
--verify-trusted-package <absolute-folder> <flat|groups> checks a binary record from stdin against that folder.
--check-trusted-script-package <absolute-folder> validates a flat package and checks its script initialization frame without executing JavaScript.
--check-display-session inspects live Windows monitors, Repeat/Span targets, and foreground fullscreen occlusion.\n\
--check-resource-policy inspects host hardware defaults, pre-activation budget evaluation, and 15360x1440 tiled asset planning.\n\
--check-six-monitor-layout verifies Repeat and 15360x1440 Span modes across six 2560x1440 outputs, including exceeded-budget behavior.\n\
Use local packages you trust. These developer commands run in the CLI process.";

fn main() -> ExitCode {
    let args: Result<Vec<String>, OsString> = std::env::args_os()
        .skip(1)
        .map(OsString::into_string)
        .collect();
    let Ok(args) = args else {
        eprintln!("Arguments must be valid UTF-8");
        return ExitCode::from(2);
    };
    match args.as_slice() {
        [] => {
            println!("Sahne development CLI\nRun wallpaper-cli --help for available commands.");
            ExitCode::SUCCESS
        }
        [arg] if arg == "--help" || arg == "-h" => {
            println!(
                "Usage: wallpaper-cli [--help | --version | --scene-check | --hierarchy-check | --compile-check | --compile-image-check | --compile-groups-check | --compiled-provenance-fixture [static|image|groups|animated-shapes]]\n--scene-check validates and roundtrips a fixed built-in flat scene.\n--hierarchy-check validates and roundtrips an original version-2 group fixture; no group rendering.\n--compile-check compiles original built-in HTML/CSS and independently validates the scene.\n--compile-image-check also decodes an original fixed PNG and validates its pixel assets against the scene.\n--compile-groups-check compiles original HTML/CSS/PNG into version-2 groups and independently checks scene/assets.\n--compiled-provenance-fixture writes a binary provenance record to stdout. An omitted name selects the legacy groups record.\n--verify-compiled-provenance-fixture [static|image|groups|animated-shapes] checks binary stdin against the selected embedded fixture.\nThese checks perform no rendering or script execution."
            );
            println!("{LOCAL_PACKAGE_HELP}");
            println!("{SETTINGS_HELP}");
            ExitCode::SUCCESS
        }
        [arg] if arg == "--version" || arg == "-V" => {
            println!("wallpaper-cli {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        [arg] if arg == "--scene-check" => match check_scene() {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("Scene self-check failed: {error}");
                ExitCode::from(1)
            }
        },
        [arg] if arg == "--hierarchy-check" => match check_hierarchy() {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("Hierarchy self-check failed: {error}");
                ExitCode::from(1)
            }
        },
        [arg] if arg == "--compile-groups-check" => match check_group_compiler() {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("Group compiler self-check failed: {error}");
                ExitCode::from(1)
            }
        },
        [arg] if arg == "--compile-check" || arg == "--compile-image-check" => {
            match check_compiler(arg == "--compile-image-check") {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("Compiler self-check failed: {error}");
                    ExitCode::from(1)
                }
            }
        }
        [arg] if arg == "--verify-compiled-provenance-fixture" => provenance_fixture(None, true),
        [arg, name] if arg == "--verify-compiled-provenance-fixture" => {
            provenance_fixture(Some(name), true)
        }
        [arg] if arg == "--compiled-provenance-fixture" => provenance_fixture(None, false),
        [arg, name] if arg == "--compiled-provenance-fixture" => {
            provenance_fixture(Some(name), false)
        }
        [arg, path] if arg == "--init-settings" => settings_cmd::init(path),
        [arg, path] if arg == "--check-settings" => settings_cmd::check(path),
        [arg, path, target] if arg == "--select-wallpaper" => settings_cmd::select(path, target),
        [arg, path, id] if arg == "--remove-wallpaper" => settings_cmd::remove(path, id),
        #[cfg(windows)]
        [arg, settings_path, package_dir, library_rel_path]
            if arg == "--import-trusted-package" =>
        {
            settings_cmd::import_trusted_package(settings_path, package_dir, library_rel_path)
        }
        #[cfg(windows)]
        [arg] if arg == "--check-display-session" => check_display_session(),
        #[cfg(windows)]
        [arg] if arg == "--check-resource-policy" => check_resource_policy(),
        #[cfg(windows)]
        [arg] if arg == "--check-six-monitor-layout" => check_six_monitor_layout(),
        #[cfg(windows)]
        [arg, path] if arg == "--check-trusted-script-package" => {
            local_package::run(path, "flat", local_package::Action::CheckScript)
        }
        #[cfg(windows)]
        [arg, path, mode]
            if matches!(
                arg.as_str(),
                "--check-trusted-package" | "--export-trusted-package" | "--verify-trusted-package"
            ) =>
        {
            use local_package::Action;
            let action = match arg.as_str() {
                "--check-trusted-package" => Action::Check,
                "--export-trusted-package" => Action::Export,
                _ => Action::Verify,
            };
            local_package::run(path, mode, action)
        }
        _ => {
            eprintln!("Unsupported arguments. Run wallpaper-cli --help.");
            ExitCode::from(2)
        }
    }
}

fn check_group_compiler() -> Result<(), Box<dyn std::error::Error>> {
    let package = wallpaper_compiler::fixtures::groups_package()?;
    let compiled = wallpaper_compiler::compile_groups(
        &package,
        wallpaper_compiler::Viewport {
            width: 1920,
            height: 1080,
            background: wallpaper_scene::Color([12, 17, 22, 255]),
        },
    )?;
    let bytes = compiled.scene().encode();
    let decoded = wallpaper_scene::hierarchy::decode(&bytes)?;
    wallpaper_media::validate_hierarchy_assets(&decoded, compiled.images())?;
    if &decoded != compiled.scene()
        || decoded.encode() != bytes
        || decoded.scene().layers.len() != 10
        || decoded.commands().len() != 15
        || compiled.symbols().get("blue") != Some(&5)
        || decoded.resolved()[4].bounds.x != 190.0
        || decoded.resolved()[4].bounds.y != 200.0
    {
        return Err(std::io::Error::other(
            "Compiled group scene changed during independent validation",
        )
        .into());
    }
    println!(
        "Group compiler self-check passed: version={}, layers={}, commands={}, images={}, encoded bytes={}. Original embedded sources only; no group rendering or script execution.",
        decoded.scene().version,
        decoded.scene().layers.len(),
        decoded.commands().len(),
        compiled.images().len(),
        bytes.len()
    );
    Ok(())
}

fn check_hierarchy() -> Result<(), Box<dyn std::error::Error>> {
    use wallpaper_scene::hierarchy;
    let scene = hierarchy::fixtures::original().validate()?;
    let bytes = scene.encode();
    let decoded = hierarchy::decode(&bytes)?;
    if decoded != scene
        || decoded.encode() != bytes
        || decoded.commands().len() != 5
        || decoded.resolved()[2].bounds.x != 190.0
        || decoded.resolved()[2].bounds.y != 200.0
    {
        return Err(
            std::io::Error::other("Hierarchy roundtrip or derived commands changed").into(),
        );
    }
    println!(
        "Hierarchy self-check passed: version={}, layers={}, commands={}, encoded bytes={}. Fixed typed data only; no source parsing, rendering or script execution.",
        decoded.scene().version,
        decoded.scene().layers.len(),
        decoded.commands().len(),
        bytes.len()
    );
    Ok(())
}

fn check_compiler(image: bool) -> Result<(), Box<dyn std::error::Error>> {
    let package = if image {
        wallpaper_compiler::fixtures::image_package()?
    } else {
        wallpaper_compiler::fixtures::static_package()?
    };
    let compiled = wallpaper_compiler::compile(
        &package,
        wallpaper_compiler::Viewport {
            width: 1920,
            height: 1080,
            background: wallpaper_scene::Color([12, 17, 22, 255]),
        },
    )?;
    let bytes = compiled.scene().encode();
    let decoded = wallpaper_scene::decode(&bytes)?;
    wallpaper_media::validate_assets(&decoded, compiled.images())?;
    if &decoded != compiled.scene() || decoded.encode() != bytes {
        return Err(
            std::io::Error::other("Compiled scene changed during independent decode").into(),
        );
    }
    println!(
        "Compiler self-check passed: nodes={}, named elements={}, encoded bytes={}, images={}. Original embedded sources only; no rendering or script execution.",
        decoded.scene().nodes.len(),
        compiled.symbols().len(),
        bytes.len(),
        compiled.images().len()
    );
    Ok(())
}

fn check_scene() -> Result<(), Box<dyn std::error::Error>> {
    use wallpaper_scene::{Color, Content, ImageResource, Node, Rect, SCENE_VERSION, Scene};
    // Original fixed data only: resource dimensions are metadata, not an image decoder.
    let scene = Scene {
        version: SCENE_VERSION,
        width: 1920,
        height: 1080,
        background: Color([16, 22, 28, 255]),
        resources: vec![ImageResource {
            id: 1,
            width: 2,
            height: 2,
        }],
        nodes: vec![
            Node {
                id: 1,
                bounds: Rect {
                    x: 80.0,
                    y: 80.0,
                    width: 640.0,
                    height: 240.0,
                },
                content: Content::Rectangle {
                    color: Color([40, 80, 120, 255]),
                },
            },
            Node {
                id: 2,
                bounds: Rect {
                    x: 100.0,
                    y: 110.0,
                    width: 560.0,
                    height: 80.0,
                },
                content: Content::Text {
                    text: "Sahne scene foundation".into(),
                    font_size: 32.0,
                    color: Color([255; 4]),
                },
            },
            Node {
                id: 3,
                bounds: Rect {
                    x: 760.0,
                    y: 80.0,
                    width: 160.0,
                    height: 160.0,
                },
                content: Content::Image { resource: 1 },
            },
        ],
    }
    .validate()?;
    let bytes = scene.encode();
    let decoded = wallpaper_scene::decode(&bytes)?;
    if decoded != scene || decoded.encode() != bytes {
        return Err(std::io::Error::other("Scene roundtrip changed validated data").into());
    }
    println!(
        "Scene self-check passed: version={}, nodes={}, resources={}, encoded bytes={}. Fixed data only; no rendering or external input.",
        decoded.scene().version,
        decoded.scene().nodes.len(),
        decoded.scene().resources.len(),
        bytes.len()
    );
    Ok(())
}

fn provenance_fixture(name: Option<&str>, verify: bool) -> ExitCode {
    if name.is_some_and(|name| !matches!(name, "static" | "image" | "groups" | "animated-shapes")) {
        eprintln!("Unknown compiled provenance fixture");
        return ExitCode::from(2);
    }
    use wallpaper_compiler::provenance;
    let result = if verify {
        provenance::verify_fixture(std::io::stdin().lock(), name)
    } else {
        provenance::write_fixture(std::io::stdout().lock(), name)
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Compiled provenance fixture failed: {error}");
            ExitCode::from(1)
        }
    }
}

#[cfg(windows)]
fn check_display_session() -> ExitCode {
    use wallpaper_format::MultiMonitorMode;
    use wallpaper_platform::{
        display_monitors::{enumerate_monitors, query_foreground_window},
        session_policy::{SessionController, SessionLifecycleSignal, detect_occluded_monitors},
    };
    let monitors = match enumerate_monitors() {
        Ok(monitors) => monitors,
        Err(error) => {
            eprintln!("Display enumeration failed: {error}");
            return ExitCode::from(1);
        }
    };
    let fg = query_foreground_window(std::process::id(), None);
    let occluded = detect_occluded_monitors(&monitors, fg.as_ref());
    let mut repeat = SessionController::new(MultiMonitorMode::Repeat, monitors.clone());
    repeat.apply(SessionLifecycleSignal::FullscreenOccluded(occluded.clone()));
    let mut span = SessionController::new(MultiMonitorMode::Span, monitors.clone());
    span.apply(SessionLifecycleSignal::FullscreenOccluded(occluded.clone()));

    let span_bounds = span.targets().first().map(|target| target.bounds);
    println!(
        "Display session check passed: monitors={}, repeatTargets={}, activeRepeatTargets={}, spanBounds={span_bounds:?}, occludedMonitors={}",
        monitors.len(),
        repeat.targets().len(),
        repeat.active_targets().count(),
        occluded.len()
    );
    ExitCode::SUCCESS
}

#[cfg(windows)]
fn check_resource_policy() -> ExitCode {
    use wallpaper_format::{evaluate_pre_activation, recommended_budget};
    use wallpaper_media::tiling::plan_image_tiles;
    use wallpaper_platform::hardware_info::query_hardware_profile;

    let hardware = query_hardware_profile(4096);
    let budget = recommended_budget(&hardware);
    let tile_plan = match plan_image_tiles(
        15_360,
        1440,
        hardware.max_texture_dimension,
        budget.max_decoded_image_bytes,
    ) {
        Ok(plan) => plan,
        Err(error) => {
            eprintln!("Resource policy tile planning failed: {error}");
            return ExitCode::from(1);
        }
    };
    let estimate = evaluate_pre_activation(
        2 * 1024 * 1024 * 1024,
        tile_plan.total_decoded_bytes,
        tile_plan.tiles.len(),
        15_360,
        &budget,
        hardware.max_texture_dimension,
    );
    println!(
        "Resource policy check passed: ramMib={}, cpus={}, monitors={}, workerMemMib={}, maxDecodedMiB={}, maxFps={}, panoramaTiles={}, requiresTiling={}, verdict={:?}",
        hardware.total_ram_mib,
        hardware.logical_cpus,
        hardware.monitor_count,
        budget.max_worker_memory_mib,
        budget.max_decoded_image_bytes / (1024 * 1024),
        budget.max_fps,
        tile_plan.tiles.len(),
        estimate.requires_tiling,
        estimate.verdict
    );
    ExitCode::SUCCESS
}

#[cfg(windows)]
fn check_six_monitor_layout() -> ExitCode {
    use wallpaper_format::{
        BudgetVerdict, MultiMonitorMode, ResourceBudget, evaluate_pre_activation,
    };
    use wallpaper_media::tiling::plan_image_tiles;
    use wallpaper_platform::session_policy::{
        DisplayRect, ForegroundWindowInfo, MonitorInfo, SessionController, SessionLifecycleSignal,
        detect_occluded_monitors,
    };

    let monitors: Vec<MonitorInfo> = (0..6)
        .map(|i| MonitorInfo {
            id: format!("DISPLAY{}", i + 1),
            primary: i == 0,
            bounds: DisplayRect {
                x: i * 2560,
                y: 0,
                width: 2560,
                height: 1440,
            },
            work_area: DisplayRect {
                x: i * 2560,
                y: 0,
                width: 2560,
                height: 1400,
            },
        })
        .collect();

    let mut repeat = SessionController::new(MultiMonitorMode::Repeat, monitors.clone());
    let fg = ForegroundWindowInfo {
        bounds: monitors[2].bounds,
        is_fullscreen_candidate: true,
    };
    let occluded = detect_occluded_monitors(&monitors, Some(&fg));
    repeat.apply(SessionLifecycleSignal::FullscreenOccluded(occluded));

    let span = SessionController::new(MultiMonitorMode::Span, monitors);
    let span_bounds = span.targets()[0].bounds;

    let default_budget = ResourceBudget::default();
    let tile_plan = match plan_image_tiles(
        span_bounds.width,
        span_bounds.height,
        4096,
        default_budget.max_decoded_image_bytes,
    ) {
        Ok(plan) => plan,
        Err(error) => {
            eprintln!("Six-monitor panorama tile planning failed: {error}");
            return ExitCode::from(1);
        }
    };

    let tight_budget = ResourceBudget {
        max_decoded_image_bytes: 64 * 1024 * 1024,
        ..default_budget
    };
    let tight_estimate = evaluate_pre_activation(
        tile_plan.total_decoded_bytes as u64,
        tile_plan.total_decoded_bytes,
        tile_plan.tiles.len(),
        span_bounds.width,
        &tight_budget,
        4096,
    );
    if !matches!(tight_estimate.verdict, BudgetVerdict::Exceeded { .. }) {
        eprintln!("Expected tight 64 MiB budget to reject 15360x1440 panorama");
        return ExitCode::from(1);
    }

    println!(
        "Six-monitor layout check passed: outputs=6x2560x1440, repeatTargets={}, activeAfterFullscreen={}, span={}x{}, panoramaBytes={}, panoramaTiles={}, tightBudgetVerdict={:?}",
        repeat.targets().len(),
        repeat.active_targets().count(),
        span_bounds.width,
        span_bounds.height,
        tile_plan.total_decoded_bytes,
        tile_plan.tiles.len(),
        tight_estimate.verdict
    );
    ExitCode::SUCCESS
}
