use flux::infra::db::StateManager;
use std::path::PathBuf;
use tempfile::tempdir;

#[test]
fn the_shelf_is_kept_in_order() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("s.db");
    let db = StateManager::new_with_path(&path).unwrap();
    assert!(db.load_shelf().is_empty());

    let items: Vec<PathBuf> = ["/b/2", "/a/1 1"].iter().map(PathBuf::from).collect();
    db.save_shelf(&items).unwrap();
    drop(db);
    let db = StateManager::new_with_path(&path).unwrap();
    assert_eq!(db.load_shelf(), items);

    db.save_shelf(&[]).unwrap();
    assert!(db.load_shelf().is_empty());
}
