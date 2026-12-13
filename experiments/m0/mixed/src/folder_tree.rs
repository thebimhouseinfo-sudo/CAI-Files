//! Metadata-only directory discovery for the native Explorer.
use std::{cmp::Ordering, io, path::{Path, PathBuf}};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) enum Kind { Folder, File, LinkOrOther }

#[derive(Clone, Debug)]
pub(super) struct Entry {
    pub path: PathBuf,
    pub name: String,
    pub kind: Kind,
}

pub(super) fn children(path: &Path) -> io::Result<Vec<Entry>> {
    if !path.is_absolute() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "Enter an absolute folder path"));
    }
    let mut out = Vec::new();
    for entry in std::fs::read_dir(path)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        let kind = if ty.is_dir() { Kind::Folder } else if ty.is_file() { Kind::File } else { Kind::LinkOrOther };
        out.push(Entry { path: entry.path(), name: entry.file_name().to_string_lossy().into_owned(), kind });
    }
    let mut keyed: Vec<_> = out.into_iter().map(|e| (e.name.to_lowercase(), e)).collect();
    keyed.sort_unstable_by(|(a, ea), (b, eb)| (ea.kind != Kind::Folder).cmp(&(eb.kind != Kind::Folder))
        .then_with(|| natural_cmp(a.as_bytes(), b.as_bytes())).then_with(|| ea.path.cmp(&eb.path)));
    Ok(keyed.into_iter().map(|(_, e)| e).collect())
}

// Compare ASCII digit runs by value, without parsing an integer or depending on locale.
// Ties (including zero-padded numbers) use the original path at the caller.
fn natural_cmp(mut a: &[u8], mut b: &[u8]) -> Ordering {
    while let (Some(&first_a), Some(&first_b)) = (a.first(), b.first()) {
        let ord = if first_a.is_ascii_digit() && first_b.is_ascii_digit() {
            let an = a.iter().take_while(|x| x.is_ascii_digit()).count();
            let bn = b.iter().take_while(|x| x.is_ascii_digit()).count();
            let ar = &a[..an];
            let br = &b[..bn];
            let ar = &ar[ar.iter().take_while(|&&x| x == b'0').count()..];
            let br = &br[br.iter().take_while(|&&x| x == b'0').count()..];
            a = &a[an..]; b = &b[bn..];
            ar.len().cmp(&br.len()).then_with(|| ar.cmp(br))
        } else {
            a = &a[1..]; b = &b[1..];
            first_a.cmp(&first_b)
        };
        if ord != Ordering::Equal { return ord; }
    }
    a.len().cmp(&b.len())
}

pub(super) fn create_folder(parent: &Path, name: &str) -> io::Result<PathBuf> {
    if !parent.is_absolute() || !std::fs::symlink_metadata(parent)?.is_dir() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "Destination must be an existing absolute directory"));
    }
    validate_name(name)?;
    let child = parent.join(name);
    // One exclusive OS operation. Existing paths and data are never replaced.
    std::fs::create_dir(&child)?;
    Ok(child)
}

pub(super) fn create_text_file(parent: &Path, name: &str) -> io::Result<PathBuf> {
    if !parent.is_absolute() || !std::fs::symlink_metadata(parent)?.is_dir() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "Destination must be an existing absolute directory"));
    }
    validate_name(name)?;
    let child = if Path::new(name).extension().and_then(|ext| ext.to_str()).is_some_and(|ext| ext.eq_ignore_ascii_case("txt")) {
        parent.join(name)
    } else {
        parent.join(format!("{name}.txt"))
    };
    // Atomic create-new: an existing file, directory or link cannot be overwritten.
    std::fs::OpenOptions::new().write(true).create_new(true).open(&child)?;
    Ok(child)
}

fn validate_name(name: &str) -> io::Result<()> {
    let reserved_stem = name.split('.').next().unwrap_or_default().trim_end().to_ascii_uppercase();
    let legacy_device = ["COM", "LPT"].into_iter().any(|prefix| {
        reserved_stem.strip_prefix(prefix).is_some_and(|suffix|
            matches!(suffix, "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"))
    });
    if name.is_empty() || name.ends_with([' ', '.']) || matches!(name, "." | "..") ||
        name.chars().any(|c| c.is_control() || matches!(c, '/' | '\\' | ':' | '<' | '>' | '"' | '|' | '?' | '*')) ||
        matches!(reserved_stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") || legacy_device {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "Enter one valid folder name, without a path"));
    }
    Ok(())
}

