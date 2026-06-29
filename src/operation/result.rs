//! Migration result UI.
use chrono::{DateTime, Utc};
use console::Style;
use std::fmt::{self, Display, Formatter};
use std::time::Duration;
use tern_core::error::{ErrorKind, MigrationError, TernError, TernResult};
use tern_core::migration::MigrationData;

/// The result of an operation.
pub type OpResult = Result<OpComplete, OpError>;

/// A successful operation applied to a collection of migrations.
#[derive(Clone, Debug, Default)]
pub struct OpComplete(Vec<OpSuccess>);

impl FromIterator<OpSuccess> for OpComplete {
    fn from_iter<T: IntoIterator<Item = OpSuccess>>(iter: T) -> Self {
        Self(iter.into_iter().collect())
    }
}

impl From<OpSuccess> for OpComplete {
    fn from(value: OpSuccess) -> Self {
        Self(vec![value])
    }
}

impl Display for OpComplete {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        if self.0.is_empty() {
            return writeln!(
                f,
                "{}",
                Style::new().yellow().italic().apply_to("Operation OK"),
            );
        }
        let total = self.0.iter().map(|v| v.duration).sum::<Duration>();
        let migrations = match self.0.len() {
            1 => "1 migration".to_string(),
            n => format!("{n} migrations"),
        };
        writeln!(
            f,
            "{}",
            Style::new()
                .bold()
                .apply_to(format!("{migrations} in {total:.2?}"))
        )?;
        self.0.iter().try_for_each(|v| write!(f, "{v}"))
    }
}

impl IntoIterator for OpComplete {
    type IntoIter = IterOpComplete;
    type Item = OpSuccess;

    fn into_iter(self) -> Self::IntoIter {
        IterOpComplete::new(self.0)
    }
}

impl Extend<OpSuccess> for OpComplete {
    fn extend<T: IntoIterator<Item = OpSuccess>>(&mut self, iter: T) {
        self.0.extend(iter);
    }
}

/// A successful operation applied to one migration.
#[derive(Clone, Debug)]
pub struct OpSuccess {
    version: i64,
    description: String,
    query: String,
    end_time: DateTime<Utc>,
    duration: Duration,
}

impl From<&MigrationData> for OpSuccess {
    fn from(value: &MigrationData) -> Self {
        Self {
            version: value.version(),
            description: value.description().into(),
            query: value.content().into(),
            end_time: value.applied_at(),
            duration: value
                .duration_millis()
                .try_into()
                .map(Duration::from_millis)
                .unwrap_or_default(),
        }
    }
}

impl From<MigrationData> for OpSuccess {
    fn from(value: MigrationData) -> Self {
        Self {
            version: value.version(),
            description: value.description().into(),
            query: value.content().into(),
            end_time: value.applied_at(),
            duration: value
                .duration_millis()
                .try_into()
                .map(Duration::from_millis)
                .unwrap_or_default(),
        }
    }
}

impl Display for OpSuccess {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let dim = Style::new().dim();
        writeln!(
            f,
            "{} {} {}",
            Style::new().green().bold().apply_to("✓"),
            Style::new().bold().apply_to(format!("V{}", self.version)),
            self.description,
        )?;
        self.query
            .lines()
            .try_for_each(|l| writeln!(f, "    {}", dim.apply_to(l)))?;
        writeln!(
            f,
            "    {}",
            dim.apply_to(format!(
                "finished {} · {:.1?}",
                self.end_time.format("%Y-%m-%d %H:%M:%S UTC"),
                self.duration
            ))
        )
    }
}

/// An operation that failed.
#[derive(Debug, thiserror::Error)]
pub struct OpError {
    partial: Vec<OpSuccess>,
    error: TernError,
}

impl OpError {
    /// New `OpError`.
    pub fn new(partial: Vec<OpSuccess>, error: TernError) -> Self {
        Self { partial, error }
    }

    /// Returns whether there are any partial successful results available.
    pub fn has_partial(&self) -> bool {
        !self.partial.is_empty()
    }

    /// Return the partial results.
    pub fn partial(&self) -> &[OpSuccess] {
        self.partial.as_slice()
    }

    /// Consume this type, returning the inner error.
    pub fn into_inner(self) -> TernError {
        self.error
    }
}

impl Display for OpError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        self.partial.iter().try_for_each(|v| write!(f, "{v}"))?;
        writeln!(
            f,
            "{} {}",
            Style::new().red().bold().apply_to("✗"),
            Style::new().red().apply_to(&self.error)
        )
    }
}

impl From<TernError> for OpError {
    fn from(value: TernError) -> Self {
        Self::new(Vec::new(), value)
    }
}

impl MigrationError for OpError {
    fn message(&self) -> String {
        self.to_string()
    }

    fn kind(&self) -> ErrorKind {
        ErrorKind::Ops
    }
}

/// Iterator of `OpSuccess` values.
pub struct IterOpComplete(Box<dyn Iterator<Item = OpSuccess>>);

impl IterOpComplete {
    pub(super) fn new(vs: Vec<OpSuccess>) -> Self {
        Self(Box::new(vs.into_iter()))
    }
}

impl Iterator for IterOpComplete {
    type Item = OpSuccess;

    fn next(&mut self) -> Option<Self::Item> {
        self.0.next()
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct CollectOp(Vec<OpSuccess>);

impl CollectOp {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn push<R: Into<OpSuccess>>(&mut self, res: R) {
        self.0.push(res.into());
    }

    pub(crate) fn ok(self) -> OpResult {
        Ok(OpComplete(self.0))
    }
}

pub(crate) trait PushErr<T> {
    fn push_err(self, collect: &mut CollectOp) -> Result<T, OpError>;
}

impl<T> PushErr<T> for TernResult<T> {
    fn push_err(self, collect: &mut CollectOp) -> Result<T, OpError> {
        match self {
            Ok(v) => Ok(v),
            Err(e) => {
                let partial = std::mem::take(&mut collect.0);
                Err(OpError::new(partial, e))
            },
        }
    }
}
