//! Metadata-only directory discovery for the native Explorer.
use std::{io, path::{Path, PathBuf}};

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
    out.sort_by_cached_key(|entry| (entry.kind != Kind::Folder, entry.name.to_lowercase(), entry.path.clone()));
    Ok(out)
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
}
