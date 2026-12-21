//! Metadata-only directory discovery for the native Explorer.
use std::{
    cmp::Ordering,
    collections::HashSet,
    io,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering as AtomicOrdering},
    time::SystemTime,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Kind {
    Folder,
    File,
    LinkOrOther,
}

#[derive(Clone, Debug)]
pub(super) struct Entry {
    pub path: PathBuf,
    pub name: String,
    pub kind: Kind,
    pub modified: Option<SystemTime>,
    pub created: Option<SystemTime>,
    pub size: Option<u64>,
    pub hidden: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum SortBy {
    #[default]
    Name,
    DateModified,
    DateCreated,
    Type,
    Size,
}

impl SortBy {
    pub const ALL: [Self; 5] = [
        Self::Name,
        Self::DateModified,
        Self::DateCreated,
        Self::Type,
        Self::Size,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Name => "Name",
            Self::DateModified => "Date Modified",
            Self::DateCreated => "Date Created",
            Self::Type => "Type",
            Self::Size => "Size",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum GroupBy {
    #[default]
    None,
    Type,
    DateModified,
    DateCreated,
    Size,
}

impl GroupBy {
    pub const ALL: [Self; 5] = [
        Self::None,
        Self::Type,
        Self::DateModified,
        Self::DateCreated,
        Self::Size,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Type => "Type",
            Self::DateModified => "Date Modified",
            Self::DateCreated => "Date Created",
            Self::Size => "Size",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct SortRule {
    pub by: SortBy,
    pub ascending: bool,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct SortOptions {
    pub rules: [Option<SortRule>; 3],
    pub group_by: GroupBy,
    pub folders_first: bool,
}

impl Default for SortOptions {
    fn default() -> Self {
        Self {
            rules: [
                Some(SortRule {
                    by: SortBy::Name,
                    ascending: true,
                }),
                None,
                None,
            ],
            group_by: GroupBy::None,
            folders_first: true,
        }
    }
}

impl SortOptions {
    pub fn single(by: SortBy, ascending: bool, folders_first: bool) -> Self {
        Self {
            rules: [Some(SortRule { by, ascending }), None, None],
            group_by: GroupBy::None,
            folders_first,
        }
    }
}

pub(super) struct SearchMatches {
    pub visible: HashSet<PathBuf>,
    pub expanded: HashSet<PathBuf>,
    pub skipped_directories: usize,
}

pub(super) fn drive_roots() -> io::Result<Vec<PathBuf>> {
    #[cfg(windows)]
    {
        use windows::Win32::Storage::FileSystem::GetLogicalDrives;
        let mask = unsafe { GetLogicalDrives() };
        if mask == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok((0..26_u32)
            .filter(|letter| mask & (1_u32 << *letter) != 0)
            .map(|letter| PathBuf::from(format!("{}:\\", char::from(b'A' + letter as u8))))
            .collect())
    }
    #[cfg(not(windows))]
    {
        Ok(vec![PathBuf::from("/")])
    }
}

#[derive(Clone, Debug)]
pub(super) struct DriveInfo {
    pub root: PathBuf,
    pub free_bytes: u64,
    pub total_bytes: u64,
}

pub(super) fn drive_info() -> io::Result<Vec<DriveInfo>> {
    let roots = drive_roots()?;
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
        use windows::core::PCWSTR;

        Ok(roots
            .into_iter()
            .map(|root| {
                let wide: Vec<u16> = root
                    .as_os_str()
                    .encode_wide()
                    .chain(std::iter::once(0))
                    .collect();
                let mut free_to_caller = 0_u64;
                let mut total = 0_u64;
                let mut total_free = 0_u64;
                let ok = unsafe {
                    GetDiskFreeSpaceExW(
                        PCWSTR::from_raw(wide.as_ptr()),
                        Some(&mut free_to_caller),
                        Some(&mut total),
                        Some(&mut total_free),
                    )
                    .is_ok()
                };
                DriveInfo {
                    root,
                    free_bytes: if ok { free_to_caller } else { 0 },
                    total_bytes: if ok { total } else { 0 },
                }
            })
            .collect())
    }
    #[cfg(not(windows))]
    {
        Ok(roots
            .into_iter()
            .map(|root| DriveInfo {
                root,
                free_bytes: 0,
                total_bytes: 0,
            })
            .collect())
    }
}

pub(super) fn children(path: &Path) -> io::Result<Vec<Entry>> {
    if !path.is_absolute() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Enter an absolute folder path",
        ));
    }
    let mut out = Vec::new();
    for entry in std::fs::read_dir(path)? {
        let Ok(entry) = entry else {
            continue;
        };
        let Ok(ty) = entry.file_type() else {
            continue;
        };
        let kind = if ty.is_dir() {
            Kind::Folder
        } else if ty.is_file() {
            Kind::File
        } else {
            Kind::LinkOrOther
        };
        let name = entry.file_name().to_string_lossy().into_owned();
        let metadata = (kind != Kind::LinkOrOther)
            .then(|| entry.metadata().ok())
            .flatten();
        out.push(Entry {
            path: entry.path(),
            hidden: is_hidden(&name, metadata.as_ref()),
            name,
            kind,
            modified: metadata
                .as_ref()
                .and_then(|metadata| metadata.modified().ok()),
            created: metadata
                .as_ref()
                .and_then(|metadata| metadata.created().ok()),
            size: (kind == Kind::File)
                .then(|| metadata.as_ref().map(std::fs::Metadata::len))
                .flatten(),
        });
    }
    sort_entries(&mut out, SortOptions::single(SortBy::Name, true, true));
    Ok(out)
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
            a = &a[an..];
            b = &b[bn..];
            ar.len().cmp(&br.len()).then_with(|| ar.cmp(br))
        } else {
            a = &a[1..];
            b = &b[1..];
            first_a.cmp(&first_b)
        };
        if ord != Ordering::Equal {
            return ord;
        }
    }
    a.len().cmp(&b.len())
}

