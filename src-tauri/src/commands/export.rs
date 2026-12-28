use crate::commands::transcribe::{TranscriptSegment, TranscriptWord};
use anyhow::{anyhow, Result};
use std::fs;
use std::path::PathBuf;
use tauri::AppHandle;
use tauri_plugin_dialog::DialogExt;

fn format_timestamp(ms: u64, decimal_sep: char) -> String {
    let total_secs = ms / 1000;
    let millis = ms % 1000;
    let hours = total_secs / 3600;
    let minutes = (total_secs % 3600) / 60;
    let seconds = total_secs % 60;
    format!(
        "{:02}:{:02}:{:02}{}{:03}",
        hours, minutes, seconds, decimal_sep, millis
    )
}

/// Najdłuższy napis: dwie linie po około 42 znaki.
const MAX_CUE_CHARS: usize = 84;
/// Po końcu zdania zaczynamy nowy napis, jeśli bieżący ma już tyle znaków.
const SENTENCE_BREAK_CHARS: usize = 42;

struct Cue {
    start_ms: u64,
    end_ms: u64,
    text: String,
}

/// Po dłuższej przerwie między słowami zaczynamy nowy napis, żeby stary nie wisiał w ciszy.
const PAUSE_BREAK_MS: u64 = 1000;

/// Docelowa długość napisu dla pozostałych słów: tyle napisów, ile trzeba przy MAX_CUE_CHARS,
/// i po równo między nimi.
fn even_cue_chars(words: &[TranscriptWord]) -> usize {
    let rest: usize = words.iter().map(|w| w.text.chars().count() + 1).sum::<usize>().saturating_sub(1);
    let cues = rest.div_ceil(MAX_CUE_CHARS).max(1);
    rest.div_ceil(cues).clamp(1, MAX_CUE_CHARS)
}

/// Dzieli długie segmenty i segmenty z pauzą na krótsze napisy według czasów słów.
/// Krótkie segmenty bez pauzy i segmenty bez słów zostają bez zmian.
fn subtitle_cues(segments: &[TranscriptSegment]) -> Vec<Cue> {
    let mut cues = Vec::new();
    for seg in segments {
        let text = seg.text.trim();
        let has_pause = seg.words.windows(2).any(|p| p[1].start_ms.saturating_sub(p[0].end_ms) > PAUSE_BREAK_MS);
        if seg.words.is_empty() || (text.chars().count() <= MAX_CUE_CHARS && !has_pause) {
            cues.push(Cue { start_ms: seg.start_ms, end_ms: seg.end_ms, text: text.to_string() });
            continue;
        }

        let first_idx = cues.len();
        let mut cur = String::new();
        let mut cur_start = 0;
        let mut cur_end = 0;
        // Długość napisu, do której dzielimy: reszta fragmentu po równo, najwyżej MAX_CUE_CHARS,
        // żeby z końca zdania nie zostawało samotne słowo w osobnym napisie.
        let mut target = MAX_CUE_CHARS;
        for (i, w) in seg.words.iter().enumerate() {
            let len = cur.chars().count();
            if !cur.is_empty() && len + 1 + w.text.chars().count() > target {
                cues.push(Cue { start_ms: cur_start, end_ms: cur_end, text: std::mem::take(&mut cur) });
            }
            if !cur.is_empty() && w.start_ms.saturating_sub(cur_end) > PAUSE_BREAK_MS {
                cues.push(Cue { start_ms: cur_start, end_ms: cur_end, text: std::mem::take(&mut cur) });
            }
            if cur.is_empty() {
                cur_start = w.start_ms;
                target = even_cue_chars(&seg.words[i..]);
            } else {
                cur.push(' ');
            }
            cur.push_str(&w.text);
            cur_end = w.end_ms;
            let ends_sentence = w.text.ends_with(['.', '?', '!', '…']);
            if ends_sentence && cur.chars().count() >= SENTENCE_BREAK_CHARS {
                cues.push(Cue { start_ms: cur_start, end_ms: cur_end, text: std::mem::take(&mut cur) });
            }
        }
        if !cur.is_empty() {
            cues.push(Cue { start_ms: cur_start, end_ms: cur_end, text: cur });
        }

        // Pierwszy i ostatni napis obejmują cały segment, żeby nie zgubić jego krańców.
        if let Some(first) = cues.get_mut(first_idx) {
            first.start_ms = seg.start_ms.min(first.start_ms);
        }
        if let Some(last) = cues.last_mut() {
            last.end_ms = seg.end_ms.max(last.end_ms);
        }
        // Napis o zerowej długości dociągamy do początku następnego.
        for i in first_idx..cues.len() {
            if cues[i].end_ms <= cues[i].start_ms {
                let next = cues.get(i + 1).map_or(seg.end_ms, |c| c.start_ms);
                cues[i].end_ms = next.max(cues[i].start_ms + 1);
            }
        }
    }
    cues
}

