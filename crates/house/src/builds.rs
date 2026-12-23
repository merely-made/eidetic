use std::borrow::Cow;
use std::fs::{DirEntry, File, Metadata, TryLockError};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, SystemTime};

use crate::args::Options;
use crate::checkouts::dirs;
use crate::daily::{EVERY, Stamp};

const USAGE: &str =
    "usage: house builds prune [--root DIR] [--cache-gb GB] [--total-gb GB] [--idle-mins MINS] [--dry-run]";

pub const STAMP: &str = ".house-builds-pruned";
pub const LIMITS: &str = "house-builds.toml";
const MARK: &str = ".rustc_info.json";
const DOOMED: &str = ".pruned-";
const TURN: &str = ".house-builds-pruned.running";
const RETRY: Duration = Duration::from_secs(3 * 3600);
const IN_USE: &str = "in use";
const SEES_PROGRAMS: bool = cfg!(any(windows, target_os = "linux"));
const GB: f64 = 1_073_741_824.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Limits {
    pub cache_gb: f64,
    pub total_gb: f64,
    pub idle_mins: f64,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits { cache_gb: 60.0, total_gb: 300.0, idle_mins: 360.0 }
    }
}

impl Limits {
    fn set(&mut self, key: &str, value: f64) -> Result<(), String> {
        let slot = match key {
            "cache_gb" => &mut self.cache_gb,
            "total_gb" => &mut self.total_gb,
            "idle_mins" => &mut self.idle_mins,
            _ => return Err(format!("{key} is not cache_gb, total_gb or idle_mins")),
        };
        if !(0.0..=1e9).contains(&value) {
            return Err(format!("{key} expects a number from 0 up, not {value}"));
        }
        *slot = value;
        Ok(())
    }

