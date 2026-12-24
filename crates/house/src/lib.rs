pub mod args;
pub mod background;
pub mod builds;
pub mod checkouts;
pub mod convergence;
pub mod cycles;
pub mod daily;
pub mod doc_audit;
pub mod duplicates;
pub mod fleet;
pub mod hooks;
pub mod json;
pub mod lints;
pub mod notes;
pub mod patches;
pub mod remote;
pub mod resolved;
pub mod suites;
pub mod text;
pub mod watch;
pub mod words;

use std::process::ExitCode;

const USAGE: &str = "usage: house --version | line-ceiling [--config PATH] FILE... | decisions <check|regen [--stage]|lookup ...|anchors ...> | resolved <record|push|show COMMIT [--write [--force]]> | hooks [--no-decisions] [--bans DIR]... [--lints DIR]... [--patches] [--clippy ARGS]... | hooks --check | hooks --sync [--family-dir DIR] | cycles [--family-dir DIR | --remote] [--repo NAME]... [--allowlist PATH] [--dev-warn] [--strict-locks] [--verbose] [--json] | doc-audit [--json] [--root DIR] [path options] | patches --from URL [--branch B] [--forks PREFIX] [--manifest PATH]... [--family-dir DIR | --remote] | patches --check | convergence [--manifest PATH]... [--repo NAME] [--rows FEATURE,...] [--targets TRIPLE,...] [--all] | convergence --list | lints | lints --check [--manifest PATH]... | duplicates [--manifest PATH]... [--repo NAME] | watch --floor-gb GB --build-dir DIR [--interval SECS] -- COMMAND [ARGS]... | checkouts prune [--cargo-home DIR] [--dry-run] | builds prune [--root DIR] [--cache-gb GB] [--total-gb GB] [--idle-mins MINS] [--dry-run] | remote ... | fleet [--ssh-config PATH] [--eidetic DIR] [--host HOST]... [--local-only] [--force] [--dry-run] [--timeout SECS] | suites <list | path SUITE | state SUITE [--within FOLDER] | check [SUITE]... | refresh [SUITE]... [--to COMMIT]> [--dir DIR]";

pub fn version_line() -> String {
    format!("house {} ({})", env!("CARGO_PKG_VERSION"), env!("HOUSE_GIT_SHA"))
}

pub fn run(args: &[String]) -> ExitCode {
    let rest = args.get(1..).unwrap_or_default();
    match args.first().map(String::as_str) {
        Some("--version" | "-V" | "version") if rest.is_empty() => {
            println!("{}", version_line());
            ExitCode::SUCCESS
        }
        Some("line-ceiling") => line_ceiling::run(rest.to_vec()),
        Some("decisions") => responsa::cli::run_args(rest),
        Some("resolved") => resolved::run(rest),
        Some("hooks") => hooks::run(rest),
        Some("cycles") => cycles::run(rest),
        Some("doc-audit") => doc_audit::run(rest),
        Some("patches") => patches::run(rest),
        Some("convergence") => convergence::run(rest),
        Some("lints") => lints::run(rest),
        Some("duplicates") => duplicates::run(rest),
        Some("watch") => watch::run(rest),
        Some("checkouts") => checkouts::run(rest),
        Some("builds") => builds::run(rest),
        Some("remote") => remote::run(rest),
        Some("fleet") => fleet::run(rest),
        Some("suites") => suites::run(rest),
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}