/// Nazwa mówcy do napisów: podana przez użytkownika albo „#<numer od 1>”, gdy brak lub pusta.
fn speaker_name(names: &[String], id: u32) -> String {
    names
        .get(id as usize)
        .map(|n| n.trim())
        .filter(|n| !n.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| format!("#{}", id + 1))
}

/// Napisy z etykietą mówcy, ułożone według czasu. Segmenty dwóch ścieżek (mikrofon i system)
/// nachodzą na siebie, więc napisy układamy po czasie dopiero po podziale segmentów.
/// Napis dostaje „Nazwa: ”, gdy jego mówca różni się od mówcy poprzedniego napisu
/// (także po napisie bez mówcy). Napisy bez mówcy: bez etykiety.
fn labeled_cues(segments: &[TranscriptSegment], names: &[String]) -> Vec<Cue> {
    let mut all: Vec<(Cue, Option<u32>)> = Vec::new();
    for seg in segments {
        // Segment bez tekstu nie daje napisu (ani pustej etykiety „Mówca:”).
        if seg.text.trim().is_empty() {
            continue;
        }
        all.extend(subtitle_cues(std::slice::from_ref(seg)).into_iter().map(|c| (c, seg.speaker)));
    }
    // Sortowanie stabilne: przy równym początku zostaje kolejność segmentów.
    all.sort_by_key(|(c, _)| c.start_ms);

    let mut prev: Option<u32> = None;
    let mut out = Vec::with_capacity(all.len());
    for (mut cue, speaker) in all {
        if let Some(id) = speaker {
            if prev != Some(id) {
                cue.text = format!("{}: {}", speaker_name(names, id), cue.text);
            }
        }
        prev = speaker;
        out.push(cue);
    }
    out
}

pub(crate) fn build_srt(segments: &[TranscriptSegment], names: &[String]) -> String {
    let mut out = String::new();
    for (idx, cue) in labeled_cues(segments, names).iter().enumerate() {
        out.push_str(&format!(
            "{}\n{} --> {}\n{}\n\n",
            idx + 1,
            format_timestamp(cue.start_ms, ','),
            format_timestamp(cue.end_ms, ','),
            cue.text
        ));
    }
    out
}

fn build_vtt(segments: &[TranscriptSegment], names: &[String]) -> String {
    let mut out = String::from("WEBVTT\n\n");
    for cue in labeled_cues(segments, names) {
        out.push_str(&format!(
            "{} --> {}\n{}\n\n",
            format_timestamp(cue.start_ms, '.'),
            format_timestamp(cue.end_ms, '.'),
            cue.text
        ));
    }
    out
}

