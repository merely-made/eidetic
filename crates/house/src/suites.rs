use std::path::Path;
use std::process::ExitCode;

use paredros::{Suite, Suites};
use serde_json::json;

use crate::args::Options;

pub mod refresh;

const USAGE: &str = "usage: house suites <list | path SUITE | state SUITE [--within FOLDER] | check [SUITE]... | refresh [SUITE]... [--to COMMIT]> [--dir DIR]";

pub fn run(args: &[String]) -> ExitCode {
    let Some((command, rest)) = args.split_first() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let named = rest.iter().take_while(|arg| !arg.starts_with("--")).count();
    let (names, options) = rest.split_at(named);
    let valued: &[&str] = match command.as_str() {
        "list" | "path" | "check" => &["dir"],
        "state" => &["dir", "within"],
        "refresh" => &["dir", "to"],
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    let wrong = match command.as_str() {
        "list" => named != 0,
        "path" | "state" => named != 1,
        _ => false,
    };
    let options = match Options::parse(options, &[], valued) {
        Ok(options) if !wrong => options,
        Ok(_) => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
        Err(e) => {
            eprintln!("house suites: {e}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let done = open(options.value("dir")).and_then(|suites| match command.as_str() {
        "list" => Ok(list(&suites)),
        "path" => suite(&suites, &names[0]).map(|found| found.folder().display().to_string()),
        "state" => state(&suite(&suites, &names[0])?, options.value("within").unwrap_or_default()),
        "check" => check(&suites, names),
        _ => refresh::run(&suites, names, options.value("to")),
    });
    match done {
        Ok(text) => {
            println!("{text}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("house suites: {e}");
            ExitCode::FAILURE
        }
    }
}

/// `--dir`, or the copy beside the repository that this runs in.
fn open(dir: Option<&str>) -> Result<Suites, String> {
    let found = match dir {
        Some(dir) => Suites::at(std::path::absolute(dir).map_err(|e| format!("--dir {dir}: {e}"))?),
        None => Suites::beside(std::env::current_dir().map_err(|e| e.to_string())?),
    };
    found.map_err(|e| e.to_string())
}

fn suite(suites: &Suites, path: &str) -> Result<Suite, String> {
    suites.suite(path).map_err(|e| e.to_string())
}

fn list(suites: &Suites) -> String {
    let width = suites.listed().iter().map(|s| s.path.len()).max().unwrap_or(0);
    let row = |s: &paredros::Listed| {
        let commit = s.commit.get(..10).unwrap_or(&s.commit);
        format!("{:width$}  {commit}  {}  {}", s.path, s.date, s.name)
    };
    suites.listed().iter().map(row).collect::<Vec<_>>().join("\n")
}

/// What a run records about the suite it read, after checking that the files are the ones named.
fn state(suite: &Suite, within: &str) -> Result<String, String> {
    suite.check(within).map_err(|e| e.to_string())?;
    let tree = suite.tree().map_err(|e| e.to_string())?;
    let listed = suite.listed();
    let state = json!({
        "suite": listed.path,
        "folder": suite.folder(),
        "commit": listed.commit,
        "date": listed.date,
        "tree": tree,
    });
    Ok(state.to_string())
}

/// Checks the named suites, or each one that is here. A sparse clone leaves suites out.
fn check(suites: &Suites, names: &[String]) -> Result<String, String> {
    let all: Vec<_> = suites.listed().iter().map(|s| s.path.clone()).collect();
    let mut lines = Vec::new();
    let mut wrong = Vec::new();
    for path in if names.is_empty() { &all } else { names } {
        match suites.suite(path) {
            Ok(found) => match found.check("") {
                Ok(()) => lines.push(format!("{path}: as listed")),
                Err(e) => wrong.push(e.to_string()),
            },
            Err(_) if names.is_empty() => lines.push(format!("{path}: not here")),
            Err(e) => wrong.push(e.to_string()),
        }
    }
    for listed in suites.listed() {
        if let Some(licence) = listed.licence_file.as_deref()
            && suites.root().join(Path::new(&listed.path)).is_dir()
            && !suites.root().join(licence).is_file()
        {
            wrong.push(format!("{}: there is no licence file {licence}", listed.path));
        }
    }
    if wrong.is_empty() { Ok(lines.join("\n")) } else { Err(wrong.join("\n")) }
}
