//! Bounded, read-only Excel workbook preview. No macros, evaluation or network.
use calamine::{Reader, Xlsx};
use std::{
    fs,
    io::{Cursor, Read},
    path::Path,
};
type PreviewResult<T> = Result<T, Box<dyn std::error::Error>>;

const MAX_INPUT: u64 = 16 * 1024 * 1024;
const MAX_EXPANDED: u64 = 64 * 1024 * 1024;
const MAX_ENTRIES: usize = 4096;
const MAX_SHEETS: usize = 64;
const MAX_ROWS: usize = 10_000;
const MAX_COLS: usize = 128;
const MAX_CELLS: usize = 50_000;
const MAX_CELL_CHARS: usize = 256;

pub(super) struct Workbook {
    pub sheets: Vec<Sheet>,
    pub clipped: bool,
}

pub(super) struct Sheet {
    pub name: String,
    pub rows: Vec<Vec<String>>,
    pub columns: usize,
    pub clipped: bool,
    pub merged: Vec<(usize, usize, usize, usize)>,
}

impl Sheet {
    pub fn cell(&self, row: usize, column: usize) -> &str {
        self.rows
            .get(row)
            .and_then(|cells| cells.get(column))
            .map_or("", String::as_str)
    }

    pub fn merge_at(&self, row: usize, col: usize) -> Option<(usize, usize, usize, usize)> {
        self.merged
            .iter()
            .copied()
            .find(|&(r0, c0, r1, c1)| row >= r0 && row <= r1 && col >= c0 && col <= c1)
    }
}

pub(super) fn accepts(path: &Path) -> bool {
    path.extension().and_then(|s| s.to_str()).is_some_and(|s| {
        s.eq_ignore_ascii_case("xlsx")
            || s.eq_ignore_ascii_case("xlsm")
            || s.eq_ignore_ascii_case("xlsb")
            || s.eq_ignore_ascii_case("xls")
            || s.eq_ignore_ascii_case("ods")
    })
}

pub(super) fn load(path: &Path) -> Result<Workbook, String> {
    let load = || -> PreviewResult<Workbook> {
        if !accepts(path) || !fs::symlink_metadata(path)?.is_file() {
            return Err("Select a regular XLSX file".into());
        }
        let mut bytes = Vec::new();
        fs::File::open(path)?
            .take(MAX_INPUT + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() as u64 > MAX_INPUT {
            return Err("Workbook exceeds the 16 MiB preview size limit".into());
        }
        if path
            .extension()
            .and_then(|s| s.to_str())
            .is_some_and(|s| s.eq_ignore_ascii_case("xlsx"))
        {
            parse(&bytes)
        } else {
            parse_auto(path)
        }
    };
    load().map_err(|e| e.to_string())
}

fn parse_auto(path: &Path) -> PreviewResult<Workbook> {
    let mut book = calamine::open_workbook_auto(path)?;
    let names = book.sheet_names();
    if names.is_empty() {
        return Err("Workbook has no sheet".into());
    }
    let sheet_count = names.len();
    let mut workbook = Workbook {
        sheets: Vec::new(),
        clipped: sheet_count > MAX_SHEETS,
    };
    let mut cells_read = 0;
    for (sheet_index, name) in names.into_iter().take(MAX_SHEETS).enumerate() {
        let range = book.worksheet_range(&name)?;
        let merged = match &mut book {
            calamine::Sheets::Xlsx(x) => x.merge_cells_by_sheet_name(&name).unwrap_or_default(),
            calamine::Sheets::Xls(x) => x.merge_cells_by_sheet_name(&name).unwrap_or_default(),
            _ => Vec::new(),
        }
        .into_iter()
        .map(|d| (d.start.0 as usize, d.start.1 as usize, d.end.0 as usize, d.end.1 as usize))
        .collect();
        let mut sheet = Sheet {
            name,
            rows: Vec::new(),
            columns: 0,
            clipped: false,
            merged,
        };
        for (row_idx, row_data) in range.rows().enumerate() {
            if row_idx >= MAX_ROWS {
                sheet.clipped = true;
                workbook.clipped = true;
                break;
            }
            let mut row_vec = Vec::new();
            for (col_idx, cell) in row_data.iter().enumerate() {
                if col_idx >= MAX_COLS || cells_read >= MAX_CELLS {
                    sheet.clipped = true;
                    workbook.clipped = true;
                    break;
                }
                let text = cell.to_string();
                if !text.is_empty() {
                    cells_read += 1;
                    let mut chars = text.chars();
                    let bounded: String = chars.by_ref().take(MAX_CELL_CHARS).collect();
                    row_vec.push(if chars.next().is_some() {
                        format!("{bounded}…")
                    } else {
                        bounded
                    });
                    sheet.columns = sheet.columns.max(col_idx + 1);
                } else {
                    row_vec.push(String::new());
                }
            }
            sheet.rows.push(row_vec);
        }
        workbook.sheets.push(sheet);
        let _ = sheet_index;
    }
    Ok(workbook)
}

fn parse(bytes: &[u8]) -> PreviewResult<Workbook> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes))?;
    if archive.len() > MAX_ENTRIES {
        return Err("Workbook contains too many archive entries".into());
    }
    let mut expanded = 0_u64;
    for index in 0..archive.len() {
        expanded = expanded.saturating_add(archive.by_index(index)?.size());
        if expanded > MAX_EXPANDED {
            return Err("Workbook exceeds the declared archive size limit for preview".into());
        }
    }
    drop(archive);

    let mut book = Xlsx::new(Cursor::new(bytes))?;
    let names = book.sheet_names();
    if names.is_empty() {
        return Err("Workbook has no sheet".into());
    }
    let sheet_count = names.len();
    let mut workbook = Workbook {
        sheets: Vec::new(),
        clipped: sheet_count > MAX_SHEETS,
    };
    let mut cells_read = 0;
    for (sheet_index, name) in names.into_iter().take(MAX_SHEETS).enumerate() {
        let merged = book
            .merge_cells_by_sheet_name(&name)
            .unwrap_or_default()
            .into_iter()
            .map(|d| (d.start.0 as usize, d.start.1 as usize, d.end.0 as usize, d.end.1 as usize))
            .collect();
        let mut cells = book.worksheet_cells_reader(&name)?;
        let mut sheet = Sheet {
            name,
            rows: Vec::new(),
            columns: 0,
            clipped: false,
            merged,
        };
        while let Some(cell) = cells.next_cell()? {
            if cells_read == MAX_CELLS {
                sheet.clipped = true;
                workbook.clipped = true;
                break;
            }
            cells_read += 1;
            let (row, column) = cell.get_position();
            let (row, column) = (row as usize, column as usize);
            if row >= MAX_ROWS || column >= MAX_COLS {
                sheet.clipped = true;
                workbook.clipped = true;
                continue;
            }
            sheet
                .rows
                .resize_with(sheet.rows.len().max(row + 1), Vec::new);
            let cells = &mut sheet.rows[row];
            cells.resize_with(cells.len().max(column + 1), String::new);
            let value = calamine::Data::from((*cell.get_value()).clone()).to_string();
            let mut chars = value.chars();
            cells[column] = chars.by_ref().take(MAX_CELL_CHARS).collect();
            sheet.columns = sheet.columns.max(column + 1);
            if chars.next().is_some() {
                sheet.clipped = true;
                workbook.clipped = true;
            }
        }
        workbook.sheets.push(sheet);
        if cells_read == MAX_CELLS && sheet_index + 1 < sheet_count {
            workbook.clipped = true;
            break;
        }
    }
    Ok(workbook)
}

