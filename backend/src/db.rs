//! Database access that works with PostgreSQL and MySQL, selected at runtime by `DB_TYPE`.
//!
//! All SQL in the backend is written with `?` placeholders (MySQL style). The helpers here
//! translate them to `$1, $2, …` for PostgreSQL before executing. Dialect-specific statements
//! can pass an explicit MySQL variant with `.mysql(sql)`.

use std::{fmt::Write as _, marker::PhantomData, time::Duration};

use sqlx::{
    AssertSqlSafe, FromRow, Transaction,
    mysql::{
        MySql, MySqlArguments, MySqlConnectOptions, MySqlPool, MySqlPoolOptions, MySqlRow,
        MySqlSslMode,
    },
    postgres::{PgArguments, PgConnectOptions, PgPool, PgPoolOptions, PgRow, PgSslMode, Postgres},
    query::{Query, QueryAs},
};

use crate::config::{DbConfig, DbType};

static POSTGRES_MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("./migrations/postgres");
static MYSQL_MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("./migrations/mysql");

pub fn migrations(db_type: DbType) -> &'static sqlx::migrate::Migrator {
    match db_type {
        DbType::Postgresql => &POSTGRES_MIGRATOR,
        DbType::MySql => &MYSQL_MIGRATOR,
    }
}

pub async fn run_migrations(db: &Db, db_type: DbType) -> Result<(), sqlx::migrate::MigrateError> {
    let mut migrator =
        sqlx::migrate::Migrator::with_migrations(migrations(db_type).iter().cloned().collect());
    // Production may already carry history from the old incremental migrations (or a manually
    // migrated schema): ignore missing old versions and let the idempotent init migration apply.
    migrator.set_ignore_missing(true);
    match db {
        Db::Postgres(pool) => migrator.run(pool).await,
        Db::MySql(pool) => migrator.run(pool).await,
    }
}

#[derive(Clone)]
pub enum Db {
    Postgres(PgPool),
    MySql(MySqlPool),
}

impl Db {
    pub fn db_type(&self) -> DbType {
        match self {
            Self::Postgres(_) => DbType::Postgresql,
            Self::MySql(_) => DbType::MySql,
        }
    }

    pub fn is_postgres(&self) -> bool {
        matches!(self, Self::Postgres(_))
    }

    pub async fn begin(&self) -> Result<DbTx<'_>, sqlx::Error> {
        Ok(match self {
            Self::Postgres(pool) => DbTx::Postgres(pool.begin().await?),
            Self::MySql(pool) => DbTx::MySql(pool.begin().await?),
        })
    }

    pub async fn close(&self) {
        match self {
            Self::Postgres(pool) => pool.close().await,
            Self::MySql(pool) => pool.close().await,
        }
    }
}

pub enum DbTx<'a> {
    Postgres(Transaction<'a, Postgres>),
    MySql(Transaction<'a, MySql>),
}

impl DbTx<'_> {
    pub async fn commit(self) -> Result<(), sqlx::Error> {
        match self {
            Self::Postgres(tx) => tx.commit().await,
            Self::MySql(tx) => tx.commit().await,
        }
    }

    pub async fn rollback(self) -> Result<(), sqlx::Error> {
        match self {
            Self::Postgres(tx) => tx.rollback().await,
            Self::MySql(tx) => tx.rollback().await,
        }
    }
}

impl DbConfig {
    fn pg_options(&self, database: &str) -> PgConnectOptions {
        PgConnectOptions::new()
            .host(&self.host)
            .port(self.port)
            .username(&self.user)
            .password(&self.password)
            .database(database)
            .ssl_mode(if self.ssl_required {
                PgSslMode::Require
            } else {
                PgSslMode::Prefer
            })
    }

    fn mysql_options(&self, database: &str) -> MySqlConnectOptions {
        MySqlConnectOptions::new()
            .host(&self.host)
            .port(self.port)
            .username(&self.user)
            .password(&self.password)
            .database(database)
            .charset("utf8mb4")
            .ssl_mode(if self.ssl_required {
                MySqlSslMode::Required
            } else {
                MySqlSslMode::Preferred
            })
    }

    pub async fn connect(
        &self,
        max_connections: u32,
        acquire_timeout: Duration,
    ) -> Result<Db, sqlx::Error> {
        match self.db_type {
            DbType::Postgresql => Ok(Db::Postgres(
                PgPoolOptions::new()
                    .max_connections(max_connections)
                    .acquire_timeout(acquire_timeout)
                    .connect_with(self.pg_options(&self.name))
                    .await?,
            )),
            DbType::MySql => Ok(Db::MySql(
                MySqlPoolOptions::new()
                    .max_connections(max_connections)
                    .acquire_timeout(acquire_timeout)
                    .connect_with(self.mysql_options(&self.name))
                    .await?,
            )),
        }
    }

