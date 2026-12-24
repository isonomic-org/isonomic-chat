// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading the text out of a file's bytes. Slow for a large one: run it off
//! the main thread.

use super::{FILE_LIMIT, docx};

/// The most bytes a packed document may take once unpacked.
pub const UNPACKED_LIMIT: u64 = 50 << 20;

/// A file as the model reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadFile {
    /// Its media type, such as `text/csv`.
    pub media_type: String,
    /// Its text.
    pub text: String,
}

/// Why a file cannot go with a message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// A PDF: nothing reads them yet.
    Pdf,
    /// A picture: no model sees them yet.
    Picture,
    /// Over [`FILE_LIMIT`], or [`UNPACKED_LIMIT`] once unpacked.
    TooLarge,
    /// A folder.
    Folder,
    /// No text in it.
    Empty,
    /// One more than a message takes.
    TooMany,
    /// Nothing that is text, or a damaged document.
    Unreadable,
}

const DOCX: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.document";
const PICTURES: &[&str] = &[
    "png", "jpg", "jpeg", "gif", "webp", "heic", "heif", "bmp", "tif", "tiff", "ico", "avif",
];
/// How the bytes of a picture begin, whatever its name says.
const PICTURE_STARTS: &[&[u8]] = &[b"\x89PNG\r\n", b"\xff\xd8\xff", b"GIF8", b"BM"];

/// The text of a file, by its name and its bytes.
pub fn read_file(name: &str, bytes: &[u8]) -> Result<ReadFile, Refusal> {
    if bytes.len() as u64 > FILE_LIMIT {
        return Err(Refusal::TooLarge);
    }
    let ending = name.rsplit_once('.').map(|(_, ending)| ending);
    let ending = ending.unwrap_or_default().to_lowercase();
    if ending == "pdf" || bytes.starts_with(b"%PDF-") {
        return Err(Refusal::Pdf);
    }
    if PICTURES.contains(&ending.as_str()) {
        return Err(Refusal::Picture);
    }
    let (media_type, text) = match ending.as_str() {
        "docx" => (DOCX, docx::text(bytes)?),
        "md" | "markdown" => ("text/markdown", plain(bytes)?),
        "csv" => ("text/csv", plain(bytes)?),
        "json" => ("application/json", plain(bytes)?),
        "html" | "htm" => ("text/html", plain(bytes)?),
        _ => ("text/plain", plain(bytes)?),
    };
    if text.trim().is_empty() {
        return Err(Refusal::Empty);
    }
    Ok(ReadFile {
        media_type: media_type.to_owned(),
        text,
    })
}

/// What the bytes from 0x80 to 0x9F are in the old Western encoding.
const WESTERN: [char; 32] = [
    '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}',
    '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
];

fn western(byte: u8) -> char {
    match byte {
        0x80..=0x9f => WESTERN[usize::from(byte - 0x80)],
        _ => char::from(byte),
    }
}

/// Whether bytes that are not all UTF-8 mostly are: a few were damaged.
fn is_damaged_utf8(bytes: &[u8]) -> bool {
    let (mut good, mut bad) = (0usize, 0usize);
    for chunk in bytes.utf8_chunks() {
        good += chunk.valid().chars().filter(|c| !c.is_ascii()).count();
        bad += usize::from(!chunk.invalid().is_empty());
    }
    good > bad
}

/// Text in UTF-8, or in UTF-16 with its mark. Text of another alphabet's
/// old encoding is read as Western, since nothing in it says which.
fn plain(bytes: &[u8]) -> Result<String, Refusal> {
    let wide = |of: fn([u8; 2]) -> u16| {
        let units = bytes[2..].as_chunks().0.iter().map(|two| of(*two));
        char::decode_utf16(units)
            .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
            .collect::<String>()
    };
    let text = if bytes.starts_with(&[0xff, 0xfe]) {
        wide(u16::from_le_bytes)
    } else if bytes.starts_with(&[0xfe, 0xff]) {
        wide(u16::from_be_bytes)
    } else if bytes.contains(&0) {
        let picture = PICTURE_STARTS.iter().any(|start| bytes.starts_with(start));
        return Err(match picture {
            true => Refusal::Picture,
            false => Refusal::Unreadable,
        });
    } else {
        match std::str::from_utf8(bytes) {
            Ok(text) => text.trim_start_matches('\u{feff}').to_owned(),
            // Bytes that are no control characters may still be text.
            Err(_) if bytes.iter().any(|b| matches!(b, 1..=8 | 14..=26 | 28..=31)) => {
                return Err(Refusal::Unreadable);
            }
            Err(_) if is_damaged_utf8(bytes) => String::from_utf8_lossy(bytes).into_owned(),
            Err(_) => bytes.iter().map(|&b| western(b)).collect(),
        }
    };
    Ok(text
        .replace("\r\n", "\n")
        .replace(['\r'], "\n")
        .replace('\0', ""))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text_of(name: &str, bytes: &[u8]) -> String {
        read_file(name, bytes).expect("it is read").text
    }

    #[test]
    fn text_is_read_whatever_the_name_says() {
        assert_eq!(text_of("a.csv", b"a,b\r\n1,2\r\n"), "a,b\n1,2\n");
        assert_eq!(
            read_file("a.csv", b"a").map(|f| f.media_type),
            Ok("text/csv".into())
        );
        assert_eq!(text_of("Makefile", "\u{feff}שלום".as_bytes()), "שלום");
        assert_eq!(text_of("old.txt", b"caf\xe9"), "café");
        assert_eq!(text_of("old.txt", b"it\x92s \x80 5"), "it’s € 5");
        let mut damaged = "שלום עולם".as_bytes().to_vec();
        damaged.push(0xd7);
        assert_eq!(text_of("a.txt", &damaged), "שלום עולם\u{fffd}");
        assert_eq!(text_of("wide.txt", b"\xff\xfeh\0i\0"), "hi");
        assert_eq!(text_of("page.html", b"<b>x</b>"), "<b>x</b>");
    }

    #[test]
    fn what_cannot_be_read_says_why() {
        assert_eq!(read_file("a.PDF", b"x"), Err(Refusal::Pdf));
        assert_eq!(read_file("a.txt", b"%PDF-1.7"), Err(Refusal::Pdf));
        assert_eq!(read_file("a.JPG", b"x"), Err(Refusal::Picture));
        assert_eq!(
            read_file("shot", b"\x89PNG\r\n\x1a\n\0\0"),
            Err(Refusal::Picture)
        );
        assert_eq!(read_file("a.bin", b"a\0b"), Err(Refusal::Unreadable));
        assert_eq!(read_file("a.bin", b"\x01\xff"), Err(Refusal::Unreadable));
        assert_eq!(read_file("a.txt", b" \n"), Err(Refusal::Empty));
        assert_eq!(read_file("a.docx", b"not a zip"), Err(Refusal::Unreadable));
        let large = vec![b'a'; FILE_LIMIT as usize + 1];
        assert_eq!(read_file("a.txt", &large), Err(Refusal::TooLarge));
    }
}