pub(super) fn entry_group(entry: &Entry, group_by: GroupBy, now: SystemTime) -> (u8, String) {
    match group_by {
        GroupBy::None => (0, String::new()),
        GroupBy::Type => match entry.kind {
            Kind::Folder => (0, "Folders".to_owned()),
            Kind::File => match entry
                .path
                .extension()
                .and_then(|e| e.to_str())
                .map(str::to_lowercase)
            {
                Some(ext) if !ext.is_empty() => (1, format!(".{ext}")),
                _ => (2, "No extension".to_owned()),
            },
            Kind::LinkOrOther => (3, "Other".to_owned()),
        },
        GroupBy::DateModified | GroupBy::DateCreated => {
            let ts = if group_by == GroupBy::DateModified {
                entry.modified
            } else {
                entry.created
            };
            match ts {
                None => (5, "Unknown date".to_owned()),
                Some(t) => {
                    let age_secs = now.duration_since(t).map(|d| d.as_secs()).unwrap_or(0);
                    const DAY: u64 = 86_400;
                    if age_secs < DAY {
                        (0, "Today".to_owned())
                    } else if age_secs < 7 * DAY {
                        (1, "Last 7 days".to_owned())
                    } else if age_secs < 30 * DAY {
                        (2, "Last 30 days".to_owned())
                    } else if age_secs < 365 * DAY {
                        (3, "This year".to_owned())
                    } else {
                        (4, "Older".to_owned())
                    }
                }
            }
        }
        GroupBy::Size => match entry.kind {
            Kind::Folder => (0, "Folders".to_owned()),
            Kind::LinkOrOther => (6, "Other".to_owned()),
            Kind::File => match entry.size {
                None => (5, "Unknown size".to_owned()),
                Some(0) => (1, "Empty (0 B)".to_owned()),
                Some(s) if s < 100 * 1024 => (2, "Small (< 100 KB)".to_owned()),
                Some(s) if s < 10 * 1024 * 1024 => (3, "Medium (< 10 MB)".to_owned()),
                Some(_) => (4, "Large (≥ 10 MB)".to_owned()),
            },
        },
    }
}

fn compare_by_rule(a: &Entry, b: &Entry, rule: SortRule) -> Ordering {
    let order = match rule.by {
        SortBy::Name => compare_names(a, b),
        SortBy::DateModified => compare_optional(&a.modified, &b.modified, rule.ascending),
        SortBy::DateCreated => compare_optional(&a.created, &b.created, rule.ascending),
        SortBy::Type => entry_type(a).cmp(&entry_type(b)),
        SortBy::Size => compare_optional(&a.size, &b.size, rule.ascending),
    };
    if matches!(
        rule.by,
        SortBy::DateModified | SortBy::DateCreated | SortBy::Size
    ) || rule.ascending
    {
        order
    } else {
        order.reverse()
    }
}

pub(super) fn sort_entries(entries: &mut [Entry], options: SortOptions) {
    let now = SystemTime::now();
    entries.sort_by(|a, b| {
        let mut ord = Ordering::Equal;
        if options.group_by != GroupBy::None {
            ord = entry_group(a, options.group_by, now)
                .cmp(&entry_group(b, options.group_by, now));
        }
        if ord == Ordering::Equal && options.folders_first {
            ord = (a.kind != Kind::Folder).cmp(&(b.kind != Kind::Folder));
        }
        if ord == Ordering::Equal {
            for rule in options.rules.into_iter().flatten() {
                ord = compare_by_rule(a, b, rule);
                if ord != Ordering::Equal {
                    break;
                }
            }
        }
        ord.then_with(|| compare_names(a, b))
            .then_with(|| a.path.cmp(&b.path))
    });
}

fn compare_names(a: &Entry, b: &Entry) -> Ordering {
    let a = a.name.to_lowercase();
    let b = b.name.to_lowercase();
    natural_cmp(a.as_bytes(), b.as_bytes())
}

fn compare_optional<T: Ord>(a: &Option<T>, b: &Option<T>, ascending: bool) -> Ordering {
    match (a, b) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        (Some(a), Some(b)) if ascending => a.cmp(b),
        (Some(a), Some(b)) => b.cmp(a),
    }
}

fn entry_type(entry: &Entry) -> String {
    match entry.kind {
        Kind::Folder => "folder".to_owned(),
        Kind::File => entry
            .path
            .extension()
            .and_then(|extension| extension.to_str())
            .map(str::to_lowercase)
            .unwrap_or_else(|| "file".to_owned()),
        Kind::LinkOrOther => "other".to_owned(),
    }
}

#[cfg(windows)]
fn is_hidden(name: &str, metadata: Option<&std::fs::Metadata>) -> bool {
    use std::os::windows::fs::MetadataExt;
    name.starts_with('.') || metadata.is_some_and(|metadata| metadata.file_attributes() & 0x2 != 0)
}

#[cfg(not(windows))]
fn is_hidden(name: &str, _: Option<&std::fs::Metadata>) -> bool {
    name.starts_with('.')
}

pub(super) fn search(
    root: &Path,
    query: &str,
    show_hidden: bool,
    cancelled: &AtomicBool,
) -> io::Result<SearchMatches> {
    const MAX_ENTRIES: usize = 50_000;
    const MAX_DEPTH: usize = 32;

    let mut matches = SearchMatches {
        visible: HashSet::new(),
        expanded: HashSet::new(),
        skipped_directories: 0,
    };
    let mut pending = vec![(root.to_path_buf(), 0_usize)];
    let mut visited = 0_usize;

    while let Some((folder, depth)) = pending.pop() {
        if cancelled.load(AtomicOrdering::Relaxed) {
            break;
        }
        if depth >= MAX_DEPTH {
            matches.skipped_directories += 1;
            continue;
        }
        let entries = match std::fs::read_dir(&folder) {
            Ok(entries) => entries,
            Err(error) if folder == root => return Err(error),
            Err(_) => {
                matches.skipped_directories += 1;
                continue;
            }
        };
        for entry in entries {
            if cancelled.load(AtomicOrdering::Relaxed) {
                break;
            }
            visited += 1;
            if visited > MAX_ENTRIES {
                return Err(io::Error::other(
                    "Search reached the 50,000-entry limit; narrow the folder or query.",
                ));
            }
            let entry = match entry {
                Ok(entry) => entry,
                Err(_) => {
                    matches.skipped_directories += 1;
                    continue;
                }
            };
            let file_type = match entry.file_type() {
                Ok(file_type) => file_type,
                Err(_) => {
                    matches.skipped_directories += 1;
                    continue;
                }
            };
            let name = entry.file_name().to_string_lossy().into_owned();
            let metadata = entry.metadata().ok();
            if !show_hidden && is_hidden(&name, metadata.as_ref()) {
                continue;
            }
            let path = entry.path();
            if name.to_lowercase().contains(query) {
                matches.visible.insert(path.clone());
                let mut ancestor = path.parent();
                while let Some(parent) = ancestor {
                    if parent == root || !parent.starts_with(root) {
                        break;
                    }
                    matches.visible.insert(parent.to_path_buf());
                    matches.expanded.insert(parent.to_path_buf());
                    ancestor = parent.parent();
                }
            }
            if file_type.is_dir() {
                pending.push((path, depth + 1));
            }
        }
    }
    Ok(matches)
}