    pub fn connect_lazy(&self, acquire_timeout: Duration) -> Db {
        match self.db_type {
            DbType::Postgresql => Db::Postgres(
                PgPoolOptions::new()
                    .acquire_timeout(acquire_timeout)
                    .connect_lazy_with(self.pg_options(&self.name)),
            ),
            DbType::MySql => Db::MySql(
                MySqlPoolOptions::new()
                    .acquire_timeout(acquire_timeout)
                    .connect_lazy_with(self.mysql_options(&self.name)),
            ),
        }
    }

    pub fn with_database(&self, name: &str) -> Self {
        let mut c = self.clone();
        c.name = name.to_string();
        c
    }
}

/// Result of a write statement.
pub struct DbExecResult {
    rows_affected: u64,
    last_insert_id: Option<i64>,
}

impl DbExecResult {
    pub fn rows_affected(&self) -> u64 {
        self.rows_affected
    }

    pub fn last_insert_id(&self) -> Option<i64> {
        self.last_insert_id
    }
}

/// A bound parameter value, independent of the database driver.
pub enum DbValue {
    I64(i64),
    I32(i32),
    Bool(bool),
    Text(String),
    OptI64(Option<i64>),
    OptI32(Option<i32>),
    OptBool(Option<bool>),
    OptText(Option<String>),
}

pub trait IntoDbValue {
    fn into_db_value(self) -> DbValue;
}

impl IntoDbValue for i64 {
    fn into_db_value(self) -> DbValue {
        DbValue::I64(self)
    }
}
impl IntoDbValue for &i64 {
    fn into_db_value(self) -> DbValue {
        DbValue::I64(*self)
    }
}
impl IntoDbValue for i32 {
    fn into_db_value(self) -> DbValue {
        DbValue::I32(self)
    }
}
impl IntoDbValue for bool {
    fn into_db_value(self) -> DbValue {
        DbValue::Bool(self)
    }
}
impl IntoDbValue for String {
    fn into_db_value(self) -> DbValue {
        DbValue::Text(self)
    }
}
impl IntoDbValue for &String {
    fn into_db_value(self) -> DbValue {
        DbValue::Text(self.clone())
    }
}
impl IntoDbValue for &str {
    fn into_db_value(self) -> DbValue {
        DbValue::Text(self.to_string())
    }
}
impl IntoDbValue for Option<i64> {
    fn into_db_value(self) -> DbValue {
        DbValue::OptI64(self)
    }
}
impl IntoDbValue for &Option<i64> {
    fn into_db_value(self) -> DbValue {
        DbValue::OptI64(*self)
    }
}
impl IntoDbValue for Option<i32> {
    fn into_db_value(self) -> DbValue {
        DbValue::OptI32(self)
    }
}
impl IntoDbValue for &Option<i32> {
    fn into_db_value(self) -> DbValue {
        DbValue::OptI32(*self)
    }
}
impl IntoDbValue for Option<bool> {
    fn into_db_value(self) -> DbValue {
        DbValue::OptBool(self)
    }
}
impl IntoDbValue for Option<String> {
    fn into_db_value(self) -> DbValue {
        DbValue::OptText(self)
    }
}
impl IntoDbValue for &Option<String> {
    fn into_db_value(self) -> DbValue {
        DbValue::OptText(self.clone())
    }
}
impl IntoDbValue for Option<&str> {
    fn into_db_value(self) -> DbValue {
        DbValue::OptText(self.map(str::to_string))
    }
}

/// Convert `?` placeholders to PostgreSQL's `$1`, `$2`, … (ignoring single-quoted literals).
pub fn pg_sql(sql: &str) -> String {
    let mut out = String::with_capacity(sql.len() + 8);
    let mut chars = sql.chars().peekable();
    let mut n = 0usize;
    let mut in_quote = false;
    while let Some(c) = chars.next() {
        if c == '\'' {
            out.push(c);
            if in_quote && chars.peek() == Some(&'\'') {
                out.push(chars.next().unwrap());
            } else {
                in_quote = !in_quote;
            }
        } else if c == '?' && !in_quote {
            n += 1;
            write!(out, "${n}").unwrap();
        } else {
            out.push(c);
        }
    }
    out
}