    pub fn parse(text: &str) -> Result<Limits, String> {
        let mut limits = Limits::default();
        for (key, value) in &text.parse::<toml::Table>().map_err(|e| e.to_string())? {
            let number = value.as_float().or_else(|| value.as_integer().map(|i| i as f64));
            limits.set(key, number.ok_or_else(|| format!("{key} is not a number"))?)?;
        }
        Ok(limits)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Cache {
    pub path: PathBuf,
    pub bytes: u64,
    pub used: SystemTime,
}

#[derive(Debug, Default)]
pub struct Outcome {
    pub gone: Vec<Cache>,
    pub kept: Vec<(Cache, String)>,
    pub left: u64,
}

pub fn run(args: &[String]) -> ExitCode {
    if args.first().map(String::as_str) != Some("prune") {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    }
    if !SEES_PROGRAMS {
        eprintln!("house builds: this system does not tell which programs run from a cache, so none is deleted");
        return ExitCode::FAILURE;
    }
    let (root, limits, dry) = match settings(&args[1..]) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("house builds: {e}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    match prune(&root, limits, dry) {
        Ok((outcome, failed)) => {
            report(&root, limits, dry, &outcome);
            if !dry && !outcome.kept.is_empty() {
                let _ = Stamp::new(&root, STAMP).due_in(RETRY);
            }
            for (path, why) in &failed {
                eprintln!("house builds: could not delete {}: {why}", path.display());
            }
            if failed.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
        }
        Err(e) => {
            eprintln!("house builds: {}: {e}", root.display());
            ExitCode::FAILURE
        }
    }
}

fn settings(args: &[String]) -> Result<(PathBuf, Limits, bool), String> {
    let o = Options::parse(args, &["dry-run"], &["root", "cache-gb", "total-gb", "idle-mins"])?;
    let root = match o.value("root") {
        Some(dir) => std::path::absolute(dir).map_err(|e| format!("--root {dir}: {e}"))?,
        None => shared_root().ok_or("CARGO_BUILD_BUILD_DIR names no shared folder: pass --root")?,
    };
    let file = root.join(LIMITS);
    let mut limits = if file.is_file() {
        std::fs::read_to_string(&file)
            .map_err(|e| e.to_string())
            .and_then(|text| Limits::parse(&text))
            .map_err(|e| format!("{}: {e}", file.display()))?
    } else {
        Limits::default()
    };
    for name in ["cache-gb", "total-gb", "idle-mins"] {
        if let Some(text) = o.value(name) {
            let number = text.parse().map_err(|_| format!("--{name} expects a number, not {text}"))?;
            limits.set(&name.replace('-', "_"), number)?;
        }
    }
    Ok((root, limits, o.flag("dry-run")))
}

pub fn shared_root() -> Option<PathBuf> {
    root_of(&std::env::var("CARGO_BUILD_BUILD_DIR").ok()?)
}

fn root_of(template: &str) -> Option<PathBuf> {
    let (fixed, _) = template.split_once('{')?;
    let root = PathBuf::from(fixed.strip_suffix(['/', '\\'])?);
    (root.is_absolute() && root.parent().is_some()).then_some(root)
}

pub fn daily() {
    if let Some(root) = shared_root().filter(|r| SEES_PROGRAMS && r.is_dir()) {
        Stamp::new(&root, STAMP).prune("build cache", &["builds", "prune", "--root"]);
    }
}

pub fn prune(root: &Path, limits: Limits, dry: bool) -> std::io::Result<(Outcome, Vec<(PathBuf, String)>)> {
    let _turn = if dry { None } else { Some(turn(root)?) };
    let unfinished: Vec<Cache> = set_aside_before(root)?.into_iter().map(measure).collect();
    if !dry {
        clear(root, Duration::ZERO)?;
    }
    let idle = Duration::from_secs_f64(limits.idle_mins * 60.0);
    let mut outcome = choose(scan(root)?, limits, |cache| {
        if recent(cache.used, idle) || hold(&cache.path).is_none() || busy(&cache.path, idle) {
            return Err(IN_USE.into());
        }
        if dry { Ok(()) } else { set_aside(root, &cache.path, idle) }
    });
    outcome.gone.splice(0..0, unfinished);
    let failed = if dry { Vec::new() } else { clear(root, idle)? };
    let stays = |c: &mut Cache| failed.iter().any(|(dir, _)| *dir == c.path || *dir == aside(root, &c.path));
    outcome.left += outcome.gone.extract_if(.., stays).map(|c| c.bytes).sum::<u64>();
    Ok((outcome, failed))
}

fn turn(root: &Path) -> std::io::Result<File> {
    let file = File::options().create(true).truncate(false).write(true).open(root.join(TURN))?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(TryLockError::WouldBlock) => Err(std::io::Error::other("another prune is at work here")),
        Err(TryLockError::Error(e)) => Err(e),
    }
}

pub fn choose(
    mut caches: Vec<Cache>,
    limits: Limits,
    mut take: impl FnMut(&Cache) -> Result<(), String>,
) -> Outcome {
    let mut out = Outcome::default();
    caches.sort_by(|a, b| a.used.cmp(&b.used).then_with(|| a.path.cmp(&b.path)));
    let (large, rest): (Vec<_>, Vec<_>) = caches.into_iter().partition(|c| gb(c.bytes) > limits.cache_gb);
    for cache in large {
        match take(&cache) {
            Ok(()) => out.gone.push(cache),
            Err(why) => out.kept.push((cache, why)),
        }
    }
    out.left = rest.iter().map(|c| c.bytes).sum();
    let mut passed = Vec::new();
    for cache in rest {
        if gb(out.left) <= limits.total_gb {
            break;
        }
        match take(&cache) {
            Ok(()) => {
                out.left -= cache.bytes;
                out.gone.push(cache);
            }
            Err(why) => passed.push((cache, why)),
        }
    }
    out.left += out.kept.iter().map(|(c, _)| c.bytes).sum::<u64>();
    if gb(out.left) > limits.total_gb {
        out.kept.append(&mut passed);
    }
    out
}

pub fn scan(root: &Path) -> std::io::Result<Vec<Cache>> {
    let outer = dirs(std::fs::read_dir(root)?).filter(|d| hex(&name(d), 2));
    let inner = outer.filter_map(|d| std::fs::read_dir(d).ok()).flat_map(dirs);
    let marked = |d: &PathBuf| hex(&name(d), 14) && d.join(MARK).is_file();
    let mut found: Vec<Cache> = inner.filter(marked).map(measure).collect();
    found.retain(|c| marked(&c.path));
    Ok(found)
}

fn name(dir: &Path) -> Cow<'_, str> {
    dir.file_name().unwrap_or_default().to_string_lossy()
}

fn hex(name: &str, digits: usize) -> bool {
    name.len() == digits && name.bytes().all(|b| b.is_ascii_hexdigit())
}

fn measure(path: PathBuf) -> Cache {
    let (mut bytes, mut used) = (0, read_at(&path));
    walk(&path, |_, meta| {
        used = latest(used, meta.modified());
        if !meta.is_dir() {
            bytes += meta.len();
        }
    });
    Cache { path, bytes, used }
}

