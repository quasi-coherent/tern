//! Migration queries.
use nom_query::dialect::Dialect;
use regex::Regex;
use std::collections::BTreeSet;
use std::fmt::{self, Display, Formatter};
use std::path::Path;
use std::str::FromStr;
use std::sync::OnceLock;

use crate::error::{TernError, TernResult};

// Placeholder for queries that don't exist yet.
const PENDING_QUERY: &str = "-- Query pending resolution.\nSELECT 1;";

/// A migration's SQL query.
#[derive(Clone, Debug)]
pub struct Query {
    pub(crate) inner: BTreeSet<Statement>,
    pub(crate) no_tx: bool,
}

impl Query {
    /// Returns a builder that can build a `Query` incrementally.
    ///
    /// # Examples
    ///
    /// ```rust
    /// # use tern_core::query::{Query, QueryBuilder};
    /// let mut b1 = Query::builder();
    /// b1.push_sql("CREATE TABLE blah (c1 text);");
    /// b1.push_sql("CREATE INDEX blah_idx ON blah (c1);");
    /// let q1 = b1.build().unwrap();
    ///
    /// // This builder built a query that runs in a transaction.
    /// assert_eq!(q1.size(), 1);
    ///
    /// let mut b2 = Query::builder().no_tx();
    /// b2.push_sql("CREATE TABLE blah (c1 text);");
    /// b2.push_sql("CREATE INDEX blah_idx ON blah (c1);");
    ///
    /// // This builder built a query that has two statements running
    /// // independently outside of a transaction.
    /// let q2 = b2.build().unwrap();
    /// assert_eq!(q2.size(), 2);
    /// ```
    pub fn builder() -> QueryBuilder {
        QueryBuilder::default()
    }

    /// Placeholder for a query that resolves at a later time.
    pub fn pending() -> Self {
        let stat = Statement::new(0, PENDING_QUERY);
        let mut inner = BTreeSet::new();
        inner.insert(stat);
        Self { inner, no_tx: false }
    }

    /// Build the `Query` from a file.
    pub fn from_file<P: AsRef<Path>>(path: P) -> TernResult<Self> {
        let sql = std::fs::read_to_string(path)?;
        let (no_tx, dialect) = header(sql.lines())?;
        dialect.build_query(no_tx, &sql)
    }

    /// Build the `Query` from raw SQL.
    pub fn from_sql<T: ?Sized + AsRef<str>>(sql: &T) -> TernResult<Self> {
        let sql = sql.as_ref();
        let (no_tx, dialect) = header(sql.lines())?;
        dialect.build_query(no_tx, sql)
    }

    /// Set whether this `Query` should run in a transaction.
    pub fn in_tx(mut self, yes: bool) -> Query {
        self.no_tx = !yes;
        self
    }

    /// Return the number of `Statement`s in this query.
    pub fn size(&self) -> usize {
        if !self.no_tx {
            return 1;
        }
        self.inner.len()
    }

    /// Returns whether this `Query` is to run in a database transaction.
    pub fn is_in_tx(&self) -> bool {
        !self.no_tx
    }

    /// Return the raw query in a string.
    pub fn into_raw(&self) -> String {
        let mut buf = String::new();
        let n = self.size();

        if self.no_tx {
            self.inner.iter().for_each(|st| {
                let num = st.idx;
                let q = &st.sql;
                buf.push_str(&format!("-- [Statement {num}/{n}]"));
                buf.push('\n');
                buf.push_str(q);
            })
        } else {
            let sql = self
                .inner
                .iter()
                .map(|st| st.raw())
                .collect::<Vec<_>>()
                .join("\n");
            buf.push_str(&sql);
        }

        buf
    }
}

impl Display for Query {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(&self.into_raw())
    }
}

/// Build a query incrementally.
#[derive(Clone, Debug, Default)]
pub struct QueryBuilder {
    buf: String,
    no_tx: bool,
    dialect: FoundDialect,
}

impl QueryBuilder {
    /// New empty `QueryBuilder`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Make the `QueryBuilder` for the MySQL dialect.
    pub fn mysql(self) -> Self {
        Self { dialect: SqlDialect::MySql.into(), ..self }
    }

    /// Make the `QueryBuilder` for the PostgreSQL dialect.
    pub fn postgres(self) -> Self {
        Self { dialect: SqlDialect::Postgres.into(), ..self }
    }

    /// Make the `QueryBuilder` for the SQLite dialect.
    pub fn sqlite(self) -> Self {
        Self { dialect: SqlDialect::Sqlite.into(), ..self }
    }

    /// Build a query that doesn't run in a transaction.
    pub fn no_tx(self) -> Self {
        Self { no_tx: true, ..self }
    }

    /// Push the raw SQL to the query builder.
    pub fn push_sql<T: AsRef<str>>(&mut self, sql: T) {
        let sql = sql.as_ref().trim();
        if !sql.is_empty() {
            self.buf.push_str(sql);
            self.buf.push('\n');
        }
    }

