use super::{Error, Measured, Result, Results, Row};
use serde::{Deserialize, Serialize};

/// Disjoint counts for the rest of `wpt_total`, excluding passes and varying tests.
/// When a row has no breakdown, none of these counts can be inferred from its total.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Outcomes {
    pub failed: u64,
    pub unsupported: u64,
    pub outside_profile: u64,
    pub untested: u64,
}

/// A checked v1 file with optional per-row outcomes. The original [`Results`],
/// [`Row`] and [`Measured`] struct literals and file writer remain unchanged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scorecard {
    results: Results,
    outcomes: Vec<Option<Outcomes>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    schema: String,
    #[serde(default)]
    result: Vec<Record>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    spec: String,
    measured: Measured,
    outcomes: Option<Outcomes>,
}

impl Scorecard {
    /// Read either form of a v1 results file, including mixed files.
    ///
    /// # Errors
    /// Returns the parse error or the checks that failed in [`Self::new`].
    pub fn read(text: &str) -> Result<Self> {
        let file: File = toml::from_str(text).map_err(|error| Error(error.to_string()))?;
        let (result, outcomes) = file
            .result
            .into_iter()
            .map(|r| {
                (
                    Row {
                        spec: r.spec,
                        measured: r.measured,
                    },
                    r.outcomes,
                )
            })
            .unzip();
        Self::new(
            Results {
                schema: file.schema,
                result,
            },
            outcomes,
        )
    }

    /// Supply one entry per row, in file order. `None` means unreported, not zero.
    ///
    /// # Errors
    /// Rejects invalid results, mismatched rows or totals that do not balance.
    pub fn new(results: Results, outcomes: Vec<Option<Outcomes>>) -> Result<Self> {
        let mut errors = results.check();
        if outcomes.len() != results.result.len() {
            errors.push("expected one optional outcomes entry per row".to_owned());
        }
        for (row, counts) in results.result.iter().zip(&outcomes) {
            let Some(c) = counts else { continue };
            let m = &row.measured;
            let (Some(pass), Some(total)) = (m.wpt_pass, m.wpt_total) else {
                errors.push(format!(
                    "{}: outcomes need wpt_pass and wpt_total",
                    row.name()
                ));
                continue;
            };
            let sum: u128 = [
                pass,
                m.wpt_vary.unwrap_or(0),
                c.failed,
                c.unsupported,
                c.outside_profile,
                c.untested,
            ]
            .into_iter()
            .map(u128::from)
            .sum();
            if sum != u128::from(total) {
                errors.push(format!(
                    "{}: passes, varying tests and outcomes add up to {sum}, expected {total}",
                    row.name()
                ));
            }
        }
        if errors.is_empty() {
            Ok(Self { results, outcomes })
        } else {
            Err(Error(errors.join("\n")))
        }
    }

    /// Read an unambiguous row and its own breakdown.
    ///
    /// # Errors
    /// As for [`Results::row`].
    pub fn row(
        &self,
        spec: &str,
        engine: Option<&str>,
        graphics: Option<&str>,
    ) -> Result<(&Row, Option<Outcomes>)> {
        let index = self.results.row_index(spec, engine, graphics)?;
        Ok((&self.results.result[index], self.outcomes[index]))
    }

    /// The rows with their optional counts, in file order.
    pub fn rows(&self) -> impl ExactSizeIterator<Item = (&Row, Option<Outcomes>)> {
        self.results
            .result
            .iter()
            .zip(self.outcomes.iter().copied())
    }

    /// Write both counts and breakdowns without changing old rows.
    #[must_use]
    pub fn write(&self, about: &str) -> String {
        self.results.write_with(about, &self.outcomes)
    }

    /// Compare matching rows as [`Results::differences`] does, also detecting
    /// changed breakdowns even when the totals stayed the same.
    #[must_use]
    pub fn differences(&self, new: &Self) -> Vec<String> {
        let mut lines = self.results.differences(&new.results);
        for (row, old) in self.rows() {
            if let Some((_, now)) = new.rows().find(|(other, _)| other.key() == row.key())
                && old != now
            {
                lines.push(format!(
                    "{}: outcomes were {old:?}, now {now:?}",
                    row.name()
                ));
            }
        }
        lines
    }
}
