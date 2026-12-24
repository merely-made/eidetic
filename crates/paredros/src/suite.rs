use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use crate::git::{git, main_checkout};
use crate::list::{Kept, List, Listed};
use crate::{DIR_VARIABLE, Error, LIST, REPOSITORY, Result};

/// A copy of paredros and its list of suites.
#[derive(Clone, Debug)]
pub struct Suites {
    root: PathBuf,
    crates: PathBuf,
    listed: Vec<Listed>,
}

/// One suite, with its files in place.
#[derive(Clone, Debug)]
pub struct Suite {
    folder: PathBuf,
    listed: Listed,
}

impl Suites {
    /// The copy beside the repository that `inside` is in, or the one that `PAREDROS_DIR` names.
    ///
    /// # Errors
    ///
    /// If there is no copy. The message has the command that gets one.
    pub fn beside(inside: impl AsRef<Path>) -> Result<Self> {
        let named = env::var_os(DIR_VARIABLE).filter(|value| !value.is_empty());
        Self::find(named.map(PathBuf::from), inside.as_ref())
    }

    fn find(named: Option<PathBuf>, inside: &Path) -> Result<Self> {
        if let Some(root) = named {
            let root = std::path::absolute(&root)
                .map_err(|error| Error(format!("cannot use {DIR_VARIABLE}: {error}")))?;
            if !root.join(LIST).is_file() {
                let root = root.display();
                return Err(Error(format!(
                    "{DIR_VARIABLE} names {root}, which has no {LIST}"
                )));
            }
            let mut suites = Self::at(root)?;
            // The plain clones stay beside the repository that asks.
            if let Ok(main) = main_checkout(inside) {
                suites.crates = crates_beside(&main);
            }
            return Ok(suites);
        }
        let root = main_checkout(inside)?.with_file_name("paredros");
        if !root.join(LIST).is_file() {
            let root = root.display();
            return Err(Error(format!(
                "the standards tests are missing: there is no {LIST} in {root}\n\
                 get them with: git clone {REPOSITORY} \"{root}\"\n\
                 or set {DIR_VARIABLE} to another copy"
            )));
        }
        Self::at(root)
    }

    /// The copy in the folder `root`.
    ///
    /// # Errors
    ///
    /// If its list cannot be read.
    pub fn at(root: impl Into<PathBuf>) -> Result<Self> {
        let root = root.into();
        let path = root.join(LIST);
        let error = |why: &dyn std::fmt::Display| Error(format!("{}: {why}", path.display()));
        let text = fs::read_to_string(&path).map_err(|why| error(&why))?;
        let list: List = toml::from_str(&text).map_err(|why| error(&why))?;
        Ok(Self {
            crates: crates_beside(&root),
            root,
            listed: list.suite,
        })
    }

    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    #[must_use]
    pub fn listed(&self) -> &[Listed] {
        &self.listed
    }

    /// The suite whose `path` in the list is `path`.
    ///
    /// # Errors
    ///
    /// If the list has no such suite or its folder is missing. So no test passes without its files.
    pub fn suite(&self, path: &str) -> Result<Suite> {
        let Some(listed) = self.listed.iter().find(|listed| listed.path == path) else {
            let known: Vec<_> = self
                .listed
                .iter()
                .map(|listed| listed.path.as_str())
                .collect();
            let (list, known) = (self.root.join(LIST), known.join(", "));
            return Err(Error(format!(
                "{} has no {path}. It has {known}",
                list.display()
            )));
        };
        let (folder, fix) = match listed.kept {
            Kept::Paredros => {
                let root = self.root.display();
                (
                    // The system's own separators, for programs that compare paths.
                    self.root.join(path).components().collect(),
                    format!("git -C \"{root}\" sparse-checkout add {path}"),
                )
            }
            Kept::Crates => {
                let folder = self.crates.join(path);
                let (from, to) = (&listed.upstream, folder.display());
                let fix = match &listed.file {
                    Some(file) => format!("curl --create-dirs -o \"{to}/{file}\" {from}"),
                    // The suites are compared byte for byte.
                    None => format!("git clone -c core.autocrlf=false {from} \"{to}\""),
                };
                (folder, fix)
            }
        };
        if !folder.is_dir() {
            let folder = folder.display();
            return Err(Error(format!(
                "the {path} tests are missing: there is no folder {folder}\nget them with: {fix}"
            )));
        }
        Ok(Suite {
            folder,
            listed: listed.clone(),
        })
    }
}

/// `Code/crates`, from `Code/repos/<repository>`.
fn crates_beside(repository: &Path) -> PathBuf {
    let code = repository.ancestors().nth(2).unwrap_or(repository);
    code.join("crates")
}

impl Suite {
    #[must_use]
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    #[must_use]
    pub fn listed(&self) -> &Listed {
        &self.listed
    }

    /// The upstream commit that the list names.
    #[must_use]
    pub fn commit(&self) -> &str {
        &self.listed.commit
    }

    /// The id of the suite's files in Git. It changes when a file of the suite changes, and stays
    /// when anything else in paredros does.
    ///
    /// # Errors
    ///
    /// If Git does not know the folder.
    pub fn tree(&self) -> Result<String> {
        if let Some(file) = &self.listed.file {
            return git(&self.folder, &["hash-object", "--no-filters", file]);
        }
        git(&self.folder, &["rev-parse", "HEAD:./"])
    }

    /// [`Suite::check`], for expected results that were taken at the upstream commit `commit`.
    ///
    /// # Errors
    ///
    /// If the suite is at another commit, or `within` is not as Git has it.
    pub fn check_at(&self, commit: &str, within: &str) -> Result<()> {
        if self.commit() != commit {
            let (folder, listed) = (self.folder.display(), self.commit());
            return Err(Error(format!("{folder} is at {listed}, not {commit}")));
        }
        if !self.folder.join(within).exists() {
            return Err(Error(format!("{} has no {within}", self.folder.display())));
        }
        self.check(within)
    }

    /// Fails unless the files below `within` are the ones that the list and [`Suite::tree`] name.
    /// `""` checks the whole suite, which takes a while for a large one.
    ///
    /// # Errors
    ///
    /// If a file is changed, missing or extra, or a plain clone is at another commit.
    pub fn check(&self, within: &str) -> Result<()> {
        let folder = self.folder.display();
        if self.listed.kept == Kept::Crates {
            let head = match self.listed.file {
                Some(_) => self.tree()?,
                None => git(&self.folder, &["rev-parse", "HEAD"])?,
            };
            if head != self.listed.commit {
                let listed = &self.listed.commit;
                return Err(Error(format!(
                    "{folder} is at {head}, and {LIST} says {listed}"
                )));
            }
        }
        if self.listed.file.is_some() {
            return Ok(());
        }
        let within = if within.is_empty() { "." } else { within };
        let changed = git(&self.folder, &["status", "--porcelain", "--", within])?;
        if changed.is_empty() {
            return Ok(());
        }
        let first: Vec<_> = changed.lines().take(5).collect();
        let count = changed.lines().count();
        Err(Error(format!(
            "{count} files differ in {folder}:\n{}",
            first.join("\n")
        )))
    }
}

#[cfg(test)]
mod tests;
