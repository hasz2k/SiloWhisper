use anyhow::{anyhow, Result};
use std::io::{Cursor, Write};
use std::path::PathBuf;
use tauri::AppHandle;
use tauri_plugin_dialog::DialogExt;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

const CONTENT_TYPES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/></Types>"#;

const ROOT_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#;

const DOCUMENT_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>"#;

/// Domyślna czcionka Calibri 11 pt i odstęp po akapicie, żeby dokument wyglądał jak zwykły plik Worda.
const STYLES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Calibri" w:hAnsi="Calibri" w:eastAsia="Calibri" w:cs="Calibri"/><w:sz w:val="22"/><w:szCs w:val="22"/><w:lang w:val="pl-PL"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after="120" w:line="276" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style><w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:qFormat/><w:pPr><w:keepNext/><w:spacing w:before="240" w:after="80"/><w:outlineLvl w:val="0"/></w:pPr><w:rPr><w:b/><w:sz w:val="32"/><w:szCs w:val="32"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="Heading2"><w:name w:val="heading 2"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:qFormat/><w:pPr><w:keepNext/><w:spacing w:before="200" w:after="60"/><w:outlineLvl w:val="1"/></w:pPr><w:rPr><w:b/><w:sz w:val="26"/><w:szCs w:val="26"/></w:rPr></w:style></w:styles>"#;

#[tauri::command]
pub async fn export_docx(
    app: AppHandle,
    content: String,
    default_name: String,
) -> Result<String, String> {
    export_docx_inner(app, content, default_name)
        .await
        .map_err(|e| e.to_string())
}

async fn export_docx_inner(app: AppHandle, content: String, default_name: String) -> Result<String> {
    let path = app
        .dialog()
        .file()
        .set_file_name(&default_name)
        .add_filter("Word", &["docx"])
        .blocking_save_file()
        .ok_or_else(|| anyhow!("Anulowano zapis"))?;

    let path_buf: PathBuf = path
        .into_path()
        .map_err(|e| anyhow!("Nieprawidłowa ścieżka: {e}"))?;

    let bytes = build_docx(&content)?;
    std::fs::write(&path_buf, bytes).map_err(|e| anyhow!("Nie można zapisać pliku: {e}"))?;

    Ok(path_buf.display().to_string())
}

/// Zamienia znaki specjalne XML na encje i usuwa znaki sterujące, których XML 1.0 nie dopuszcza.
pub(crate) fn xml_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\t' => out.push(c),
            c if (c as u32) < 0x20 || c == '\u{FFFE}' || c == '\u{FFFF}' => {}
            c => out.push(c),
        }
    }
    out
}

/// Treść `word/document.xml`: każda linia tekstu to osobny akapit, pusta linia to pusty akapit.
fn build_document_xml(content: &str) -> String {
    let mut body = String::new();
    for line in content.lines() {
        let line = line.trim_end_matches('\r');
        if line.is_empty() {
            body.push_str("<w:p/>");
        } else {
            body.push_str("<w:p><w:r><w:t xml:space=\"preserve\">");
            body.push_str(&xml_escape(line));
            body.push_str("</w:t></w:r></w:p>");
        }
    }
    document_xml(&body)
}

/// Dokument A4 z gotowych akapitów.
fn document_xml(body: &str) -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            "\n",
            r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>"#,
            "{}",
            r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1134" w:right="1134" w:bottom="1134" w:left="1134" w:header="708" w:footer="708" w:gutter="0"/></w:sectPr>"#,
            "</w:body></w:document>"
        ),
        if body.is_empty() { "<w:p/>" } else { body }
    )
}

/// Buduje plik DOCX (archiwum ZIP z minimalnym zestawem części Office Open XML), format A4.
pub fn build_docx(content: &str) -> Result<Vec<u8>> {
    write_parts(&build_document_xml(content), None)
}

/// Dokument z gotowych akapitów (`<w:p>`) i, gdy są listy, z ich numeracją (`word/numbering.xml`).
pub(crate) fn build_docx_parts(body: &str, numbering: Option<&str>) -> Result<Vec<u8>> {
    write_parts(&document_xml(body), numbering)
}