pub(super) fn create_folder(parent: &Path, name: &str) -> io::Result<PathBuf> {
    if !parent.is_absolute() || !std::fs::symlink_metadata(parent)?.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Destination must be an existing absolute directory",
        ));
    }
    validate_name(name)?;
    let child = parent.join(name);
    // One exclusive OS operation. Existing paths and data are never replaced.
    std::fs::create_dir(&child)?;
    Ok(child)
}

pub(super) fn create_text_file(parent: &Path, name: &str) -> io::Result<PathBuf> {
    create_file(parent, name, "txt")
}

pub(super) fn create_html_file(parent: &Path, name: &str) -> io::Result<PathBuf> {
    create_file(parent, name, "html")
}

#[cfg(windows)]
pub(super) fn create_shortcut(parent: &Path, name: &str, target: &Path) -> io::Result<PathBuf> {
    use std::{
        os::windows::ffi::OsStrExt,
        time::{SystemTime, UNIX_EPOCH},
    };
    use windows::{
        Win32::{
            Foundation::RPC_E_CHANGED_MODE,
            System::Com::{
                CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
                CoUninitialize, IPersistFile,
            },
            UI::Shell::{IShellLinkW, ShellLink},
        },
        core::{Interface, PCWSTR},
    };

    if !parent.is_absolute() || !std::fs::symlink_metadata(parent)?.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Destination must be an existing absolute directory",
        ));
    }
    validate_name(name)?;
    let target_metadata = std::fs::metadata(target)?;
    if !target_metadata.is_file() && !target_metadata.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Shortcut target must be a file or folder",
        ));
    }
    let child = if Path::new(name)
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("lnk"))
    {
        parent.join(name)
    } else {
        parent.join(format!("{name}.lnk"))
    };

    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let mut temporary = None;
    for attempt in 0..32_u8 {
        let candidate = parent.join(format!(
            ".cai-shortcut-{}-{nonce}-{attempt}.lnk",
            std::process::id()
        ));
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(file) => {
                drop(file);
                temporary = Some(candidate);
                break;
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => (),
            Err(error) => return Err(error),
        }
    }
    let temporary =
        temporary.ok_or_else(|| io::Error::other("Could not reserve a temporary shortcut file"))?;

    struct ComScope(bool);
    impl Drop for ComScope {
        fn drop(&mut self) {
            if self.0 {
                unsafe { CoUninitialize() };
            }
        }
    }

    let save_result = (|| {
        let apartment = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        if apartment.is_err() && apartment.0 != RPC_E_CHANGED_MODE.0 {
            return Err(io::Error::other(apartment.to_string()));
        }
        let _scope = ComScope(apartment.is_ok());
        let link: IShellLinkW = unsafe {
            CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)
                .map_err(|error| io::Error::other(error.to_string()))?
        };
        let target_wide: Vec<u16> = target.as_os_str().encode_wide().chain(Some(0)).collect();
        let temp_wide: Vec<u16> = temporary.as_os_str().encode_wide().chain(Some(0)).collect();
        unsafe {
            link.SetPath(PCWSTR(target_wide.as_ptr()))
                .map_err(|error| io::Error::other(error.to_string()))?;
            let persist: IPersistFile = link
                .cast()
                .map_err(|error: windows::core::Error| io::Error::other(error.to_string()))?;
            persist
                .Save(PCWSTR(temp_wide.as_ptr()), true)
                .map_err(|error| io::Error::other(error.to_string()))
        }
    })();
    if let Err(error) = save_result {
        let _ = std::fs::remove_file(&temporary);
        return Err(error);
    }

    let source = wide_path(&temporary)?;
    let destination = wide_path(&child)?;
    if let Err(error) = unsafe {
        windows::Win32::Storage::FileSystem::MoveFileW(
            PCWSTR(source.as_ptr()),
            PCWSTR(destination.as_ptr()),
        )
    } {
        let _ = std::fs::remove_file(&temporary);
        return Err(io::Error::other(error.to_string()));
    }
    Ok(child)
}

#[cfg(not(windows))]
pub(super) fn create_shortcut(_: &Path, _: &str, _: &Path) -> io::Result<PathBuf> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "Native shortcuts are available in the Windows build",
    ))
}

fn create_file(parent: &Path, name: &str, extension: &str) -> io::Result<PathBuf> {
    if !parent.is_absolute() || !std::fs::symlink_metadata(parent)?.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Destination must be an existing absolute directory",
        ));
    }
    validate_name(name)?;
    let child = if Path::new(name)
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case(extension))
    {
        parent.join(name)
    } else {
        parent.join(format!("{name}.{extension}"))
    };
    // Atomic create-new: an existing file, directory or link cannot be overwritten.
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&child)?;
    Ok(child)
}

fn validate_name(name: &str) -> io::Result<()> {
    let reserved_stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_uppercase();
    let legacy_device = ["COM", "LPT"].into_iter().any(|prefix| {
        reserved_stem.strip_prefix(prefix).is_some_and(|suffix| {
            matches!(
                suffix,
                "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
            )
        })
    });
    if name.is_empty()
        || name.ends_with([' ', '.'])
        || matches!(name, "." | "..")
        || name.chars().any(|c| {
            c.is_control() || matches!(c, '/' | '\\' | ':' | '<' | '>' | '"' | '|' | '?' | '*')
        })
        || matches!(reserved_stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || legacy_device
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Enter one valid folder name, without a path",
        ));
    }
    Ok(())
}

#[cfg(windows)]
fn wide_path(path: &Path) -> io::Result<Vec<u16>> {
    use std::os::windows::ffi::OsStrExt;
    let mut units: Vec<u16> = path.as_os_str().encode_wide().collect();
    if units.contains(&0) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "Invalid path"));
    }
    units.push(0);
    Ok(units)
}

fn validate_delete_sources(sources: &[PathBuf]) -> io::Result<()> {
    if sources.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Select at least one file or folder",
        ));
    }
    for source in sources {
        validate_entry(source)?;
    }
    Ok(())
}

pub(super) struct DeleteOutcome {
    pub(super) aborted: bool,
    pub(super) unconfirmed: usize,
}

pub(super) struct TransferOutcome {
    pub(super) aborted: bool,
    pub(super) unconfirmed: usize,
}

