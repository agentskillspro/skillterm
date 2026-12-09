//! `skillterm completions <shell>` and the hidden `__cli-json`.

use anyhow::Result;
use clap::{Args, CommandFactory};
use clap_complete::Shell;
use serde_json::{Value, json};

#[derive(Args)]
pub struct Opts {
    /// Shell to generate completions for
    pub shell: Shell,
}

pub fn run<C: CommandFactory>(o: Opts) -> Result<()> {
    let mut cmd = C::command();
    clap_complete::generate(o.shell, &mut cmd, "skillterm", &mut std::io::stdout());
    Ok(())
}

/// Print the command tree as JSON. The website builds its CLI reference from
/// this and its tests fail if a documented command or flag does not exist.
pub fn cli_json<C: CommandFactory>() -> Result<()> {
    let cmd = C::command();
    println!("{}", serde_json::to_string_pretty(&describe(&cmd))?);
    Ok(())
}

fn describe(cmd: &clap::Command) -> Value {
    let args: Vec<Value> = cmd
        .get_arguments()
        .filter(|a| !a.is_hide_set() && a.get_id() != "help" && a.get_id() != "version")
        .map(|a| {
            json!({
                "id": a.get_id().as_str(),
                "long": a.get_long(),
                "short": a.get_short().map(|c| c.to_string()),
                "aliases": a.get_visible_aliases().unwrap_or_default(),
                "positional": a.is_positional(),
                "required": a.is_required_set(),
                "takes_value": a.get_action().takes_values(),
                "global": a.is_global_set(),
                "help": a.get_help().map(|h| h.to_string()),
                "possible_values": a.get_possible_values().iter().map(|v| v.get_name().to_string()).collect::<Vec<_>>(),
            })
        })
        .collect();
    let subs: Vec<Value> = cmd
        .get_subcommands()
        .filter(|s| !s.is_hide_set() && s.get_name() != "help")
        .map(describe)
        .collect();
    json!({
        "name": cmd.get_name(),
        "about": cmd.get_about().map(|a| a.to_string()),
        "aliases": cmd.get_visible_aliases().collect::<Vec<_>>(),
        "version": cmd.get_version(),
        "args": args,
        "subcommands": subs,
    })
}
