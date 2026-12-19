//! Read-only text preview. Deliberately limited until file workers are integrated.
use std::{
    fs,
    io::{self, Read},
    path::Path,
};

const MAX_PREVIEW_BYTES: u64 = 256 * 1024;

pub(super) fn accepts(path: &Path) -> bool {
    path.extension().and_then(|s| s.to_str()).is_some_and(|s| {
        s.eq_ignore_ascii_case("txt")
            || s.eq_ignore_ascii_case("md")
            || s.eq_ignore_ascii_case("html")
            || s.eq_ignore_ascii_case("htm")
    })
}

pub(super) fn read(path: &Path) -> io::Result<String> {
    if !accepts(path) || !fs::symlink_metadata(path)?.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Select a regular TXT or Markdown file",
        ));
    }
    let file = fs::File::open(path)?;
    let mut bytes = Vec::new();
    file.take(MAX_PREVIEW_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_PREVIEW_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Text preview supports files up to 256 KiB in this build",
        ));
    }
    if bytes.contains(&0) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Text preview does not support this encoding",
        ));
    }
    String::from_utf8(bytes)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "Text preview requires UTF-8"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    struct Scratch(PathBuf);
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    #[test]
    fn uses_selected_file_and_never_rewrites_source() {
        let t = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let folder =
            Scratch(std::env::temp_dir().join(format!("cai-text-{}-{t}", std::process::id())));
        fs::create_dir(&folder.0).unwrap();
        let a = folder.0.join("A.TXT");
        let b = folder.0.join("B.md");
        fs::write(&a, "Mặt bằng\r\n").unwrap();
        fs::write(&b, "# Revision B").unwrap();
        assert_eq!(read(&a).unwrap(), "Mặt bằng\r\n");
        assert_eq!(read(&b).unwrap(), "# Revision B");
        assert_eq!(fs::read(&a).unwrap(), "Mặt bằng\r\n".as_bytes());
        fs::write(&b, [0xff, 0x41]).unwrap();
        assert!(read(&b).is_err());
        fs::write(&b, vec![b'a'; MAX_PREVIEW_BYTES as usize + 1]).unwrap();
        assert!(read(&b).is_err());
        assert_eq!(fs::metadata(&b).unwrap().len(), MAX_PREVIEW_BYTES + 1);
    }
}
