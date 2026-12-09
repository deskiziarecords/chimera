// chimera-state/src/lib.rs
use serde::{Serialize, Deserialize};
use std::path::{Path, PathBuf};

#[derive(Debug, thiserror::Error)]
pub enum StateError {
    #[error("state entry not found")]
    NotFound,
}

pub struct StateManager {
    storage_path: PathBuf,
}

impl StateManager {
    pub fn new(storage_path: impl Into<PathBuf>) -> Self {
        Self {
            storage_path: storage_path.into(),
        }
    }

    /// Root path used for persistence.
    pub fn storage_path(&self) -> &Path {
        &self.storage_path
    }

    pub fn save<T: Serialize>(&self, _key: &str, _data: &T) -> Result<(), StateError> {
        // Implement sled/rocksdb storage here
        Ok(())
    }

    pub fn load<T: for<'de> Deserialize<'de>>(&self, _key: &str) -> Result<T, StateError> {
        // Implement retrieval here
        Err(StateError::NotFound)
    }
}