#[cfg(test)]
mod tests {
    use super::*;
    use zip::write::SimpleFileOptions;

    fn workbook_bytes() -> Vec<u8> {
        let mut archive = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let options = SimpleFileOptions::default();
        let parts = [
            (
                "[Content_Types].xml",
                r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/><Override PartName="/xl/worksheets/sheet2.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>"#,
            ),
            (
                "_rels/.rels",
                r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#,
            ),
            (
                "xl/workbook.xml",
                r#"<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="First" sheetId="1" r:id="rId1"/><sheet name="Second" sheetId="2" r:id="rId2"/></sheets></workbook>"#,
            ),
            (
                "xl/_rels/workbook.xml.rels",
                r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet2.xml"/></Relationships>"#,
            ),
            (
                "xl/worksheets/sheet1.xml",
                r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>Heading</t></is></c><c r="C2"><v>123</v></c><c r="D2"><f>SUM(1,2)</f><v>3</v></c></row></sheetData></worksheet>"#,
            ),
            (
                "xl/worksheets/sheet2.xml",
                r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="B1" t="inlineStr"><is><t>Second sheet</t></is></c></row></sheetData></worksheet>"#,
            ),
        ];
        for (path, contents) in parts {
            archive.start_file(path, options).unwrap();
            std::io::Write::write_all(&mut archive, contents.as_bytes()).unwrap();
        }
        archive.finish().unwrap().into_inner()
    }

    #[test]
    fn loads_every_sheet_and_keeps_sparse_cell_coordinates() {
        let workbook = parse(&workbook_bytes()).unwrap();
        assert_eq!(workbook.sheets.len(), 2);
        assert_eq!(workbook.sheets[0].name, "First");
        assert_eq!(workbook.sheets[0].cell(0, 0), "Heading");
        assert_eq!(workbook.sheets[0].cell(1, 2), "123");
        assert_eq!(workbook.sheets[0].cell(1, 3), "3");
        assert_eq!(workbook.sheets[0].cell(1, 1), "");
        assert_eq!(workbook.sheets[1].cell(0, 1), "Second sheet");
        assert!(!workbook.clipped);
    }
}
