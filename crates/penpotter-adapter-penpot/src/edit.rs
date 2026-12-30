//! One change session: read the file at its revision, send the changes against
//! exactly that revision and read the file back. Every write tool ends this
//! way, so the read-back verdict (`verified`, `revnBefore`, `revnAfter`) means
//! the same thing in every tool.

use penpotter_core::PenpotterError;
use serde_json::Value;

use crate::change;
use crate::config::PenpotConfig;
use crate::files::{self, FileRevision};
use crate::transport::PenpotHttp;

/// The file read back after a change, with the revision it carries.
pub struct ReadBack {
    pub file: Value,
    pub revision: FileRevision,
}

/// Applies `changes` against `revision` and reads the file back.
pub fn apply(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    file_id: &str,
    revision: &FileRevision,
    changes: &[Value],
) -> Result<ReadBack, PenpotterError> {
    let session_id = files::new_session_id()?;
    change::update_file(http, config, file_id, &session_id, revision, changes)?;
    let file = change::get_file(http, config, file_id)?;
    let revision = files::parse_revision(&file)?;
    Ok(ReadBack { file, revision })
}

/// Applies Transit-encoded `changes` against `revision` and reads the file
/// back: the encoding is needed where a value carries a keyword or a record.
pub fn apply_transit(
    http: &dyn PenpotHttp,
    config: &PenpotConfig,
    file_id: &str,
    revision: &FileRevision,
    changes: &[Value],
) -> Result<ReadBack, PenpotterError> {
    let session_id = files::new_session_id()?;
    change::update_file_transit(http, config, file_id, &session_id, revision, changes)?;
    let file = change::get_file(http, config, file_id)?;
    let revision = files::parse_revision(&file)?;
    Ok(ReadBack { file, revision })
}
