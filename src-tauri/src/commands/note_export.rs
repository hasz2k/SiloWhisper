//! Eksport notatki do PDF i DOCX z formatowaniem. Bloki przygotowuje okno (`src/lib/note.ts`).

use crate::commands::export_docx::{build_docx_parts, xml_escape};
use anyhow::{anyhow, Result};
use printpdf::*;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;

#[derive(serde::Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Run {
    /// Tekst; `\n` to przejście do nowej linii w tym samym akapicie.
    pub text: String,
    #[serde(default)]
    pub bold: bool,
    #[serde(default)]
    pub italic: bool,
    #[serde(default)]
    pub underline: bool,
}

#[derive(serde::Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Heading,
    Paragraph,
    /// Punkt listy.
    Item,
}

#[derive(serde::Deserialize, Clone, Debug)]
pub struct Block {
    pub kind: Kind,
    /// Nagłówek: 1 lub 2. Lista: zagnieżdżenie od 0. Akapit: zagnieżdżenie w liście od 1, poza listą 0.
    #[serde(default)]
    pub level: u8,
    /// Numer punktu; brak przy liście punktowanej.
    #[serde(default)]
    pub number: Option<u32>,
    /// Numer listy w notatce: każda lista numerowana liczy od nowa.
    #[serde(default)]
    pub list: u32,
    pub runs: Vec<Run>,
}

