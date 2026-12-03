use std::path::Path;
use std::process::{Command, Stdio};

const GOOSE: &str = env!("CARGO_BIN_EXE_goose");

fn goose(root: &Path) -> Command {
    let mut command = Command::new(GOOSE);
    command
        .env("GOOSE_PATH_ROOT", root)
        .env("GOOSE_DISABLE_KEYRING", "1")
        .env("GOOSE_TELEMETRY_OFF", "1")
        .env_remove("GOOSE_LOCALE");
    command
}

#[test]
fn info_uses_english_until_a_supported_locale_is_requested() {
    let root = tempfile::tempdir().unwrap();
    for (requested, system, heading) in [
        (None, "C", "goose Version:"),
        (None, "it_IT.UTF-8", "goose Version:"),
        (Some(""), "it_IT.UTF-8", "goose Version:"),
        (Some("it"), "C", "Versione di goose:"),
        (Some("it_IT.UTF-8"), "C", "Versione di goose:"),
        (Some("en"), "it_IT.UTF-8", "goose Version:"),
        (Some("xx"), "it_IT.UTF-8", "goose Version:"),
    ] {
        let mut command = goose(root.path());
        command.arg("info").env("LC_ALL", system);
        if let Some(locale) = requested {
            command.env("GOOSE_LOCALE", locale);
        }
        let output = command.output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let stdout = String::from_utf8(output.stdout).unwrap();
        assert!(
            stdout.contains(heading),
            "{requested:?}, {system}: {stdout}"
        );
    }
}

#[test]
fn configure_terminal_error_uses_the_selected_locale_and_executable_name() {
    let root = tempfile::tempdir().unwrap();
    let name = Path::new(GOOSE).file_name().unwrap().to_str().unwrap();
    for (locale, expected) in [
        ("", "requires an interactive terminal"),
        ("it", "richiede un terminale interattivo"),
    ] {
        let output = goose(root.path())
            .arg("configure")
            .env("GOOSE_LOCALE", locale)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert!(!output.status.success());
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains(&format!("{name} configure {expected}")),
            "{stderr}"
        );
    }
}
