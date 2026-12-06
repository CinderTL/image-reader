pub mod library;
pub mod natsort;
pub mod state;
pub mod tags;

use std::io::{self, Write};
use std::path::Path;

/// Write to `<path>.tmp`, sync, then rename over `path`.
pub(crate) fn write_atomic(path: &Path, data: &[u8]) -> io::Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = Path::new(&tmp);
    let mut f = std::fs::File::create(tmp)?;
    f.write_all(data)?;
    f.sync_all()?;
    std::fs::rename(tmp, path)
}