fn walk(cache: &Path, mut each: impl FnMut(&DirEntry, &Metadata)) {
    let mut open = vec![cache.to_path_buf()];
    while let Some(dir) = open.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for entry in entries.filter_map(Result::ok) {
            let Ok(meta) = entry.metadata() else { continue };
            if meta.is_dir() {
                open.push(entry.path());
            }
            each(&entry, &meta);
        }
    }
}

fn read_at(cache: &Path) -> SystemTime {
    let times = std::fs::metadata(cache.join(MARK)).map(|m| [m.modified(), m.accessed()]);
    times.into_iter().flatten().filter_map(Result::ok).max().unwrap_or(SystemTime::UNIX_EPOCH)
}

fn latest(used: SystemTime, time: std::io::Result<SystemTime>) -> SystemTime {
    time.ok().filter(|t| *t < SystemTime::now() + EVERY).map_or(used, |t| used.max(t))
}

fn recent(used: SystemTime, idle: Duration) -> bool {
    SystemTime::now().duration_since(used).map_or(true, |d| d < idle)
}

fn busy(cache: &Path, idle: Duration) -> bool {
    let (mut used, mut runs) = (read_at(cache), false);
    walk(cache, |entry, meta| {
        used = latest(used, meta.modified());
        runs = runs || running(entry, meta);
    });
    runs || recent(used, idle)
}

fn running(entry: &DirEntry, meta: &Metadata) -> bool {
    program(entry, meta)
        && !meta.permissions().readonly()
        && File::options().write(true).open(entry.path()).is_err()
}

#[cfg(windows)]
fn program(entry: &DirEntry, _: &Metadata) -> bool {
    let path = entry.path();
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe") || e.eq_ignore_ascii_case("dll"))
}

#[cfg(unix)]
fn program(_: &DirEntry, meta: &Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    meta.is_file() && meta.permissions().mode() & 0o111 != 0
}

fn locks(cache: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut level = vec![cache.to_path_buf()];
    for _ in 0..3 {
        let mut below = Vec::new();
        for entry in level.iter().filter_map(|d| std::fs::read_dir(d).ok()).flatten().filter_map(Result::ok) {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                below.push(entry.path());
            } else if name.starts_with(".cargo") && name.ends_with("lock") {
                found.push(entry.path());
            }
        }
        level = below;
    }
    found
}

fn hold(cache: &Path) -> Option<Vec<File>> {
    let mut held = Vec::new();
    for lock in locks(cache) {
        let file = File::options().read(true).write(true).open(lock).ok()?;
        file.try_lock().ok()?;
        held.push(file);
    }
    Some(held)
}

fn aside(root: &Path, cache: &Path) -> PathBuf {
    let hash: Vec<_> = cache.strip_prefix(root).unwrap_or(cache).iter().map(|p| p.to_string_lossy()).collect();
    root.join(format!("{DOOMED}{}", hash.join("-")))
}

pub fn set_aside(root: &Path, cache: &Path, idle: Duration) -> Result<(), String> {
    let aside = aside(root, cache);
    let mut held = hold(cache).ok_or(IN_USE)?;
    if cfg!(windows) {
        held.clear();
    }
    match std::fs::rename(cache, &aside) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
        moved => moved.map_err(|e| e.to_string())?,
    }
    drop(held);
    if !busy(&aside, idle) {
        return Ok(());
    }
    std::fs::rename(&aside, cache).map_err(|e| format!("{IN_USE}, but still at {}: {e}", aside.display()))?;
    Err(IN_USE.into())
}

fn set_aside_before(root: &Path) -> std::io::Result<Vec<PathBuf>> {
    let found = dirs(std::fs::read_dir(root)?).filter(|d| {
        let name = name(d);
        let hash = name.strip_prefix(DOOMED).and_then(|n| n.split_once('-'));
        hash.is_some_and(|(outer, inner)| hex(outer, 2) && hex(inner, 14))
    });
    Ok(found.collect())
}

pub fn clear(root: &Path, idle: Duration) -> std::io::Result<Vec<(PathBuf, String)>> {
    let mut failed = Vec::new();
    for dir in set_aside_before(root)? {
        if busy(&dir, idle) {
            failed.push((dir, IN_USE.into()));
        } else if let Err(e) = std::fs::remove_dir_all(&dir) {
            failed.push((dir, e.to_string()));
        }
    }
    Ok(failed)
}

