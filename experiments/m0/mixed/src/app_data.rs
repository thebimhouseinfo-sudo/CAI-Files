//! Portable app data paths (`%LOCALAPPDATA%\CAI-Files\`) and atomic `config.json` storage.
use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
};

pub(super) const CONFIG_SCHEMA_VERSION: u32 = 1;

#[derive(Clone, Debug)]
pub(super) struct AppPaths {
    pub data_root: PathBuf,
}

impl AppPaths {
    pub fn resolve(exe_dir: &Path) -> Self {
        if exe_dir.join("portable.flag").is_file() {
            return Self {
                data_root: exe_dir.join("data"),
            };
        }
        #[cfg(windows)]
        {
            if let Some(root) = unredirected_local_app_data() {
                return Self {
                    data_root: root.join("CAI-Files"),
                };
            }
        }
        #[cfg(not(windows))]
        {
            if let Some(xdg) = std::env::var_os("XDG_DATA_HOME") {
                let root = PathBuf::from(xdg);
                if !root.as_os_str().is_empty() {
                    return Self {
                        data_root: root.join("CAI-Files"),
                    };
                }
            }
            if let Some(home) = std::env::var_os("HOME") {
                let root = PathBuf::from(home);
                if !root.as_os_str().is_empty() {
                    return Self {
                        data_root: root.join(".local").join("share").join("CAI-Files"),
                    };
                }
            }
        }
        Self {
            data_root: exe_dir.join("data"),
        }
    }

    pub fn config_file(&self) -> PathBuf {
        self.data_root.join("config.json")
    }

    pub fn webview_cache_dir(&self) -> PathBuf {
        self.data_root.join("cache").join("webview2")
    }

    pub fn logs_dir(&self) -> PathBuf {
        self.data_root.join("logs")
    }

    pub fn ensure_dirs(&self) {
        let _ = fs::create_dir_all(&self.data_root);
        let _ = fs::create_dir_all(self.webview_cache_dir());
        let _ = fs::create_dir_all(self.logs_dir());
    }
}

/// Resolves the unredirected per-user LocalAppData path on Windows, falling back to `LOCALAPPDATA`.
#[cfg(windows)]
fn unredirected_local_app_data() -> Option<PathBuf> {
    use std::ffi::{OsString, c_void};
    use std::os::windows::ffi::OsStringExt;

    #[repr(C)]
    struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    // FOLDERID_LocalAppData: {F1B32785-6FBA-4FCF-9D55-7B8E7F157091}
    const FOLDERID_LOCAL_APP_DATA: Guid = Guid {
        data1: 0xF1B3_2785,
        data2: 0x6FBA,
        data3: 0x4FCF,
        data4: [0x9D, 0x55, 0x7B, 0x8E, 0x7F, 0x15, 0x70, 0x91],
    };
    const KF_FLAG_NO_PACKAGE_REDIRECTION: u32 = 0x0001_0000;

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SHGetKnownFolderPath(
            rfid: *const Guid,
            dw_flags: u32,
            h_token: *mut c_void,
            ppsz_path: *mut *mut u16,
        ) -> i32;
    }

    #[link(name = "ole32")]
    unsafe extern "system" {
        fn CoTaskMemFree(pv: *mut c_void);
    }

    let mut raw: *mut u16 = std::ptr::null_mut();
    let hr = unsafe {
        SHGetKnownFolderPath(
            &FOLDERID_LOCAL_APP_DATA,
            KF_FLAG_NO_PACKAGE_REDIRECTION,
            std::ptr::null_mut(),
            &mut raw,
        )
    };
    if hr == 0 && !raw.is_null() {
        let mut len = 0usize;
        unsafe {
            while *raw.add(len) != 0 {
                len += 1;
            }
            let slice = std::slice::from_raw_parts(raw, len);
            let path = PathBuf::from(OsString::from_wide(slice));
            CoTaskMemFree(raw.cast());
            if !path.as_os_str().is_empty() {
                return Some(path);
            }
        }
    } else if !raw.is_null() {
        unsafe {
            CoTaskMemFree(raw.cast());
        }
    }

    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .filter(|p| !p.as_os_str().is_empty())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct AppConfig {
    pub schema_version: u32,
    pub theme: String,
    pub pinned_roots: Vec<PathBuf>,
    pub favorite_paths: Vec<PathBuf>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            schema_version: CONFIG_SCHEMA_VERSION,
            theme: "dark".to_owned(),
            pinned_roots: Vec::new(),
            favorite_paths: Vec::new(),
        }
    }
}

