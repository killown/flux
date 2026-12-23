use super::StateManager;
use rusqlite::{params, Result};
use std::ffi::OsString;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::PathBuf;

impl StateManager {
    pub fn load_shelf(&self) -> Vec<PathBuf> {
        crate::hit!("load_shelf");
        let conn = self.conn.lock().unwrap();
        conn.prepare("SELECT path FROM shelf ORDER BY pos")
            .and_then(|mut stmt| {
                stmt.query_map([], |r| r.get::<_, Vec<u8>>(0)).map(|rows| {
                    rows.flatten()
                        .map(|b| PathBuf::from(OsString::from_vec(b)))
                        .collect()
                })
            })
            .unwrap_or_default()
    }

    /// Replaces the saved shelf.
    pub fn save_shelf(&self, items: &[PathBuf]) -> Result<()> {
        crate::hit!("save_shelf");
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM shelf", [])?;
        {
            let mut insert = tx.prepare("INSERT INTO shelf (pos, path) VALUES (?1, ?2)")?;
            for (pos, path) in items.iter().enumerate() {
                insert.execute(params![pos as i64, path.as_os_str().as_bytes()])?;
            }
        }
        tx.commit()
    }
}
