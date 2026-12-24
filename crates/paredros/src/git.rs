use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::{Error, Result};

/// Runs git in `folder` and gives what it printed.
pub(crate) fn git(folder: &Path, arguments: &[&str]) -> Result<String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(folder)
        .args(arguments)
        // Git sets these in a hook, where they name the hook's repository.
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .output()
        .map_err(|error| Error(format!("cannot run git: {error}")))?;
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).trim().to_owned();
    if output.status.success() {
        Ok(text(&output.stdout))
    } else {
        let command = arguments.join(" ");
        Err(Error(format!(
            "git {command} in {}: {}",
            folder.display(),
            text(&output.stderr)
        )))
    }
}

/// The main checkout of the repository that `inside` is in, also from a worktree.
pub(crate) fn main_checkout(inside: &Path) -> Result<PathBuf> {
    let checkout = inside
        .ancestors()
        .find(|folder| folder.join(".git").exists())
        .ok_or_else(|| Error(format!("{} is not in a git checkout", inside.display())))?;
    // A worktree's .git file names a folder inside the main checkout's .git.
    let of_worktree = || {
        let pointer = fs::read_to_string(checkout.join(".git")).ok()?;
        let git_dir = checkout.join(pointer.trim().strip_prefix("gitdir: ")?);
        let worktrees = git_dir.parent()?;
        let main = worktrees.ancestors().nth(2)?;
        (worktrees.file_name()? == "worktrees").then(|| main.components().collect())
    };
    Ok(of_worktree().unwrap_or_else(|| checkout.to_path_buf()))
}