impl AppConfig {
    pub fn load(path: &Path) -> Option<Self> {
        let text = fs::read_to_string(path).ok()?;
        match Self::from_json(&text) {
            Ok(cfg) => Some(cfg),
            Err(_) => {
                // Keep a backup of a corrupt config file instead of silently discarding it.
                let backup = path.with_extension("json.bak");
                let _ = fs::rename(path, backup);
                None
            }
        }
    }

    pub fn save_atomic(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let tmp = path.with_extension("json.tmp");
        let content = self.to_json();
        fs::write(&tmp, content.as_bytes())?;
        #[cfg(windows)]
        {
            // On Windows, fs::rename fails if the target already exists on older FS layers;
            // use MoveFileExW with MOVEFILE_REPLACE_EXISTING for atomic replacement.
            use std::os::windows::ffi::OsStrExt;
            const MOVEFILE_REPLACE_EXISTING: u32 = 0x1;
            const MOVEFILE_WRITE_THROUGH: u32 = 0x8;
            #[link(name = "kernel32")]
            unsafe extern "system" {
                fn MoveFileExW(existing: *const u16, new_path: *const u16, flags: u32) -> i32;
            }
            let src: Vec<u16> = tmp.as_os_str().encode_wide().chain(Some(0)).collect();
            let dst: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
            if unsafe {
                MoveFileExW(
                    src.as_ptr(),
                    dst.as_ptr(),
                    MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
                )
            } == 0
            {
                let err = io::Error::last_os_error();
                let _ = fs::remove_file(&tmp);
                return Err(err);
            }
            Ok(())
        }
        #[cfg(not(windows))]
        {
            fs::rename(&tmp, path)
        }
    }

    pub fn to_json(&self) -> String {
        let mut out = String::from("{\n");
        out.push_str(&format!("  \"schema_version\": {},\n", self.schema_version));
        out.push_str(&format!("  \"theme\": {},\n", json_quote(&self.theme)));
        out.push_str("  \"pinned_roots\": [");
        for (i, root) in self.pinned_roots.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            out.push_str(&json_quote(&root.to_string_lossy()));
        }
        out.push_str("],\n");
        out.push_str("  \"favorite_paths\": [");
        for (i, fav) in self.favorite_paths.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            out.push_str(&json_quote(&fav.to_string_lossy()));
        }
        out.push_str("]\n}\n");
        out
    }

    pub fn from_json(input: &str) -> Result<Self, String> {
        let value = JsonValue::parse(input)?;
        let obj = value
            .as_object()
            .ok_or_else(|| "config.json root must be an object".to_owned())?;
        let mut cfg = Self::default();
        if let Some(ver) = obj.get("schema_version").and_then(JsonValue::as_u64) {
            cfg.schema_version = ver as u32;
        }
        if let Some(theme) = obj.get("theme").and_then(JsonValue::as_str) {
            cfg.theme = theme.to_owned();
        }
        if let Some(roots) = obj.get("pinned_roots").and_then(JsonValue::as_array) {
            for item in roots {
                if let Some(s) = item.as_str() {
                    if !s.is_empty() {
                        let p = PathBuf::from(s);
                        if !cfg.pinned_roots.contains(&p) {
                            cfg.pinned_roots.push(p);
                        }
                    }
                }
            }
        }
        if let Some(favs) = obj.get("favorite_paths").and_then(JsonValue::as_array) {
            for item in favs {
                if let Some(s) = item.as_str() {
                    if !s.is_empty() {
                        let p = PathBuf::from(s);
                        if !cfg.favorite_paths.contains(&p) {
                            cfg.favorite_paths.push(p);
                        }
                    }
                }
            }
        }
        Ok(cfg)
    }
}

pub(super) fn json_quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Minimal zero-dependency JSON DOM used for `config.json`.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum JsonValue {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<JsonValue>),
    Object(BTreeMap<String, JsonValue>),
}