#[tauri::command]
pub async fn export_txt(
    app: AppHandle,
    content: String,
    default_name: String,
) -> Result<String, String> {
    save_dialog_write(app, &default_name, "Tekst", "txt", content)
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn export_srt(
    app: AppHandle,
    segments: Vec<TranscriptSegment>,
    default_name: String,
    speaker_names: Option<Vec<String>>,
) -> Result<String, String> {
    let content = build_srt(&segments, &speaker_names.unwrap_or_default());
    save_dialog_write(app, &default_name, "SubRip Subtitle", "srt", content)
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn export_vtt(
    app: AppHandle,
    segments: Vec<TranscriptSegment>,
    default_name: String,
    speaker_names: Option<Vec<String>>,
) -> Result<String, String> {
    let content = build_vtt(&segments, &speaker_names.unwrap_or_default());
    save_dialog_write(app, &default_name, "WebVTT Subtitle", "vtt", content)
    .await
    .map_err(|e| e.to_string())
}

async fn save_dialog_write(
    app: AppHandle,
    default_name: &str,
        filter_name: &str,
        ext: &str,
        content: String,
) -> Result<String> {
    let path = app
    .dialog()
    .file()
    .set_file_name(default_name)
    .add_filter(filter_name, &[ext])
    .blocking_save_file()
    .ok_or_else(|| anyhow!("Anulowano zapis"))?;

    let path_buf: PathBuf = path
    .into_path()
    .map_err(|e| anyhow!("Nieprawidłowa ścieżka: {e}"))?;

    fs::write(&path_buf, content).map_err(|e| anyhow!("Nie można zapisać pliku: {e}"))?;

    Ok(path_buf.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::transcribe::TranscriptWord;

    fn seg(start_ms: u64, end_ms: u64, words: &[(&str, u64, u64)]) -> TranscriptSegment {
        let words: Vec<TranscriptWord> = words
            .iter()
            .map(|&(t, s, e)| TranscriptWord { start_ms: s, end_ms: e, text: t.to_string(), p: 1.0 })
            .collect();
        let text = words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ");
        TranscriptSegment { start_ms, end_ms, text, words, speaker: None, track: None }
    }

    fn long_segment() -> TranscriptSegment {
        // 30 słów po 5 znaków = 179 znaków, każde słowo 100 ms.
        let words: Vec<(String, u64, u64)> =
            (0..30).map(|i| (format!("sl{:03}", i), 1000 + i * 100, 1000 + i * 100 + 90)).collect();
        let refs: Vec<(&str, u64, u64)> = words.iter().map(|(t, s, e)| (t.as_str(), *s, *e)).collect();
        seg(900, 4100, &refs)
    }

    #[test]
    fn short_segment_stays_one_cue() {
        let s = seg(0, 2000, &[("Dzień", 0, 500), ("dobry.", 500, 1200)]);
        let c = subtitle_cues(&[s]);
        assert_eq!(c.len(), 1);
        assert_eq!((c[0].start_ms, c[0].end_ms, c[0].text.as_str()), (0, 2000, "Dzień dobry."));
    }

    #[test]
    fn long_pause_between_words_starts_a_new_cue() {
        // Krótki segment z pauzą 5,9 s w środku: napis nie może wisieć w ciszy.
        let s = seg(19_000, 28_000, &[("few", 19_640, 19_780), ("days.", 20_240, 20_570), ("And", 26_300, 26_300), ("an", 26_300, 26_500)]);
        let c = subtitle_cues(&[s]);
        let got: Vec<_> = c.iter().map(|c| (c.start_ms, c.end_ms, c.text.as_str())).collect();
        assert_eq!(got, [(19_000, 20_570, "few days."), (26_300, 28_000, "And an")]);
        // Przerwa równa 1 s albo krótsza nie dzieli.
        let s = seg(0, 2000, &[("raz", 0, 500), ("dwa", 1500, 2000)]);
        assert_eq!(subtitle_cues(&[s]).len(), 1);
    }

    #[test]
    fn long_segment_without_words_stays_one_cue() {
        let mut s = long_segment();
        s.words.clear();
        assert_eq!(subtitle_cues(&[s]).len(), 1);
    }

    #[test]
    fn long_segment_is_split_into_short_ordered_cues() {
        let s = long_segment();
        let c = subtitle_cues(&[s.clone()]);
        assert!(c.len() >= 3, "{}", c.len());
        assert!(c.iter().all(|c| c.text.chars().count() <= MAX_CUE_CHARS));
        assert!(c.iter().all(|c| c.start_ms < c.end_ms));
        assert!(c.windows(2).all(|p| p[0].start_ms <= p[1].start_ms));
        assert_eq!(c.first().unwrap().start_ms, 900);
        assert_eq!(c.last().unwrap().end_ms, 4100);
        let joined = c.iter().map(|c| c.text.as_str()).collect::<Vec<_>>().join(" ");
        assert_eq!(joined, s.text);
    }

    #[test]
    fn segment_slightly_over_limit_splits_evenly_without_orphan_words() {
        // 100 znaków bez kropek i pauz: dwa napisy po około 50, a nie 84 + samotne słowo.
        let words: Vec<(&str, u64, u64)> = (0..20).map(|i| ("słowo", i * 100, i * 100 + 90)).collect();
        let c = subtitle_cues(&[seg(0, 2000, &words)]);
        assert_eq!(c.len(), 2, "{:?}", c.iter().map(|c| &c.text).collect::<Vec<_>>());
        assert!(c.iter().all(|c| c.text.chars().count() >= 40), "{:?}", c.iter().map(|c| &c.text).collect::<Vec<_>>());
    }

    #[test]
    fn breaks_after_sentence_end_once_cue_is_long_enough() {
        let mut words = vec![("Pierwsze", 0, 100), ("zdanie", 100, 200), ("jest", 200, 300), ("dosyć", 300, 400),
                             ("długie", 400, 500), ("i", 500, 600), ("kończy", 600, 700), ("się.", 700, 800)];
        for i in 0..12 { words.push(("dalej", 800 + i * 100, 890 + i * 100)); }
        let c = subtitle_cues(&[seg(0, 2000, &words)]);
        assert!(c[0].text.ends_with("się."), "{}", c[0].text);
    }

    #[test]
    fn srt_numbers_cues_and_uses_comma() {
        let out = build_srt(&[long_segment()], &[]);
        assert!(out.starts_with("1\n00:00:00,900 --> "));
        assert!(out.contains("\n2\n"));
    }

    #[test]
    fn polish_letters_count_as_one_char() {
        // 84 znaki z „ż” zajmują więcej bajtów, ale mieszczą się w jednym napisie.
        let w: Vec<(&str, u64, u64)> = (0..14).map(|i| ("żółćę", i * 100, i * 100 + 90)).collect();
        let s = seg(0, 1400, &w);
        assert_eq!(s.text.chars().count(), 83);
        assert_eq!(subtitle_cues(&[s]).len(), 1);
    }

    #[test]
    fn speaker_labels_on_change_only() {
        let mut a = seg(0, 1000, &[]);
        a.text = "Dzień dobry.".into();
        a.speaker = Some(0);
        let mut b = seg(1000, 2000, &[]);
        b.text = "Co słychać?".into();
        b.speaker = Some(0);
        let mut c = seg(2000, 3000, &[]);
        c.text = "Dobrze.".into();
        c.speaker = Some(1);
        let mut d = seg(3000, 4000, &[]);
        d.text = "Muzyka".into();
        let mut e = seg(4000, 5000, &[]);
        e.text = "A ty?".into();
        e.speaker = Some(1);
        let names = vec!["Anna".to_string(), " ".to_string()];
        let c = labeled_cues(&[a, b, c, d, e], &names);
        let texts: Vec<&str> = c.iter().map(|c| c.text.as_str()).collect();
        assert_eq!(texts, ["Anna: Dzień dobry.", "Co słychać?", "#2: Dobrze.", "Muzyka", "#2: A ty?"]);
    }

    #[test]
    fn speaker_label_only_on_first_cue_of_long_segment() {
        let mut s = long_segment();
        s.speaker = Some(0);
        let c = labeled_cues(&[s], &["Jan".to_string()]);
        assert!(c.len() > 1);
        assert!(c[0].text.starts_with("Jan: "));
        assert!(!c[1].text.starts_with("Jan: "));
    }

    #[test]
    fn overlapping_tracks_are_ordered_by_time_and_relabeled() {
        // Mikrofon (mówca 0) mówi w środku długiej wypowiedzi z filmu (mówca 1).
        let mut sys = seg(0, 12_000, &[("Film", 0, 500), ("mówi.", 500, 1000), ("Dalej", 10_000, 10_500), ("mówi.", 10_500, 12_000)]);
        sys.speaker = Some(1);
        let mut mic = seg(4000, 6000, &[("Ja", 4000, 4500), ("też.", 4500, 6000)]);
        mic.speaker = Some(0);
        let names = vec!["Ja".to_string(), "System".to_string()];
        let c = labeled_cues(&[sys, mic], &names);
        let got: Vec<_> = c.iter().map(|c| (c.start_ms, c.text.as_str())).collect();
        assert_eq!(got, [(0, "System: Film mówi."), (4000, "Ja: Ja też."), (10_000, "System: Dalej mówi.")]);
        // Napisy SRT idą po kolei w czasie.
        assert!(c.windows(2).all(|p| p[0].start_ms <= p[1].start_ms));
    }

    #[test]
    fn empty_segment_gives_no_cue_and_keeps_label_for_next() {
        let mut a = seg(0, 1000, &[]);
        a.text = " ".into();
        a.speaker = Some(1);
        let mut b = seg(1000, 2000, &[]);
        b.text = "No właśnie.".into();
        b.speaker = Some(1);
        let c = labeled_cues(&[a, b], &[]);
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].text, "#2: No właśnie.");
    }
}