fn validate_transfer(sources: &[PathBuf], destination: &Path, cut: bool) -> io::Result<()> {
    if sources.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Select at least one file or folder",
        ));
    }
    if !destination.is_absolute() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Destination must be an existing absolute folder",
        ));
    }
    let destination_type = std::fs::symlink_metadata(destination)?.file_type();
    if !destination_type.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Destination must be an existing absolute folder",
        ));
    }
    let canonical_destination = std::fs::canonicalize(destination)?;
    for source in sources {
        validate_entry(source)?;
        let canonical_source = std::fs::canonicalize(source)?;
        if canonical_destination == canonical_source
            || (std::fs::symlink_metadata(source)?.is_dir()
                && canonical_destination.starts_with(&canonical_source))
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "A folder cannot be transferred into itself or one of its descendants",
            ));
        }
        if cut
            && source
                .parent()
                .and_then(|parent| std::fs::canonicalize(parent).ok())
                .as_ref()
                == Some(&canonical_destination)
        {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "Item is already in that folder",
            ));
        }
        let name = source.file_name().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "Filesystem roots cannot be transferred",
            )
        })?;
        let target = destination.join(name);
        match std::fs::symlink_metadata(&target) {
            Ok(_) => {
                return Err(io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    format!("Destination already contains {}", target.display()),
                ));
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => (),
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

fn validate_entry(path: &Path) -> io::Result<()> {
    if !path.is_absolute() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Select an absolute file or folder path",
        ));
    }
    if path.file_name().is_none() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Filesystem roots cannot be used as file operation targets",
        ));
    }
    let file_type = std::fs::symlink_metadata(path)?.file_type();
    if !(file_type.is_file() || file_type.is_dir()) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Select an existing file or folder",
        ));
    }
    Ok(())
}

fn unconfirmed_delete_count(sources: &[PathBuf]) -> usize {
    sources
        .iter()
        .filter(|source| {
            !matches!(
                std::fs::symlink_metadata(source),
                Err(error) if error.kind() == io::ErrorKind::NotFound
            )
        })
        .count()
}

#[cfg(windows)]
pub(super) fn delete_entries_to_recycle_bin(sources: &[PathBuf]) -> io::Result<DeleteOutcome> {
    use windows::{
        Win32::{
            Foundation::RPC_E_CHANGED_MODE,
            System::Com::{
                CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
                CoUninitialize,
            },
            UI::Shell::{
                FOF_NOCONFIRMMKDIR, FOFX_ADDUNDORECORD, FOFX_RECYCLEONDELETE, FileOperation,
                IFileOperation, IShellItem, SHCreateItemFromParsingName,
            },
        },
        core::PCWSTR,
    };

    validate_delete_sources(sources)?;
    let apartment = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    if apartment.is_err() && apartment.0 != RPC_E_CHANGED_MODE.0 {
        return Err(io::Error::other(apartment.to_string()));
    }
    struct ComApartment(bool);
    impl Drop for ComApartment {
        fn drop(&mut self) {
            if self.0 {
                unsafe {
                    CoUninitialize();
                }
            }
        }
    }
    let _apartment = ComApartment(apartment.is_ok());
    let operation: IFileOperation = unsafe { CoCreateInstance(&FileOperation, None, CLSCTX_ALL) }
        .map_err(|error| io::Error::other(error.to_string()))?;
    // Recycle explicitly; never fall back to a permanent delete if the shell cannot do so.
    unsafe {
        operation.SetOperationFlags(FOF_NOCONFIRMMKDIR | FOFX_ADDUNDORECORD | FOFX_RECYCLEONDELETE)
    }
    .map_err(|error| io::Error::other(error.to_string()))?;

    for source in sources {
        let path = wide_path(source)?;
        let item: IShellItem = unsafe { SHCreateItemFromParsingName(PCWSTR(path.as_ptr()), None) }
            .map_err(|error| io::Error::other(error.to_string()))?;
        unsafe { operation.DeleteItem(&item, None) }
            .map_err(|error| io::Error::other(error.to_string()))?;
    }
    unsafe { operation.PerformOperations() }
        .map_err(|error| io::Error::other(error.to_string()))?;
    let aborted = unsafe { operation.GetAnyOperationsAborted() }
        .map(|aborted| aborted.as_bool())
        .map_err(|error| io::Error::other(error.to_string()))?;
    Ok(DeleteOutcome {
        aborted,
        unconfirmed: unconfirmed_delete_count(sources),
    })
}

#[cfg(not(windows))]
pub(super) fn delete_entries_to_recycle_bin(_: &[PathBuf]) -> io::Result<DeleteOutcome> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "Recycle Bin is available on Windows in this build",
    ))
}

#[cfg(windows)]
pub(super) fn transfer_entries(
    sources: &[PathBuf],
    destination: &Path,
    cut: bool,
) -> io::Result<TransferOutcome> {
    use windows::{
        Win32::{
            Foundation::RPC_E_CHANGED_MODE,
            System::Com::{
                CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
                CoUninitialize,
            },
            UI::Shell::{
                FOF_NOCONFIRMMKDIR, FOFX_ADDUNDORECORD, FileOperation, IFileOperation, IShellItem,
                SHCreateItemFromParsingName,
            },
        },
        core::PCWSTR,
    };

    validate_transfer(sources, destination, cut)?;
    let apartment = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    if apartment.is_err() && apartment.0 != RPC_E_CHANGED_MODE.0 {
        return Err(io::Error::other(apartment.to_string()));
    }
    struct ComApartment(bool);
    impl Drop for ComApartment {
        fn drop(&mut self) {
            if self.0 {
                unsafe {
                    CoUninitialize();
                }
            }
        }
    }
    let _apartment = ComApartment(apartment.is_ok());
    let operation: IFileOperation = unsafe { CoCreateInstance(&FileOperation, None, CLSCTX_ALL) }
        .map_err(|error| io::Error::other(error.to_string()))?;
    unsafe { operation.SetOperationFlags(FOF_NOCONFIRMMKDIR | FOFX_ADDUNDORECORD) }
        .map_err(|error| io::Error::other(error.to_string()))?;

    let destination_wide = wide_path(destination)?;
    let destination_item: IShellItem =
        unsafe { SHCreateItemFromParsingName(PCWSTR(destination_wide.as_ptr()), None) }
            .map_err(|error| io::Error::other(error.to_string()))?;
    for source in sources {
        let source_wide = wide_path(source)?;
        let source_item: IShellItem =
            unsafe { SHCreateItemFromParsingName(PCWSTR(source_wide.as_ptr()), None) }
                .map_err(|error| io::Error::other(error.to_string()))?;
        if cut {
            unsafe { operation.MoveItem(&source_item, &destination_item, None, None) }
        } else {
            unsafe { operation.CopyItem(&source_item, &destination_item, None, None) }
        }
        .map_err(|error| io::Error::other(error.to_string()))?;
    }
    unsafe { operation.PerformOperations() }
        .map_err(|error| io::Error::other(error.to_string()))?;
    let aborted = unsafe { operation.GetAnyOperationsAborted() }
        .map(|aborted| aborted.as_bool())
        .map_err(|error| io::Error::other(error.to_string()))?;
    let unconfirmed = sources
        .iter()
        .filter(|source| {
            let target_exists = source
                .file_name()
                .is_some_and(|name| destination.join(name).exists());
            if cut {
                source.exists() || !target_exists
            } else {
                !target_exists
            }
        })
        .count();
    Ok(TransferOutcome {
        aborted,
        unconfirmed,
    })
}

