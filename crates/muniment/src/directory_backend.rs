use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;

use crate::backend::{Backend, TransactFn, TransactionReader, WriteOp};
use crate::error::StoreError;

const RESERVED: &str = ".muniment";
const LOCK_FILE: &str = ".muniment-lock";
const REDO_FILE: &str = ".muniment-redo";
const REDO_STAGING_FILE: &str = ".muniment-redo.staging";
const TEMP_PREFIX: &str = ".muniment-tmp-";
const LOG_EXTENSION: &str = ".jsonl";
const REDO_MAGIC: &[u8] = b"muniment-redo/1\n";

#[derive(Clone)]
pub struct DirectoryBackend {
    inner: Arc<Inner>,
}

struct Inner {
    root: PathBuf,
    _lock: File,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    logs: LogCache,
    poisoned: Option<String>,
}

#[derive(Default)]
struct LogCache(HashMap<PathBuf, LogIndex>);

#[derive(Default)]
struct LogIndex {
    starts: Vec<u64>,
    end: u64,
    reader: Option<File>,
}

impl LogIndex {
    fn len(&self) -> u64 {
        self.starts.len() as u64
    }

    fn span(&self, index: u64) -> Option<(u64, u64)> {
        let at = usize::try_from(index).ok()?;
        let start = *self.starts.get(at)?;
        let next = self.starts.get(at + 1).copied().unwrap_or(self.end);
        Some((start, next - 1))
    }

    fn push(&mut self, line_len: u64) {
        self.starts.push(self.end);
        self.end += line_len + 1;
    }
}

enum Target {
    File(PathBuf),
    Entry { log: PathBuf, index: u64 },
}

enum LogEffect {
    Unchanged,
    Append(Vec<Vec<u8>>),
    Truncate(u64),
    Rewrite(Vec<Vec<u8>>),
    Remove,
}

struct Effects {
    files: BTreeMap<PathBuf, Option<Vec<u8>>>,
    logs: Vec<(PathBuf, LogEffect)>,
}

impl Effects {
    fn needs_redo(&self) -> bool {
        let changed = self
            .logs
            .iter()
            .filter(|(_, effect)| !matches!(effect, LogEffect::Unchanged));
        let multi_line = changed
            .clone()
            .any(|(_, effect)| matches!(effect, LogEffect::Append(lines) if lines.len() > 1));
        self.files.len() + changed.count() > 1 || multi_line
    }
}

fn io_error(path: &Path, error: io::Error) -> StoreError {
    StoreError::Backend(format!("{}: {error}", path.display()))
}

fn bad_key(key: &str, why: &str) -> StoreError {
    StoreError::Backend(format!("key {key:?} {why}"))
}

fn is_entry_segment(segment: &str) -> bool {
    segment.len() == 16
        && segment
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

fn segment_problem(segment: &str) -> Option<&'static str> {
    if segment.is_empty() || segment == "." || segment == ".." {
        return Some("has an empty, `.` or `..` segment");
    }
    if segment.starts_with(RESERVED) {
        return Some("uses a name the store reserves (`.muniment…`)");
    }
    if segment
        .chars()
        .any(|c| c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '\\' | '|' | '?' | '*'))
    {
        return Some("holds a character some file systems forbid");
    }
    if segment.ends_with('.') || segment.ends_with(' ') {
        return Some("has a segment ending in a dot or a space");
    }
    let stem = segment
        .split('.')
        .next()
        .unwrap_or(segment)
        .to_ascii_uppercase();
    let device = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.as_bytes()[3].is_ascii_digit());
    device.then_some("names a reserved device")
}

fn remove_if_present(path: &Path) -> Result<(), StoreError> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(io_error(path, error)),
        _ => Ok(()),
    }
}

#[cfg(unix)]
fn sync_dir(dir: &Path) -> Result<(), StoreError> {
    File::open(dir)
        .and_then(|handle| handle.sync_all())
        .map_err(|error| io_error(dir, error))
}

#[cfg(not(unix))]
fn sync_dir(_dir: &Path) -> Result<(), StoreError> {
    Ok(())
}

