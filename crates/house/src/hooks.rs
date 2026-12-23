use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::words;

const TEMPLATE: &str = include_str!("template.yaml");
pub const FILE: &str = ".pre-commit-config.yaml";
const HEADER: &str = "# house hooks";
const USAGE: &str = "usage: house hooks [--no-decisions] [--regen] [--bans DIR]... [--lints DIR]... [--patches] [--deny] [--deny-args ARGS] [--clippy-base ARGS] [--clippy ARGS]... [--local FILE] | house hooks --check | house hooks --sync [--family-dir DIR]";
const CLIPPY_BASE: &str = "--all-targets";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mode {
    Render,
    Check,
    Sync { family_dir: Option<PathBuf> },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    pub decisions: bool,
    pub bans: Vec<String>,
    pub lints: Vec<String>,
    pub patches: bool,
    pub deny: bool,
    pub clippy: Vec<String>,
    pub deny_args: Option<String>,
    pub regen: bool,
    pub clippy_base: Option<String>,
    pub local: Option<(String, String)>,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            decisions: true,
            deny: false,
            clippy: Vec::new(),
            regen: false,
            clippy_base: None,
            local: None,
            deny_args: None,
            bans: Vec::new(),
            lints: Vec::new(),
            patches: false,
        }
    }
}

impl Options {
    pub fn parse(args: &[String]) -> Result<(Options, bool), String> {
        let (o, mode) = Self::parse_mode_in(args, Path::new("."))?;
        match mode {
            Mode::Render => Ok((o, false)),
            Mode::Check => Ok((o, true)),
            Mode::Sync { .. } => Err(USAGE.into()),
        }
    }

    pub fn parse_mode_in(args: &[String], base: &Path) -> Result<(Options, Mode), String> {
        let mut o = Options::default();
        let mut check = false;
        let mut sync = false;
        let mut family_dir: Option<PathBuf> = None;
        let mut iter = args.iter();
        while let Some(a) = iter.next() {
            match a.as_str() {
                "--no-decisions" => o.decisions = false,
                "--deny" => o.deny = true,
                "--patches" => o.patches = true,
                "--check" => check = true,
                "--sync" => sync = true,
                "--family-dir" => {
                    let dir = iter.next().ok_or("--family-dir needs a directory")?;
                    if dir.trim().is_empty() {
                        return Err("--family-dir needs a directory".into());
                    }
                    family_dir = Some(PathBuf::from(dir));
                }
                "--bans" => add_dir(&mut o.bans, a, iter.next())?,
                "--lints" => add_dir(&mut o.lints, a, iter.next())?,
                "--regen" => o.regen = true,
                "--deny-args" => {
                    let extra = iter.next().ok_or("--deny-args needs its cargo deny arguments")?;
                    if extra.trim().is_empty() || extra.contains(['\n', '\r']) {
                        return Err("--deny-args needs arguments on one line".into());
                    }
                    o.deny = true;
                    o.deny_args = Some(extra.clone());
                }
                "--clippy-base" => {
                    let base_args = iter.next().ok_or("--clippy-base needs its cargo clippy arguments")?;
                    if base_args.trim().is_empty() || base_args.contains(['\n', '\r']) {
                        return Err("--clippy-base needs arguments on one line".into());
                    }
                    o.clippy_base = Some(base_args.clone());
                }
                "--local" => {
                    let path = iter.next().ok_or("--local needs a file")?;
                    let full = base.join(path);
                    let text = std::fs::read_to_string(&full).map_err(|e| format!("--local {path}: {e}"))?;
                    o.local = Some((path.clone(), text.replace("\r\n", "\n")));
                }
                "--clippy" => {
                    let extra = iter.next().ok_or("--clippy needs its cargo clippy arguments")?;
                    if extra.trim().is_empty() || extra.contains(['\n', '\r']) {
                        return Err("--clippy needs arguments on one line".into());
                    }
                    o.clippy.push(extra.clone());
                }
                _ => return Err(USAGE.into()),
            }
        }
        if check && sync {
            return Err("pass either --check or --sync, not both".into());
        }
        if family_dir.is_some() && !sync {
            return Err("--family-dir requires --sync".into());
        }
        if o.deny && !o.bans.is_empty() {
            return Err("--bans replaces --deny and --deny-args; name one form".into());
        }
        let mode = if check {
            Mode::Check
        } else if sync {
            Mode::Sync { family_dir }
        } else {
            Mode::Render
        };
        Ok((o, mode))
    }

    pub fn command_line(&self) -> String {
        let mut line = String::new();
        if !self.decisions {
            line.push_str(" --no-decisions");
        }
        if self.regen {
            line.push_str(" --regen");
        }
        for dir in &self.bans {
            line.push_str(" --bans ");
            line.push_str(&words::quote(dir));
        }
        for dir in &self.lints {
            line.push_str(" --lints ");
            line.push_str(&words::quote(dir));
        }
        match &self.deny_args {
            Some(extra) => {
                line.push_str(" --deny-args ");
                line.push_str(&words::quote(extra));
            }
            None if self.deny => line.push_str(" --deny"),
            None => {}
        }
        if self.patches {
            line.push_str(" --patches");
        }
        if let Some(base) = &self.clippy_base {
            line.push_str(" --clippy-base ");
            line.push_str(&words::quote(base));
        }
        for c in &self.clippy {
            line.push_str(" --clippy ");
            line.push_str(&words::quote(c));
        }
        if let Some((path, _)) = &self.local {
            line.push_str(" --local ");
            line.push_str(&words::quote(path));
        }
        line
    }

