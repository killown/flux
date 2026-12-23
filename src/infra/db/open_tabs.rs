use super::StateManager;
use crate::domain::model::{SavedTab, ViewMode};
use rusqlite::{params, Result};
use std::ffi::OsString;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::PathBuf;

impl StateManager {
    /// Returns the saved tabs in tab order and the index of the active tab.
    /// Empty when no tabs were ever saved.
    pub fn load_open_tabs(&self) -> (Vec<SavedTab>, usize) {
        crate::hit!("load_open_tabs");
        let conn = self.conn.lock().unwrap();
        let tabs: Vec<SavedTab> = conn
            .prepare("SELECT path, mode, selected FROM open_tabs ORDER BY pos")
            .and_then(|mut stmt| {
                stmt.query_map([], |r| {
                    let mode: Option<String> = r.get(1)?;
                    let selected: Option<Vec<u8>> = r.get(2)?;
                    Ok(SavedTab {
                        path: PathBuf::from(OsString::from_vec(r.get(0)?)),
                        mode: mode.as_deref().and_then(ViewMode::from_name),
                        selected: selected.map(|b| PathBuf::from(OsString::from_vec(b))),
                    })
                })
                .map(|rows| rows.flatten().collect())
            })
            .unwrap_or_default();
        let active = conn
            .query_row("SELECT active FROM open_tabs_state WHERE id = 1", [], |r| {
                r.get::<_, i64>(0)
            })
            .ok()
            .and_then(|a| usize::try_from(a).ok())
            .unwrap_or(0);
        (tabs, active)
    }

    /// Replaces the saved tabs with `tabs`, in tab order, and records `active`.
    pub fn save_open_tabs(&self, tabs: &[SavedTab], active: usize) -> Result<()> {
        crate::hit!("save_open_tabs");
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM open_tabs", [])?;
        {
            let mut insert = tx.prepare(
                "INSERT INTO open_tabs (pos, path, mode, selected) VALUES (?1, ?2, ?3, ?4)",
            )?;
            for (pos, tab) in tabs.iter().enumerate() {
                insert.execute(params![
                    pos as i64,
                    tab.path.as_os_str().as_bytes(),
                    tab.mode.map(ViewMode::name),
                    tab.selected.as_ref().map(|p| p.as_os_str().as_bytes())
                ])?;
            }
        }
        tx.execute(
            "INSERT INTO open_tabs_state (id, active) VALUES (1, ?1)
             ON CONFLICT(id) DO UPDATE SET active = excluded.active",
            params![active as i64],
        )?;
        tx.commit()
    }
}