fn push_pg_bind<'q>(
    q: Query<'q, Postgres, PgArguments>,
    v: DbValue,
) -> Query<'q, Postgres, PgArguments> {
    match v {
        DbValue::I64(v) => q.bind(v),
        DbValue::I32(v) => q.bind(v),
        DbValue::Bool(v) => q.bind(v),
        DbValue::Text(v) => q.bind(v),
        DbValue::OptI64(v) => q.bind(v),
        DbValue::OptI32(v) => q.bind(v),
        DbValue::OptBool(v) => q.bind(v),
        DbValue::OptText(v) => q.bind(v),
    }
}

fn push_mysql_bind<'q>(
    q: Query<'q, MySql, MySqlArguments>,
    v: DbValue,
) -> Query<'q, MySql, MySqlArguments> {
    match v {
        DbValue::I64(v) => q.bind(v),
        DbValue::I32(v) => q.bind(v),
        DbValue::Bool(v) => q.bind(v),
        DbValue::Text(v) => q.bind(v),
        DbValue::OptI64(v) => q.bind(v),
        DbValue::OptI32(v) => q.bind(v),
        DbValue::OptBool(v) => q.bind(v),
        DbValue::OptText(v) => q.bind(v),
    }
}

fn push_pg_bind_as<T>(
    q: QueryAs<'static, Postgres, T, PgArguments>,
    v: DbValue,
) -> QueryAs<'static, Postgres, T, PgArguments>
where
    T: DbRow,
{
    match v {
        DbValue::I64(v) => q.bind(v),
        DbValue::I32(v) => q.bind(v),
        DbValue::Bool(v) => q.bind(v),
        DbValue::Text(v) => q.bind(v),
        DbValue::OptI64(v) => q.bind(v),
        DbValue::OptI32(v) => q.bind(v),
        DbValue::OptBool(v) => q.bind(v),
        DbValue::OptText(v) => q.bind(v),
    }
}

fn push_mysql_bind_as<T>(
    q: QueryAs<'static, MySql, T, MySqlArguments>,
    v: DbValue,
) -> QueryAs<'static, MySql, T, MySqlArguments>
where
    T: DbRow,
{
    match v {
        DbValue::I64(v) => q.bind(v),
        DbValue::I32(v) => q.bind(v),
        DbValue::Bool(v) => q.bind(v),
        DbValue::Text(v) => q.bind(v),
        DbValue::OptI64(v) => q.bind(v),
        DbValue::OptI32(v) => q.bind(v),
        DbValue::OptBool(v) => q.bind(v),
        DbValue::OptText(v) => q.bind(v),
    }
}

fn pg_query(sql: &str, binds: Vec<DbValue>) -> Query<'static, Postgres, PgArguments> {
    let mut q: Query<'static, Postgres, PgArguments> = sqlx::query(AssertSqlSafe(pg_sql(sql)));
    for b in binds {
        q = push_pg_bind(q, b);
    }
    q
}

fn mysql_query(sql: &str, binds: Vec<DbValue>) -> Query<'static, MySql, MySqlArguments> {
    let mut q: Query<'static, MySql, MySqlArguments> = sqlx::query(AssertSqlSafe(sql.to_string()));
    for b in binds {
        q = push_mysql_bind(q, b);
    }
    q
}

fn pg_query_as<T: DbRow>(
    sql: &str,
    binds: Vec<DbValue>,
) -> QueryAs<'static, Postgres, T, PgArguments> {
    let mut q: QueryAs<'static, Postgres, T, PgArguments> =
        sqlx::query_as(AssertSqlSafe(pg_sql(sql)));
    for b in binds {
        q = push_pg_bind_as(q, b);
    }
    q
}

fn mysql_query_as<T: DbRow>(
    sql: &str,
    binds: Vec<DbValue>,
) -> QueryAs<'static, MySql, T, MySqlArguments> {
    let mut q: QueryAs<'static, MySql, T, MySqlArguments> =
        sqlx::query_as(AssertSqlSafe(sql.to_string()));
    for b in binds {
        q = push_mysql_bind_as(q, b);
    }
    q
}

pub trait DbRow: for<'r> FromRow<'r, PgRow> + for<'r> FromRow<'r, MySqlRow> + Send + Unpin {}
impl<T> DbRow for T where
    T: for<'r> FromRow<'r, PgRow> + for<'r> FromRow<'r, MySqlRow> + Send + Unpin
{
}

pub struct DbQuery {
    sql: String,
    mysql_sql: Option<String>,
    binds: Vec<DbValue>,
}

