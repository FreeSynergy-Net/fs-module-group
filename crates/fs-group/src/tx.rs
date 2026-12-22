//! One unit of work on the store, with the contract's error: `Tx` wraps the guard of the layer (`v5::Conn`).
//!
//! Pattern: Adapter + Unit of Work (every call maps the error of the layer; `finish` commits on `Ok`, rolls back on `Err`
//! and keeps the contract's own error through the rollback).

use fs_kernel_group_directory::groups::Result;
use fs_objects::v5;
use fs_objects::v5::spec::Table;
use turso::Value;

use crate::codec::{Row, adapt};
use crate::store::Store;

/// The connection for one unit of work (a transaction for `Store::begin`, plain reading for `Store::read`).
pub struct Tx<'a>(pub(crate) v5::Conn<'a>, pub(crate) Option<&'a Store>);

impl Tx<'_> {
    /// The layer's connection (for the layer's own functions: envelope, hold).
    #[must_use]
    pub(crate) fn inner(&self) -> &v5::Conn<'_> {
        &self.0
    }

    /// Rows of a query.
    ///
    /// # Errors
    /// `Storage` when the engine refuses.
    pub(crate) async fn query(&self, sql: &str, params: Vec<Value>) -> Result<Vec<Row>> {
        self.0.query(sql, params).await.map_err(adapt)
    }

    /// Execute a statement; the number of rows it changed.
    ///
    /// # Errors
    /// `Storage` when the engine refuses.
    pub(crate) async fn exec(&self, sql: &str, params: Vec<Value>) -> Result<u64> {
        self.0.exec(sql, params).await.map_err(adapt)
    }

    /// Insert one row after the checks of the layer (`values` in column order).
    ///
    /// # Errors
    /// `Storage(Corrupt)` when a value does not fit its column.
    pub(crate) async fn insert(&self, t: &Table, values: Vec<Value>) -> Result<()> {
        self.0.insert(t, values).await.map_err(adapt)
    }

    /// Insert or update on the primary key `key` (never `REPLACE`).
    ///
    /// # Errors
    /// As [`Tx::insert`].
    pub(crate) async fn upsert(&self, t: &Table, key: &[&str], values: Vec<Value>) -> Result<()> {
        self.0.upsert(t, key, values).await.map_err(adapt)
    }

    /// End the unit of work: commit on `Ok`, roll back on `Err`. The contract's own error survives the rollback.
    ///
    /// # Errors
    /// The error of `r`, or of the commit.
    pub(crate) async fn finish<T>(self, r: Result<T>) -> Result<T> {
        match r {
            Ok(v) => {
                let store = self.1;
                let keeper = store.and_then(Store::keeper);
                // CANCELLATION SAFE: the index goes cold SYNCHRONOUSLY before the commit is awaited. If this future is dropped anywhere after
                // that (the commit stands, the refresh never runs), the index stays cold - never the old, warm, stale state.
                if let Some(keeper) = keeper {
                    keeper.go_cold();
                }
                let done = self.0.finish(Ok(v)).await.map_err(adapt);
                // After EITHER outcome the index is rebuilt from the store (a failed commit changed nothing, so it comes back as it was).
                if let (Some(keeper), Some(store)) = (keeper, store) {
                    keeper.refresh(store).await;
                }
                done
            }
            Err(e) => {
                let _ = self
                    .0
                    .finish::<()>(Err(v5::Error::Unavailable(format!("{e:?}"))))
                    .await;
                Err(e)
            }
        }
    }

    /// End the unit of work for an answer that is an error AND must be kept (an invitation that ran out is stored as expired, then the
    /// asker is told so): the outer result decides commit or rollback, the inner one is what the caller gets after the commit.
    ///
    /// # Errors
    /// The error of the outer result or of the commit, else the inner result.
    pub(crate) async fn finish_kept<T>(self, r: Result<Result<T>>) -> Result<T> {
        self.finish(r).await?
    }
}