#[cfg(windows)]
fn wide_path(path: &Path) -> io::Result<Vec<u16>> {
    use std::os::windows::ffi::OsStrExt;
    let mut units: Vec<u16> = path.as_os_str().encode_wide().collect();
    if units.contains(&0) { return Err(io::Error::new(io::ErrorKind::InvalidInput, "Invalid path")); }
    units.push(0);
    Ok(units)
}

#[cfg(windows)]
pub(super) fn copy_file_into(source: &Path, destination: &Path) -> io::Result<PathBuf> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CopyFileW(existing: *const u16, new_path: *const u16, fail_if_exists: i32) -> i32;
    }
    if !source.is_absolute() || !std::fs::symlink_metadata(source)?.is_file() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "Select an existing regular file"));
    }
    if !destination.is_absolute() || !std::fs::symlink_metadata(destination)?.is_dir() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "Destination must be an existing absolute directory"));
    }
    let name = source.file_name().and_then(|name| name.to_str()).ok_or_else(|| io::Error::other("Invalid file name"))?;
    validate_name(name)?;
    let target = destination.join(name);
    let existing = wide_path(source)?;
    let new_path = wide_path(&target)?;
    // Atomic no-replacement decision in the OS, not an exists-then-copy check.
    if unsafe { CopyFileW(existing.as_ptr(), new_path.as_ptr(), 1) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(target)
}

#[cfg(not(windows))]
pub(super) fn copy_file_into(_: &Path, _: &Path) -> io::Result<PathBuf> {
    Err(io::Error::new(io::ErrorKind::Unsupported, "Copy is available on Windows in this build"))
}

#[cfg(windows)]
pub(super) fn move_file_into(source: &Path, directory: &Path) -> io::Result<PathBuf> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn MoveFileExW(existing: *const u16, new_path: *const u16, flags: u32) -> i32;
    }
    if !source.is_absolute() || !std::fs::symlink_metadata(source)?.is_file() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "Select an existing regular file"));
    }
    if !directory.is_absolute() || !std::fs::symlink_metadata(directory)?.is_dir() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "Destination must be an existing absolute directory"));
    }
    let name = source.file_name().and_then(|name| name.to_str()).ok_or_else(|| io::Error::other("Invalid file name"))?;
    validate_name(name)?;
    let target = directory.join(name);
    if source == target {
        return Err(io::Error::new(io::ErrorKind::AlreadyExists, "File is already in that folder"));
    }
    let from = wide_path(source)?;
    let to = wide_path(&target)?;
    // No REPLACE_EXISTING, COPY_ALLOWED, or delayed move. A cross-volume move fails instead of copying and deleting.
    if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), 0) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(target)
}

#[cfg(not(windows))]
pub(super) fn move_file_into(_: &Path, _: &Path) -> io::Result<PathBuf> {
    Err(io::Error::new(io::ErrorKind::Unsupported, "Move is available on Windows in this build"))
}

#[cfg(windows)]
pub(super) fn rename_file(source: &Path, name: &str) -> io::Result<PathBuf> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn MoveFileW(existing: *const u16, new_path: *const u16) -> i32;
    }

    validate_name(name)?;
    if !source.is_absolute() || !std::fs::symlink_metadata(source)?.is_file() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "Select an existing regular file"));
    }
    let parent = source.parent().ok_or_else(|| io::Error::other("File parent is unavailable"))?;
    let target = parent.join(name);
    if target == source { return Ok(target); }
    let existing = wide_path(source)?;
    let new_path = wide_path(&target)?;
    // Unlike std::fs::rename, MoveFileW must not replace an existing target.
    // The UTF-16 buffers are NUL-terminated and valid for the duration of the call.
    if unsafe { MoveFileW(existing.as_ptr(), new_path.as_ptr()) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(target)
}

