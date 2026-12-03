use super::Result;
use std::{
    fs,
    io::{self, Read, Write},
    sync::{Once, mpsc},
    thread,
    time::{Duration, Instant},
};
use wallpaper_media::flat_output::{self, FlatOutput};
use wallpaper_protocol::{Body, Message, read_frame, write_frame};

enum IntakeReply {
    Compiled(FlatOutput, Option<Body>),
    Rejected(&'static str),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    WorkerTimeout,
    WorkerExit,
    WorkerFailure,
    TruncatedResponse,
    OversizedResponse,
}

impl Fault {
    fn probe_case(self) -> &'static str {
        match self {
            Self::WorkerTimeout => "package-intake-timeout-check",
            Self::WorkerExit => "package-intake-exit-check",
            Self::WorkerFailure => "package-intake-failure-check",
            Self::TruncatedResponse => "package-intake-truncated-check",
            Self::OversizedResponse => "package-intake-oversized-check",
        }
    }
}

pub fn check(folder: &str) -> Result<()> {
    let compiled = load(folder)?;
    println!("Package validated and compiled in AppContainer.");
    println!(
        "Host independently validated flat output. Nodes: {}. Images: {}.",
        compiled.scene.scene().nodes.len(),
        compiled.images.len()
    );
    Ok(())
}

pub fn check_fault(folder: &str, fault: Fault) -> Result<()> {
    let error = match load_package_with_case(folder, true, Some(fault.probe_case())) {
        Ok(_) => return Err("Package intake fault fixture unexpectedly succeeded".into()),
        Err(error) => error,
    };
    let text = error.to_string();
    let expected = match fault {
        Fault::WorkerTimeout => (text == "Package helper exchange timed out")
            .then_some("Package intake watchdog stopped helper."),
        Fault::WorkerExit => text
            .starts_with("Missing package helper reply")
            .then_some("Package intake detected early helper exit."),
        Fault::WorkerFailure => text
            .starts_with("Package helper exited abnormally with status 42")
            .then_some("Package intake detected abnormal helper exit."),
        Fault::TruncatedResponse => (text.contains("failed to fill whole buffer")
            || text.contains("UnexpectedEof"))
        .then_some("Package intake rejected truncated helper response."),
        Fault::OversizedResponse => text
            .contains("frame length outside bounds")
            .then_some("Package intake rejected oversized helper response."),
    };
    let Some(message) = expected else {
        return Err(format!("Unexpected package intake fault error: {text}").into());
    };
    println!("{message}");
    Ok(())
}

pub fn load(folder: &str) -> Result<FlatOutput> {
    load_package_with_case(folder, false, None).map(|(output, _)| output)
}

pub fn load_script(folder: &str) -> Result<(FlatOutput, Body)> {
    let (output, program) = load_package_with_case(folder, true, None)?;
    Ok((output, program.ok_or("Missing isolated script program")?))
}

pub fn recover_profiles_on_startup() {
    static RECOVER: Once = Once::new();
    RECOVER.call_once(
        || match wallpaper_sandbox::recover_pending_preview_profiles() {
            Ok(0) => {}
            Ok(count) => println!("Recovered orphaned AppContainer profiles: {count}."),
            Err(error) => eprintln!("Could not check pending AppContainer profiles: {error}"),
        },
    );
}

