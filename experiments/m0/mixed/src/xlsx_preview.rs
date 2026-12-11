//! Bounded, read-only first-sheet Excel preview. No macros, evaluation or network.
use calamine::{Reader, Xlsx};
use std::{fs, io::{Cursor, Read}, path::Path};
type PreviewResult<T> = Result<T, Box<dyn std::error::Error>>;

const MAX_INPUT: u64 = 16 * 1024 * 1024;
const MAX_EXPANDED: u64 = 64 * 1024 * 1024;
const MAX_ENTRIES: usize = 4096;
const ROWS: usize = 200;
const COLS: usize = 40;
const MAX_CELL_CHARS: usize = 512;

pub(super) struct Sheet {
    pub name: String,
    pub rows: Vec<Vec<String>>,
    pub clipped: bool,
}

pub(super) fn accepts(path: &Path) -> bool {
    path.extension().and_then(|s| s.to_str()).is_some_and(|s| s.eq_ignore_ascii_case("xlsx"))
}

pub(super) fn load(path: &Path) -> Result<Sheet, String> {
    let load = || -> PreviewResult<Sheet> {
        if !accepts(path) || !fs::symlink_metadata(path)?.is_file() {
            return Err("Select a regular XLSX file".into());
        }
        let mut bytes = Vec::new();
        fs::File::open(path)?.take(MAX_INPUT + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 > MAX_INPUT { return Err("Workbook exceeds the 16 MiB preview size limit".into()); }
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes.as_slice()))?;
        if archive.len() > MAX_ENTRIES { return Err("Workbook contains too many archive entries".into()); }
        let mut expanded = 0_u64;
        for index in 0..archive.len() {
            expanded = expanded.saturating_add(archive.by_index(index)?.size());
            if expanded > MAX_EXPANDED { return Err("Workbook exceeds the declared archive size limit for preview".into()); }
        }
        drop(archive);
        let mut book = Xlsx::new(Cursor::new(bytes))?;
        let name = book.sheet_names().into_iter().next().ok_or("Workbook has no sheet")?;
        let mut cells = book.worksheet_cells_reader(&name)?;
        let mut rows: Vec<Vec<String>> = Vec::new();
        let mut clipped = false;
        while let Some(cell) = cells.next_cell()? {
            let (r, c) = cell.get_position();
            let (r, c) = (r as usize, c as usize);
            if r >= ROWS || c >= COLS { clipped = true; continue; }
            rows.resize_with(rows.len().max(r+1), Vec::new);
            let row = &mut rows[r];
            row.resize_with(row.len().max(c+1), String::new);
            let value = calamine::Data::from((*cell.get_value()).clone()).to_string();
            let mut chars = value.chars();
            let visible = chars.by_ref().take(MAX_CELL_CHARS).collect::<String>();
            if chars.next().is_some() { clipped = true; }
            row[c] = visible;
        }
        Ok(Sheet { name, rows, clipped })
    };
    load().map_err(|e| e.to_string())
}