pub fn query(sql: impl Into<String>) -> DbQuery {
    DbQuery {
        sql: sql.into(),
        mysql_sql: None,
        binds: Vec::new(),
    }
}

pub fn query_as<T>(sql: impl Into<String>) -> DbQueryAs<T> {
    DbQueryAs {
        inner: query(sql),
        _marker: PhantomData,
    }
}

impl DbQuery {
    /// Override the SQL used on MySQL (for dialect-specific statements).
    pub fn mysql(mut self, sql: impl Into<String>) -> Self {
        self.mysql_sql = Some(sql.into());
        self
    }

    pub fn bind<T: IntoDbValue>(mut self, value: T) -> Self {
        self.binds.push(value.into_db_value());
        self
    }

    pub async fn execute(self, db: &Db) -> Result<DbExecResult, sqlx::Error> {
        match db {
            Db::Postgres(pool) => {
                let res = pg_query(&self.sql, self.binds).execute(pool).await?;
                Ok(DbExecResult {
                    rows_affected: res.rows_affected(),
                    last_insert_id: None,
                })
            }
            Db::MySql(pool) => {
                let sql = self.mysql_sql.as_deref().unwrap_or(&self.sql);
                let res = mysql_query(sql, self.binds).execute(pool).await?;
                Ok(DbExecResult {
                    rows_affected: res.rows_affected(),
                    last_insert_id: Some(res.last_insert_id() as i64),
                })
            }
        }
    }

    pub async fn execute_tx(self, tx: &mut DbTx<'_>) -> Result<DbExecResult, sqlx::Error> {
        match (self, tx) {
            (q, DbTx::Postgres(tx)) => {
                let res = pg_query(&q.sql, q.binds).execute(&mut **tx).await?;
                Ok(DbExecResult {
                    rows_affected: res.rows_affected(),
                    last_insert_id: None,
                })
            }
            (q, DbTx::MySql(tx)) => {
                let sql = q.mysql_sql.as_deref().unwrap_or(&q.sql);
                let res = mysql_query(sql, q.binds).execute(&mut **tx).await?;
                Ok(DbExecResult {
                    rows_affected: res.rows_affected(),
                    last_insert_id: Some(res.last_insert_id() as i64),
                })
            }
        }
    }

    /// Execute an INSERT whose PostgreSQL SQL ends with `RETURNING id`, returning the new id.
    pub async fn return_id(self, db: &Db) -> Result<i64, sqlx::Error> {
        match db {
            Db::Postgres(pool) => {
                let (id,): (i64,) = pg_query_as(&self.sql, self.binds).fetch_one(pool).await?;
                Ok(id)
            }
            Db::MySql(pool) => {
                let sql = self.mysql_sql.as_deref().unwrap_or(&self.sql);
                let res = mysql_query(sql, self.binds).execute(pool).await?;
                Ok(res.last_insert_id() as i64)
            }
        }
    }

    pub async fn return_id_tx(self, tx: &mut DbTx<'_>) -> Result<i64, sqlx::Error> {
        match (self, tx) {
            (q, DbTx::Postgres(tx)) => {
                let (id,): (i64,) = pg_query_as(&q.sql, q.binds).fetch_one(&mut **tx).await?;
                Ok(id)
            }
            (q, DbTx::MySql(tx)) => {
                let sql = q.mysql_sql.as_deref().unwrap_or(&q.sql);
                let res = mysql_query(sql, q.binds).execute(&mut **tx).await?;
                Ok(res.last_insert_id() as i64)
            }
        }
    }
}

pub struct DbQueryAs<T> {
    inner: DbQuery,
    _marker: PhantomData<T>,
}

impl<T: DbRow> DbQueryAs<T> {
    pub fn mysql(mut self, sql: impl Into<String>) -> Self {
        self.inner = self.inner.mysql(sql);
        self
    }

    pub fn bind<B: IntoDbValue>(mut self, value: B) -> Self {
        self.inner = self.inner.bind(value);
        self
    }

    pub async fn fetch_all(self, db: &Db) -> Result<Vec<T>, sqlx::Error> {
        match db {
            Db::Postgres(pool) => {
                pg_query_as(&self.inner.sql, self.inner.binds)
                    .fetch_all(pool)
                    .await
            }
            Db::MySql(pool) => {
                let sql = self.inner.mysql_sql.as_deref().unwrap_or(&self.inner.sql);
                mysql_query_as(sql, self.inner.binds).fetch_all(pool).await
            }
        }
    }

