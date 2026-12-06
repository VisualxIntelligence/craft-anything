//! Filesystem results that may be absent: a missing path is expected, anything else is logged.

use std::path::Path;

/// `Some` on success; `None` for a path that isn't there; `None` with a warning for any other error.
pub(crate) fn present<T>(result: std::io::Result<T>, action: &str, path: &Path) -> Option<T> {
    match result {
        Ok(v) => Some(v),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => {
            log::warn!("{action} {} failed: {e}", path.display());
            None
        }
    }
}
