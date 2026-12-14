//! The module's view of the v5 store: the shared layer (`fs_objects::v5`) with the contract's error.
//!
//! Pattern: Adapter (the layer speaks `fs-types`; the contract speaks its own error, so every call maps it). `Conn` is the
//! guard of one unit of work (drop guard, `finish`).

use fs_kernel_group_directory::groups::Error;
use fs_objects::v5;

use crate::codec::adapt;
use crate::registry::DOMAIN;
use crate::tx::Tx;

type Result<T> = std::result::Result<T, Error>;

/// The store (one file, one program: the module `group`).
pub struct Store(v5::Store);

impl Store {
    /// Open (creating if needed) the store at `path` (`:memory:` is volatile), register the `group_` domain.
    ///
    /// # Errors
    /// `Storage` when the engine cannot open the file or a step fails.
    pub async fn open(path: &str, now: i64) -> Result<Self> {
        let s = Self(v5::Store::open(path, now).await.map_err(adapt)?);
        s.0.register_domain(&DOMAIN, now).await.map_err(adapt)?;
        Ok(s)
    }

    /// Lock the connection and open a transaction (`BEGIN IMMEDIATE`).
    ///
    /// # Errors
    /// `Storage` when the engine refuses.
    pub(crate) async fn begin(&self) -> Result<Tx<'_>> {
        self.0.begin().await.map(Tx).map_err(adapt)
    }

    /// Lock the connection for reading (no transaction).
    pub(crate) async fn read(&self) -> Tx<'_> {
        Tx(self.0.read().await)
    }
}