    pub async fn fetch_optional(self, db: &Db) -> Result<Option<T>, sqlx::Error> {
        match db {
            Db::Postgres(pool) => {
                pg_query_as(&self.inner.sql, self.inner.binds)
                    .fetch_optional(pool)
                    .await
            }
            Db::MySql(pool) => {
                let sql = self.inner.mysql_sql.as_deref().unwrap_or(&self.inner.sql);
                mysql_query_as(sql, self.inner.binds)
                    .fetch_optional(pool)
                    .await
            }
        }
    }

    pub async fn fetch_one(self, db: &Db) -> Result<T, sqlx::Error> {
        match db {
            Db::Postgres(pool) => {
                pg_query_as(&self.inner.sql, self.inner.binds)
                    .fetch_one(pool)
                    .await
            }
            Db::MySql(pool) => {
                let sql = self.inner.mysql_sql.as_deref().unwrap_or(&self.inner.sql);
                mysql_query_as(sql, self.inner.binds).fetch_one(pool).await
            }
        }
    }

    pub async fn fetch_all_tx(self, tx: &mut DbTx<'_>) -> Result<Vec<T>, sqlx::Error> {
        match (self, tx) {
            (q, DbTx::Postgres(tx)) => {
                pg_query_as(&q.inner.sql, q.inner.binds)
                    .fetch_all(&mut **tx)
                    .await
            }
            (q, DbTx::MySql(tx)) => {
                let sql = q.inner.mysql_sql.as_deref().unwrap_or(&q.inner.sql);
                mysql_query_as(sql, q.inner.binds)
                    .fetch_all(&mut **tx)
                    .await
            }
        }
    }

    pub async fn fetch_optional_tx(self, tx: &mut DbTx<'_>) -> Result<Option<T>, sqlx::Error> {
        match (self, tx) {
            (q, DbTx::Postgres(tx)) => {
                pg_query_as(&q.inner.sql, q.inner.binds)
                    .fetch_optional(&mut **tx)
                    .await
            }
            (q, DbTx::MySql(tx)) => {
                let sql = q.inner.mysql_sql.as_deref().unwrap_or(&q.inner.sql);
                mysql_query_as(sql, q.inner.binds)
                    .fetch_optional(&mut **tx)
                    .await
            }
        }
    }

    pub async fn fetch_one_tx(self, tx: &mut DbTx<'_>) -> Result<T, sqlx::Error> {
        match (self, tx) {
            (q, DbTx::Postgres(tx)) => {
                pg_query_as(&q.inner.sql, q.inner.binds)
                    .fetch_one(&mut **tx)
                    .await
            }
            (q, DbTx::MySql(tx)) => {
                let sql = q.inner.mysql_sql.as_deref().unwrap_or(&q.inner.sql);
                mysql_query_as(sql, q.inner.binds)
                    .fetch_one(&mut **tx)
                    .await
            }
        }
    }
}

/// Small dialect-neutral query builder. Bind placeholders are `?` in the built SQL.
pub struct QueryBuilder {
    sql: String,
    binds: Vec<DbValue>,
}

impl QueryBuilder {
    pub fn new(init: impl Into<String>) -> Self {
        Self {
            sql: init.into(),
            binds: Vec::new(),
        }
    }

    pub fn push(&mut self, sql: impl std::fmt::Display) -> &mut Self {
        write!(self.sql, "{sql}").unwrap();
        self
    }

    pub fn push_bind<T: IntoDbValue>(&mut self, value: T) -> &mut Self {
        self.sql.push('?');
        self.binds.push(value.into_db_value());
        self
    }

    pub fn separated<'a>(&'a mut self, separator: &'a str) -> Separated<'a> {
        Separated {
            qb: self,
            separator,
            first: true,
        }
    }

    pub fn build_query_as<T: DbRow>(mut self) -> DbQueryAs<T> {
        DbQueryAs {
            inner: DbQuery {
                sql: std::mem::take(&mut self.sql),
                mysql_sql: None,
                binds: std::mem::take(&mut self.binds),
            },
            _marker: PhantomData,
        }
    }
}

pub struct Separated<'a> {
    qb: &'a mut QueryBuilder,
    separator: &'a str,
    first: bool,
}

impl Separated<'_> {
    fn sep(&mut self) {
        if self.first {
            self.first = false;
        } else {
            self.qb.push(self.separator);
        }
    }

    pub fn push_bind<T: IntoDbValue>(&mut self, value: T) -> &mut Self {
        self.sep();
        self.qb.push_bind(value);
        self
    }

    pub fn push_unseparated(&mut self, sql: impl std::fmt::Display) -> &mut Self {
        self.qb.push(sql);
        self
    }
}
