//! The beginning of a document as plain text.

use crate::utils::text_encoding;
use crate::utils::xml::unescape_attr;
use std::io::Read;
use std::path::Path;

const MAX_CHARS: usize = 4000;
/// Bytes of XML or text that are read to get there.
const MAX_BYTES: u64 = 1024 * 1024;
const MAX_PDF_PAGES: usize = 3;

/// Whether `excerpt` knows this kind of file. Goes by the name only.
pub fn is_document(path: &Path) -> bool {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    // Hidden files are settings, and some hold passwords.
    if name.starts_with('.') {
        return false;
    }
    let extension = extension(path);
    if extension == "pdf" || !office_parts(&extension).is_empty() {
        return true;
    }
    let (mime, _) = gtk::gio::content_type_guess(Some(&*name), None);
    text_encoding::is_texty_mime(&mime)
}

/// `None` when the file cannot be read. The text is empty for a scanned document.
pub fn excerpt(path: &Path) -> Option<String> {
    crate::hit!("excerpt");
    let extension = extension(path);
    let parts = office_parts(&extension);
    let text = if extension == "pdf" {
        pdf_text(path)?
    } else if !parts.is_empty() {
        office_text(path, parts)?
    } else {
        plain_text(path)?
    };
    Some(tidy(&text))
}

fn extension(path: &Path) -> String {
    let extension = path.extension().unwrap_or_default();
    extension.to_string_lossy().to_ascii_lowercase()
}

/// The files inside an Office document that hold its text.
fn office_parts(extension: &str) -> &'static [&'static str] {
    match extension {
        "docx" => &["word/document.xml"],
        "xlsx" => &["xl/sharedStrings.xml"],
        "pptx" => &[
            "ppt/slides/slide1.xml",
            "ppt/slides/slide2.xml",
            "ppt/slides/slide3.xml",
        ],
        "odt" | "ods" | "odp" => &["content.xml"],
        _ => &[],
    }
}

fn pdf_text(path: &Path) -> Option<String> {
    let document = poppler::PopplerDocument::new_from_file(path, None).ok()?;
    let mut text = String::new();
    for page in document.pages().take(MAX_PDF_PAGES) {
        text.push_str(page.get_text().unwrap_or_default());
        text.push('\n');
    }
    Some(text)
}

fn office_text(path: &Path, parts: &[&str]) -> Option<String> {
    let mut archive = zip::ZipArchive::new(std::fs::File::open(path).ok()?).ok()?;
    let mut text = String::new();
    for part in parts {
        // Short presentations miss some slides.
        if let Ok(file) = archive.by_name(part) {
            let mut xml = Vec::new();
            file.take(MAX_BYTES).read_to_end(&mut xml).ok()?;
            text.push_str(&xml_text(&String::from_utf8_lossy(&xml)));
            text.push('\n');
        }
    }
    Some(text)
}

fn plain_text(path: &Path) -> Option<String> {
    let mut bytes = Vec::new();
    let file = std::fs::File::open(path).ok()?;
    file.take(MAX_BYTES).read_to_end(&mut bytes).ok()?;
    let cut = bytes.len() as u64 == MAX_BYTES;
    let decoded = text_encoding::decode_text(&bytes, cut, true)?;
    Some(decoded.text)
}

/// The text between the tags, one paragraph per line.
fn xml_text(xml: &str) -> String {
    let mut text = String::new();
    let mut hidden = false;
    for piece in xml.split('<').skip(1) {
        let Some((tag, content)) = piece.split_once('>') else {
            break;
        };
        let name = tag.split([' ', '/']).find(|part| !part.is_empty());
        let name = name.unwrap_or_default();
        let name = name.rsplit(':').next().unwrap_or(name);
        match name {
            "p" | "h" | "si" if tag.starts_with('/') => text.push('\n'),
            "tab" | "br" | "s" | "line-break" => text.push(' '),
            // Field codes and text that was deleted with changes tracked.
            "instrText" | "delText" => hidden = !tag.starts_with('/'),
            _ => {}
        }
        if !hidden {
            text.push_str(&unescape_attr(content));
        }
    }
    text
}

/// Drops empty lines and repeated spaces, and cuts the text to size.
fn tidy(text: &str) -> String {
    let lines = text
        .lines()
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "));
    let lines: Vec<String> = lines.filter(|line| !line.is_empty()).collect();
    lines.join("\n").chars().take(MAX_CHARS).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn known_documents() {
        for name in [
            "a.pdf", "a.PDF", "a.docx", "a.ods", "a.txt", "a.md", "a.csv",
        ] {
            assert!(is_document(Path::new(name)), "{name}");
        }
        for name in [".env", ".notes.txt", "a.zip", "a.mp3", "a", "a.pem"] {
            assert!(!is_document(Path::new(name)), "{name}");
        }
    }

    #[test]
    fn text_is_read_from_word_files() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.docx");
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
        zip.start_file(
            "word/document.xml",
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
        zip.write_all(
            b"<?xml version=\"1.0\"?><w:p><w:t>Rent</w:t><w:t>al</w:t><w:tab/><w:t>R&#38;D</w:t>\
              <w:instrText>PAGE</w:instrText></w:p><w:p/><w:p><w:t>Two</w:t></w:p>",
        )
        .unwrap();
        zip.finish().unwrap();
        assert_eq!(excerpt(&path).as_deref(), Some("Rental R&D\nTwo"));
    }

    #[test]
    fn long_and_binary_files() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.txt");
        std::fs::write(&path, "é  a\n\n".repeat(400_000)).unwrap();
        let text = excerpt(&path).unwrap();
        assert_eq!(text.chars().count(), MAX_CHARS);
        assert!(text.starts_with("é a\né a\n"));
        std::fs::write(&path, [0, 1, 2]).unwrap();
        assert_eq!(excerpt(&path), None);
        assert_eq!(excerpt(&dir.path().join("missing.pdf")), None);
    }
}