fn replace_file(path: &Path, bytes: &[u8]) -> Result<(), StoreError> {
    let parent = path.parent().expect("a key's file has a parent");
    fs::create_dir_all(parent).map_err(|error| io_error(parent, error))?;
    let name = path.file_name().expect("a key's file has a name");
    let temp = parent.join(format!("{TEMP_PREFIX}{}", name.to_string_lossy()));
    let mut file = File::create(&temp).map_err(|error| io_error(&temp, error))?;
    file.write_all(bytes)
        .and_then(|()| file.sync_all())
        .map_err(|error| io_error(&temp, error))?;
    drop(file);
    fs::rename(&temp, path).map_err(|error| io_error(path, error))?;
    sync_dir(parent)
}

fn prune_empty(root: &Path, mut dir: &Path) {
    while dir != root && dir.starts_with(root) {
        if fs::remove_dir(dir).is_err() {
            break;
        }
        match dir.parent() {
            Some(parent) => dir = parent,
            None => break,
        }
    }
}

fn load_index(log: &Path) -> Result<LogIndex, StoreError> {
    let bytes = match fs::read(log) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(LogIndex::default()),
        Err(error) => return Err(io_error(log, error)),
    };
    let mut index = LogIndex::default();
    for (at, byte) in bytes.iter().enumerate() {
        if *byte == b'\n' {
            index.push(at as u64 - index.end);
        }
    }
    if bytes.len() as u64 > index.end {
        let file = OpenOptions::new()
            .write(true)
            .open(log)
            .map_err(|error| io_error(log, error))?;
        file.set_len(index.end)
            .and_then(|()| file.sync_all())
            .map_err(|error| io_error(log, error))?;
    }
    Ok(index)
}

impl LogCache {
    fn index(&mut self, log: &Path) -> Result<&mut LogIndex, StoreError> {
        if !self.0.contains_key(log) {
            let index = load_index(log)?;
            self.0.insert(log.to_path_buf(), index);
        }
        Ok(self.0.get_mut(log).expect("just inserted"))
    }

    fn read(&mut self, log: &Path, seq: u64) -> Result<Option<Vec<u8>>, StoreError> {
        let index = self.index(log)?;
        let Some((start, end)) = index.span(seq) else {
            return Ok(None);
        };
        if index.reader.is_none() {
            index.reader = Some(File::open(log).map_err(|error| io_error(log, error))?);
        }
        let reader = index.reader.as_mut().expect("just opened");
        let mut bytes = vec![0; (end - start) as usize];
        reader
            .seek(SeekFrom::Start(start))
            .and_then(|_| reader.read_exact(&mut bytes))
            .map_err(|error| io_error(log, error))?;
        Ok(Some(bytes))
    }

    fn forget(&mut self, log: &Path) {
        self.0.remove(log);
    }
}

fn encode_redo(ops: &[WriteOp]) -> Vec<u8> {
    fn push(out: &mut Vec<u8>, bytes: &[u8]) {
        out.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
        out.extend_from_slice(bytes);
    }
    let mut out = REDO_MAGIC.to_vec();
    out.extend_from_slice(&(ops.len() as u64).to_le_bytes());
    for op in ops {
        match op {
            WriteOp::Put { key, value } => {
                out.push(1);
                push(&mut out, key.as_bytes());
                push(&mut out, value);
            }
            WriteOp::Delete { key } => {
                out.push(2);
                push(&mut out, key.as_bytes());
            }
        }
    }
    let hash = blake3::hash(&out);
    out.extend_from_slice(hash.as_bytes());
    out
}

fn decode_redo(bytes: &[u8]) -> Option<Vec<WriteOp>> {
    fn take<'a>(rest: &mut &'a [u8], len: usize) -> Option<&'a [u8]> {
        if rest.len() < len {
            return None;
        }
        let (head, tail) = rest.split_at(len);
        *rest = tail;
        Some(head)
    }
    fn number(rest: &mut &[u8]) -> Option<u64> {
        Some(u64::from_le_bytes(take(rest, 8)?.try_into().ok()?))
    }
    fn field<'a>(rest: &mut &'a [u8]) -> Option<&'a [u8]> {
        let len = usize::try_from(number(rest)?).ok()?;
        take(rest, len)
    }

    let body_len = bytes.len().checked_sub(blake3::OUT_LEN)?;
    let (body, hash) = bytes.split_at(body_len);
    if blake3::hash(body).as_bytes() != hash {
        return None;
    }
    let mut rest = body.strip_prefix(REDO_MAGIC)?;
    let count = number(&mut rest)?;
    let mut ops = Vec::new();
    for _ in 0..count {
        let tag = take(&mut rest, 1)?[0];
        let key = String::from_utf8(field(&mut rest)?.to_vec()).ok()?;
        ops.push(match tag {
            1 => WriteOp::Put {
                key,
                value: field(&mut rest)?.to_vec(),
            },
            2 => WriteOp::Delete { key },
            _ => return None,
        });
    }
    rest.is_empty().then_some(ops)
}