#[tauri::command]
pub async fn export_note_pdf(app: AppHandle, blocks: Vec<Block>, default_name: String) -> Result<String, String> {
    let run = || -> Result<String> {
        let path = save_path(&app, &default_name, "PDF", "pdf")?;
        let dir = app.path().resource_dir()?.join("resources/fonts");
        std::fs::write(&path, build_pdf(&blocks, &dir)?).map_err(|e| anyhow!("Nie można zapisać pliku: {e}"))?;
        Ok(path.display().to_string())
    };
    run().map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn export_note_docx(app: AppHandle, blocks: Vec<Block>, default_name: String) -> Result<String, String> {
    let run = || -> Result<String> {
        let path = save_path(&app, &default_name, "Word", "docx")?;
        std::fs::write(&path, build_docx(&blocks)?).map_err(|e| anyhow!("Nie można zapisać pliku: {e}"))?;
        Ok(path.display().to_string())
    };
    run().map_err(|e| e.to_string())
}

fn save_path(app: &AppHandle, default_name: &str, label: &str, ext: &str) -> Result<PathBuf> {
    app.dialog()
        .file()
        .set_file_name(default_name)
        .add_filter(label, &[ext])
        .blocking_save_file()
        .ok_or_else(|| anyhow!("Anulowano zapis"))?
        .into_path()
        .map_err(|e| anyhow!("Nieprawidłowa ścieżka: {e}"))
}

// ---------- DOCX ----------

const MAX_LIST_LEVEL: u8 = 8;

fn docx_run(run: &Run) -> String {
    let mut props = String::new();
    if run.bold {
        props.push_str("<w:b/>");
    }
    if run.italic {
        props.push_str("<w:i/>");
    }
    if run.underline {
        props.push_str("<w:u w:val=\"single\"/>");
    }
    if !props.is_empty() {
        props = format!("<w:rPr>{props}</w:rPr>");
    }
    let text = run
        .text
        .split('\n')
        .map(|t| format!("<w:t xml:space=\"preserve\">{}</w:t>", xml_escape(t)))
        .collect::<Vec<_>>()
        .join("<w:br/>");
    format!("<w:r>{props}{text}</w:r>")
}

fn docx_body(blocks: &[Block]) -> String {
    let mut body = String::new();
    for b in blocks {
        let level = b.level.min(MAX_LIST_LEVEL);
        let props = match b.kind {
            Kind::Heading => format!("<w:pStyle w:val=\"Heading{}\"/>", b.level.clamp(1, 2)),
            Kind::Item => {
                // Lista 1 to punkty, numerowane mają własne numery od 2.
                let id = if b.number.is_some() { b.list + 2 } else { 1 };
                format!("<w:numPr><w:ilvl w:val=\"{level}\"/><w:numId w:val=\"{id}\"/></w:numPr><w:spacing w:after=\"40\"/>")
            }
            Kind::Paragraph if level > 0 => format!("<w:ind w:left=\"{}\"/>", 360 * level as u32),
            Kind::Paragraph => String::new(),
        };
        let runs: String = b.runs.iter().map(docx_run).collect();
        body.push_str(&format!("<w:p><w:pPr>{props}</w:pPr>{runs}</w:p>"));
    }
    body
}

/// `word/numbering.xml`: punkty i osobna numeracja dla każdej listy numerowanej, od jej pierwszego numeru.
fn docx_numbering(blocks: &[Block]) -> String {
    let levels = |format: &str, text: &dyn Fn(u8) -> String| -> String {
        (0..=MAX_LIST_LEVEL)
            .map(|l| {
                format!(
                    "<w:lvl w:ilvl=\"{l}\"><w:start w:val=\"1\"/><w:numFmt w:val=\"{format}\"/><w:lvlText w:val=\"{}\"/><w:lvlJc w:val=\"left\"/><w:pPr><w:ind w:left=\"{}\" w:hanging=\"360\"/></w:pPr></w:lvl>",
                    text(l),
                    360 * (l as u32 + 1)
                )
            })
            .collect()
    };
    let mut nums = String::from("<w:num w:numId=\"1\"><w:abstractNumId w:val=\"0\"/></w:num>");
    let mut seen = Vec::new();
    for b in blocks {
        let (Kind::Item, Some(start)) = (b.kind, b.number) else { continue };
        if seen.contains(&b.list) {
            continue;
        }
        seen.push(b.list);
        nums.push_str(&format!(
            "<w:num w:numId=\"{}\"><w:abstractNumId w:val=\"1\"/><w:lvlOverride w:ilvl=\"{}\"><w:startOverride w:val=\"{start}\"/></w:lvlOverride></w:num>",
            b.list + 2,
            b.level.min(MAX_LIST_LEVEL)
        ));
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:numbering xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:abstractNum w:abstractNumId=\"0\"><w:multiLevelType w:val=\"hybridMultilevel\"/>{}</w:abstractNum><w:abstractNum w:abstractNumId=\"1\"><w:multiLevelType w:val=\"hybridMultilevel\"/>{}</w:abstractNum>{nums}</w:numbering>",
        levels("bullet", &|_| "•".into()),
        levels("decimal", &|l| format!("%{}.", l + 1)),
    )
}

pub fn build_docx(blocks: &[Block]) -> Result<Vec<u8>> {
    build_docx_parts(&docx_body(blocks), Some(&docx_numbering(blocks)))
}

// ---------- PDF ----------

const PAGE_W: f32 = 595.28;
const PAGE_H: f32 = 841.89;
const MARGIN: f32 = 56.7;
const BODY_SIZE: f32 = 11.0;
const INDENT: f32 = 18.0;

struct Fonts {
    /// Zwykła, pogrubiona, kursywa, pogrubiona kursywa.
    parsed: Vec<ParsedFont>,
}

impl Fonts {
    fn load(dir: &Path) -> Result<Self> {
        let mut parsed = Vec::new();
        for name in ["Inter-Regular", "Inter-Bold", "Inter-Italic", "Inter-BoldItalic"] {
            let path = dir.join(format!("{name}.ttf"));
            let data = std::fs::read(&path).map_err(|e| anyhow!("Nie można wczytać czcionki {}: {e}", path.display()))?;
            parsed.push(
                ParsedFont::from_bytes(&data, 0, &mut Vec::new()).ok_or_else(|| anyhow!("Nie można sparsować czcionki {name}"))?,
            );
        }
        Ok(Self { parsed })
    }

    /// Szerokość tekstu w punktach.
    fn width(&self, style: usize, size: f32, text: &str) -> f32 {
        let font = &self.parsed[style];
        let units: u32 = text
            .chars()
            .map(|c| font.get_horizontal_advance(font.lookup_glyph_index(c as u32).unwrap_or(0)) as u32)
            .sum();
        units as f32 * size / font.font_metrics.units_per_em as f32
    }
}

/// Kawałek tekstu w jednym stylu, od pozycji `x` w linii.
#[derive(Clone, Debug, PartialEq)]
struct Piece {
    x: f32,
    width: f32,
    style: usize,
    underline: bool,
    text: String,
}

/// Dzieli tekst z formatowaniem na linie nie szersze niż `max`. Słowo dłuższe od linii jest dzielone.
fn wrap(fonts: &Fonts, runs: &[Run], size: f32, all_bold: bool, max: f32) -> Vec<Vec<Piece>> {
    let mut lines: Vec<Vec<Piece>> = Vec::new();
    let mut line: Vec<Piece> = Vec::new();
    // Słowo może zmieniać styl w środku, więc składa się z kawałków.
    let mut word: Vec<(usize, bool, char)> = Vec::new();

    fn end(line: &[Piece]) -> f32 {
        line.last().map_or(0.0, |p| p.x + p.width)
    }
    fn push(fonts: &Fonts, line: &mut Vec<Piece>, size: f32, (style, underline, c): (usize, bool, char)) {
        match line.last_mut() {
            Some(p) if p.style == style && p.underline == underline => {
                p.text.push(c);
                p.width += fonts.width(style, size, c.encode_utf8(&mut [0; 4]));
            }
            _ => {
                let x = end(line);
                let text = c.to_string();
                let width = fonts.width(style, size, &text);
                line.push(Piece { x, width, style, underline, text });
            }
        }
    }
    fn trim_end(fonts: &Fonts, line: &mut Vec<Piece>, size: f32) {
        while let Some(p) = line.last_mut() {
            p.text.truncate(p.text.trim_end_matches(' ').len());
            if !p.text.is_empty() {
                p.width = fonts.width(p.style, size, &p.text);
                break;
            }
            line.pop();
        }
    }
    let flush = |line: &mut Vec<Piece>, lines: &mut Vec<Vec<Piece>>, word: &mut Vec<(usize, bool, char)>| {
        let width: f32 = word.iter().map(|(s, _, c)| fonts.width(*s, size, c.encode_utf8(&mut [0; 4]))).sum();
        if !line.is_empty() && end(line) + width > max {
            trim_end(fonts, line, size);
            lines.push(std::mem::take(line));
        }
        for ch in word.drain(..) {
            let w = fonts.width(ch.0, size, ch.2.encode_utf8(&mut [0; 4]));
            if !line.is_empty() && end(line) + w > max {
                lines.push(std::mem::take(line));
            }
            push(fonts, line, size, ch);
        }
    };

    for run in runs {
        let style = (run.bold || all_bold) as usize + 2 * run.italic as usize;
        for c in run.text.chars() {
            match c {
                '\n' => {
                    flush(&mut line, &mut lines, &mut word);
                    trim_end(fonts, &mut line, size);
                    lines.push(std::mem::take(&mut line));
                }
                // Spacja na początku zawiniętej linii znika.
                ' ' | '\t' => {
                    flush(&mut line, &mut lines, &mut word);
                    if !line.is_empty() {
                        push(fonts, &mut line, size, (style, run.underline, ' '));
                    }
                }
                c if c.is_control() => {}
                c => word.push((style, run.underline, c)),
            }
        }
    }
    flush(&mut line, &mut lines, &mut word);
    trim_end(fonts, &mut line, size);
    lines.push(line);
    lines
}

/// Linia na stronie: wysokość od dołu, rozmiar pisma i kawałki tekstu.
#[derive(Debug)]
struct Placed {
    y: f32,
    size: f32,
    pieces: Vec<Piece>,
}

fn layout(fonts: &Fonts, blocks: &[Block]) -> Vec<Vec<Placed>> {
    let top = PAGE_H - MARGIN - BODY_SIZE;
    let mut pages = vec![Vec::new()];
    let mut y = top;
    for (i, b) in blocks.iter().enumerate() {
        let (size, before, after) = match b.kind {
            Kind::Heading if b.level <= 1 => (17.0, 10.0, 5.0),
            Kind::Heading => (13.5, 8.0, 4.0),
            Kind::Paragraph => (BODY_SIZE, 0.0, 6.0),
            Kind::Item => (BODY_SIZE, 0.0, if blocks.get(i + 1).is_some_and(|n| n.kind == Kind::Item) { 2.0 } else { 6.0 }),
        };
        let height = size * 1.4;
        let indent = match b.kind {
            Kind::Item => INDENT * (b.level.min(MAX_LIST_LEVEL) as f32 + 1.0),
            Kind::Paragraph => INDENT * b.level.min(MAX_LIST_LEVEL) as f32,
            Kind::Heading => 0.0,
        };
        let lines = wrap(fonts, &b.runs, size, b.kind == Kind::Heading, PAGE_W - 2.0 * MARGIN - indent);
        if y < top {
            y -= before;
        }
        // Nagłówek nie zostaje sam na dole strony.
        let needed = if b.kind == Kind::Heading { height * lines.len() as f32 + BODY_SIZE * 1.4 } else { 0.0 };
        if y < top && y - needed < MARGIN {
            pages.push(Vec::new());
            y = top;
        }
        for (n, mut pieces) in lines.into_iter().enumerate() {
            if y < MARGIN {
                pages.push(Vec::new());
                y = top;
            }
            for p in &mut pieces {
                p.x += MARGIN + indent;
            }
            if n == 0 && b.kind == Kind::Item {
                let text = b.number.map_or("•".to_string(), |n| format!("{n}."));
                let width = fonts.width(0, size, &text);
                // Długi numer (np. „100.”) wchodzi w lewy margines zamiast na tekst.
                pieces.insert(0, Piece { x: MARGIN + indent - width.max(INDENT - 6.0) - 6.0, width, style: 0, underline: false, text });
            }
            if !pieces.is_empty() {
                pages.last_mut().expect("zawsze jest strona").push(Placed { y, size, pieces });
            }
            y -= height;
        }
        y -= after;
    }
    if pages.len() > 1 && pages.last().is_some_and(|p| p.is_empty()) {
        pages.pop();
    }
    pages
}

pub fn build_pdf(blocks: &[Block], fonts_dir: &Path) -> Result<Vec<u8>> {
    let fonts = Fonts::load(fonts_dir)?;
    let mut doc = PdfDocument::new("SiloWhisper");
    let ids: Vec<FontId> = fonts.parsed.iter().map(|f| doc.add_font(f)).collect();
    let point = |x: f32, y: f32| Point { x: Pt(x), y: Pt(y) };
    let pages = layout(&fonts, blocks)
        .into_iter()
        .map(|lines| {
            let mut ops = Vec::new();
            for Placed { y, size, pieces } in lines {
                for p in pieces {
                    if p.underline {
                        let line = |x| LinePoint { p: point(x, y - size * 0.14), bezier: false };
                        ops.push(Op::SetOutlineThickness { pt: Pt(size * 0.06) });
                        ops.push(Op::DrawLine { line: Line { points: vec![line(p.x), line(p.x + p.width)], is_closed: false } });
                    }
                    ops.extend([
                        Op::StartTextSection,
                        Op::SetTextCursor { pos: point(p.x, y) },
                        Op::SetFont { font: PdfFontHandle::External(ids[p.style].clone()), size: Pt(size) },
                        Op::ShowText { items: vec![TextItem::Text(p.text)] },
                        Op::EndTextSection,
                    ]);
                }
            }
            PdfPage::new(Pt(PAGE_W).into(), Pt(PAGE_H).into(), ops)
        })
        .collect();
    doc.with_pages(pages);
    Ok(doc.save(&PdfSaveOptions::default(), &mut Vec::new()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    fn fonts_dir() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/fonts")
    }

    fn run(text: &str) -> Run {
        Run { text: text.into(), ..Default::default() }
    }

    fn block(kind: Kind, level: u8, runs: Vec<Run>) -> Block {
        Block { kind, level, number: None, list: 0, runs }
    }

    fn text_of(line: &[Piece]) -> String {
        line.iter().map(|p| p.text.as_str()).collect()
    }

    fn part(docx: &[u8], name: &str) -> String {
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(docx)).unwrap();
        let mut s = String::new();
        zip.by_name(name).unwrap().read_to_string(&mut s).unwrap();
        s
    }

    #[test]
    fn wrapping_keeps_every_word_and_fits() {
        let fonts = Fonts::load(&fonts_dir()).unwrap();
        let long = "Zażółć gęślą jaźń i jeszcze kilka słów ".repeat(12);
        let runs = [run("Początek "), Run { bold: true, ..run(&long) }, Run { italic: true, underline: true, ..run("sklejone") }, run(", koniec")];
        let lines = wrap(&fonts, &runs, BODY_SIZE, false, 300.0);
        assert!(lines.len() > 5);
        for l in &lines {
            let last = l.last().unwrap();
            assert!(last.x + last.width <= 300.0, "{l:?}");
            assert!(!text_of(l).starts_with(' ') && !text_of(l).ends_with(' '));
        }
        let joined = lines.iter().map(|l| text_of(l)).collect::<Vec<_>>().join(" ");
        assert_eq!(joined, format!("Początek {}sklejone, koniec", long));
    }

    #[test]
    fn a_word_longer_than_the_line_is_split_without_loss() {
        let fonts = Fonts::load(&fonts_dir()).unwrap();
        let word = "https://przyklad.pl/".repeat(20);
        let lines = wrap(&fonts, &[run(&word)], BODY_SIZE, false, 200.0);
        assert_eq!(lines.iter().map(|l| text_of(l)).collect::<String>(), word);
        assert!(lines.iter().all(|l| l.last().unwrap().x + l.last().unwrap().width <= 200.0));
    }

    #[test]
    fn line_breaks_and_empty_paragraphs() {
        let fonts = Fonts::load(&fonts_dir()).unwrap();
        let lines = wrap(&fonts, &[run("a\n\nb")], BODY_SIZE, false, 200.0);
        assert_eq!(lines.iter().map(|l| text_of(l)).collect::<Vec<_>>(), ["a", "", "b"]);
        assert_eq!(wrap(&fonts, &[], BODY_SIZE, false, 200.0).len(), 1);
    }

    #[test]
    fn pages_hold_everything_and_headings_stay_with_text() {
        let fonts = Fonts::load(&fonts_dir()).unwrap();
        for n in 1..90 {
            let mut blocks = vec![block(Kind::Paragraph, 0, vec![run("tekst")]); n];
            blocks.push(block(Kind::Heading, 1, vec![run("Nagłówek")]));
            blocks.push(block(Kind::Paragraph, 0, vec![run("pod nagłówkiem")]));
            let pages = layout(&fonts, &blocks);
            let page = |t: &str| pages.iter().position(|p| p.iter().any(|l| text_of(&l.pieces) == t)).unwrap();
            assert_eq!(page("Nagłówek"), page("pod nagłówkiem"), "{n}");
            assert_eq!(pages.iter().flatten().filter(|l| text_of(&l.pieces) == "tekst").count(), n);
            assert!(pages.iter().all(|p| !p.is_empty()));
            assert!(pages.iter().flatten().all(|l| l.y >= MARGIN && l.y <= PAGE_H - MARGIN));
        }
    }

    #[test]
    fn docx_has_headings_marks_and_separate_numbering() {
        let item = |list, number, text| Block { number, list, ..block(Kind::Item, 0, vec![run(text)]) };
        let docx = build_docx(&[
            block(Kind::Heading, 1, vec![run("Tytuł & <x>")]),
            block(Kind::Paragraph, 0, vec![Run { bold: true, italic: true, underline: true, ..run("a\nb") }]),
            item(0, None, "punkt"),
            item(1, Some(1), "jeden"),
            item(1, Some(2), "dwa"),
            item(2, Some(5), "pięć"),
        ])
        .unwrap();
        let doc = part(&docx, "word/document.xml");
        assert!(doc.contains("<w:pStyle w:val=\"Heading1\"/>") && doc.contains("Tytuł &amp; &lt;x&gt;"));
        assert!(doc.contains("<w:b/><w:i/><w:u w:val=\"single\"/>") && doc.contains("<w:br/>"));
        let numbering = part(&docx, "word/numbering.xml");
        assert_eq!(numbering.matches("<w:num ").count(), 3);
        assert!(numbering.contains("<w:startOverride w:val=\"5\"/>"));
        assert!(part(&docx, "word/styles.xml").contains("w:styleId=\"Heading2\""));
        assert!(part(&docx, "[Content_Types].xml").contains("numbering.xml"));
        assert!(part(&docx, "word/_rels/document.xml.rels").contains("numbering.xml"));
    }

    /// Zapisuje przykładowe pliki do obejrzenia: NOTE_OUT=/katalog cargo test write_sample_note -- --ignored
    #[test]
    #[ignore]
    fn write_sample_note() {
        let dir = PathBuf::from(std::env::var("NOTE_OUT").expect("NOTE_OUT"));
        let item = |level, list, number, text: &str| Block { level, number, list, ..block(Kind::Item, level, vec![run(text)]) };
        let blocks = [
            block(Kind::Heading, 1, vec![run("Spotkanie w sprawie strony")]),
            block(Kind::Paragraph, 0, vec![
                run("Anna pokaże "), Run { bold: true, ..run("projekt strony") }, run(" klientowi "),
                Run { italic: true, ..run("w środę") }, run(". "), Run { underline: true, ..run("Termin: 15 stycznia") }, run(", "),
                Run { bold: true, italic: true, underline: true, ..run("zażółć gęślą jaźń") }, run(". Dłuższe zdanie, które musi przejść do drugiej linii, żeby było widać zawijanie."),
            ]),
            block(Kind::Heading, 2, vec![run("Zadania")]),
            item(0, 0, None, "Poprawa wersji na telefon"),
            item(1, 0, None, "Menu i stopka"),
            item(0, 0, None, "Teksty i zdjęcia od Piotra, najpóźniej we wtorek, bo potem zostaje już tylko tydzień na testy całej strony"),
            item(0, 1, Some(1), "Pierwszy krok"),
            item(0, 1, Some(2), "Drugi krok"),
            block(Kind::Paragraph, 0, vec![run("Linia pierwsza\nlinia druga")]),
        ];
        std::fs::write(dir.join("notatka.pdf"), build_pdf(&blocks, &fonts_dir()).unwrap()).unwrap();
        std::fs::write(dir.join("notatka.docx"), build_docx(&blocks).unwrap()).unwrap();
    }
}