impl JsonValue {
    pub fn parse(input: &str) -> Result<Self, String> {
        let mut parser = JsonParser {
            bytes: input.as_bytes(),
            pos: 0,
        };
        // Skip UTF-8 BOM if present.
        if parser.bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
            parser.pos = 3;
        }
        let val = parser.parse_value()?;
        parser.skip_ws();
        if parser.pos != parser.bytes.len() {
            return Err("Trailing characters after JSON value".into());
        }
        Ok(val)
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn as_u64(&self) -> Option<u64> {
        match self {
            Self::Number(n) if *n >= 0.0 && n.is_finite() => Some(*n as u64),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&[JsonValue]> {
        match self {
            Self::Array(a) => Some(a.as_slice()),
            _ => None,
        }
    }

    pub fn as_object(&self) -> Option<&BTreeMap<String, JsonValue>> {
        match self {
            Self::Object(o) => Some(o),
            _ => None,
        }
    }
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() {
            match self.bytes[self.pos] {
                b' ' | b'\t' | b'\r' | b'\n' => self.pos += 1,
                _ => break,
            }
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn parse_value(&mut self) -> Result<JsonValue, String> {
        self.skip_ws();
        match self.peek() {
            Some(b'{') => self.parse_object(),
            Some(b'[') => self.parse_array(),
            Some(b'"') => self.parse_string().map(JsonValue::String),
            Some(b't') => self.expect_lit(b"true", JsonValue::Bool(true)),
            Some(b'f') => self.expect_lit(b"false", JsonValue::Bool(false)),
            Some(b'n') => self.expect_lit(b"null", JsonValue::Null),
            Some(b'-' | b'0'..=b'9') => self.parse_number(),
            Some(ch) => Err(format!("Unexpected byte 0x{ch:02x} at {}", self.pos)),
            None => Err("Unexpected end of JSON".into()),
        }
    }

    fn expect_lit(&mut self, lit: &[u8], val: JsonValue) -> Result<JsonValue, String> {
        if self.bytes[self.pos..].starts_with(lit) {
            self.pos += lit.len();
            Ok(val)
        } else {
            Err(format!("Invalid literal at {}", self.pos))
        }
    }

    fn parse_object(&mut self) -> Result<JsonValue, String> {
        self.pos += 1; // '{'
        let mut map = BTreeMap::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(JsonValue::Object(map));
        }
        loop {
            self.skip_ws();
            if self.peek() != Some(b'"') {
                return Err(format!("Expected object key at {}", self.pos));
            }
            let key = self.parse_string()?;
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err(format!("Expected ':' at {}", self.pos));
            }
            self.pos += 1;
            let val = self.parse_value()?;
            map.insert(key, val);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(JsonValue::Object(map));
                }
                _ => return Err(format!("Expected ',' or '}}' at {}", self.pos)),
            }
        }
    }

    fn parse_array(&mut self) -> Result<JsonValue, String> {
        self.pos += 1; // '['
        let mut arr = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(JsonValue::Array(arr));
        }
        loop {
            let val = self.parse_value()?;
            arr.push(val);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(JsonValue::Array(arr));
                }
                _ => return Err(format!("Expected ',' or ']' at {}", self.pos)),
            }
        }
    }

    fn parse_string(&mut self) -> Result<String, String> {
        self.pos += 1; // '"'
        let mut out = String::new();
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            self.pos += 1;
            match b {
                b'"' => return Ok(out),
                b'\\' => {
                    if self.pos >= self.bytes.len() {
                        return Err("Unterminated escape in JSON string".into());
                    }
                    let esc = self.bytes[self.pos];
                    self.pos += 1;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{0008}'),
                        b'f' => out.push('\u{000C}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            if self.pos + 4 > self.bytes.len() {
                                return Err("Truncated \\u escape".into());
                            }
                            let hex = std::str::from_utf8(&self.bytes[self.pos..self.pos + 4])
                                .map_err(|_| "Invalid UTF-8 in \\u escape".to_owned())?;
                            let code = u32::from_str_radix(hex, 16)
                                .map_err(|_| "Invalid hex in \\u escape".to_owned())?;
                            self.pos += 4;
                            if let Some(ch) = char::from_u32(code) {
                                out.push(ch);
                            }
                        }
                        _ => return Err(format!("Unknown escape \\{}", esc as char)),
                    }
                }
                _ if b < 0x80 => out.push(b as char),
                _ => {
                    let start = self.pos - 1;
                    while self.pos < self.bytes.len()
                        && (self.bytes[self.pos] & 0xC0) == 0x80
                    {
                        self.pos += 1;
                    }
                    let chunk = std::str::from_utf8(&self.bytes[start..self.pos])
                        .map_err(|_| "Invalid UTF-8 in JSON string".to_owned())?;
                    out.push_str(chunk);
                }
            }
        }
        Err("Unterminated JSON string".into())
    }

    fn parse_number(&mut self) -> Result<JsonValue, String> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.pos += 1;
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        let slice = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|_| "Invalid number".to_owned())?;
        let num = slice
            .parse::<f64>()
            .map_err(|_| format!("Invalid JSON number: {slice}"))?;
        Ok(JsonValue::Number(num))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_roundtrips_paths_and_unicode() {
        let cfg = AppConfig {
            schema_version: CONFIG_SCHEMA_VERSION,
            theme: "light".into(),
            pinned_roots: vec![
                PathBuf::from(r"D:\Dự án #1\MEP"),
                PathBuf::from(r"C:\Users\Test\Docs"),
            ],
            favorite_paths: vec![PathBuf::from(r"D:\Dự án #1\Audio")],
        };
        let json = cfg.to_json();
        let parsed = AppConfig::from_json(&json).unwrap();
        assert_eq!(parsed, cfg);
    }
}
