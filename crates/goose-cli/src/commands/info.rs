use crate::i18n::{format_message as tf, message as t};
use anyhow::{anyhow, Result};
use console::{measure_text_width, pad_str, style, Alignment};
use goose::config::paths::Paths;
use goose::config::Config;
use goose::conversation::message::Message;
use goose::session::session_manager::{DB_NAME, SESSIONS_FOLDER};
use oi_kit_providers::errors::ProviderError;
use serde_yaml;
use std::time::Duration;

fn print_aligned(label: &str, value: &str, width: usize) {
    println!(
        "  {} {}",
        pad_str(label, width, Alignment::Left, None),
        value
    );
}

use goose::config::base::CONFIG_YAML_NAME;
use std::ffi::OsStr;
use std::fs;
use std::path::Path;

fn check_path_status(path: &Path) -> String {
    if path.exists() {
        "".to_string()
    } else {
        let mut current = path.parent();
        while let Some(parent) = current {
            if parent.exists() {
                return match fs::metadata(parent).map(|m| !m.permissions().readonly()) {
                    Ok(true) => style(t("info.missing_can_create")).dim().to_string(),
                    Ok(false) => style(t("info.missing_readonly")).red().to_string(),
                    Err(_) => style(t("info.missing_cannot_check")).red().to_string(),
                };
            }
            current = parent.parent();
        }
        style(t("info.missing_no_writable_parent"))
            .red()
            .to_string()
    }
}

struct ProviderCheckSuccess {
    provider: String,
    model: String,
    elapsed: Duration,
}

enum ProviderCheckError {
    NotConfigured {
        label: &'static str,
        error: String,
    },
    InvalidModel(String),
    ProviderCreate {
        error: String,
        show_api_key_hint: bool,
    },
    ProviderRequest(ProviderError),
}

async fn check_provider(
    config: &Config,
) -> std::result::Result<ProviderCheckSuccess, ProviderCheckError> {
    let (provider, model) = match (config.get_goose_provider(), config.get_goose_model()) {
        (Ok(provider), Ok(model)) => (provider, model),
        (Err(e), _) => {
            return Err(ProviderCheckError::NotConfigured {
                label: t("info.provider"),
                error: e.to_string(),
            });
        }
        (_, Err(e)) => {
            return Err(ProviderCheckError::NotConfigured {
                label: t("info.model"),
                error: e.to_string(),
            });
        }
    };

    let model_config = goose::model_config::model_config_from_user_config(&provider, &model)
        .map_err(|e| ProviderCheckError::InvalidModel(e.to_string()))?;

    let provider_client = goose::providers::create(&provider, Vec::new())
        .await
        .map_err(|e| {
            let error = e.to_string();
            ProviderCheckError::ProviderCreate {
                show_api_key_hint: error.contains("not found") || error.contains("API_KEY"),
                error,
            }
        })?;

    let test_msg = Message::user().with_text("Say 'ok'");
    let start = std::time::Instant::now();
    goose::session_context::with_session_id(
        Some("check".to_string()),
        provider_client.complete(&model_config, "", &[test_msg], &[]),
    )
    .await
    .map_err(ProviderCheckError::ProviderRequest)?;

    Ok(ProviderCheckSuccess {
        provider,
        model,
        elapsed: start.elapsed(),
    })
}

