use anyhow::{anyhow, Result};
use printpdf::*;
use std::fs::File;
use std::io::BufWriter;
use std::path::PathBuf;
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;

#[tauri::command]
pub async fn export_pdf(
    app: AppHandle,
    content: String,
    default_name: String,
) -> Result<String, String> {
    export_pdf_inner(app, content, default_name)
    .await
    .map_err(|e| e.to_string())
}

async fn export_pdf_inner(
    app: AppHandle,
    content: String,
    default_name: String,
) -> Result<String> {
    let path = app
    .dialog()
    .file()
    .set_file_name(&default_name)
    .add_filter("PDF", &["pdf"])
    .blocking_save_file()
    .ok_or_else(|| anyhow!("Anulowano zapis"))?;

    let path_buf: PathBuf = path
    .into_path()
    .map_err(|e| anyhow!("Nieprawidłowa ścieżka: {e}"))?;

    let font_path = app
    .path()
    .resource_dir()
    .map_err(|e| anyhow!("Brak resource_dir: {e}"))?
    .join("resources/fonts/Inter-Regular.ttf");

    let font_data = std::fs::read(&font_path)
    .map_err(|e| anyhow!("Nie można wczytać czcionki {}: {e}", font_path.display()))?;

    generate_pdf(&content, &font_data, &path_buf)?;

    Ok(path_buf.display().to_string())
}

const PAGE_WIDTH_MM: f32 = 210.0;
const PAGE_HEIGHT_MM: f32 = 297.0;
const FONT_SIZE: f32 = 11.0;
const LINE_HEIGHT: f32 = 5.5;
const PARAGRAPH_GAP: f32 = LINE_HEIGHT * 0.3;
const MARGIN_LEFT: f32 = 20.0;
const MARGIN_TOP: f32 = 270.0;
const MARGIN_BOTTOM: f32 = 20.0;
const MAX_WIDTH_MM: f32 = 170.0;
/// Linia, od której zaczynają się statystyki na końcu tekstu (`src/lib/statsText.ts`).
const STATS_SEPARATOR: &str = "---";

/// Rozkłada tekst na strony: dla każdej linii jej wysokość na stronie i treść.
/// Statystyki na końcu (od ostatniej linii „---”) zostają w całości na jednej stronie, jeśli się na niej mieszczą.
fn paginate(content: &str) -> Vec<Vec<(f32, String)>> {
    let paragraphs: Vec<Vec<String>> = content.split('\n').map(|p| wrap_text(p, FONT_SIZE, MAX_WIDTH_MM)).collect();
    let stats_start = content.split('\n').collect::<Vec<_>>().iter().rposition(|p| *p == STATS_SEPARATOR);

    let mut pages = Vec::new();
    let mut page: Vec<(f32, String)> = Vec::new();
    let mut y = MARGIN_TOP;
    for (i, lines) in paragraphs.iter().enumerate() {
        if stats_start == Some(i) && !page.is_empty() {
            let height = height_to_last_line(&paragraphs[i..]);
            if y - height < MARGIN_BOTTOM && MARGIN_TOP - height >= MARGIN_BOTTOM {
                pages.push(std::mem::take(&mut page));
                y = MARGIN_TOP;
            }
        }
        for line in lines {
            // Jeśli zabraknie miejsca na obecnej stronie, zapisz ją i zacznij nową
            if y < MARGIN_BOTTOM {
                pages.push(std::mem::take(&mut page));
                y = MARGIN_TOP;
                // Pomijamy puste linie tuż po przejściu na nową stronę
                if line.is_empty() {
                    continue;
                }
            }
            if !line.is_empty() {
                page.push((y, line.clone()));
            }
            y -= LINE_HEIGHT;
        }
        y -= PARAGRAPH_GAP;
    }
    // Ostatnia strona (lub pusta, jeśli dokument nie miał tekstu)
    if !page.is_empty() || pages.is_empty() {
        pages.push(page);
    }
    pages
}

/// Odległość od pierwszej do ostatniej niepustej linii akapitów.
fn height_to_last_line(paragraphs: &[Vec<String>]) -> f32 {
    let (mut offset, mut last) = (0.0, 0.0);
    for lines in paragraphs {
        for line in lines {
            if !line.is_empty() {
                last = offset;
            }
            offset += LINE_HEIGHT;
        }
        offset += PARAGRAPH_GAP;
    }
    last
}