impl DirectoryBackend {
    pub fn open(root: impl AsRef<Path>) -> Result<Self, StoreError> {
        let root = root.as_ref().to_path_buf();
        fs::create_dir_all(&root).map_err(|error| io_error(&root, error))?;
        let lock_path = root.join(LOCK_FILE);
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&lock_path)
            .map_err(|error| io_error(&lock_path, error))?;
        match lock.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => {
                return Err(StoreError::Backend(format!(
                    "{} is already open in another handle or process",
                    root.display()
                )));
            }
            Err(TryLockError::Error(error)) => return Err(io_error(&lock_path, error)),
        }
        let inner = Inner {
            root,
            _lock: lock,
            state: Mutex::new(State::default()),
        };
        inner.recover()?;
        Ok(Self {
            inner: Arc::new(inner),
        })
    }

    pub fn root(&self) -> &Path {
        &self.inner.root
    }
}

struct Reader<'a> {
    inner: &'a Inner,
    logs: RefCell<&'a mut LogCache>,
}

impl TransactionReader for Reader<'_> {
    fn get(&self, key: &str) -> Result<Option<Vec<u8>>, StoreError> {
        let mut logs = self.logs.borrow_mut();
        self.inner.get(&mut logs, key)
    }

    fn list(&self, prefix: &str) -> Result<Vec<String>, StoreError> {
        let mut logs = self.logs.borrow_mut();
        self.inner.keys(&mut logs, prefix)
    }
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait(?Send))]
impl Backend for DirectoryBackend {
    async fn get(&self, key: &str) -> Result<Option<Vec<u8>>, StoreError> {
        let mut state = self.inner.locked()?;
        self.inner.get(&mut state.logs, key)
    }

    async fn put(&self, key: &str, bytes: &[u8]) -> Result<(), StoreError> {
        let op = WriteOp::Put {
            key: key.to_string(),
            value: bytes.to_vec(),
        };
        let mut state = self.inner.locked()?;
        self.inner.apply(&mut state, std::slice::from_ref(&op))
    }

    async fn delete(&self, key: &str) -> Result<(), StoreError> {
        let op = WriteOp::Delete {
            key: key.to_string(),
        };
        let mut state = self.inner.locked()?;
        self.inner.apply(&mut state, std::slice::from_ref(&op))
    }

    async fn list(&self, prefix: &str) -> Result<Vec<String>, StoreError> {
        let mut state = self.inner.locked()?;
        self.inner.keys(&mut state.logs, prefix)
    }

    async fn scan(&self, start: &str, end: &str) -> Result<Vec<String>, StoreError> {
        if start >= end {
            return Ok(Vec::new());
        }
        let common = start
            .char_indices()
            .zip(end.chars())
            .find(|((_, a), b)| a != b)
            .map_or(start.len().min(end.len()), |((at, _), _)| at);
        let mut state = self.inner.locked()?;
        let mut keys = self.inner.keys(&mut state.logs, &start[..common])?;
        keys.retain(|key| key.as_str() >= start && key.as_str() < end);
        keys.sort();
        Ok(keys)
    }

    async fn apply(&self, ops: &[WriteOp]) -> Result<(), StoreError> {
        let mut state = self.inner.locked()?;
        self.inner.apply(&mut state, ops)
    }

    async fn transact(&self, f: TransactFn) -> Result<(), StoreError> {
        let mut state = self.inner.locked()?;
        let ops = {
            let reader = Reader {
                inner: &self.inner,
                logs: RefCell::new(&mut state.logs),
            };
            f(&reader)
        };
        self.inner.apply(&mut state, &ops)
    }

    fn single_owner(&self) -> bool {
        true
    }

    fn accepts_key(&self, key: &str) -> bool {
        self.inner.target(key).is_ok()
    }
}

#[cfg(test)]
mod tests;

mod transaction;
