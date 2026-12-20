use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use super::record;
use super::runner::{self, Job};
use crate::args::Options;

pub const RUN_LINE: &str = "house-remote-run";
pub const RUNNING_LINE: &str = "house-remote-running";
pub const RUNNING_EXIT: u8 = 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    pub root: PathBuf,
}

impl Layout {
    pub fn worktree(&self, repo: &str) -> PathBuf {
        self.root.join(repo)
    }
    pub fn build_dir(&self, repo: &str) -> PathBuf {
        self.root.join("build").join(repo)
    }
    pub fn logs(&self) -> PathBuf {
        self.root.join("logs")
    }
    pub fn records(&self) -> PathBuf {
        self.root.join("records")
    }
    pub fn inbox(&self) -> PathBuf {
        self.root.join("inbox")
    }
    pub fn log(&self, id: &str) -> PathBuf {
        self.logs().join(format!("{id}.log"))
    }
    pub fn record(&self, id: &str) -> PathBuf {
        self.records().join(format!("{id}.json"))
    }
    pub fn error(&self, id: &str) -> PathBuf {
        self.records().join(format!("{id}.error"))
    }
    pub fn run_lock(&self) -> PathBuf {
        self.root.join(".run.lock")
    }
    pub fn run_id(&self) -> PathBuf {
        self.root.join(".run.id")
    }
}

pub fn layout(o: &Options) -> Result<Layout, String> {
    if let Some(root) = o.value("root") {
        let root = std::path::absolute(root).map_err(|e| format!("--root {root}: {e}"))?;
        return Ok(Layout { root });
    }
    let user = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    let home = std::env::var_os(user).filter(|h| !h.is_empty()).ok_or(format!("{user} is not set; pass --root"))?;
    Ok(Layout { root: PathBuf::from(home).join("lanes") })
}