    /// Finalize and build the `Query`.
    pub fn build(self) -> TernResult<Query> {
        self.dialect.build_query(self.no_tx, &self.buf)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
enum SqlDialect {
    MySql,
    Postgres,
    Sqlite,
}

impl FromStr for SqlDialect {
    type Err = TernError;

    fn from_str(s: &str) -> TernResult<Self> {
        Ok(match s.to_lowercase().trim() {
            "mysql" | "mariadb" => Self::MySql,
            "postgres" | "postgresql" | "pg" | "pgsql" => Self::Postgres,
            "sqlite" | "sqlite3" => Self::Sqlite,
            _ => {
                return Err(TernError::QueryBuilder(format!(
                    "unrecognized sql dialect {s}"
                )));
            },
        })
    }
}

impl Display for SqlDialect {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let s = match self {
            Self::MySql => "mysql",
            Self::Postgres => "postgresql",
            Self::Sqlite => "sqlite",
        };
        f.write_str(s)
    }
}

// Implement `nom_query::Dialect` for the enum to get one statement parser
// instead of handling an enum of statement parsers.
#[derive(Clone, Copy, Debug, Default)]
struct FoundDialect(Option<SqlDialect>);

impl FoundDialect {
    fn build_query(self, no_tx: bool, input: &str) -> TernResult<Query> {
        let mut iter = nom_query::Statement::new(self).iter_statements(input);
        let mut inner = BTreeSet::new();

        if no_tx {
            // Push each parsed statement individually.
            iter.enumerate().try_for_each(|(idx, res)| {
                let idx = idx as u32;
                let s = res.map_err(|e| TernError::stat(e, idx))?;
                let stat = Statement::new(idx, s);
                inner.insert(stat);
                Ok::<_, TernError>(())
            })?;
        } else {
            // If !no_tx there's only one statement to push.
            let stat =
                iter.try_fold(Statement::default(), |mut acc, res| {
                    let s = res.map_err(|e| TernError::stat(e, 0))?;
                    acc.push_sql(s);
                    Ok::<_, TernError>(acc)
                })?;
            inner.insert(stat);
        }

        Ok(Query { inner, no_tx })
    }
}

impl<'a> Dialect<'a> for FoundDialect {
    type Error = nom::error::Error<&'a str>;

    fn parse(&self, i: &'a str) -> nom::IResult<&'a str, &'a str, Self::Error> {
        match self.0 {
            None => nom_query::dialect::Defaults.parse(i),
            Some(SqlDialect::Postgres) => nom_query::dialect::Postgres.parse(i),
            Some(SqlDialect::MySql) => nom_query::dialect::MySql.parse(i),
            Some(SqlDialect::Sqlite) => nom_query::dialect::Sqlite.parse(i),
        }
    }
}

impl From<SqlDialect> for FoundDialect {
    fn from(value: SqlDialect) -> Self {
        Self(Some(value))
    }
}

// Implements `Ord` by hand rather than in the derive macro for extra caution.
//
// A migration is possibly applied by executing a collection of these
// statements.  This determines the order that happens in.  A set of statements
// ran out of order is obviously bad and potentially catastrophic.
//
// The `Ord` on a derive macro would change to alphabetical order if the fields
// `sql` and `idx` were swapped, so this guards against that.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct Statement {
    pub(crate) idx: u32,
    pub(crate) sql: String,
}

impl Statement {
    pub(crate) fn new<T: AsRef<str>>(idx: u32, sql: T) -> Self {
        Self { idx, sql: sql.as_ref().into() }
    }

    pub(crate) fn raw(&self) -> &str {
        &self.sql
    }

    pub(crate) fn push_sql<T: AsRef<str>>(&mut self, sql: T) {
        let v = sql.as_ref().trim();
        if !v.is_empty() {
            if !self.sql.is_empty() {
                self.sql.push('\n');
            }
            self.sql.push_str(v);
        }
    }
}

impl std::cmp::PartialOrd for Statement {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl std::cmp::Ord for Statement {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.idx.cmp(&other.idx)
    }
}

fn tern_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^\-{2,}.*tern:([\w\,]*)").unwrap())
}

fn tern_annot(line: &str) -> Option<&str> {
    let re = tern_re();
    let caps = re.captures(line)?;
    let annot = caps.get(1)?;
    if annot.is_empty() {
        return None;
    }
    Some(annot.as_str())
}

// Parse the first line for annotations.
fn header<'a>(
    mut lines: impl Iterator<Item = &'a str>,
) -> TernResult<(bool, FoundDialect)> {
    let Some(annot) = lines.find(|l| !l.trim().is_empty()).and_then(tern_annot)
    else {
        return Ok((false, FoundDialect::default()));
    };

    let no_tx = annot.contains("noTransaction");

    // For both "noTransaction,pg" and "pg,noTransaction":
    let dstr = annot.replace("noTransaction", "").replace(",", "");
    if dstr.is_empty() {
        return Ok((no_tx, FoundDialect::default()));
    }

    let dialect = SqlDialect::from_str(&dstr)?;

    Ok((no_tx, FoundDialect(Some(dialect))))
}
