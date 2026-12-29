//! The results file, `spec-results.toml`: how many tests of a standard a program passes.

use std::fmt::Write as _;

use serde::{Deserialize, Serialize};

use crate::{Error, Result};

mod scorecard;
pub use scorecard::{Outcomes, Scorecard};

pub const SCHEMA: &str = "merely.spec-results/v1";

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Results {
    pub schema: String,
    #[serde(default)]
    pub result: Vec<Row>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Row {
    /// The standard's id in the registry of merelyllc.com.
    pub spec: String,
    pub measured: Measured,
}

/// Counts copied from a run, never estimated. A test that varies between runs is in its total and
/// not among the passes.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct Measured {
    pub on: String,
    pub scope: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub engine: Option<String>,
    /// The suite's `path` in paredros, its upstream commit, and [`crate::Suite::tree`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suite: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tree: Option<String>,
    /// The operating system, as [`crate::system`] names it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub system: Option<String>,
    /// Backend, adapter and driver, for a program that drew.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub graphics: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wpt_pass: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wpt_vary: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wpt_total: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub files_all_pass: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub files_vary: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub files: Option<u64>,
    /// Screenshot tests that matched a verified reference, of those that ran.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reftests_pass: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reftests_vary: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reftests_run: Option<u64>,
    /// Screenshot tests that the runner could not attempt, outside of `reftests_run`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reftests_skipped: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub idl_named: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub idl_total: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub css_props_named: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub css_props_total: Option<u64>,
}

impl Row {
    fn key(&self) -> (&str, Option<&str>, Option<&str>) {
        let measured = &self.measured;
        (
            &self.spec,
            measured.engine.as_deref(),
            measured.graphics.as_deref(),
        )
    }

    fn name(&self) -> String {
        let (spec, engine, graphics) = self.key();
        [Some(spec), engine, graphics]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" / ")
    }
}

impl Results {
    #[must_use]
    pub fn new(result: Vec<Row>) -> Self {
        Self {
            schema: SCHEMA.to_owned(),
            result,
        }
    }

    /// Reads and checks a results file without outcome breakdowns.
    /// Use [`Scorecard::read`] for files that may include them.
    ///
    /// # Errors
    ///
    /// If it is not a results file, or [`Results::check`] finds something.
    pub fn read(text: &str) -> Result<Self> {
        let results: Self = toml::from_str(text).map_err(|error| Error(error.to_string()))?;
        let errors = results.check();
        if errors.is_empty() {
            Ok(results)
        } else {
            Err(Error(errors.join("\n")))
        }
    }

    /// Everything that is wrong with the rows.
    #[must_use]
    pub fn check(&self) -> Vec<String> {
        let mut errors = Vec::new();
        if self.schema != SCHEMA {
            errors.push(format!("the schema must be {SCHEMA}, not {}", self.schema));
        }
        for (index, row) in self.result.iter().enumerate() {
            let name = row.name();
            errors.extend(
                row.measured
                    .check()
                    .iter()
                    .map(|why| format!("{name}: {why}")),
            );
            if self.result[..index]
                .iter()
                .any(|other| other.key() == row.key())
            {
                errors.push(format!("{name}: there are two rows for it"));
            }
        }
        errors
    }

    /// The row of a standard. `engine` and `graphics` choose among several.
    ///
    /// # Errors
    ///
    /// If no row fits, or more than one does.
    pub fn row(&self, spec: &str, engine: Option<&str>, graphics: Option<&str>) -> Result<&Row> {
        self.row_index(spec, engine, graphics)
            .map(|i| &self.result[i])
    }

    fn row_index(&self, spec: &str, engine: Option<&str>, graphics: Option<&str>) -> Result<usize> {
        let fits = |wanted: Option<&str>, has: &Option<String>| {
            wanted.is_none_or(|wanted| has.as_deref() == Some(wanted))
        };
        let mut rows = self.result.iter().enumerate().filter(|(_, row)| {
            let measured = &row.measured;
            row.spec == spec && fits(engine, &measured.engine) && fits(graphics, &measured.graphics)
        });
        match (rows.next(), rows.next()) {
            (Some((index, _)), None) => Ok(index),
            (Some((_, one)), Some((_, two))) => {
                let (one, two) = (one.name(), two.name());
                Err(Error(format!(
                    "{spec} has several rows, among them {one} and {two}"
                )))
            }
            (None, _) => Err(Error(format!("there is no row for {spec}"))),
        }
    }

