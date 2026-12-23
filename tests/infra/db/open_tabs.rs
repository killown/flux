use flux::domain::model::{SavedSide, SavedTab, ViewMode};
use flux::infra::db::StateManager;
use tempfile::tempdir;

fn tab(path: &str, mode: ViewMode) -> SavedTab {
    SavedTab {
        path: path.into(),
        mode: Some(mode),
        selected: Some(format!("{path}/item").into()),
        side: None,
    }
}

#[test]
fn fresh_db_has_no_saved_tabs() {
    let dir = tempdir().unwrap();
    let db = StateManager::new_with_path(&dir.path().join("s.db")).unwrap();
    assert_eq!(db.load_open_tabs(), (Vec::new(), 0));
}

#[test]
fn saved_tabs_round_trip_in_order_with_active_index() {
    let dir = tempdir().unwrap();
    let db = StateManager::new_with_path(&dir.path().join("s.db")).unwrap();
    let tabs = [
        tab("/home/a", ViewMode::Grid),
        tab("/srv/b b", ViewMode::Columns),
        tab("/tmp/c", ViewMode::List),
    ];
    db.save_open_tabs(&tabs, 2).unwrap();
    assert_eq!(db.load_open_tabs(), (tabs.to_vec(), 2));
}

#[test]
fn saving_again_replaces_the_previous_tabs() {
    let dir = tempdir().unwrap();
    let db = StateManager::new_with_path(&dir.path().join("s.db")).unwrap();
    db.save_open_tabs(&[tab("/a", ViewMode::Grid), tab("/b", ViewMode::List)], 1)
        .unwrap();
    db.save_open_tabs(&[tab("/c", ViewMode::Columns)], 0)
        .unwrap();
    assert_eq!(db.load_open_tabs(), (vec![tab("/c", ViewMode::Columns)], 0));
}

#[test]
fn tabs_saved_by_older_versions_are_kept() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("s.db");
    rusqlite::Connection::open(&path)
        .unwrap()
        .execute_batch(
            "CREATE TABLE open_tabs (pos INTEGER PRIMARY KEY, path BLOB NOT NULL);
             INSERT INTO open_tabs VALUES (0, CAST('/a' AS BLOB));",
        )
        .unwrap();
    let old = SavedTab {
        path: "/a".into(),
        mode: None,
        selected: None,
        side: None,
    };
    let db = StateManager::new_with_path(&path).unwrap();
    assert_eq!(db.load_open_tabs(), (vec![old], 0));

    let tabs = [tab("/b", ViewMode::Columns)];
    db.save_open_tabs(&tabs, 0).unwrap();
    drop(db);
    let db = StateManager::new_with_path(&path).unwrap();
    assert_eq!(db.load_open_tabs(), (tabs.to_vec(), 0));
}

#[test]
fn split_tabs_keep_their_other_side() {
    let dir = tempdir().unwrap();
    let db = StateManager::new_with_path(&dir.path().join("s.db")).unwrap();
    let split = SavedTab {
        side: Some(SavedSide {
            path: "/other".into(),
            mode: Some(ViewMode::List),
            selected: None,
            percent: 35,
            on_right: false,
        }),
        ..tab("/a", ViewMode::Columns)
    };
    let tabs = [split, tab("/b", ViewMode::Grid)];
    db.save_open_tabs(&tabs, 0).unwrap();
    assert_eq!(db.load_open_tabs(), (tabs.to_vec(), 0));
}