#[cfg(not(windows))]
pub(super) fn rename_file(_: &Path, _: &str) -> io::Result<PathBuf> {
    Err(io::Error::new(io::ErrorKind::Unsupported, "Rename is available on Windows in this build"))
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Scratch(PathBuf);
    impl Drop for Scratch { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
    #[test]
    fn lists_one_level_without_reading_file_contents() {
        let unique = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let root = Scratch(std::env::temp_dir().join(format!("cai-tree-{}-{unique}", std::process::id())));
        std::fs::create_dir(&root.0).unwrap();
        std::fs::create_dir(root.0.join("Zulu")).unwrap();
        std::fs::write(root.0.join("Zulu/child.txt"), "child").unwrap();
        std::fs::write(root.0.join("Alpha.txt"), [0xff, 0xfe, 0x00]).unwrap();
        let rows = children(&root.0).unwrap();
        assert_eq!(rows.iter().map(|e| (e.name.as_str(), &e.kind)).collect::<Vec<_>>(),
            vec![("Zulu", &Kind::Folder), ("Alpha.txt", &Kind::File)]);
        assert_eq!(children(&rows[0].path).unwrap()[0].name, "child.txt");
    }
    #[test]
    fn rejects_relative_paths() {
        assert_eq!(children(Path::new(".")).unwrap_err().kind(), io::ErrorKind::InvalidInput);
    }
    #[test]
    fn compares_digit_runs_without_integer_overflow() {
        assert_eq!(natural_cmp(b"plan 2", b"plan 10"), Ordering::Less);
        assert_eq!(natural_cmp(b"r002b", b"r2a"), Ordering::Greater);
        assert_eq!(natural_cmp(b"r002a", b"r2a"), Ordering::Equal);
        assert_eq!(natural_cmp(b"rev99999999999999999999999", b"rev100000000000000000000000"), Ordering::Less);
        assert_eq!(natural_cmp(b"plan1", b"plan10"), Ordering::Less);
        assert_eq!(natural_cmp(b"f2-a", b"f2-b"), Ordering::Less);
    }

    #[test]
    fn creates_only_the_named_child_and_never_overwrites() {
        let unique = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let root = Scratch(std::env::temp_dir().join(format!("cai-new-{}-{unique}", std::process::id())));
        std::fs::create_dir(&root.0).unwrap();
        std::fs::write(root.0.join("existing"), b"keep me").unwrap();
        for name in ["", ".", "..", "../bad", "a/b", "a\\b", "C:x", "bad. ", "CON.txt", "LPT¹", "existing"] {
            assert!(create_folder(&root.0, name).is_err(), "accepted {name:?}");
        }
        let created = create_folder(&root.0, "Hồ sơ 2").unwrap();
        assert!(created.is_dir());
        assert_eq!(created.parent(), Some(root.0.as_path()));
        assert!(create_folder(&root.0, "Hồ sơ 2").is_err());
        assert_eq!(std::fs::read(root.0.join("existing")).unwrap(), b"keep me");
        assert_eq!(children(&root.0).unwrap().len(), 2);
    }


    #[test]
    fn creates_blank_txt_in_selected_folder_without_replacing_any_entry() {
        let unique = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let root = Scratch(std::env::temp_dir().join(format!("cai-new-txt-{}-{unique}", std::process::id())));
        std::fs::create_dir(&root.0).unwrap();
        let nested = root.0.join("Selected");
        std::fs::create_dir(&nested).unwrap();
        std::fs::write(nested.join("occupied.txt"), b"original").unwrap();
        std::fs::create_dir(nested.join("directory.txt")).unwrap();
        for name in ["", "..", "../escape", "a/b", "bad. ", "CON", "PRN.txt", "occupied", "directory"] {
            assert!(create_text_file(&nested, name).is_err(), "accepted {name:?}");
        }
        assert!(create_text_file(Path::new("."), "relative").is_err());
        assert!(create_text_file(&nested.join("missing"), "no directory").is_err());
        let file = create_text_file(&nested, "Hồ sơ 2").unwrap();
        assert_eq!(file, nested.join("Hồ sơ 2.txt"));
        assert_eq!(std::fs::read(file).unwrap(), b"");
        let second = create_text_file(&nested, "With extension.TXT").unwrap();
        assert_eq!(second, nested.join("With extension.TXT"));
        assert!(create_text_file(&nested, "Hồ sơ 2").is_err());
        assert_eq!(std::fs::read(nested.join("occupied.txt")).unwrap(), b"original");
        assert!(!root.0.join("escape.txt").exists());
        assert_eq!(children(&nested).unwrap().len(), 4);
    }

    #[cfg(windows)]
    #[test]
    fn native_copy_keeps_the_source_and_refuses_file_and_folder_collisions() {
        let unique = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let root = Scratch(std::env::temp_dir().join(format!("cai-copy-{}-{unique}", std::process::id())));
        std::fs::create_dir(&root.0).unwrap();
        let dest = root.0.join("Đích");
        std::fs::create_dir(&dest).unwrap();
        let source = root.0.join("Hồ sơ.txt");
        std::fs::write(&source, b"source bytes").unwrap();
        assert!(copy_file_into(&source, &root.0).is_err());
        assert!(copy_file_into(&root.0, &dest).is_err());
        assert!(copy_file_into(&source, Path::new(".")).is_err());
        let target = dest.join("Hồ sơ.txt");
        std::fs::create_dir(&target).unwrap();
        assert!(copy_file_into(&source, &dest).is_err());
        assert!(target.is_dir());
        std::fs::remove_dir(&target).unwrap();
        assert_eq!(copy_file_into(&source, &dest).unwrap(), target);
        assert_eq!(std::fs::read(&target).unwrap(), b"source bytes");
        std::fs::write(&target, b"destination bytes").unwrap();
        assert!(copy_file_into(&source, &dest).is_err());
        assert_eq!(std::fs::read(&target).unwrap(), b"destination bytes");
        assert_eq!(std::fs::read(&source).unwrap(), b"source bytes");
    }

    #[cfg(windows)]
    #[test]
    fn native_move_keeps_source_on_collision_and_transfers_only_after_success() {
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let root = Scratch(std::env::temp_dir().join(format!("cai-move-{}-{stamp}", std::process::id())));
        let dest = root.0.join("Đích");
        std::fs::create_dir_all(&dest).unwrap();
        let source = root.0.join("Hồ sơ.txt");
        let target = dest.join("Hồ sơ.txt");
        std::fs::write(&source, b"source").unwrap();
        std::fs::write(&target, b"existing").unwrap();
        assert!(move_file_into(&source, &root.0).is_err());
        assert!(move_file_into(&source, &dest).is_err());
        assert_eq!(std::fs::read(&source).unwrap(), b"source");
        assert_eq!(std::fs::read(&target).unwrap(), b"existing");
        std::fs::remove_file(&target).unwrap();
        assert_eq!(move_file_into(&source, &dest).unwrap(), target);
        assert!(!source.exists());
        assert_eq!(std::fs::read(&target).unwrap(), b"source");
    }

    #[cfg(windows)]
    #[test]
    fn native_rename_never_replaces_the_destination() {
        let unique = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let root = Scratch(std::env::temp_dir().join(format!("cai-rename-{}-{unique}", std::process::id())));
        std::fs::create_dir(&root.0).unwrap();
        let source = root.0.join("old.txt");
        std::fs::write(&source, b"source bytes").unwrap();
        let occupied = root.0.join("occupied.txt");
        std::fs::write(&occupied, b"do not overwrite").unwrap();
        assert!(rename_file(&source, "occupied.txt").is_err());
        assert_eq!(std::fs::read(&source).unwrap(), b"source bytes");
        assert_eq!(std::fs::read(&occupied).unwrap(), b"do not overwrite");
        assert!(rename_file(&source, "../escape.txt").is_err());
        let new = rename_file(&source, "Hồ sơ.txt").unwrap();
        assert_eq!(new, root.0.join("Hồ sơ.txt"));
        assert!(!source.exists());
        assert_eq!(std::fs::read(new).unwrap(), b"source bytes");
        assert_eq!(std::fs::read(occupied).unwrap(), b"do not overwrite");
    }

}