    /// Where two files disagree, whenever and on whichever system they ran. One line for each row.
    #[must_use]
    pub fn differences(&self, new: &Self) -> Vec<String> {
        let counted = |row: &Row| Measured {
            on: String::new(),
            system: None,
            ..row.measured.clone()
        };
        let find = |rows: &Self, key| rows.result.iter().find(|row| row.key() == key).cloned();
        let mut lines = Vec::new();
        for old in &self.result {
            match find(new, old.key()) {
                None => lines.push(format!("{}: only in the file", old.name())),
                Some(now) if counted(&now) != counted(old) => {
                    let (was, is) = (old.measured.inline(), now.measured.inline());
                    lines.push(format!("{}: the file has {was}, the run {is}", old.name()));
                }
                Some(_) => {}
            }
        }
        for row in &new.result {
            if find(self, row.key()).is_none() {
                lines.push(format!("{}: only in the run", row.name()));
            }
        }
        lines
    }

    /// The file's text. `about` becomes the comment at its top.
    #[must_use]
    pub fn write(&self, about: &str) -> String {
        self.write_with(about, &[])
    }

    fn write_with(&self, about: &str, outcomes: &[Option<Outcomes>]) -> String {
        let mut text = String::new();
        for line in about.lines() {
            let _ = writeln!(text, "{}", format!("# {line}").trim_end());
        }
        let _ = writeln!(text, "schema = {}", quoted(&self.schema));
        for (i, row) in self.result.iter().enumerate() {
            let (spec, measured) = (quoted(&row.spec), row.measured.inline());
            let _ = write!(text, "\n[[result]]\nspec = {spec}\nmeasured = {measured}\n");
            if let Some(Some(counts)) = outcomes.get(i) {
                let Outcomes {
                    failed,
                    unsupported,
                    outside_profile,
                    untested,
                } = counts;
                let _ = writeln!(
                    text,
                    "outcomes = {{ failed = {failed}, unsupported = {unsupported}, outside_profile = {outside_profile}, untested = {untested} }}"
                );
            }
        }
        text
    }
}

impl Measured {
    /// Everything that is wrong with the counts.
    #[must_use]
    pub fn check(&self) -> Vec<String> {
        let mut errors = Vec::new();
        let digits = |range| {
            self.on
                .get(range)
                .is_some_and(|part: &str| part.parse::<u16>().is_ok())
        };
        let dashes = self.on.get(4..5) == Some("-") && self.on.get(7..8) == Some("-");
        if self.on.len() != 10 || !dashes || !digits(0..4) || !digits(5..7) || !digits(8..10) {
            errors.push(format!(
                "`on` must be a date like 2026-12-24, not {:?}",
                self.on
            ));
        }
        if self.scope.trim().is_empty() || self.scope.contains('\n') {
            errors.push("`scope` must be one line".to_owned());
        }
        let groups = [
            ("wpt_pass", self.wpt_pass, self.wpt_vary, self.wpt_total),
            (
                "files_all_pass",
                self.files_all_pass,
                self.files_vary,
                self.files,
            ),
            (
                "reftests_pass",
                self.reftests_pass,
                self.reftests_vary,
                self.reftests_run,
            ),
            ("idl_named", self.idl_named, None, self.idl_total),
            (
                "css_props_named",
                self.css_props_named,
                None,
                self.css_props_total,
            ),
        ];
        for (name, part, vary, total) in groups {
            match (part, vary, total) {
                (None, None, None) => {}
                (Some(part), vary, Some(total)) => {
                    let sum = u128::from(part) + u128::from(vary.unwrap_or(0));
                    if sum > u128::from(total) {
                        errors.push(format!("{name} and what varies are {sum} of {total}"));
                    }
                }
                _ => errors.push(format!("{name} needs both its count and its total")),
            }
        }
        if groups.iter().all(|(_, part, ..)| part.is_none()) {
            errors.push("it has no counts".to_owned());
        }
        if self.reftests_skipped.is_some() && self.reftests_run.is_none() {
            errors.push("reftests_skipped needs reftests_run".to_owned());
        }
        errors
    }

    fn inline(&self) -> String {
        let lines = toml::to_string(self).expect("strings and numbers are TOML");
        let fields: Vec<_> = lines.lines().collect();
        format!("{{ {} }}", fields.join(", "))
    }
}

fn quoted(text: &str) -> String {
    toml::Value::String(text.to_owned()).to_string()
}

#[cfg(test)]
mod tests;