#[cfg(not(windows))]
pub(super) fn transfer_entries(_: &[PathBuf], _: &Path, _: bool) -> io::Result<TransferOutcome> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "File and folder transfer is available on Windows in this build",
    ))
}

#[cfg(windows)]
pub(super) fn open_associated(path: &Path) -> io::Result<()> {
    use windows::{
        Win32::{
            UI::Shell::{SHELLEXECUTEINFOW, ShellExecuteExW},
            UI::WindowsAndMessaging::SW_SHOWNORMAL,
        },
        core::PCWSTR,
    };

    validate_entry(path)?;
    let path = wide_path(path)?;
    let mut execute = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        lpFile: PCWSTR(path.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    unsafe { ShellExecuteExW(&mut execute) }.map_err(|error| io::Error::other(error.to_string()))
}

#[cfg(not(windows))]
pub(super) fn open_associated(_: &Path) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "Open is available on Windows in this build",
    ))
}

#[cfg(windows)]
pub(super) fn open_with_dialog(path: &Path) -> io::Result<()> {
    use windows::{
        Win32::UI::Shell::{OAIF_ALLOW_REGISTRATION, OPENASINFO, SHOpenWithDialog},
        core::PCWSTR,
    };

    validate_entry(path)?;
    let path = wide_path(path)?;
    let info = OPENASINFO {
        pcszFile: PCWSTR(path.as_ptr()),
        oaifInFlags: OAIF_ALLOW_REGISTRATION,
        ..Default::default()
    };
    unsafe { SHOpenWithDialog(None, &info) }.map_err(|error| io::Error::other(error.to_string()))
}

#[cfg(not(windows))]
pub(super) fn open_with_dialog(_: &Path) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "Open With is available on Windows in this build",
    ))
}

#[cfg(windows)]
pub(super) fn show_properties(path: &Path) -> io::Result<()> {
    use windows::{
        Win32::UI::Shell::{SEE_MASK_INVOKEIDLIST, SHELLEXECUTEINFOW, ShellExecuteExW},
        Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL,
        core::PCWSTR,
    };

    validate_entry(path)?;
    let path = wide_path(path)?;
    let verb: Vec<u16> = "properties"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let mut execute = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_INVOKEIDLIST,
        lpVerb: PCWSTR(verb.as_ptr()),
        lpFile: PCWSTR(path.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    unsafe { ShellExecuteExW(&mut execute) }.map_err(|error| io::Error::other(error.to_string()))
}

#[cfg(not(windows))]
pub(super) fn show_properties(_: &Path) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "Properties is available on Windows in this build",
    ))
}

#[cfg(all(windows, test))]
pub(super) fn copy_file_into(source: &Path, destination: &Path) -> io::Result<PathBuf> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CopyFileW(existing: *const u16, new_path: *const u16, fail_if_exists: i32) -> i32;
    }
    validate_entry(source)?;
    if !destination.is_absolute() || !std::fs::symlink_metadata(destination)?.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Destination must be an existing absolute directory",
        ));
    }
    let name = source
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| io::Error::other("Invalid file name"))?;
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

#[cfg(all(windows, test))]
pub(super) fn move_file_into(source: &Path, directory: &Path) -> io::Result<PathBuf> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn MoveFileExW(existing: *const u16, new_path: *const u16, flags: u32) -> i32;
    }
    validate_entry(source)?;
    if !directory.is_absolute() || !std::fs::symlink_metadata(directory)?.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Destination must be an existing absolute directory",
        ));
    }
    let name = source
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| io::Error::other("Invalid file name"))?;
    validate_name(name)?;
    let target = directory.join(name);
    if source == target {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "File is already in that folder",
        ));
    }
    let from = wide_path(source)?;
    let to = wide_path(&target)?;
    // No REPLACE_EXISTING, COPY_ALLOWED, or delayed move. A cross-volume move fails instead of copying and deleting.
    if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), 0) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(target)
}

#[cfg(windows)]
pub(super) fn rename_entry(source: &Path, name: &str) -> io::Result<PathBuf> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn MoveFileW(existing: *const u16, new_path: *const u16) -> i32;
    }

    validate_name(name)?;
    validate_entry(source)?;
    let parent = source
        .parent()
        .ok_or_else(|| io::Error::other("Item parent is unavailable"))?;
    let target = parent.join(name);
    if target == source {
        return Ok(target);
    }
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
pub(super) fn rename_entry(_: &Path, _: &str) -> io::Result<PathBuf> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "Rename is available on Windows in this build",
    ))
}

fn encode_hdrop_wide_paths(paths: &[PathBuf]) -> Vec<u16> {
    let mut out = Vec::new();
    for path in paths {
        #[cfg(windows)]
        {
            use std::os::windows::ffi::OsStrExt;
            out.extend(path.as_os_str().encode_wide());
        }
        #[cfg(not(windows))]
        {
            out.extend(path.to_string_lossy().encode_utf16());
        }
        out.push(0);
    }
    out.push(0);
    out
}

#[cfg(windows)]
pub(super) fn clipboard_has_files() -> bool {
    const CF_HDROP: u32 = 15;
    #[link(name = "user32")]
    unsafe extern "system" {
        fn IsClipboardFormatAvailable(format: u32) -> i32;
    }
    unsafe { IsClipboardFormatAvailable(CF_HDROP) != 0 }
}

#[cfg(not(windows))]
pub(super) fn clipboard_has_files() -> bool {
    false
}

