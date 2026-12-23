use super::StateManager;
use crate::domain::model::{SavedSide, SavedTab, ViewMode};
use rusqlite::{params, Result, Row};
use std::ffi::OsString;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::PathBuf;

fn path_at(row: &Row, column: usize) -> Result<Option<PathBuf>> {
    let bytes: Option<Vec<u8>> = row.get(column)?;
    Ok(bytes.map(|b| PathBuf::from(OsString::from_vec(b))))
}

fn mode_at(row: &Row, column: usize) -> Result<Option<ViewMode>> {
    let name: Option<String> = row.get(column)?;
    Ok(name.as_deref().and_then(ViewMode::from_name))
}

impl StateManager {
    /// Returns the saved tabs in tab order and the index of the active tab.
    /// Empty when no tabs were ever saved.
    pub fn load_open_tabs(&self) -> (Vec<SavedTab>, usize) {
        crate::hit!("load_open_tabs");
        let conn = self.conn.lock().unwrap();
        let tabs: Vec<SavedTab> = conn
            .prepare(
                "SELECT path, mode, selected, side_path, side_mode, side_selected,
                        side_percent, side_on_right
                 FROM open_tabs ORDER BY pos",
            )
            .and_then(|mut stmt| {
                stmt.query_map([], |r| {
                    let side = match path_at(r, 3)? {
                        None => None,
                        Some(path) => Some(SavedSide {
                            path,
                            mode: mode_at(r, 4)?,
                            selected: path_at(r, 5)?,
                            percent: r.get::<_, Option<i32>>(6)?.unwrap_or(50).clamp(5, 95),
                            on_right: r.get::<_, Option<bool>>(7)?.unwrap_or(true),
                        }),
                    };
                    Ok(SavedTab {
                        path: PathBuf::from(OsString::from_vec(r.get(0)?)),
                        mode: mode_at(r, 1)?,
                        selected: path_at(r, 2)?,
                        side,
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
                "INSERT INTO open_tabs (pos, path, mode, selected, side_path, side_mode,
                                        side_selected, side_percent, side_on_right)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            )?;
            for (pos, tab) in tabs.iter().enumerate() {
                let side = tab.side.as_ref();
                insert.execute(params![
                    pos as i64,
                    tab.path.as_os_str().as_bytes(),
                    tab.mode.map(ViewMode::name),
                    tab.selected.as_ref().map(|p| p.as_os_str().as_bytes()),
                    side.map(|s| s.path.as_os_str().as_bytes()),
                    side.and_then(|s| s.mode).map(ViewMode::name),
                    side.and_then(|s| s.selected.as_ref())
                        .map(|p| p.as_os_str().as_bytes()),
                    side.map(|s| s.percent),
                    side.map(|s| s.on_right)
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