fn report(root: &Path, limits: Limits, dry: bool, outcome: &Outcome) {
    if dry {
        for cache in &outcome.gone {
            println!("{:7.1} GB  {}", gb(cache.bytes), cache.path.display());
        }
    }
    eprintln!(
        "house builds: {} {} build caches under {}: {:.1} GB; {:.1} GB left (limits: {} GB each, {} GB in all)",
        if dry { "would delete" } else { "deleted" },
        outcome.gone.len(),
        root.display(),
        gb(outcome.gone.iter().map(|c| c.bytes).sum()),
        gb(outcome.left),
        limits.cache_gb,
        limits.total_gb
    );
    for (cache, why) in &outcome.kept {
        eprintln!("house builds: kept {} ({:.1} GB): {why}", cache.path.display(), gb(cache.bytes));
    }
}

fn gb(bytes: u64) -> f64 {
    bytes as f64 / GB
}

#[cfg(test)]
mod tests {
    use super::*;

    const EACH: u64 = 1 << 30;

    fn caches(rows: &[(&str, u64, u64)]) -> Vec<Cache> {
        let now = SystemTime::now();
        rows.iter()
            .map(|(name, size, hours)| Cache {
                path: PathBuf::from(name),
                bytes: size * EACH,
                used: now - Duration::from_secs(hours * 3600),
            })
            .collect()
    }

    fn names<'a>(caches: impl IntoIterator<Item = &'a Cache>) -> Vec<String> {
        caches.into_iter().map(|c| c.path.display().to_string()).collect()
    }

    fn picked(rows: &[(&str, u64, u64)], in_use: &[&str]) -> (Vec<String>, Vec<String>, u64) {
        let limits = Limits { cache_gb: 60.0, total_gb: 100.0, idle_mins: 0.0 };
        let out = choose(caches(rows), limits, |c| {
            if in_use.contains(&c.path.to_str().unwrap()) { Err("in use".into()) } else { Ok(()) }
        });
        (names(&out.gone), names(out.kept.iter().map(|(c, _)| c)), out.left / EACH)
    }

    #[test]
    fn large_caches_go_first_then_the_least_recently_used_until_the_total_fits() {
        let rows = [("new", 40, 1), ("big", 61, 2), ("mid", 40, 5), ("old", 30, 90), ("older", 5, 100)];
        assert_eq!(picked(&rows, &[]), (vec!["big".into(), "older".into(), "old".into()], vec![], 80));
        assert_eq!(picked(&rows[..1], &[]), (vec![], vec![], 40));
        assert_eq!(picked(&[("even", 60, 9), ("full", 40, 1)], &[]), (vec![], vec![], 100));
    }

    #[test]
    fn a_large_cache_in_use_waits_and_no_other_goes_in_its_place() {
        let rows = [("big", 90, 0), ("mid", 50, 5), ("old", 40, 90)];
        assert_eq!(picked(&rows, &["big"]), (vec![], vec!["big".into()], 180));
    }

    #[test]
    fn a_small_cache_in_use_is_passed_over_for_the_next_oldest() {
        let rows = [("a", 50, 90), ("b", 40, 50), ("c", 45, 5)];
        assert_eq!(picked(&rows, &["a"]), (vec!["b".into()], vec![], 95));
        assert_eq!(picked(&rows, &["a", "b", "c"]), (vec![], vec!["a".into(), "b".into(), "c".into()], 135));
    }

    #[test]
    fn a_shared_folder_is_what_comes_before_the_template() {
        let base = if cfg!(windows) { "C:" } else { "" };
        let shared = Some(PathBuf::from(format!("{base}/t/build")));
        assert_eq!(root_of(&format!("{base}/t/build/{{workspace-path-hash}}")), shared);
        assert_eq!(root_of(&format!("{base}/t/build/{{workspace-path-hash}}/y")), shared);
        assert_eq!(root_of(&format!("{base}/t/build-{{workspace-path-hash}}")), None, "/t holds more than caches");
        for none in ["{workspace-root}/target/build", "t/build/{workspace-path-hash}", "{cargo-cache-home}/b"] {
            assert_eq!(root_of(none), None, "{none}");
        }
        assert_eq!(root_of(&format!("{base}/{{workspace-path-hash}}")), None);
        assert_eq!(root_of(&format!("{base}/t/build/graphshell")), None);
    }

    #[test]
    fn limits_come_from_the_file_and_a_misspelt_one_is_an_error() {
        let read = Limits::parse("total_gb = 200\nidle_mins = 1.5\n").unwrap();
        assert_eq!(read, Limits { cache_gb: 60.0, total_gb: 200.0, idle_mins: 1.5 });
        assert_eq!(Limits::parse("").unwrap(), Limits::default());
        for bad in ["total = 200", "total_gb = \"200\"", "total_gb = -1", "total_gb = nan", "total_gb ="] {
            assert!(Limits::parse(bad).is_err(), "{bad}");
        }
    }
}
