//! Bounded text extraction from DOCX. Page layout, images and embedded objects are not rendered.
use quick_xml::{
    Reader,
    escape::{resolve_predefined_entity, unescape},
    events::Event,
};
use std::{
    collections::HashMap,
    fs,
    io::{Cursor, Read},
    path::Path,
};
type PreviewResult<T> = Result<T, Box<dyn std::error::Error>>;

const MAX_INPUT: u64 = 16 * 1024 * 1024;
const MAX_EXPANDED: u64 = 64 * 1024 * 1024;
const MAX_XML: u64 = 32 * 1024 * 1024;
const MAX_ENTRIES: usize = 4096;
const MAX_PARAGRAPHS: usize = 50_000;
const MAX_TEXT_CHARS: usize = 1_000_000;

pub(super) struct DocImage {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

pub(super) struct TableCell {
    pub text: String,
    pub span: usize,
    pub fill: Option<[u8; 3]>,
}

pub(super) enum DocBlock {
    Heading(u8, String),
    Paragraph {
        text: String,
        bold: bool,
        italic: bool,
        bullet: bool,
    },
    Table {
        col_widths: Vec<f32>,
        rows: Vec<Vec<TableCell>>,
    },
    Image(usize),
}

pub(super) struct Document {
    pub paragraphs: Vec<String>,
    pub blocks: Vec<DocBlock>,
    pub images: Vec<DocImage>,
    pub clipped: bool,
}

pub(super) fn accepts(path: &Path) -> bool {
    path.extension().and_then(|s| s.to_str()).is_some_and(|s| {
        s.eq_ignore_ascii_case("docx") || s.eq_ignore_ascii_case("doc")
    })
}

pub(super) fn load(path: &Path) -> Result<Document, String> {
    let load = || -> PreviewResult<Document> {
        if !accepts(path) || !fs::symlink_metadata(path)?.is_file() {
            return Err("Select a regular DOC or DOCX file".into());
        }
        let mut bytes = Vec::new();
        fs::File::open(path)?
            .take(MAX_INPUT + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() as u64 > MAX_INPUT {
            return Err("Document exceeds the 16 MiB preview size limit".into());
        }
        if path
            .extension()
            .and_then(|s| s.to_str())
            .is_some_and(|s| s.eq_ignore_ascii_case("doc"))
            && !bytes.starts_with(b"PK")
        {
            return Ok(extract_legacy_doc(&bytes));
        }
        extract(&bytes)
    };
    load().map_err(|error| error.to_string())
}

fn extract_legacy_doc(bytes: &[u8]) -> Document {
    let mut paragraphs = Vec::new();
    let mut current = String::new();
    for chunk in bytes.chunks_exact(2) {
        let code = u16::from_le_bytes([chunk[0], chunk[1]]);
        if let Some(ch) = char::from_u32(u32::from(code)) {
            if ch == '\r' || ch == '\n' {
                let t = current.trim().to_owned();
                if t.len() >= 3 && t.chars().any(|c| c.is_alphabetic()) {
                    paragraphs.push(t);
                    if paragraphs.len() >= 2000 {
                        break;
                    }
                }
                current.clear();
            } else if !ch.is_control() && (ch.is_ascii_graphic() || ch == ' ' || ('\u{00C0}'..='\u{1EF9}').contains(&ch)) {
                current.push(ch);
            } else {
                let t = current.trim().to_owned();
                if t.len() >= 12 && t.chars().filter(|c| c.is_alphabetic()).count() >= 4 {
                    paragraphs.push(t);
                    if paragraphs.len() >= 2000 {
                        break;
                    }
                }
                current.clear();
            }
        }
    }
    if paragraphs.is_empty() {
        paragraphs.push("Legacy binary .doc file: no readable text stream extracted; use Open to view in Word.".into());
    }
    let blocks = paragraphs
        .iter()
        .map(|p| DocBlock::Paragraph {
            text: p.clone(),
            bold: false,
            italic: false,
            bullet: false,
        })
        .collect();
    Document {
        paragraphs,
        blocks,
        images: Vec::new(),
        clipped: false,
    }
}

fn extract(bytes: &[u8]) -> PreviewResult<Document> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes))?;
    if archive.len() > MAX_ENTRIES {
        return Err("DOCX contains too many archive entries".into());
    }
    let mut expanded = 0_u64;
    for index in 0..archive.len() {
        expanded = expanded.saturating_add(archive.by_index(index)?.size());
        if expanded > MAX_EXPANDED {
            return Err("DOCX exceeds the declared archive size limit for preview".into());
        }
    }
    let mut rels: HashMap<String, String> = HashMap::new();
    if let Ok(mut rel_entry) = archive.by_name("word/_rels/document.xml.rels") {
        let mut rel_xml = Vec::new();
        if rel_entry.take(1024 * 1024).read_to_end(&mut rel_xml).is_ok() {
            let mut rr = Reader::from_reader(Cursor::new(&rel_xml));
            let mut buf = Vec::new();
            loop {
                match rr.read_event_into(&mut buf) {
                    Ok(Event::Empty(e)) | Ok(Event::Start(e)) => {
                        if e.local_name().as_ref() == b"Relationship" {
                            let mut id = None;
                            let mut target = None;
                            let mut external = false;
                            for a in e.attributes().flatten() {
                                match a.key.local_name().as_ref() {
                                    b"Id" => id = std::str::from_utf8(&a.value).ok().map(str::to_owned),
                                    b"Target" => {
                                        target = std::str::from_utf8(&a.value).ok().map(str::to_owned)
                                    }
                                    b"TargetMode" => {
                                        external = std::str::from_utf8(&a.value)
                                            .is_ok_and(|v| v.eq_ignore_ascii_case("external"));
                                    }
                                    _ => (),
                                }
                            }
                            if external {
                                continue;
                            }
                            if let (Some(k), Some(t)) = (id, target) {
                                let clean = t.trim_start_matches('/');
                                let full = if let Some(stripped) = clean.strip_prefix("../") {
                                    stripped.to_owned()
                                } else if clean.starts_with("word/") {
                                    clean.to_owned()
                                } else {
                                    format!("word/{clean}")
                                };
                                rels.insert(k, full);
                            }
                        }
                    }
                    Ok(Event::Eof) | Err(_) => break,
                    _ => (),
                }
                buf.clear();
            }
        }
    }
    let mut images: Vec<DocImage> = Vec::new();
    let mut rid_to_img: HashMap<String, usize> = HashMap::new();
    for (rid, media_path) in &rels {
        if images.len() >= 32 {
            break;
        }
        if let Ok(entry) = archive.by_name(media_path) {
            let mut img_bytes = Vec::new();
            if entry.take(4 * 1024 * 1024).read_to_end(&mut img_bytes).is_ok() {
                if let Ok(dyn_img) = image::load_from_memory(&img_bytes) {
                    let rgba = dyn_img.to_rgba8();
                    let idx = images.len();
                    images.push(DocImage {
                        width: rgba.width() as usize,
                        height: rgba.height() as usize,
                        rgba: rgba.into_raw(),
                    });
                    rid_to_img.insert(rid.clone(), idx);
                }
            }
        }
    }

    let mut xml = Vec::new();
    archive
        .by_name("word/document.xml")?
        .take(MAX_XML + 1)
        .read_to_end(&mut xml)?;
    if xml.len() as u64 > MAX_XML {
        return Err("DOCX document XML exceeds the preview size limit".into());
    }
    extract_document_xml(&xml, &rid_to_img, images)
}