    fn block_on(&self, name: &str) -> Result<usize, String> {
        match name {
            "decisions" => Ok(usize::from(self.decisions)),
            "deny" => Ok(usize::from(self.deny)),
            "regen" => Ok(usize::from(self.regen && self.decisions)),
            "local" => Ok(usize::from(self.local.is_some())),
            "clippy" => Ok(self.clippy.len()),
            "bans" => Ok(self.bans.len()),
            "lints" => Ok(usize::from(!self.lints.is_empty())),
            "patches" => Ok(usize::from(self.patches)),
            _ => Err(format!("template: unknown block {name}")),
        }
    }
}

fn fill(line: &str, vars: &[(&str, &str)]) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let found = after.find("}}").and_then(|end| {
            let key = &after[..end];
            vars.iter().find(|(k, _)| *k == key).map(|(_, v)| (end, *v))
        });
        match found {
            Some((end, value)) => {
                out.push_str(value);
                rest = &after[end + 2..];
            }
            None => {
                out.push_str("{{");
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

fn yaml_scalar(s: &str) -> String {
    let risky = s.contains(": ")
        || s.contains(" #")
        || ends_colon(s)
        || s.contains('\t')
        || s.starts_with(|c: char| "-?:,[]{}#&*!|>'\"%@`".contains(c) || c.is_whitespace())
        || s.ends_with(char::is_whitespace);
    if risky { format!("'{}'", s.replace('\'', "''")) } else { s.to_string() }
}

fn ends_colon(s: &str) -> bool {
    s.ends_with(':')
}

pub fn render(options: &Options) -> String {
    let opts = options.command_line();
    let base = self_base(options);
    let deny = options.deny_args.as_ref().map_or_else(|| "check bans".to_string(), |a| format!("{a} check bans"));
    let lints = lints_entry(&options.lints);
    let globals = [("options", opts.as_str()), ("base", base.as_str()), ("deny", deny.as_str()), ("lints", lints.as_str())];
    let mut out = String::new();
    let mut lines = TEMPLATE.lines();
    while let Some(line) = lines.next() {
        if let Some(block) = line.strip_prefix("#{") {
            let body: Vec<&str> = lines.by_ref().take_while(|l| *l != "#}").collect();
            let times = options.block_on(block).expect("template block");
            if let (true, Some((_, text))) = (block == "local", &options.local) {
                for l in text.lines() {
                    if !l.trim().is_empty() {
                        out.push_str("      ");
                        out.push_str(l);
                    }
                    out.push('\n');
                }
                continue;
            }
            for i in 0..times {
                let pass = match block {
                    "clippy" => options.clippy.get(i).map(|args| clippy_pass(i, args)),
                    "bans" => options.bans.get(i).map(|dir| bans_pass(dir)),
                    _ => None,
                };
                let mut vars = globals.to_vec();
                if let Some([n, name, entry]) = &pass {
                    vars.extend([("n", n.as_str()), ("name", name.as_str()), ("entry", entry.as_str())]);
                }
                for l in &body {
                    out.push_str(&fill(l, &vars));
                    out.push('\n');
                }
            }
            continue;
        }
        out.push_str(&fill(line, &globals));
        out.push('\n');
    }
    out
}

fn self_base(options: &Options) -> String {
    options.clippy_base.clone().unwrap_or_else(|| CLIPPY_BASE.to_string())
}

fn clippy_pass(i: usize, args: &str) -> [String; 3] {
    [(i + 2).to_string(), yaml_scalar(&format!("clippy {args}")), yaml_scalar(&format!("cargo clippy {args}"))]
}

fn add_dir(dirs: &mut Vec<String>, flag: &str, dir: Option<&String>) -> Result<(), String> {
    let dir = dir.ok_or_else(|| format!("{flag} needs a workspace directory"))?;
    if !plain_dir(dir) {
        return Err(format!("{flag} {dir}: name `.` or a relative directory with `/` separators"));
    }
    if dirs.contains(dir) {
        return Err(format!("{flag} {dir} is named twice"));
    }
    dirs.push(dir.clone());
    Ok(())
}

fn lints_entry(dirs: &[String]) -> String {
    let mut entry = "house lints --check".to_string();
    if dirs != ["."] {
        for dir in dirs {
            entry.push_str(" --manifest ");
            entry.push_str(&if dir == "." { "Cargo.toml".to_string() } else { format!("{dir}/Cargo.toml") });
        }
    }
    yaml_scalar(&entry)
}

fn plain_dir(dir: &str) -> bool {
    let bad = |c: char| c.is_whitespace() || c == ':' || c == char::from(92);
    let name = |part: &str| !part.is_empty() && part != "." && part != ".." && !part.contains(bad);
    dir == "." || dir.split('/').all(name)
}

fn bans_pass(dir: &str) -> [String; 3] {
    if dir == "." {
        return [String::new(), "convergence".into(), "house convergence".into()];
    }
    let entry = format!("house convergence --manifest {dir}/Cargo.toml");
    [format!("-{}", dir.replace('/', "-")), yaml_scalar(&format!("convergence {dir}")), yaml_scalar(&entry)]
}

fn options_from_header(text: &str, base: &Path) -> Result<Options, String> {
    let first = text.lines().next().unwrap_or("");
    let rest = first
        .strip_prefix(HEADER)
        .filter(|r| r.is_empty() || r.starts_with(char::is_whitespace))
        .ok_or_else(|| format!("{FILE} does not start with `{HEADER}`; write it with `house hooks`"))?;
    let words = words::split(rest).map_err(|e| format!("{FILE}: first line: {e}"))?;
    let (options, mode) = Options::parse_mode_in(&words, base).map_err(|e| format!("{FILE}: first line: {e}"))?;
    match mode {
        Mode::Render => Ok(options),
        Mode::Check => Err(format!("{FILE}: first line names --check")),
        Mode::Sync { .. } => Err(format!("{FILE}: first line names --sync")),
    }
}

pub fn check_text(text: &str) -> Result<(), String> {
    check_text_in(text, Path::new("."))
}

fn check_text_in(text: &str, base: &Path) -> Result<(), String> {
    let text = text.replace("\r\n", "\n");
    let options = options_from_header(&text, base)?;
    if text == render(&options) {
        Ok(())
    } else {
        Err(format!(
            "{FILE} differs from what `house hooks{}` writes; rerun it into the file",
            options.command_line()
        ))
    }
}

pub fn sync_repo(repo_dir: &Path) -> Result<bool, String> {
    let path = repo_dir.join(FILE);
    let raw = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let normalized = raw.replace("\r\n", "\n");
    let options = options_from_header(&normalized, repo_dir)?;
    let want = render(&options);
    if normalized == want {
        return Ok(false);
    }
    std::fs::write(&path, want).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(true)
}

pub fn sync_family(family_dir: &Path) -> Result<(Vec<String>, usize, Vec<String>), String> {
    let entries = std::fs::read_dir(family_dir).map_err(|e| format!("{}: {e}", family_dir.display()))?;
    let mut dirs: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| e.path())
        .collect();
    dirs.sort();
    let mut updated = Vec::new();
    let mut current = 0usize;
    let mut skipped = Vec::new();
    for dir in dirs {
        let hook = dir.join(FILE);
        if !hook.is_file() {
            continue;
        }
        let name = dir.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let raw = std::fs::read_to_string(&hook).map_err(|e| format!("{}: {e}", hook.display()))?;
        let first = raw.lines().next().unwrap_or("");
        let has_header = first.strip_prefix(HEADER).is_some_and(|r| r.is_empty() || r.starts_with(char::is_whitespace));
        if !has_header {
            skipped.push(name);
            continue;
        }
        if sync_repo(&dir)? {
            updated.push(name);
        } else {
            current += 1;
        }
    }
    Ok((updated, current, skipped))
}

fn run_sync(family_dir: Option<&Path>) -> ExitCode {
    if let Some(dir) = family_dir {
        match sync_family(dir) {
            Ok((updated, current, skipped)) => {
                for name in &updated {
                    eprintln!("house hooks --sync: updated {name}");
                }
                if !skipped.is_empty() {
                    eprintln!("house hooks --sync: skipped hand-written: {}", skipped.join(", "));
                }
                eprintln!("house hooks --sync: {} updated, {current} already current", updated.len());
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("house hooks: {e}");
                ExitCode::FAILURE
            }
        }
    } else {
        match sync_repo(Path::new(".")) {
            Ok(true) => {
                eprintln!("house hooks --sync: updated {FILE}");
                ExitCode::SUCCESS
            }
            Ok(false) => {
                eprintln!("house hooks --sync: {FILE} already current");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("house hooks: {e}");
                ExitCode::FAILURE
            }
        }
    }
}

pub fn run(args: &[String]) -> ExitCode {
    let (options, mode) = match Options::parse_mode_in(args, Path::new(".")) {
        Ok(parsed) => parsed,
        Err(e) => {
            eprintln!("house hooks: {e}");
            return ExitCode::from(2);
        }
    };
    match mode {
        Mode::Render => {
            print!("{}", render(&options));
            ExitCode::SUCCESS
        }
        Mode::Check => {
            if options != Options::default() {
                eprintln!("house hooks: --check reads its options from the file's first line; pass none");
                return ExitCode::from(2);
            }
            match std::fs::read_to_string(FILE).map_err(|e| format!("{FILE}: {e}")).and_then(|t| check_text(&t)) {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("house hooks: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        Mode::Sync { family_dir } => {
            if options != Options::default() {
                eprintln!("house hooks: --sync reads its options from each file's first line; pass none");
                return ExitCode::from(2);
            }
            run_sync(family_dir.as_deref())
        }
    }
}

#[cfg(test)]
mod tests;