fn write_parts(document: &str, numbering: Option<&str>) -> Result<Vec<u8>> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let mut types = CONTENT_TYPES.to_string();
    let mut rels = DOCUMENT_RELS.to_string();
    if numbering.is_some() {
        types = types.replace("</Types>", r#"<Override PartName="/word/numbering.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml"/></Types>"#);
        rels = rels.replace("</Relationships>", r#"<Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/numbering" Target="numbering.xml"/></Relationships>"#);
    }
    let mut parts: Vec<(&str, &str)> = vec![
        ("[Content_Types].xml", &types),
        ("_rels/.rels", ROOT_RELS),
        ("word/_rels/document.xml.rels", &rels),
        ("word/styles.xml", STYLES),
        ("word/document.xml", document),
    ];
    if let Some(numbering) = numbering {
        parts.push(("word/numbering.xml", numbering));
    }
    for (name, data) in parts {
        zip.start_file(name, options)
            .map_err(|e| anyhow!("Błąd tworzenia DOCX ({name}): {e}"))?;
        zip.write_all(data.as_bytes())
            .map_err(|e| anyhow!("Błąd zapisu DOCX ({name}): {e}"))?;
    }
    let cursor = zip.finish().map_err(|e| anyhow!("Błąd zamykania DOCX: {e}"))?;
    Ok(cursor.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    fn read_part(docx: &[u8], name: &str) -> String {
        let mut archive = zip::ZipArchive::new(Cursor::new(docx)).unwrap();
        let mut file = archive.by_name(name).unwrap();
        let mut s = String::new();
        file.read_to_string(&mut s).unwrap();
        s
    }

    #[test]
    fn escapes_xml_and_drops_control_chars() {
        assert_eq!(xml_escape("a & b <c> \"d\""), "a &amp; b &lt;c&gt; &quot;d&quot;");
        assert_eq!(xml_escape("x\u{0}y\u{8}z\tq"), "xyz\tq");
    }

    #[test]
    fn one_paragraph_per_line() {
        let xml = build_document_xml("Pierwsza\n\nTrzecia\r\n");
        assert_eq!(xml.matches("<w:p>").count(), 2);
        assert_eq!(xml.matches("<w:p/>").count(), 1);
        assert!(xml.contains(">Pierwsza</w:t>"));
        assert!(xml.contains(">Trzecia</w:t>"));
        assert!(!xml.contains('\r'));
    }

    #[test]
    fn empty_text_still_has_a_paragraph() {
        assert!(build_document_xml("").contains("<w:body><w:p/>"));
    }

    #[test]
    fn docx_has_all_parts_and_polish_letters() {
        let text = "Zażółć gęślą jaźń. ĄĘÓŁŚŻŹĆŃ & <test>";
        let docx = build_docx(text).unwrap();
        assert_eq!(&docx[..2], b"PK");
        for part in [
            "[Content_Types].xml",
            "_rels/.rels",
            "word/_rels/document.xml.rels",
            "word/styles.xml",
        ] {
            assert!(!read_part(&docx, part).is_empty(), "{part}");
        }
        let doc = read_part(&docx, "word/document.xml");
        assert!(doc.contains("Zażółć gęślą jaźń. ĄĘÓŁŚŻŹĆŃ &amp; &lt;test&gt;"));
    }

    /// Zapisuje przykładowy plik do sprawdzenia w Wordzie lub LibreOffice.
    /// Uruchom: AI_TRANSKRYPT_DOCX_OUT=/tmp/test.docx cargo test write_sample_docx -- --ignored
    #[test]
    #[ignore]
    fn write_sample_docx() {
        let out = std::env::var("AI_TRANSKRYPT_DOCX_OUT").expect("AI_TRANSKRYPT_DOCX_OUT");
        let text = "Dzień dobry. Dzwonię w sprawie faktury.\n\nZażółć gęślą jaźń. ZAŻÓŁĆ GĘŚLĄ JAŹŃ.\nA & B <C> \"D\"";
        std::fs::write(out, build_docx(text).unwrap()).unwrap();
    }
}