fn parse_hex_rgb(s: &str) -> Option<[u8; 3]> {
    let hex = s.trim().trim_start_matches('#');
    if hex.len() != 6 || hex.eq_ignore_ascii_case("auto") {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some([r, g, b])
}

fn extract_document_xml(
    xml: &[u8],
    rid_to_img: &HashMap<String, usize>,
    images: Vec<DocImage>,
) -> PreviewResult<Document> {
    let mut reader = Reader::from_reader(Cursor::new(xml));
    reader.config_mut().trim_text(false);
    let mut buffer = Vec::new();
    let mut paragraphs = Vec::new();
    let mut blocks = Vec::new();
    let mut paragraph = String::new();
    let mut in_body = false;
    let mut in_paragraph = false;
    let mut in_text = false;
    let mut in_table = false;
    let mut table_col_widths: Vec<f32> = Vec::new();
    let mut table_rows: Vec<Vec<TableCell>> = Vec::new();
    let mut in_table_row = false;
    let mut in_table_cell = false;
    let mut row_cells: Vec<TableCell> = Vec::new();
    let mut cell_text = String::new();
    let mut cell_span = 1_usize;
    let mut cell_fill: Option<[u8; 3]> = None;
    let mut heading_level: Option<u8> = None;
    let mut is_bold = false;
    let mut is_italic = false;
    let mut is_bullet = false;
    let mut clipped = false;
    let mut text_chars = 0;

    loop {
        let event = reader.read_event_into(&mut buffer)?;
        match event {
            Event::Start(element) => match element.local_name().as_ref() {
                b"body" => in_body = true,
                b"tbl" if in_body => {
                    in_table = true;
                    table_col_widths.clear();
                    table_rows.clear();
                }
                b"tr" if in_table => {
                    in_table_row = true;
                    row_cells.clear();
                }
                b"tc" if in_table_row => {
                    in_table_cell = true;
                    cell_text.clear();
                    cell_span = 1;
                    cell_fill = None;
                }
                b"p" if in_body => {
                    if paragraphs.len() == MAX_PARAGRAPHS {
                        clipped = true;
                        break;
                    }
                    paragraph.clear();
                    in_paragraph = true;
                    heading_level = None;
                    is_bold = false;
                    is_italic = false;
                    is_bullet = false;
                }
                b"numPr" if in_paragraph => is_bullet = true,
                b"b" if in_paragraph => is_bold = true,
                b"i" if in_paragraph => is_italic = true,
                b"t" if in_paragraph => in_text = true,
                b"tab" if in_paragraph => {
                    append_bounded(&mut paragraph, "\t", &mut text_chars, &mut clipped)
                }
                b"br" | b"cr" if in_paragraph => {
                    append_bounded(&mut paragraph, "\n", &mut text_chars, &mut clipped)
                }
                _ => (),
            },
            Event::Empty(element) => match element.local_name().as_ref() {
                b"gridCol" if in_table => {
                    for attr in element.attributes().flatten() {
                        if attr.key.local_name().as_ref() == b"w" {
                            if let Ok(v) = std::str::from_utf8(&attr.value) {
                                if let Ok(w) = v.trim().parse::<f32>() {
                                    table_col_widths.push(w.max(100.0));
                                }
                            }
                        }
                    }
                }
                b"gridSpan" if in_table_cell => {
                    for attr in element.attributes().flatten() {
                        if attr.key.local_name().as_ref() == b"val" {
                            if let Ok(v) = std::str::from_utf8(&attr.value) {
                                if let Ok(s) = v.trim().parse::<usize>() {
                                    cell_span = s.max(1);
                                }
                            }
                        }
                    }
                }
                b"shd" if in_table_cell => {
                    for attr in element.attributes().flatten() {
                        if attr.key.local_name().as_ref() == b"fill" {
                            if let Ok(v) = std::str::from_utf8(&attr.value) {
                                if let Some(rgb) = parse_hex_rgb(v) {
                                    cell_fill = Some(rgb);
                                }
                            }
                        }
                    }
                }
                b"blip" if in_body => {
                    for attr in element.attributes().flatten() {
                        if attr.key.local_name().as_ref() == b"embed" {
                            if let Ok(rid) = std::str::from_utf8(&attr.value) {
                                if let Some(&img_idx) = rid_to_img.get(rid) {
                                    blocks.push(DocBlock::Image(img_idx));
                                }
                            }
                        }
                    }
                }
                b"pStyle" if in_paragraph => {
                    for attr in element.attributes().flatten() {
                        if attr.key.local_name().as_ref() == b"val" {
                            if let Ok(v) = std::str::from_utf8(&attr.value) {
                                let lv = v.to_ascii_lowercase();
                                if lv.contains("title") {
                                    heading_level = Some(1);
                                } else if let Some(rest) = lv.strip_prefix("heading") {
                                    if let Ok(n) = rest.trim().parse::<u8>() {
                                        heading_level = Some(n.clamp(1, 4));
                                    }
                                }
                            }
                        }
                    }
                }
                b"b" if in_paragraph => is_bold = true,
                b"i" if in_paragraph => is_italic = true,
                b"tab" if in_paragraph => {
                    append_bounded(&mut paragraph, "\t", &mut text_chars, &mut clipped)
                }
                b"br" | b"cr" if in_paragraph => {
                    append_bounded(&mut paragraph, "\n", &mut text_chars, &mut clipped)
                }
                _ => (),
            },
            Event::End(element) => match element.local_name().as_ref() {
                b"t" => in_text = false,
                b"p" if in_paragraph => {
                    let text = std::mem::take(&mut paragraph);
                    if in_table_cell {
                        if !cell_text.is_empty() && !text.is_empty() {
                            cell_text.push(' ');
                        }
                        cell_text.push_str(text.trim());
                    } else {
                        if let Some(lvl) = heading_level {
                            if !text.trim().is_empty() {
                                blocks.push(DocBlock::Heading(lvl, text.clone()));
                            }
                        } else {
                            blocks.push(DocBlock::Paragraph {
                                text: text.clone(),
                                bold: is_bold,
                                italic: is_italic,
                                bullet: is_bullet,
                            });
                        }
                        paragraphs.push(text);
                    }
                    in_paragraph = false;
                }
                b"tc" if in_table_cell => {
                    row_cells.push(TableCell {
                        text: std::mem::take(&mut cell_text),
                        span: cell_span,
                        fill: cell_fill,
                    });
                    in_table_cell = false;
                }
                b"tr" if in_table_row => {
                    if !row_cells.is_empty() {
                        if paragraphs.len() < MAX_PARAGRAPHS {
                            let joined: Vec<&str> =
                                row_cells.iter().map(|c| c.text.as_str()).collect();
                            paragraphs.push(joined.join("   |   "));
                        } else {
                            clipped = true;
                        }
                        table_rows.push(std::mem::take(&mut row_cells));
                    }
                    in_table_row = false;
                }
                b"tbl" if in_table => {
                    if !table_rows.is_empty() {
                        blocks.push(DocBlock::Table {
                            col_widths: std::mem::take(&mut table_col_widths),
                            rows: std::mem::take(&mut table_rows),
                        });
                    }
                    in_table = false;
                }
                b"body" => break,
                _ => (),
            },
            Event::Text(text) if in_text => {
                let decoded = text.decode()?;
                let value = unescape(&decoded)?;
                append_bounded(&mut paragraph, &value, &mut text_chars, &mut clipped);
                if text_chars == MAX_TEXT_CHARS {
                    clipped = true;
                    break;
                }
            }
            Event::GeneralRef(reference) if in_text => {
                let name = reference.decode()?;
                let value = match reference.resolve_char_ref()? {
                    Some(character) => character.to_string(),
                    None => resolve_predefined_entity(&name)
                        .ok_or("Unsupported XML entity")?
                        .to_owned(),
                };
                append_bounded(&mut paragraph, &value, &mut text_chars, &mut clipped);
                if text_chars == MAX_TEXT_CHARS {
                    clipped = true;
                    break;
                }
            }
            Event::CData(text) if in_text => {
                let value = text.decode()?;
                append_bounded(&mut paragraph, &value, &mut text_chars, &mut clipped);
                if text_chars == MAX_TEXT_CHARS {
                    clipped = true;
                    break;
                }
            }
            Event::Eof => break,
            _ => (),
        }
        buffer.clear();
    }
    if !paragraph.is_empty() && paragraphs.len() < MAX_PARAGRAPHS {
        paragraphs.push(paragraph);
    }
    Ok(Document {
        paragraphs,
        blocks,
        images,
        clipped,
    })
}

fn append_bounded(output: &mut String, text: &str, total: &mut usize, clipped: &mut bool) {
    let remaining = MAX_TEXT_CHARS.saturating_sub(*total);
    let mut chars = text.chars();
    output.extend(chars.by_ref().take(remaining));
    *total += text.chars().count().min(remaining);
    if chars.next().is_some() {
        *clipped = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zip::write::SimpleFileOptions;

    #[test]
    fn extracts_docx_paragraphs_tabs_unicode_and_entities_without_layout_claims() {
        let xml = r#"<w:document xmlns:w="urn:word"><w:body><w:p><w:r><w:t xml:space="preserve">Hello &amp; 世界</w:t></w:r><w:r><w:tab/><w:t>next cell</w:t></w:r></w:p><w:p><w:r><w:br/><w:t>Second</w:t></w:r></w:p><w:p><w:r><w:t>Tiếng Việt có dấu: ă â đ ê ô ơ ư</w:t></w:r></w:p></w:body></w:document>"#;
        let document =
            extract_document_xml(xml.as_bytes(), &HashMap::new(), Vec::new()).unwrap();
        assert_eq!(
            document.paragraphs,
            [
                "Hello & 世界\tnext cell",
                "\nSecond",
                "Tiếng Việt có dấu: ă â đ ê ô ơ ư"
            ]
        );
        assert!(!document.clipped);
    }

    #[test]
    fn identifies_docx_and_doc_support() {
        assert!(accepts(Path::new("memo.DOCX")));
        assert!(accepts(Path::new("memo.doc")));
    }

    #[test]
    fn reads_only_the_main_document_xml_from_the_package() {
        let xml = br#"<w:document xmlns:w="urn:word"><w:body><w:p><w:r><w:t>Document text</w:t></w:r></w:p></w:body></w:document>"#;
        let mut archive = zip::ZipWriter::new(Cursor::new(Vec::new()));
        archive
            .start_file("word/document.xml", SimpleFileOptions::default())
            .unwrap();
        std::io::Write::write_all(&mut archive, xml).unwrap();
        let bytes = archive.finish().unwrap().into_inner();
        let document = extract(&bytes).unwrap();
        assert_eq!(document.paragraphs, ["Document text"]);
    }
}
