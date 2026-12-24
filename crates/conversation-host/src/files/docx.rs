// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The text of a `.docx` document: its paragraphs, a table's row on one
//! line with tabs between the cells.

use super::{Refusal, UNPACKED_LIMIT};
use quick_xml::Reader;
use quick_xml::escape::resolve_predefined_entity;
use quick_xml::events::Event;
use std::io::{BufReader, Cursor, Read as _};

const BODY: &str = "word/document.xml";

pub(super) fn text(bytes: &[u8]) -> Result<String, Refusal> {
    let mut packed = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| Refusal::Unreadable)?;
    let body = packed.by_name(BODY).map_err(|_| Refusal::Unreadable)?;
    // The size it claims may be a lie, so what comes out is counted.
    let mut body = body.take(UNPACKED_LIMIT + 1);
    let text = paragraphs(BufReader::new(&mut body));
    match body.limit() {
        0 => Err(Refusal::TooLarge),
        _ => text,
    }
}

fn paragraphs(xml: impl std::io::BufRead) -> Result<String, Refusal> {
    let mut reader = Reader::from_reader(xml);
    reader.config_mut().expand_empty_elements = true;
    let mut text = String::new();
    let mut buffer = Vec::new();
    let (mut in_text, mut cells) = (false, 0u32);
    // In a paragraph's `tabs`, a tab is where one stops. A second copy of a
    // drawing's words, for older readers, is passed over.
    let (mut stops, mut copies) = (false, 0u32);
    loop {
        let event = reader.read_event_into(&mut buffer);
        match event.map_err(|_| Refusal::Unreadable)? {
            Event::Start(tag) if tag.local_name().as_ref() == b"Fallback" => copies += 1,
            Event::End(tag) if tag.local_name().as_ref() == b"Fallback" => {
                copies = copies.saturating_sub(1);
            }
            Event::Eof => return Ok(text),
            _ if copies > 0 => {}
            Event::Start(tag) => match tag.local_name().as_ref() {
                b"t" => in_text = true,
                b"tabs" => stops = true,
                b"tc" => cells += 1,
                b"tab" if !stops => text.push('\t'),
                b"br" | b"cr" => text.push('\n'),
                b"noBreakHyphen" => text.push('-'),
                _ => {}
            },
            Event::Text(words) if in_text => {
                text.push_str(&words.decode().map_err(|_| Refusal::Unreadable)?);
            }
            Event::GeneralRef(name) if in_text => {
                if let Ok(Some(one)) = name.resolve_char_ref() {
                    text.push(one);
                } else if let Ok(name) = name.decode() {
                    text.push_str(resolve_predefined_entity(&name).unwrap_or_default());
                }
            }
            Event::End(tag) => match tag.local_name().as_ref() {
                b"t" => in_text = false,
                b"tabs" => stops = false,
                b"p" if cells == 0 => text.push('\n'),
                // A cell's own paragraphs stay on its row's line.
                b"p" => text.push(' '),
                b"tc" => {
                    cells = cells.saturating_sub(1);
                    text.truncate(text.trim_end_matches(' ').len());
                    text.push('\t');
                }
                b"tr" => {
                    text.truncate(text.trim_end_matches('\t').len());
                    text.push('\n');
                }
                _ => {}
            },
            _ => {}
        }
        buffer.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write as _;

    fn packed(name: &str, body: &[u8]) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        zip.start_file(name, options).expect("a file");
        zip.write_all(body).expect("written");
        zip.finish().expect("a zip").into_inner()
    }

    #[test]
    fn a_document_reads_as_its_paragraphs() {
        let body = r#"<?xml version="1.0"?><w:document xmlns:w="w"><w:body>
            <w:p><w:r><w:t>Fish &amp; chips</w:t></w:r><w:r><w:tab/><w:t xml:space="preserve"> &#x5e9;</w:t></w:r></w:p>
            <w:tbl><w:tr><w:tc><w:p><w:r><w:t>a</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>b</w:t></w:r></w:p></w:tc></w:tr></w:tbl>
            <w:p><w:r><w:t>End</w:t><w:br/><w:t>.</w:t></w:r></w:p></w:body></w:document>"#;
        let text = text(&packed(BODY, body.as_bytes())).expect("read");
        assert_eq!(text, "Fish & chips\t ש\na\tb\nEnd\n.\n");
    }

    #[test]
    fn tab_stops_and_second_copies_are_no_text() {
        let body = r#"<w:document xmlns:w="w" xmlns:mc="mc"><w:p><w:pPr><w:tabs><w:tab w:val="left"/><w:tab/></w:tabs></w:pPr>
            <w:r><w:t>co</w:t><w:noBreakHyphen/><w:t>op</w:t></w:r><mc:AlternateContent>
            <mc:Choice><w:r><w:drawing><w:p><w:pPr><w:tabs><w:tab/></w:tabs></w:pPr><w:r><w:t> box</w:t></w:r></w:p></w:drawing></w:r></mc:Choice><mc:Fallback><w:r><w:t> box</w:t></w:r></mc:Fallback>
            </mc:AlternateContent></w:p><w:p/></w:document>"#;
        let text = text(&packed(BODY, body.as_bytes())).expect("read");
        assert_eq!(text, "co-op box\n\n\n");
    }

    #[test]
    fn a_bomb_and_a_stranger_are_refused() {
        let mut bomb = b"<w:t>".to_vec();
        bomb.resize(UNPACKED_LIMIT as usize + 10, b' ');
        assert_eq!(text(&packed(BODY, &bomb)), Err(Refusal::TooLarge));
        assert_eq!(
            text(&packed("other.xml", b"<a/>")),
            Err(Refusal::Unreadable)
        );
        assert_eq!(text(&packed(BODY, b"<a></b>")), Err(Refusal::Unreadable));
    }
}