pub async fn handle_info(verbose: bool, check: bool) -> Result<()> {
    let logs_dir = Paths::in_state_dir("logs");
    let sessions_dir = Paths::in_data_dir(SESSIONS_FOLDER);
    let sessions_db = sessions_dir.join(DB_NAME);
    let config = Config::global();
    let config_dir = Paths::config_dir();
    let config_yaml_file = config_dir.join(CONFIG_YAML_NAME);

    let executable = std::env::args_os().next();
    let invoked_name = executable
        .as_deref()
        .and_then(|arg| Path::new(arg).file_name())
        .and_then(OsStr::to_str)
        .unwrap_or("goose");
    let configure_command = style(format!("{invoked_name} configure"))
        .cyan()
        .to_string();

    let paths = [
        (t("info.config_dir"), &config_dir),
        (t("info.config_yaml"), &config_yaml_file),
        (t("info.sessions_db"), &sessions_db),
        (t("info.logs_dir"), &logs_dir),
    ];

    let label_padding = paths
        .iter()
        .map(|(label, _)| measure_text_width(label))
        .max()
        .unwrap_or(0)
        + 4;
    let path_padding = paths
        .iter()
        .map(|(_, path)| measure_text_width(&path.to_string_lossy()))
        .max()
        .unwrap_or(0)
        + 4;

    println!("{}", style(t("info.version_heading")).cyan().bold());
    print_aligned(t("info.version"), env!("CARGO_PKG_VERSION"), label_padding);
    println!();

    println!("{}", style(t("info.paths_heading")).cyan().bold());
    for (label, path) in &paths {
        let label = pad_str(label, label_padding, Alignment::Left, None);
        let path_text = path.to_string_lossy();
        let path_text = pad_str(&path_text, path_padding, Alignment::Left, None);
        println!("{label}{path_text}{}", check_path_status(path));
    }

    if verbose {
        println!("\n{}", style(t("info.configuration_heading")).cyan().bold());
        let values = config.all_values()?;
        if values.is_empty() {
            println!("  {}", t("info.no_configuration"));
            println!(
                "  {}",
                tf("info.configure_hint", &[("command", &configure_command)])
            );
        } else {
            let sorted_values: std::collections::BTreeMap<_, _> =
                values.iter().map(|(k, v)| (k.clone(), v.clone())).collect();

            if let Ok(yaml) = serde_yaml::to_string(&sorted_values) {
                for line in yaml.lines() {
                    println!("  {}", line);
                }
            }
        }
    }

    if check {
        println!(
            "\n{}",
            style(t("info.provider_check_heading")).cyan().bold()
        );

        let result = check_provider(config).await;
        match &result {
            Ok(success) => {
                print_aligned(t("info.provider"), &success.provider, label_padding);
                print_aligned(t("info.model"), &success.model, label_padding);
                print_aligned(
                    t("info.auth"),
                    &style(t("info.ok")).green().to_string(),
                    label_padding,
                );
                print_aligned(
                    t("info.connection"),
                    &tf(
                        "info.verified",
                        &[
                            ("status", &style(t("info.ok")).green().to_string()),
                            ("seconds", &format!("{:.1}", success.elapsed.as_secs_f64())),
                        ],
                    ),
                    label_padding,
                );
            }
            Err(ProviderCheckError::NotConfigured { label, error }) => {
                print_aligned(
                    label,
                    &format!("{} {}", style(t("info.not_configured")).red(), error),
                    label_padding,
                );
                print_aligned(
                    t("info.hint"),
                    &tf("info.run_command", &[("command", &configure_command)]),
                    label_padding,
                );
            }
            Err(ProviderCheckError::InvalidModel(error)) => {
                print_aligned(
                    t("info.model"),
                    &format!("{} {}", style(t("info.invalid")).red(), error),
                    label_padding,
                );
            }
            Err(ProviderCheckError::ProviderCreate {
                error,
                show_api_key_hint,
            }) => {
                // Split auth failures (missing/invalid credential) from provider
                // construction failures (unknown provider, malformed provider
                // config). Labeling the latter as "Auth: FAILED" misdirects
                // troubleshooting toward rotating API keys.
                if *show_api_key_hint {
                    print_aligned(
                        t("info.auth"),
                        &format!("{} {}", style(t("info.failed")).red().bold(), error),
                        label_padding,
                    );
                    print_aligned(
                        t("info.hint"),
                        &tf("info.api_key_hint", &[("command", &configure_command)]),
                        label_padding,
                    );
                } else {
                    print_aligned(
                        t("info.provider"),
                        &format!("{} {}", style(t("info.failed")).red().bold(), error),
                        label_padding,
                    );
                    print_aligned(
                        t("info.hint"),
                        &tf("info.provider_hint", &[("command", &configure_command)]),
                        label_padding,
                    );
                }
            }
            Err(ProviderCheckError::ProviderRequest(error)) => match error {
                ProviderError::Authentication(_) => {
                    print_aligned(
                        t("info.auth"),
                        &format!("{} {}", style(t("info.failed")).red().bold(), error),
                        label_padding,
                    );
                    print_aligned(
                        t("info.hint"),
                        &tf("info.auth_hint", &[("command", &configure_command)]),
                        label_padding,
                    );
                }
                _ => {
                    print_aligned(
                        t("info.check"),
                        &format!("{} {}", style(t("info.failed")).red().bold(), error),
                        label_padding,
                    );
                }
            },
        }

        // Propagate non-zero exit status so automation (CI scripts, install
        // checks, health probes) can rely on `goose info --check` as a
        // pre-flight verifier.
        if result.is_err() {
            return Err(anyhow!(t("info.check_failed")));
        }
    }

    Ok(())
}
