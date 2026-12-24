use serde::Deserialize;

/// Where a suite's files are.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Kept {
    /// In paredros, in the folder `path`.
    #[default]
    Paredros,
    /// A plain clone in the `crates` folder beside `repos`, for a suite that states no licence.
    Crates,
}

/// One entry of `suites.toml`.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Listed {
    pub name: String,
    pub path: String,
    pub upstream: String,
    pub commit: String,
    pub date: String,
    #[serde(default)]
    pub kept: Kept,
    #[serde(default)]
    pub licence: Option<String>,
    /// The licence's file, from the top of paredros.
    #[serde(default)]
    pub licence_file: Option<String>,
    #[serde(default)]
    pub run_by: Vec<String>,
    #[serde(default)]
    pub changes: Option<String>,
    /// The only file of a suite that has no repository upstream. `commit` is then the file's Git
    /// blob id.
    #[serde(default)]
    pub file: Option<String>,
    /// What the copy holds of upstream's top folder, if not all of it.
    #[serde(default)]
    pub only: Vec<String>,
    /// A script in paredros that makes the files from a checkout of upstream, for a suite that is
    /// not upstream's files as they are.
    #[serde(default)]
    pub make: Option<String>,
    /// A script in paredros that brings other files in line with new ones of this suite.
    #[serde(default)]
    pub finish: Option<String>,
    /// Why a refresh of everything leaves this suite alone.
    #[serde(default)]
    pub held: Option<String>,
}

#[derive(Deserialize)]
pub(crate) struct List {
    #[serde(default)]
    pub(crate) suite: Vec<Listed>,
}