#[cfg(windows)]
pub(super) fn read_clipboard_files() -> io::Result<(Vec<PathBuf>, bool)> {
    use std::ffi::{OsString, c_void};
    use std::os::windows::ffi::OsStringExt;

    const CF_HDROP: u32 = 15;
    const DROPEFFECT_COPY: u32 = 1;
    const DROPEFFECT_MOVE: u32 = 2;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn OpenClipboard(hwnd_new_owner: *mut c_void) -> i32;
        fn CloseClipboard() -> i32;
        fn IsClipboardFormatAvailable(format: u32) -> i32;
        fn GetClipboardData(format: u32) -> *mut c_void;
        fn RegisterClipboardFormatW(name: *const u16) -> u32;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GlobalLock(mem: *mut c_void) -> *mut c_void;
        fn GlobalUnlock(mem: *mut c_void) -> i32;
    }
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn DragQueryFileW(hdrop: *mut c_void, file_index: u32, file: *mut u16, cch: u32) -> u32;
    }

    if unsafe { IsClipboardFormatAvailable(CF_HDROP) } == 0 {
        return Ok((Vec::new(), false));
    }
    let mut opened = false;
    for _ in 0..3 {
        if unsafe { OpenClipboard(std::ptr::null_mut()) } != 0 {
            opened = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    if !opened {
        return Err(io::Error::last_os_error());
    }
    struct ClipboardGuard;
    impl Drop for ClipboardGuard {
        fn drop(&mut self) {
            unsafe {
                CloseClipboard();
            }
        }
    }
    let _guard = ClipboardGuard;

    let hdrop = unsafe { GetClipboardData(CF_HDROP) };
    if hdrop.is_null() {
        return Ok((Vec::new(), false));
    }
    let count = unsafe { DragQueryFileW(hdrop, u32::MAX, std::ptr::null_mut(), 0) };
    let mut paths = Vec::with_capacity(count as usize);
    for index in 0..count {
        let len = unsafe { DragQueryFileW(hdrop, index, std::ptr::null_mut(), 0) };
        if len == 0 {
            continue;
        }
        let mut buf = vec![0_u16; len as usize + 1];
        let copied = unsafe { DragQueryFileW(hdrop, index, buf.as_mut_ptr(), buf.len() as u32) };
        if copied > 0 {
            paths.push(PathBuf::from(OsString::from_wide(&buf[..copied as usize])));
        }
    }

    let mut is_cut = false;
    let fmt_name: Vec<u16> = "Preferred DropEffect\0".encode_utf16().collect();
    let effect_fmt = unsafe { RegisterClipboardFormatW(fmt_name.as_ptr()) };
    if effect_fmt != 0 && unsafe { IsClipboardFormatAvailable(effect_fmt) } != 0 {
        let hmem = unsafe { GetClipboardData(effect_fmt) };
        if !hmem.is_null() {
            let ptr = unsafe { GlobalLock(hmem) } as *const u32;
            if !ptr.is_null() {
                let effect = unsafe { *ptr };
                let _ = unsafe { GlobalUnlock(hmem) };
                is_cut = (effect & DROPEFFECT_MOVE) != 0 && (effect & DROPEFFECT_COPY) == 0;
            }
        }
    }
    Ok((paths, is_cut))
}

#[cfg(not(windows))]
pub(super) fn read_clipboard_files() -> io::Result<(Vec<PathBuf>, bool)> {
    Ok((Vec::new(), false))
}

#[cfg(windows)]
pub(super) fn write_clipboard_files(paths: &[PathBuf], cut: bool) -> io::Result<()> {
    use std::ffi::c_void;

    const CF_HDROP: u32 = 15;
    const GHND: u32 = 0x0042; // GMEM_MOVEABLE | GMEM_ZEROINIT
    const DROPEFFECT_COPY: u32 = 1;
    const DROPEFFECT_MOVE: u32 = 2;

    #[repr(C)]
    struct DropFiles {
        p_files: u32,
        pt_x: i32,
        pt_y: i32,
        f_nc: i32,
        f_wide: i32,
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn OpenClipboard(hwnd_new_owner: *mut c_void) -> i32;
        fn CloseClipboard() -> i32;
        fn EmptyClipboard() -> i32;
        fn SetClipboardData(format: u32, mem: *mut c_void) -> *mut c_void;
        fn RegisterClipboardFormatW(name: *const u16) -> u32;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GlobalAlloc(flags: u32, bytes: usize) -> *mut c_void;
        fn GlobalLock(mem: *mut c_void) -> *mut c_void;
        fn GlobalUnlock(mem: *mut c_void) -> i32;
        fn GlobalFree(mem: *mut c_void) -> *mut c_void;
    }

    if paths.is_empty() {
        return Ok(());
    }
    let wide = encode_hdrop_wide_paths(paths);
    let header_size = std::mem::size_of::<DropFiles>();
    let data_bytes = wide.len() * std::mem::size_of::<u16>();
    let hdrop = unsafe { GlobalAlloc(GHND, header_size + data_bytes) };
    if hdrop.is_null() {
        return Err(io::Error::last_os_error());
    }
    let locked = unsafe { GlobalLock(hdrop) } as *mut u8;
    if locked.is_null() {
        unsafe { GlobalFree(hdrop) };
        return Err(io::Error::last_os_error());
    }
    let header = DropFiles {
        p_files: header_size as u32,
        pt_x: 0,
        pt_y: 0,
        f_nc: 0,
        f_wide: 1,
    };
    unsafe {
        std::ptr::copy_nonoverlapping(
            (&header as *const DropFiles) as *const u8,
            locked,
            header_size,
        );
        std::ptr::copy_nonoverlapping(
            wide.as_ptr() as *const u8,
            locked.add(header_size),
            data_bytes,
        );
        GlobalUnlock(hdrop);
    }

    let heffect = unsafe { GlobalAlloc(GHND, std::mem::size_of::<u32>()) };
    if !heffect.is_null() {
        let effect_ptr = unsafe { GlobalLock(heffect) } as *mut u32;
        if !effect_ptr.is_null() {
            unsafe {
                *effect_ptr = if cut { DROPEFFECT_MOVE } else { DROPEFFECT_COPY };
                GlobalUnlock(heffect);
            }
        }
    }

    let mut opened = false;
    for _ in 0..3 {
        if unsafe { OpenClipboard(std::ptr::null_mut()) } != 0 {
            opened = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    if !opened {
        unsafe {
            GlobalFree(hdrop);
            if !heffect.is_null() {
                GlobalFree(heffect);
            }
        }
        return Err(io::Error::last_os_error());
    }
    struct ClipboardGuard;
    impl Drop for ClipboardGuard {
        fn drop(&mut self) {
            unsafe {
                CloseClipboard();
            }
        }
    }
    let _guard = ClipboardGuard;

    unsafe { EmptyClipboard() };
    if unsafe { SetClipboardData(CF_HDROP, hdrop) }.is_null() {
        let err = io::Error::last_os_error();
        unsafe {
            GlobalFree(hdrop);
            if !heffect.is_null() {
                GlobalFree(heffect);
            }
        }
        return Err(err);
    }
    if !heffect.is_null() {
        let fmt_name: Vec<u16> = "Preferred DropEffect\0".encode_utf16().collect();
        let effect_fmt = unsafe { RegisterClipboardFormatW(fmt_name.as_ptr()) };
        if effect_fmt == 0 || unsafe { SetClipboardData(effect_fmt, heffect) }.is_null() {
            unsafe { GlobalFree(heffect) };
        }
    }
    Ok(())
}

#[cfg(not(windows))]
pub(super) fn write_clipboard_files(_: &[PathBuf], _: bool) -> io::Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hdrop_wide_paths_are_double_nul_terminated() {
        let encoded = encode_hdrop_wide_paths(&[
            PathBuf::from("C:\\A\\one.txt"),
            PathBuf::from("C:\\A\\two.pdf"),
        ]);
        assert!(encoded.ends_with(&[0, 0]));
        let parts: Vec<String> = encoded[..encoded.len() - 1]
            .split(|&u| u == 0)
            .filter(|s| !s.is_empty())
            .map(String::from_utf16_lossy)
            .collect();
        assert_eq!(parts, vec!["C:\\A\\one.txt", "C:\\A\\two.pdf"]);
    }

    #[cfg(windows)]
    #[test]
    fn drive_roots_lists_mounted_windows_volumes() {
        let roots = drive_roots().unwrap();
        assert!(!roots.is_empty());
        assert!(
            roots
                .iter()
                .all(|root| root.is_absolute() && root.to_string_lossy().ends_with('\\'))
        );
        assert_eq!(
            roots
                .iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len(),
            roots.len()
        );
    }

    struct Scratch(PathBuf);
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    #[test]
    fn lists_one_level_without_reading_file_contents() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root =
            Scratch(std::env::temp_dir().join(format!("cai-tree-{}-{unique}", std::process::id())));
        std::fs::create_dir(&root.0).unwrap();
        std::fs::create_dir(root.0.join("Zulu")).unwrap();
        std::fs::write(root.0.join("Zulu/child.txt"), "child").unwrap();
        std::fs::write(root.0.join("Alpha.txt"), [0xff, 0xfe, 0x00]).unwrap();
        let rows = children(&root.0).unwrap();
        assert_eq!(
            rows.iter()
                .map(|e| (e.name.as_str(), &e.kind))
                .collect::<Vec<_>>(),
            vec![("Zulu", &Kind::Folder), ("Alpha.txt", &Kind::File)]
        );
        assert_eq!(children(&rows[0].path).unwrap()[0].name, "child.txt");
    }
    #[test]
    fn rejects_relative_paths() {
        assert_eq!(
            children(Path::new(".")).unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
    }
    #[test]
    fn compares_digit_runs_without_integer_overflow() {
        assert_eq!(natural_cmp(b"plan 2", b"plan 10"), Ordering::Less);
        assert_eq!(natural_cmp(b"r002b", b"r2a"), Ordering::Greater);
        assert_eq!(natural_cmp(b"r002a", b"r2a"), Ordering::Equal);
        assert_eq!(
            natural_cmp(
                b"rev99999999999999999999999",
                b"rev100000000000000000000000"
            ),
            Ordering::Less
        );
        assert_eq!(natural_cmp(b"plan1", b"plan10"), Ordering::Less);
        assert_eq!(natural_cmp(b"f2-a", b"f2-b"), Ordering::Less);
    }

    #[test]
    fn sorts_by_size_with_folders_first_and_missing_values_last() {
        let unique = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root =
            Scratch(std::env::temp_dir().join(format!("cai-sort-{}-{unique}", std::process::id())));
        std::fs::create_dir(&root.0).unwrap();
        std::fs::create_dir(root.0.join("Folder")).unwrap();
        std::fs::write(root.0.join("small.txt"), b"x").unwrap();
        std::fs::write(root.0.join("large.txt"), b"12345").unwrap();
        let mut rows = children(&root.0).unwrap();
        sort_entries(&mut rows, SortOptions::single(SortBy::Size, false, true));
        assert_eq!(
            rows.iter()
                .map(|entry| entry.name.as_str())
                .collect::<Vec<_>>(),
            vec!["Folder", "large.txt", "small.txt"]
        );
    }

    #[test]
    fn search_finds_nested_matches_and_reveals_ancestors_without_following_hidden_items() {
        let unique = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = Scratch(
            std::env::temp_dir().join(format!("cai-search-{}-{unique}", std::process::id())),
        );
        let nested = root.0.join("Models").join("Shared");
        std::fs::create_dir_all(&nested).unwrap();
        std::fs::write(nested.join("AHU-01.ifc"), b"").unwrap();
        std::fs::create_dir(root.0.join(".private")).unwrap();
        std::fs::write(root.0.join(".private/AHU-secret.ifc"), b"").unwrap();
        let matches = search(&root.0, "ahu", false, &AtomicBool::new(false)).unwrap();
        let file = nested.join("AHU-01.ifc");
        assert!(matches.visible.contains(&file));
        assert!(matches.visible.contains(&root.0.join("Models")));
        assert!(matches.visible.contains(&nested));
        assert!(matches.expanded.contains(&root.0.join("Models")));
        assert!(
            !matches
                .visible
                .contains(&root.0.join(".private/AHU-secret.ifc"))
        );
    }

    #[test]
    fn creates_only_the_named_child_and_never_overwrites() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root =
            Scratch(std::env::temp_dir().join(format!("cai-new-{}-{unique}", std::process::id())));
        std::fs::create_dir(&root.0).unwrap();
        std::fs::write(root.0.join("existing"), b"keep me").unwrap();
        for name in [
            "", ".", "..", "../bad", "a/b", "a\\b", "C:x", "bad. ", "CON.txt", "LPT¹", "existing",
        ] {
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
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = Scratch(
            std::env::temp_dir().join(format!("cai-new-txt-{}-{unique}", std::process::id())),
        );
        std::fs::create_dir(&root.0).unwrap();
        let nested = root.0.join("Selected");
        std::fs::create_dir(&nested).unwrap();
        std::fs::write(nested.join("occupied.txt"), b"original").unwrap();
        std::fs::create_dir(nested.join("directory.txt")).unwrap();
        for name in [
            "",
            "..",
            "../escape",
            "a/b",
            "bad. ",
            "CON",
            "PRN.txt",
            "occupied",
            "directory",
        ] {
            assert!(
                create_text_file(&nested, name).is_err(),
                "accepted {name:?}"
            );
        }
        assert!(create_text_file(Path::new("."), "relative").is_err());
        assert!(create_text_file(&nested.join("missing"), "no directory").is_err());
        let file = create_text_file(&nested, "Hồ sơ 2").unwrap();
        assert_eq!(file, nested.join("Hồ sơ 2.txt"));
        assert_eq!(std::fs::read(file).unwrap(), b"");
        let second = create_text_file(&nested, "With extension.TXT").unwrap();
        assert_eq!(second, nested.join("With extension.TXT"));
        assert!(create_text_file(&nested, "Hồ sơ 2").is_err());
        assert_eq!(
            std::fs::read(nested.join("occupied.txt")).unwrap(),
            b"original"
        );
        assert!(!root.0.join("escape.txt").exists());
        assert_eq!(children(&nested).unwrap().len(), 4);
    }

    #[test]
    fn creates_blank_html_without_replacing_an_existing_file() {
        let unique = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = Scratch(
            std::env::temp_dir().join(format!("cai-new-html-{}-{unique}", std::process::id())),
        );
        std::fs::create_dir(&root.0).unwrap();
        let file = create_html_file(&root.0, "index").unwrap();
        assert_eq!(file, root.0.join("index.html"));
        assert_eq!(std::fs::read(&file).unwrap(), b"");
        assert!(create_html_file(&root.0, "index").is_err());
    }

    #[test]
    fn delete_preflight_accepts_files_and_folders_but_rejects_links_and_relative_paths() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = Scratch(std::env::temp_dir().join(format!(
            "cai-delete-preflight-{}-{unique}",
            std::process::id()
        )));
        std::fs::create_dir(&root.0).unwrap();
        let file = root.0.join("keep.txt");
        let folder = root.0.join("keep-folder");
        std::fs::write(&file, b"preserve during preflight").unwrap();
        std::fs::create_dir(&folder).unwrap();

        assert_eq!(
            validate_delete_sources(&[]).unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
        assert_eq!(
            validate_delete_sources(&[PathBuf::from("relative.txt")])
                .unwrap_err()
                .kind(),
            io::ErrorKind::InvalidInput
        );
        assert_eq!(
            validate_delete_sources(&[PathBuf::from("/")])
                .unwrap_err()
                .kind(),
            io::ErrorKind::InvalidInput
        );
        #[cfg(unix)]
        {
            let link = root.0.join("link.txt");
            std::os::unix::fs::symlink(&file, &link).unwrap();
            assert_eq!(
                validate_delete_sources(&[link]).unwrap_err().kind(),
                io::ErrorKind::InvalidInput
            );
        }
        validate_delete_sources(std::slice::from_ref(&file)).unwrap();
        validate_delete_sources(std::slice::from_ref(&folder)).unwrap();
        assert_eq!(std::fs::read(file).unwrap(), b"preserve during preflight");
    }

    #[test]
    fn transfer_preflight_rejects_self_descendant_and_same_folder_moves() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = Scratch(std::env::temp_dir().join(format!(
            "cai-transfer-preflight-{}-{unique}",
            std::process::id()
        )));
        std::fs::create_dir_all(root.0.join("source/nested")).unwrap();
        std::fs::create_dir(root.0.join("destination")).unwrap();
        let file = root.0.join("source.txt");
        std::fs::write(&file, b"unchanged").unwrap();
        std::fs::write(root.0.join("destination/source.txt"), b"keep destination").unwrap();

        assert_eq!(
            validate_transfer(&[], &root.0, false).unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
        assert_eq!(
            validate_transfer(std::slice::from_ref(&file), Path::new("."), false)
                .unwrap_err()
                .kind(),
            io::ErrorKind::InvalidInput
        );
        assert_eq!(
            validate_transfer(
                &[root.0.join("source")],
                &root.0.join("source/nested"),
                false
            )
            .unwrap_err()
            .kind(),
            io::ErrorKind::InvalidInput
        );
        assert_eq!(
            validate_transfer(std::slice::from_ref(&file), &root.0, true)
                .unwrap_err()
                .kind(),
            io::ErrorKind::AlreadyExists
        );
        assert_eq!(
            validate_transfer(
                std::slice::from_ref(&file),
                &root.0.join("destination"),
                false
            )
            .unwrap_err()
            .kind(),
            io::ErrorKind::AlreadyExists
        );
        validate_transfer(&[root.0.join("source")], &root.0.join("destination"), true).unwrap();
        assert_eq!(std::fs::read(file).unwrap(), b"unchanged");
        assert_eq!(
            std::fs::read(root.0.join("destination/source.txt")).unwrap(),
            b"keep destination"
        );
    }

    #[test]
    fn delete_verification_counts_present_or_unavailable_paths_as_unconfirmed() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = Scratch(
            std::env::temp_dir().join(format!("cai-delete-verify-{}-{unique}", std::process::id())),
        );
        std::fs::create_dir(&root.0).unwrap();
        let present = root.0.join("present.txt");
        let missing = root.0.join("missing.txt");
        std::fs::write(&present, b"still present").unwrap();

        assert_eq!(unconfirmed_delete_count(&[present.clone(), missing]), 1);
        assert_eq!(std::fs::read(present).unwrap(), b"still present");
    }

    #[cfg(windows)]
    #[test]
    fn native_copy_keeps_the_source_and_refuses_file_and_folder_collisions() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root =
            Scratch(std::env::temp_dir().join(format!("cai-copy-{}-{unique}", std::process::id())));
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
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root =
            Scratch(std::env::temp_dir().join(format!("cai-move-{}-{stamp}", std::process::id())));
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
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = Scratch(
            std::env::temp_dir().join(format!("cai-rename-{}-{unique}", std::process::id())),
        );
        std::fs::create_dir(&root.0).unwrap();
        let source = root.0.join("old.txt");
        std::fs::write(&source, b"source bytes").unwrap();
        let occupied = root.0.join("occupied.txt");
        std::fs::write(&occupied, b"do not overwrite").unwrap();
        assert!(rename_entry(&source, "occupied.txt").is_err());
        assert_eq!(std::fs::read(&source).unwrap(), b"source bytes");
        assert_eq!(std::fs::read(&occupied).unwrap(), b"do not overwrite");
        assert!(rename_entry(&source, "../escape.txt").is_err());
        let new = rename_entry(&source, "Hồ sơ.txt").unwrap();
        assert_eq!(new, root.0.join("Hồ sơ.txt"));
        assert!(!source.exists());
        assert_eq!(std::fs::read(new).unwrap(), b"source bytes");
        assert_eq!(std::fs::read(occupied).unwrap(), b"do not overwrite");
    }

    #[cfg(windows)]
    #[test]
    fn native_rename_moves_a_folder_and_preserves_its_contents() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = Scratch(
            std::env::temp_dir().join(format!("cai-rename-folder-{}-{unique}", std::process::id())),
        );
        std::fs::create_dir_all(root.0.join("old/sub")).unwrap();
        std::fs::write(root.0.join("old/sub/keep.txt"), b"folder bytes").unwrap();
        std::fs::create_dir(root.0.join("occupied")).unwrap();

        assert!(rename_entry(&root.0.join("old"), "occupied").is_err());
        assert_eq!(
            std::fs::read(root.0.join("old/sub/keep.txt")).unwrap(),
            b"folder bytes"
        );
        let renamed = rename_entry(&root.0.join("old"), "renamed").unwrap();
        assert_eq!(
            std::fs::read(renamed.join("sub/keep.txt")).unwrap(),
            b"folder bytes"
        );
        assert!(!root.0.join("old").exists());
    }
}
