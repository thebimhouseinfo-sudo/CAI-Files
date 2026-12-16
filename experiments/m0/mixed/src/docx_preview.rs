//! Bounded text extraction from DOCX. Page layout, images and embedded objects are not rendered.
use quick_xml::{
    Reader,
    escape::{resolve_predefined_entity, unescape},
    events::Event,
};
use std::{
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

pub(super) struct Document {
    pub paragraphs: Vec<String>,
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
    Document {
        paragraphs,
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
    let mut xml = Vec::new();
    archive
        .by_name("word/document.xml")?
        .take(MAX_XML + 1)
        .read_to_end(&mut xml)?;
    if xml.len() as u64 > MAX_XML {
        return Err("DOCX document XML exceeds the preview size limit".into());
    }
    extract_document_xml(&xml)
}

fn extract_document_xml(xml: &[u8]) -> PreviewResult<Document> {
    let mut reader = Reader::from_reader(Cursor::new(xml));
    reader.config_mut().trim_text(false);
    let mut buffer = Vec::new();
    let mut paragraphs = Vec::new();
    let mut paragraph = String::new();
    let mut in_body = false;
    let mut in_paragraph = false;
    let mut in_text = false;
    let mut in_table_row = false;
    let mut in_table_cell = false;
    let mut row_cells: Vec<String> = Vec::new();
    let mut cell_text = String::new();
    let mut clipped = false;
    let mut text_chars = 0;

    loop {
        let event = reader.read_event_into(&mut buffer)?;
        match event {
            Event::Start(element) => match element.local_name().as_ref() {
                b"body" => in_body = true,
                b"tr" if in_body => {
                    in_table_row = true;
                    row_cells.clear();
                }
                b"tc" if in_table_row => {
                    in_table_cell = true;
                    cell_text.clear();
                }
                b"p" if in_body => {
                    if paragraphs.len() == MAX_PARAGRAPHS {
                        clipped = true;
                        break;
                    }
                    paragraph.clear();
                    in_paragraph = true;
                }
                b"t" if in_paragraph => in_text = true,
                b"tab" if in_paragraph => {
                    append_bounded(&mut paragraph, "\t", &mut text_chars, &mut clipped)
                }
                b"br" | b"cr" if in_paragraph => {
                    append_bounded(&mut paragraph, "\n", &mut text_chars, &mut clipped)
                }
                _ => (),
            },
            Event::Empty(element) if in_paragraph => match element.local_name().as_ref() {
                b"tab" => append_bounded(&mut paragraph, "\t", &mut text_chars, &mut clipped),
                b"br" | b"cr" => {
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
                        paragraphs.push(text);
                    }
                    in_paragraph = false;
                }
                b"tc" if in_table_cell => {
                    row_cells.push(std::mem::take(&mut cell_text));
                    in_table_cell = false;
                }
                b"tr" if in_table_row => {
                    if !row_cells.is_empty() {
                        if paragraphs.len() < MAX_PARAGRAPHS {
                            paragraphs.push(row_cells.join("   |   "));
                        } else {
                            clipped = true;
                        }
                        row_cells.clear();
                    }
                    in_table_row = false;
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
        let document = extract_document_xml(xml.as_bytes()).unwrap();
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
    fn identifies_docx_without_claiming_legacy_doc_support() {
        assert!(accepts(Path::new("memo.DOCX")));
        assert!(!accepts(Path::new("memo.doc")));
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