fn load_package_with_case(
    folder: &str,
    scripted: bool,
    case_override: Option<&str>,
) -> Result<(FlatOutput, Option<Body>)> {
    let snapshot = wallpaper_platform::package_directory::collect_snapshot(folder)?;
    recover_profiles_on_startup();
    let exe = std::env::current_exe()?.with_file_name("wallpaper-sandbox-probe.exe");
    let session = wallpaper_sandbox::random_id()?;
    let nonce = wallpaper_sandbox::random_id()?;
    let base = std::env::current_dir()?.join("target/sandbox-runs");
    fs::create_dir_all(&base)?;
    let root = base.join(format!("intake-{}-{session:016x}", std::process::id()));
    let case = case_override.unwrap_or(if scripted {
        "package-script-snapshot"
    } else {
        "package-snapshot"
    });
    let wallpaper_sandbox::Channel {
        mut sandbox,
        mut input,
        mut output,
    } = wallpaper_sandbox::spawn_probe(&exe, &root, session, case, 0, None)?;

    let (sender, receiver) = mpsc::sync_channel(1);
    let channel = thread::Builder::new()
        .name("package-intake-channel".into())
        .spawn(move || {
            let result = (|| -> Result<IntakeReply> {
                let hello = read_frame(&mut output)?.ok_or("Missing package helper Hello")?;
                hello.check_context(session, 1, 0)?;
                if hello.body != (Body::Hello { api_version: 1 }) {
                    return Err("Unexpected package helper Hello".into());
                }
                write_frame(
                    &mut input,
                    &Message {
                        session,
                        sequence: 1,
                        base_revision: 0,
                        body: Body::Ping { nonce },
                    },
                )?;
                snapshot.write_to(&mut input)?;
                input.flush()?;
                drop(input);
                let reply = read_frame(&mut output)?.ok_or("Missing package helper reply")?;
                reply.check_context(session, 2, 0)?;
                let result = match reply.body {
                    Body::Pong { nonce: echoed } if echoed == nonce => {
                        let scene = flat_output::read(&mut output)?;
                        let program = if scripted {
                            let message = read_frame(&mut output)?
                                .ok_or("Missing isolated script program")?;
                            message.check_context(session, 3, 0)?;
                            Some(message.body)
                        } else {
                            None
                        };
                        IntakeReply::Compiled(scene, program)
                    }
                    Body::Reject { code: 1, message } if message == "Package validation failed" => {
                        IntakeReply::Rejected("Package rejected by AppContainer validation")
                    }
                    Body::Reject { code: 2, message }
                        if message == "Package compilation failed" =>
                    {
                        IntakeReply::Rejected("Package rejected by AppContainer compilation")
                    }
                    Body::Reject { code: 3, message }
                        if scripted && message == "Package script preparation failed" =>
                    {
                        IntakeReply::Rejected("Package rejected by AppContainer script preparation")
                    }
                    _ => return Err("Unexpected package helper reply".into()),
                };
                match output.read_exact(&mut [0]) {
                    Ok(()) => return Err("Extra package helper data".into()),
                    Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => {}
                    Err(error) => return Err(error.into()),
                }
                Ok(result)
            })()
            .map_err(|error| error.to_string());
            let _ = sender.send(result);
        });
    let channel = match channel {
        Ok(channel) => channel,
        Err(error) => {
            sandbox.cleanup_profile()?;
            return Err(error.into());
        }
    };
    let reply = receiver.recv_timeout(Duration::from_secs(8));
    let detection = Instant::now();
    let exit = match &reply {
        Ok(Ok(_)) => sandbox.wait(1000),
        Ok(Err(_)) => sandbox.wait(50),
        Err(_) => Ok(None),
    };
    let stopped = sandbox.stop();
    if let Err(error) = stopped {
        drop(sandbox);
        let _ = channel.join();
        return Err(error.into());
    }
    let joined = channel.join();
    if reply.is_err() {
        println!(
            "Package intake watchdog stopped helper in {:?} after detection.",
            detection.elapsed()
        );
    }
    sandbox.cleanup_profile()?;
    joined.map_err(|_| "Package intake channel panicked")?;
    println!("Package helper profile cleanup verified.");
    let result = match reply {
        Err(_) => return Err("Package helper exchange timed out".into()),
        Ok(Err(error)) => {
            if let Ok(Some(code)) = exit
                && code != 0
            {
                return Err(format!("Package helper exited abnormally with status {code}").into());
            }
            return Err(error.into());
        }
        Ok(Ok(result)) => result,
    };
    if exit? != Some(0) {
        return Err("Package helper did not exit cleanly".into());
    }
    match result {
        IntakeReply::Compiled(compiled, program) => Ok((compiled, program)),
        IntakeReply::Rejected(reason) => Err(reason.into()),
    }
}
