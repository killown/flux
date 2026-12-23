//! Renames several files as one step: either all of them get their name or none does.

use std::collections::HashSet;
use std::ffi::CString;
use std::io::{Error, ErrorKind, Result};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

/// Renames each pair from the first path to the second, folder by folder in the order
/// they come. Never replaces a file. On an error everything is put back.
pub fn rename_all(pairs: &[(PathBuf, PathBuf)]) -> Result<()> {
    crate::hit!("rename_all");
    let mut done: Vec<(PathBuf, PathBuf)> = Vec::new();
    let mut step = |from: &Path, to: &Path| {
        rename_new(from, to)?;
        done.push((from.to_path_buf(), to.to_path_buf()));
        Ok(())
    };
    let result = by_folder(pairs)
        .into_iter()
        .try_for_each(|group| rename_folder(&group, &mut step));
    if result.is_err() {
        for (from, to) in done.iter().rev() {
            if let Err(e) = rename_new(to, from) {
                eprintln!("[flux] could not put {to:?} back to {from:?}: {e}");
            }
        }
    }
    result
}

type Pair = (PathBuf, PathBuf);

fn by_folder(pairs: &[Pair]) -> Vec<Vec<&Pair>> {
    let mut groups: Vec<Vec<&Pair>> = Vec::new();
    for pair in pairs {
        match groups
            .iter_mut()
            .find(|g| g[0].0.parent() == pair.0.parent())
        {
            Some(group) => group.push(pair),
            None => groups.push(vec![pair]),
        }
    }
    groups
}

fn rename_folder(pairs: &[&Pair], step: &mut impl FnMut(&Path, &Path) -> Result<()>) -> Result<()> {
    let key = |path: &Path| path.to_string_lossy().to_lowercase();
    let sources: HashSet<String> = pairs.iter().map(|(from, _)| key(from)).collect();
    if !pairs.iter().any(|(_, to)| sources.contains(&key(to))) {
        return pairs.iter().try_for_each(|(from, to)| step(from, to));
    }
    // A name is still in use by another file of the batch, so all of them step aside.
    let aside = |i: usize, from: &Path| {
        from.with_file_name(format!(".flux-rename-{}-{i}", std::process::id()))
    };
    for (i, (from, _)) in pairs.iter().enumerate() {
        step(from, &aside(i, from))?;
    }
    for (i, (from, to)) in pairs.iter().enumerate() {
        step(&aside(i, from), to)?;
    }
    Ok(())
}

/// Renames `from` to `to` unless `to` exists.
fn rename_new(from: &Path, to: &Path) -> Result<()> {
    let c_path = |path: &Path| CString::new(path.as_os_str().as_bytes()).map_err(Error::other);
    let (c_from, c_to) = (c_path(from)?, c_path(to)?);
    let status = unsafe {
        libc::syscall(
            libc::SYS_renameat2,
            libc::AT_FDCWD,
            c_from.as_ptr(),
            libc::AT_FDCWD,
            c_to.as_ptr(),
            libc::RENAME_NOREPLACE,
        )
    };
    if status == 0 {
        return Ok(());
    }
    let error = Error::last_os_error();
    // Not every file system knows the flag.
    if !matches!(error.raw_os_error(), Some(libc::EINVAL | libc::ENOSYS)) {
        return Err(error);
    }
    if to.symlink_metadata().is_ok() {
        return Err(ErrorKind::AlreadyExists.into());
    }
    std::fs::rename(from, to)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn folder(names: &[&str]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for name in names {
            fs::write(dir.path().join(name), name).unwrap();
        }
        dir
    }

    fn pairs(dir: &Path, names: &[(&str, &str)]) -> Vec<Pair> {
        let pair = |(a, b): &(&str, &str)| (dir.join(a), dir.join(b));
        names.iter().map(pair).collect()
    }

    fn listing(dir: &Path) -> Vec<(String, String)> {
        let mut files: Vec<_> = fs::read_dir(dir)
            .unwrap()
            .map(|entry| {
                let entry = entry.unwrap();
                let name = entry.file_name().into_string().unwrap();
                (name, fs::read_to_string(entry.path()).unwrap())
            })
            .collect();
        files.sort();
        files
    }

    #[test]
    fn names_can_move_on_and_swap() {
        let dir = folder(&["1", "2", "a", "b"]);
        let list = pairs(
            dir.path(),
            &[("1", "2"), ("2", "3"), ("a", "b"), ("b", "a")],
        );
        rename_all(&list).unwrap();
        let expected = [("2", "1"), ("3", "2"), ("a", "b"), ("b", "a")];
        let expected = expected.map(|(a, b)| (a.to_string(), b.to_string()));
        assert_eq!(listing(dir.path()), expected);
    }

    #[test]
    fn a_failure_puts_everything_back() {
        for names in [[("1", "x"), ("2", "b")], [("1", "2"), ("2", "b")]] {
            let dir = folder(&["1", "2", "b"]);
            let before = listing(dir.path());
            assert!(rename_all(&pairs(dir.path(), &names)).is_err());
            assert_eq!(listing(dir.path()), before);
        }
    }

    #[test]
    fn a_folder_and_a_file_inside_it() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("in")).unwrap();
        fs::write(dir.path().join("in/f"), "f").unwrap();
        let list = pairs(dir.path(), &[("in/f", "in/g"), ("in", "out")]);
        rename_all(&list).unwrap();
        assert!(dir.path().join("out/g").exists());
        let back: Vec<Pair> = list
            .iter()
            .rev()
            .map(|(a, b)| (b.clone(), a.clone()))
            .collect();
        rename_all(&back).unwrap();
        assert!(dir.path().join("in/f").exists());
    }
}
