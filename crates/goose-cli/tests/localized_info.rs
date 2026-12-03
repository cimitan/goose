use std::process::Command;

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
        let mut command = Command::new(env!("CARGO_BIN_EXE_goose"));
        command
            .arg("info")
            .env("GOOSE_PATH_ROOT", root.path())
            .env("GOOSE_DISABLE_KEYRING", "1")
            .env("GOOSE_TELEMETRY_OFF", "1")
            .env("LC_ALL", system)
            .env_remove("GOOSE_LOCALE");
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
