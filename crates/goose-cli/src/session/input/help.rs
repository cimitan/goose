use super::get_newline_key;
use crate::commands::configure::configure_command;
use crate::i18n::{format_message as tf, message as t};
use goose::agents::execute_commands::list_commands;
use goose::config::GooseMode;
use strum::VariantNames;

pub(super) fn help_text() -> String {
    let line = |usage: &str, id: &'static str| format!("{usage} - {}", t(id));
    let exit_usage = tf(
        "session.help.alias",
        &[("command", "/exit"), ("alias", "/quit")],
    );
    let help_usage = tf(
        "session.help.alias",
        &[("command", "/?"), ("alias", "/help")],
    );
    let modes = GooseMode::VARIANTS.join(", ");
    let mode = tf("session.help.mode", &[("modes", &modes)]);
    let newline_key = get_newline_key().to_ascii_uppercase();

    let mut lines = vec![
        t("session.help.commands").to_owned(),
        line(&exit_usage, "session.help.exit"),
        line("/t", "session.help.toggle_theme"),
        line("/t <name>", "session.help.set_theme"),
        line("/r", "session.help.toggle_tool_output"),
        line("/extension <command>", "session.help.extension"),
        line("/builtin <names>", "session.help.builtin"),
        line("/prompts [--extension <name>]", "session.help.prompts"),
        line("/prompt <n> [--info] [key=value...]", "session.help.prompt"),
        format!("/mode <name> - {mode}"),
        line("/model [name]", "session.help.model"),
        line("/model --provider <name> [model]", "session.help.provider"),
        line("/compact", "session.help.compact"),
    ];
    lines.extend(additional_builtin_help());
    lines.extend([
        line("/status", "session.help.status"),
        line("/edit [text]", "session.help.edit"),
        format!("               {}", t("session.help.editor_env")),
        line("/skills", "session.help.skills"),
        line(&help_usage, "session.help.show_help"),
        line("/clear", "session.help.clear"),
        line("/new", "session.help.new"),
        String::new(),
        t("session.help.navigation").to_owned(),
        line(t("session.help.enter_key"), "session.help.send"),
        line(&format!("Ctrl+{newline_key}"), "session.help.add_newline"),
        line("Ctrl+C", "session.help.interrupt"),
        line(t("session.help.arrow_keys"), "session.help.history"),
        line("GOOSE_CLI_BELL=true", "session.help.bell"),
    ]);
    lines.join("\n")
}

fn additional_builtin_help() -> impl Iterator<Item = String> {
    const DOCUMENTED_BUILTINS: &[&str] =
        &["prompts", "prompt", "compact", "clear", "skills", "status"];

    list_commands()
        .iter()
        .filter(|command| !DOCUMENTED_BUILTINS.contains(&command.name))
        .map(|command| {
            let description = match command.name {
                "doctor" => t("session.help.doctor"),
                "goal" => t("session.help.goal"),
                "grind" => t("session.help.grind"),
                _ => command.description,
            };
            format!("/{} - {description}", command.name)
        })
}

pub(super) fn print_editor_help() {
    let configure = configure_command();
    let set_editor = format!("{configure} set goose_prompt_editor \"vim\"");
    let use_inline = format!("{configure} set goose_prompt_editor_always false");
    let configure_editor = tf("session.help.editor_configure", &[("command", &set_editor)]);
    let editor_on_demand = tf("session.help.editor_on_demand", &[("command", &use_inline)]);

    println!(
        "{}\n  {}",
        t("session.help.editor_heading"),
        [
            t("session.help.editor_open"),
            t("session.help.editor_prefill"),
            t("session.help.editor_context"),
            &configure_editor,
            t("session.help.editor_fallback"),
            t("session.help.editor_default"),
            &editor_on_demand,
        ]
        .join("\n  "),
    );
}