pub fn git(dir: &Path, args: &[&str]) -> Result<String, String> {
    let mut cmd = Command::new("git");
    crate::resolved::elsewhere(&mut cmd).current_dir(dir).args(args).stdin(Stdio::null());
    let out = cmd.output().map_err(|e| format!("git {}: {e}", args.join(" ")))?;
    if !out.status.success() {
        return Err(format!("git {}: {}", args.join(" "), String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

pub fn dirty_count(dir: &Path) -> Result<u64, String> {
    Ok(git(dir, &["status", "--porcelain"])?.lines().filter(|l| !l.is_empty()).count() as u64)
}

pub fn heads(args: &[String]) -> Result<(), String> {
    let o = Options::parse(args, &[], &["repo", "root"])?;
    let repo = super::checked_name(o.value("repo").ok_or("--repo is required")?)?;
    let dir = layout(&o)?.worktree(repo);
    if dir.join(".git").exists() {
        let out = git(&dir, &["for-each-ref", "--format=%(objectname)", "refs/lanes/"])?;
        println!("{out}");
    }
    Ok(())
}

pub fn id_parts(repo: &str, id: &str) -> Option<(u64, u32)> {
    let rest = id.strip_prefix(repo)?.strip_prefix('-')?;
    let (secs, n) = match rest.split_once('-') {
        Some((s, n)) => (s, n.parse().ok()?),
        None => (rest, 1),
    };
    secs.bytes().all(|b| b.is_ascii_digit()).then(|| secs.parse().ok()).flatten().map(|s| (s, n))
}

pub fn latest_of<'a>(repo: &str, names: impl IntoIterator<Item = &'a str>) -> Option<String> {
    names
        .into_iter()
        .filter_map(|n| n.strip_suffix(".log"))
        .filter_map(|id| id_parts(repo, id).map(|p| (p, id)))
        .max()
        .map(|(_, id)| id.to_string())
}

fn allocate(l: &Layout, repo: &str) -> Result<String, String> {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    for n in 1..1000u32 {
        let id = if n == 1 { format!("{repo}-{secs}") } else { format!("{repo}-{secs}-{n}") };
        match OpenOptions::new().write(true).create_new(true).open(l.log(&id)) {
            Ok(_) => return Ok(id),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(format!("{}: {e}", l.log(&id).display())),
        }
    }
    Err("no free run id this second".into())
}

pub fn receive(args: &[String]) -> Result<u8, String> {
    let job = runner::parse(args)?;
    let l = &job.layout;
    for dir in [l.root.clone(), l.logs(), l.records(), l.inbox(), l.build_dir(&job.repo)] {
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let lock = OpenOptions::new().create(true).truncate(false).write(true).open(l.run_lock()).map_err(|e| e.to_string())?;
    if lock.try_lock().is_err() {
        let holder = std::fs::read_to_string(l.run_id()).unwrap_or_default();
        return Err(format!("another run holds {} ({holder}); the host builds one thing at a time", l.run_lock().display()));
    }
    let id = allocate(l, &job.repo)?;
    let bundle = intake(&job, &id)?;
    std::fs::write(l.run_id(), &id).map_err(|e| format!("{}: {e}", l.run_id().display()))?;
    let mut child = runner::spawn(&runner::run_args(&job, &id, bundle.as_deref()), &lock, &l.log(&id))?;
    drop(lock);
    let mut out = std::io::stdout();
    let _ = writeln!(out, "{RUN_LINE} {id}").and_then(|()| out.flush());
    runner::follow(&l.log(&id), 0, || !matches!(child.try_wait(), Ok(None)));
    finished(l, &id)
}

fn intake(job: &Job, id: &str) -> Result<Option<PathBuf>, String> {
    if job.bundle_bytes == 0 {
        return Ok(None);
    }
    let mut bytes = Vec::new();
    std::io::stdin().lock().take(job.bundle_bytes).read_to_end(&mut bytes).map_err(|e| format!("stdin: {e}"))?;
    if bytes.len() as u64 != job.bundle_bytes {
        return Err(format!("the bundle arrived short: {} of {} bytes", bytes.len(), job.bundle_bytes));
    }
    record::parse_bundle_header(&bytes)?;
    let path = job.layout.inbox().join(format!("{id}.bundle"));
    std::fs::write(&path, &bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(Some(path))
}

pub fn running(l: &Layout, id: &str) -> bool {
    let Ok(file) = File::open(l.run_lock()) else { return false };
    if file.try_lock_shared().is_ok() {
        let _ = file.unlock();
        return false;
    }
    std::fs::read_to_string(l.run_id()).is_ok_and(|held| held.trim() == id)
}

fn finished(l: &Layout, id: &str) -> Result<u8, String> {
    if let Ok(text) = std::fs::read_to_string(l.record(id)) {
        let exit = record::summarize(&text).map_or(1, |s| s.exit);
        print!("{RUN_LINE} {id}\n{text}");
        let _ = std::io::stdout().flush();
        return Ok(exit);
    }
    if let Ok(e) = std::fs::read_to_string(l.error(id)) {
        return Err(format!("run {id}: {}", e.trim()));
    }
    Err(format!("run {id} ended without a record; see {}", l.log(id).display()))
}

pub fn status(args: &[String]) -> Result<u8, String> {
    let o = Options::parse(args, &["latest", "wait"], &["run", "repo", "root"])?;
    let l = layout(&o)?;
    let id = match (o.value("run"), o.flag("latest"), o.value("repo")) {
        (Some(id), false, _) => super::checked_name(id)?.to_string(),
        (None, true, Some(repo)) => {
            let names = std::fs::read_dir(l.logs()).map_err(|e| format!("{}: {e}", l.logs().display()))?;
            let names: Vec<String> = names.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
            latest_of(super::checked_name(repo)?, names.iter().map(String::as_str)).ok_or(format!("no run of {repo} here"))?
        }
        _ => return Err("status takes --run ID, or --latest --repo NAME".into()),
    };
    if !l.log(&id).exists() {
        return Err(format!("no run {id} here"));
    }
    loop {
        if l.record(&id).exists() || l.error(&id).exists() || !running(&l, &id) {
            return finished(&l, &id);
        }
        if !o.flag("wait") {
            println!("{RUNNING_LINE} {id}");
            return Ok(RUNNING_EXIT);
        }
        let from = std::fs::metadata(l.log(&id)).map_or(0, |m| m.len());
        runner::follow(&l.log(&id), from, || !running(&l, &id));
    }
}