fn generate_pdf(content: &str, font_data: &[u8], out_path: &PathBuf) -> Result<()> {
    let mut doc = PdfDocument::new("Transkrypcja");

    let mut font_warnings = Vec::new();
    let font = ParsedFont::from_bytes(font_data, 0, &mut font_warnings)
        .ok_or_else(|| anyhow!("Nie można sparsować czcionki"))?;
    let font_id = doc.add_font(&font);

    let pages = paginate(content)
        .into_iter()
        .map(|lines| {
            let ops = lines.into_iter().flat_map(|(y, line)| {
                [
                    Op::StartTextSection,
                    Op::SetTextCursor { pos: Point { x: Mm(MARGIN_LEFT).into(), y: Mm(y).into() } },
                    Op::SetFont { font: PdfFontHandle::External(font_id.clone()), size: Pt(FONT_SIZE) },
                    Op::ShowText { items: vec![TextItem::Text(line)] },
                    Op::EndTextSection,
                ]
            });
            PdfPage::new(Mm(PAGE_WIDTH_MM), Mm(PAGE_HEIGHT_MM), ops.collect())
        })
        .collect();
    doc.with_pages(pages);

    let file = File::create(out_path)?;
    let mut writer = BufWriter::new(file);
    let mut warnings = Vec::new();
    let pdf_bytes = doc.save(&PdfSaveOptions::default(), &mut warnings);
    std::io::Write::write_all(&mut writer, &pdf_bytes)?;

    Ok(())
}

fn wrap_text(text: &str, size: f32, max_width_mm: f32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    let char_width_mm = size * 0.5 / 2.835;

    for word in text.split_whitespace() {
        let word_len = word.chars().count() as f32 * char_width_mm;
        let current_len = current.chars().count() as f32 * char_width_mm;

        if current_len + word_len > max_width_mm && !current.is_empty() {
            lines.push(current.trim().to_string());
            current = String::new();
        }
        if !current.is_empty() {
            current.push(' ');
        }
        current.push_str(word);
    }

    if !current.is_empty() {
        lines.push(current.trim().to_string());
    }

    if lines.is_empty() {
        lines.push(String::new());
    }

    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    const STATS: &str = "---\nStatystyki\n\nCzas: 1:00\nMowa: 0:50\n\nSłowa: budżet (3)\n";

    fn doc(lines: usize) -> String {
        format!("{}\n\n{STATS}", vec!["tekst"; lines].join("\n"))
    }

    fn page_of(pages: &[Vec<(f32, String)>], text: &str) -> usize {
        pages.iter().position(|p| p.iter().any(|(_, l)| l == text)).unwrap()
    }

    /// Litery języków z listy nagrania (`src/lib/languages.ts`): czcionka PDF ma każdą z nich.
    #[test]
    fn pdf_font_covers_every_listed_language() {
        let font_path = concat!(env!("CARGO_MANIFEST_DIR"), "/resources/fonts/Inter-Regular.ttf");
        let font = ParsedFont::from_bytes(&std::fs::read(font_path).unwrap(), 0, &mut Vec::new()).unwrap();
        let letters = "ąćęłńóśźż äöüßẞ áéíñú¿¡ àâæçèêëîïôœùûÿ«» ìò ãõ ĳ ěščřžýůďťň ľĺŕ ґєіїабвгджзийклмнопрстуфхцчшщьюя ășț őű åøæ ğış";
        for c in letters.chars().filter(|c| !c.is_whitespace()).flat_map(|c| c.to_uppercase().chain([c])) {
            assert!(font.lookup_glyph_index(c as u32).is_some_and(|g| g != 0), "{c}");
        }
        assert!(font.lookup_glyph_index('İ' as u32).is_some_and(|g| g != 0));
    }

    #[test]
    fn stats_stay_on_one_page_wherever_the_text_ends() {
        for lines in 1..120 {
            let pages = paginate(&doc(lines));
            assert_eq!(page_of(&pages, "---"), page_of(&pages, "Słowa: budżet (3)"), "{lines} linii");
            assert!(pages.iter().all(|p| !p.is_empty()), "{lines} linii: pusta strona");
            assert!(pages.iter().flatten().all(|(y, _)| (MARGIN_BOTTOM..=MARGIN_TOP).contains(y)));
            assert_eq!(pages.iter().flatten().filter(|(_, l)| l == "tekst").count(), lines);
        }
    }

    #[test]
    fn short_text_keeps_stats_on_the_same_page() {
        assert_eq!(paginate(&doc(5)).len(), 1);
    }

    #[test]
    fn stats_longer_than_a_page_follow_the_text() {
        let pages = paginate(&format!("tekst\n\n---\n{}", vec!["mówca"; 100].join("\n")));
        assert_eq!(page_of(&pages, "tekst"), page_of(&pages, "---"));
        assert_eq!(pages.iter().flatten().filter(|(_, l)| l == "mówca").count(), 100);
    }

    #[test]
    fn empty_text_gives_one_page() {
        assert_eq!(paginate("").len(), 1);
    }
}
