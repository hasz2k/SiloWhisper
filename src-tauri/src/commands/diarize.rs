//! Rozpoznawanie mówców (diaryzacja) przez sherpa-onnx: model segmentacji pyannote 3.0
//! i model głosu 3D-Speaker ERes2Net. Wynik łączymy ze słowami transkrypcji.
//!
//! Funkcja Pro: w wersji darmowej ma działać jako podgląd pierwszych minut nagrania
//! po 3 pełnych użyciach (patrz `usage.rs`); do startu sprzedaży działa bez limitu.

use crate::commands::model::AVAILABLE_DIARIZATION_MODELS;
use crate::commands::transcribe::{TranscriptSegment, TranscriptWord};
use crate::commands::usage::Grant;
use anyhow::{anyhow, Result};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tauri::AppHandle;
use tauri_plugin_shell::process::CommandEvent;
use tauri_plugin_shell::ShellExt;

/// Nazwa sidecara (`externalBin` w tauri.conf.json, budowany przez scripts/build-diarize.sh).
/// Osobny proces, bo gotowe biblioteki sherpa-onnx gryzą się z whisper.cpp w jednym pliku.
pub const SIDECAR_NAME: &str = "ai-transkrypt-diarize";

/// Jak różne głosy łączyć w jedną osobę, gdy użytkownik nie podał liczby mówców (więcej = mniej osób).
/// Pomiar 2026-12-24, próg 0,5 → 0,8: rozmowa z reklamą i muzyką 11 → 5 mówców, cztery różne głosy 8 → 5,
/// jedna osoba nadal 1. Przy 0,9 w pierwszym nagraniu łączyły się dwa główne głosy.
const CLUSTER_THRESHOLD: f32 = 0.8;

/// Fragment nagrania przypisany jednemu mówcy (czasy w ms).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpeakerTurn {
    pub start_ms: u64,
    pub end_ms: u64,
    pub speaker: u32,
}

/// Ile ms od najbliższej wypowiedzi wolno szukać mówcy dla słowa, które nie trafiło w żadną.
pub const NEAREST_MAX_MS: u64 = 1000;

/// Wersja darmowa: rozpoznawanie mówców obejmuje tyle początkowych sekund nagrania (podgląd funkcji Pro).
pub const FREE_LIMIT_SECS: u64 = 180;

/// Limit nagrania objętego diaryzacją w ms: przy podglądzie `FREE_LIMIT_SECS`, przy pełnym użyciu brak.
pub fn limit_ms(grant: Grant) -> Option<u64> {
    (grant == Grant::Preview).then_some(FREE_LIMIT_SECS * 1000)
}

/// Czy wynik zużywa pełne użycie: tylko pełne rozpoznanie nagrania dłuższego niż podgląd.
pub fn counts_as_full_use(grant: Grant, audio_ms: u64) -> bool {
    grant == Grant::Full && audio_ms > FREE_LIMIT_SECS * 1000
}

/// Ścieżki obu modeli (segmentacja, głos) w katalogu modeli; `None`, gdy któregoś brakuje lub jest uszkodzony.
pub fn model_paths(models_dir: &Path) -> Option<(PathBuf, PathBuf)> {
    let mut paths = AVAILABLE_DIARIZATION_MODELS.iter().map(|spec| {
        let p = models_dir.join(spec.filename);
        crate::commands::model::is_model_file_valid(&p, spec).then_some(p)
    });
    let seg = paths.next()??;
    let emb = paths.next()??;
    Some((seg, emb))
}

/// Jeden wiersz wyjścia sidecara.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidecarLine {
    /// `P <procent>`
    Progress(u8),
    /// `T <start_ms> <end_ms> <mówca>`
    Turn(SpeakerTurn),
    /// `DONE <liczba mówców>`
    Done(u32),
}

/// Rozbiera wiersz wyjścia sidecara (bez końcowego \n; spacje na brzegach ignorowane).
/// Nieznany lub uszkodzony wiersz: `None`. Procent powyżej 100 przycinamy do 100.
pub fn parse_line(line: &str) -> Option<SidecarLine> {
    let mut it = line.split_whitespace();
    match it.next() {
        Some("P") => {
            if let Some(v) = it.next().and_then(|s| s.parse::<u32>().ok()) {
                if it.next().is_none() {
                    return Some(SidecarLine::Progress((v.min(100)) as u8));
                }
            }
            None
        }
        Some("T") => {
            let (start_s, end_s, speaker_s) = match (it.next(), it.next(), it.next()) {
                (Some(s), Some(e), Some(sp)) => (s.parse::<u64>().ok(), e.parse::<u64>().ok(), sp.parse::<u32>().ok()),
                _ => return None,
            };
            if let (Some(start_ms), Some(end_ms), Some(speaker)) = (start_s, end_s, speaker_s) {
                if it.next().is_none() {
                    return Some(SidecarLine::Turn(SpeakerTurn { start_ms, end_ms, speaker }));
                }
            }
            None
        }
        Some("DONE") => {
            if let Some(n) = it.next().and_then(|s| s.parse::<u32>().ok()) {
                if it.next().is_none() {
                    return Some(SidecarLine::Done(n));
                }
            }
            None
        }
        _ => None,
    }
}

/// Rozpoznaje mówców w nagraniu (16 kHz mono) w sidecarze. `num_speakers`: podana liczba albo `None` (auto).
/// `progress` dostaje procent. Ustawiona flaga `cancel` przerywa proces.
pub async fn run(
    app: &AppHandle,
    models_dir: &Path,
    samples: &[f32],
    num_speakers: Option<u32>,
    limit_ms: Option<u64>,
    cancel: &AtomicBool,
    progress: impl Fn(u8),
) -> Result<Vec<SpeakerTurn>> {
    let (seg, emb) = model_paths(models_dir)
        .ok_or_else(|| anyhow!("Brak modeli rozpoznawania mówców. Pobierz je w Ustawieniach."))?;
    // Wersja darmowa: tylko początek nagrania (16 próbek na ms).
    let samples = match limit_ms {
        Some(ms) => &samples[..samples.len().min((ms as usize).saturating_mul(16))],
        None => samples,
    };

    let input = samples_file(samples)?;
    let mut args = vec![
        "--seg".to_string(),
        seg.to_string_lossy().into_owned(),
        "--emb".to_string(),
        emb.to_string_lossy().into_owned(),
        "--input".to_string(),
        input.path().to_string_lossy().into_owned(),
    ];
    match num_speakers.filter(|n| *n > 0) {
        Some(n) => args.extend(["--speakers".into(), n.to_string()]),
        None => args.extend(["--threshold".into(), CLUSTER_THRESHOLD.to_string()]),
    }
    let mut turns = Vec::new();
    let mut done = false;
    run_sidecar(app, args, cancel, "Rozpoznawanie mówców", |line| match parse_line(line) {
        Some(SidecarLine::Progress(p)) => progress(p),
        Some(SidecarLine::Turn(t)) => turns.push(t),
        Some(SidecarLine::Done(_)) => done = true,
        None => {}
    })
    .await?;
    if !done {
        return Err(anyhow!("Rozpoznawanie mówców nie powiodło się: niepełny wynik"));
    }
    Ok(turns)
}

/// Uruchamia sidecar i podaje kolejne wiersze jego wyjścia. `what`: nazwa zadania do komunikatów.
/// Ustawiona flaga `cancel` przerywa proces; kod wyjścia inny niż 0 to błąd z treścią stderr.
pub(crate) async fn run_sidecar(
    app: &AppHandle,
    args: Vec<String>,
    cancel: &AtomicBool,
    what: &str,
    mut on_line: impl FnMut(&str),
) -> Result<()> {
    let (mut rx, child) = app
        .shell()
        .sidecar(SIDECAR_NAME)
        .map_err(|e| anyhow!("{what}: brak programu pomocniczego: {e}"))?
        .args(args)
        .spawn()
        .map_err(|e| anyhow!("{what}: nie można uruchomić programu pomocniczego: {e}"))?;
    let mut child = Some(child);

    // Bajty, nie tekst: polska litera może przyjść w dwóch porcjach.
    let mut buf: Vec<u8> = Vec::new();
    let mut stderr = String::new();
    let mut exit_code = None;
    loop {
        if cancel.load(Ordering::Relaxed) {
            if let Some(c) = child.take() {
                let _ = c.kill();
            }
            return Err(anyhow!("Transkrypcja anulowana"));
        }
        let event = match tokio::time::timeout(Duration::from_millis(200), rx.recv()).await {
            Ok(Some(ev)) => ev,
            Ok(None) => break,
            Err(_) => continue,
        };
        match event {
            CommandEvent::Stdout(bytes) => {
                buf.extend_from_slice(&bytes);
                while let Some(nl) = buf.iter().position(|b| *b == b'\n') {
                    let line: Vec<u8> = buf.drain(..=nl).collect();
                    on_line(String::from_utf8_lossy(&line).trim_end_matches(['\n', '\r']));
                }
            }
            CommandEvent::Stderr(bytes) => {
                if stderr.len() < 4096 {
                    stderr.push_str(&String::from_utf8_lossy(&bytes));
                }
            }
            CommandEvent::Terminated(p) => {
                exit_code = p.code;
                break;
            }
            _ => {}
        }
    }
    // Ostatni wiersz bez \n (gdyby proces nie dopisał końca linii).
    if !buf.is_empty() {
        on_line(&String::from_utf8_lossy(&buf));
    }
    if exit_code != Some(0) {
        let msg = stderr.trim();
        return Err(anyhow!(
            "{what}: niepowodzenie (kod {}){}{}",
            exit_code.map(|c| c.to_string()).unwrap_or_else(|| "?".into()),
            if msg.is_empty() { "" } else { ": " },
            msg
        ));
    }
    Ok(())
}

/// Surowe próbki f32 dla sidecara w pliku tymczasowym (usuwany razem ze zwróconą wartością).
pub(crate) fn samples_file(samples: &[f32]) -> Result<tempfile::NamedTempFile> {
    let input = tempfile::Builder::new()
        .prefix("silowhisper-audio-")
        .suffix(".f32")
        .tempfile()
        .map_err(|e| anyhow!("Nie można utworzyć pliku tymczasowego: {e}"))?;
    let bytes: Vec<u8> = samples.iter().flat_map(|x| x.to_le_bytes()).collect();
    std::fs::write(input.path(), bytes).map_err(|e| anyhow!("Nie można zapisać próbek: {e}"))?;
    Ok(input)
}

/// Najwięcej słów przenoszonych przy dociąganiu zmiany mówcy do granicy zdania.
pub const SNAP_MAX_WORDS: usize = 3;

/// Czy słowo kończy zdanie (także z cudzysłowem lub nawiasem po kropce: `days."`).
pub(crate) fn ends_sentence(w: &TranscriptWord) -> bool {
    w.text
        .trim_end_matches(|c: char| c.is_whitespace() || matches!(c, '"' | '”' | '’' | '\'' | '»' | ')'))
        .ends_with(['.', '?', '!', '…'])
}

/// Dociąga zmiany mówcy do granic zdań (czasy słów z Whispera bywają przesunięte o słowo-dwa).
/// Dla każdej pary sąsiednich grup A, B (kolejno od początku):
/// 1) Ogon A: słowa po ostatnim końcu zdania w A. Gdy A ma koniec zdania, a ogon ma 1..=SNAP_MAX_WORDS
///    słów, ogon przechodzi na początek B („… je. | No” + „właśnie …” -> „No właśnie …”).
/// 2) W przeciwnym razie, gdy A urywa się bez końca zdania: głowa B (słowa do pierwszego końca zdania
///    włącznie, najwyżej SNAP_MAX_WORDS) przechodzi na koniec A, także gdy to cała grupa B
///    („zrealizowaliśmy” + „je.” -> „zrealizowaliśmy je.”). Krótka odpowiedź po zakończonym zdaniu
///    („Dobrze.” + „Tak.”) zostaje u swojego mówcy.
/// Na koniec usuwa puste grupy i scala sąsiednie grupy tego samego mówcy.
pub fn snap_to_sentences(groups: &mut Vec<(u32, Vec<TranscriptWord>)>) {
    for i in 0..groups.len().saturating_sub(1) {
        let tail_start = groups[i].1.iter().rposition(ends_sentence).map(|p| p + 1);
        if let Some(ts) = tail_start {
            let n = groups[i].1.len() - ts;
            if (1..=SNAP_MAX_WORDS).contains(&n) {
                let tail: Vec<TranscriptWord> = groups[i].1.drain(ts..).collect();
                groups[i + 1].1.splice(0..0, tail);
                continue;
            }
        }
        let a_open = groups[i].1.last().is_some_and(|w| !ends_sentence(w));
        if !a_open {
            continue;
        }
        if let Some(p) = groups[i + 1].1.iter().position(ends_sentence) {
            if p < SNAP_MAX_WORDS {
                let head: Vec<TranscriptWord> = groups[i + 1].1.drain(..=p).collect();
                groups[i].1.extend(head);
            }
        }
    }
    groups.retain(|(_, w)| !w.is_empty());
    let mut merged: Vec<(u32, Vec<TranscriptWord>)> = Vec::with_capacity(groups.len());
    for (id, words) in std::mem::take(groups) {
        match merged.last_mut() {
            Some((last, w)) if *last == id => w.extend(words),
            _ => merged.push((id, words)),
        }
    }
    *groups = merged;
}

/// Mówca dla chwili `t_ms`: ten, którego wypowiedź ją obejmuje (start <= t < end; przy kilku pierwszy na liście),
/// a gdy żadna nie obejmuje: mówca wypowiedzi najbliższej w czasie, jeśli jest bliżej niż `NEAREST_MAX_MS`
/// (odległość do początku albo końca; przy remisie wcześniejsza na liście). Inaczej `None`.
pub fn speaker_at(t_ms: u64, turns: &[SpeakerTurn]) -> Option<u32> {
    if turns.is_empty() {
        return None;
    }

    // 1. Find first turn containing t_ms (start <= t < end)
    for turn in turns {
        if t_ms >= turn.start_ms && t_ms < turn.end_ms {
            return Some(turn.speaker);
        }
    }

    // 2. Calculate distance to each turn's boundary
    let mut best_speaker: Option<u32> = None;
    let mut best_distance: u64 = u64::MAX;

    for turn in turns {
        let dist_start = if t_ms < turn.start_ms { turn.start_ms - t_ms } else { u64::MAX };
        let dist_end = if t_ms >= turn.end_ms { t_ms - turn.end_ms } else { u64::MAX };

        let min_dist = dist_start.min(dist_end);

        // Update best if strictly smaller distance
        if min_dist < best_distance {
            best_distance = min_dist;
            best_speaker = Some(turn.speaker);
        }
    }

    // 3. Check threshold
    if let Some(speaker) = best_speaker {
        if best_distance <= NEAREST_MAX_MS {
            return Some(speaker);
        }
    }

    None
}

/// Dzieli segmenty transkrypcji tam, gdzie zmienia się mówca, i wpisuje numer mówcy.
/// Segment ze słowami: mówca każdego słowa to `speaker_at(środek słowa)`; słowo bez mówcy dostaje mówcę
/// poprzedniego słowa w segmencie (a pierwsze bez mówcy: pierwszego słowa z mówcą). Kolejne słowa tego samego
/// mówcy tworzą nowy segment: start = start pierwszego słowa, end = koniec ostatniego, text = słowa złączone
/// spacją, words = te słowa. Segment bez słów (albo gdy żadne słowo nie ma mówcy): zostaje cały,
/// speaker = speaker_at(środek segmentu).
pub fn split_by_speaker(segments: Vec<TranscriptSegment>, turns: &[SpeakerTurn]) -> Vec<TranscriptSegment> {
    let mut out = Vec::with_capacity(segments.len());
    for mut seg in segments {
        let ids: Vec<Option<u32>> = seg
            .words
            .iter()
            .map(|w| speaker_at((w.start_ms + w.end_ms) / 2, turns))
            .collect();
        let Some(first) = ids.iter().flatten().next().copied() else {
            seg.speaker = speaker_at((seg.start_ms + seg.end_ms) / 2, turns);
            out.push(seg);
            continue;
        };
        // Słowa bez mówcy dostają mówcę poprzedniego słowa (pierwsze: pierwszego znanego).
        let mut last = first;
        let filled: Vec<u32> = ids
            .into_iter()
            .map(|id| {
                last = id.unwrap_or(last);
                last
            })
            .collect();
        let mut groups: Vec<(u32, Vec<TranscriptWord>)> = Vec::new();
        for (w, id) in seg.words.into_iter().zip(filled) {
            match groups.last_mut() {
                Some((g, ws)) if *g == id => ws.push(w),
                _ => groups.push((id, vec![w])),
            }
        }
        snap_to_sentences(&mut groups);
        // Krótki urwany początek segmentu („Nie, to | życie, to konstans…”) po skończonym zdaniu
        // należy do następnego mówcy: w tym segmencie nie ma wcześniejszego końca zdania.
        let prev_closed = out
            .last()
            .is_none_or(|s: &TranscriptSegment| s.text.trim_end().ends_with(['.', '?', '!', '…']));
        if prev_closed
            && groups.len() >= 2
            && groups[0].1.len() <= SNAP_MAX_WORDS
            && !groups[0].1.iter().any(ends_sentence)
        {
            let (_, head) = groups.remove(0);
            groups[0].1.splice(0..0, head);
        }
        for (id, words) in groups {
            let (Some(a), Some(b)) = (words.first(), words.last()) else {
                continue;
            };
            out.push(TranscriptSegment {
                start_ms: a.start_ms,
                end_ms: b.end_ms,
                text: words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" "),
                words,
                speaker: Some(id),
                track: seg.track,
            });
        }
    }
    out
}


#[cfg(test)]
mod tests {
    use super::*;

    fn turn(a: u64, b: u64, s: u32) -> SpeakerTurn {
        SpeakerTurn { start_ms: a, end_ms: b, speaker: s }
    }

    fn word(t: &str, a: u64, b: u64) -> TranscriptWord {
        TranscriptWord { start_ms: a, end_ms: b, text: t.into(), p: 0.9 }
    }

    fn seg(words: Vec<TranscriptWord>) -> TranscriptSegment {
        let start_ms = words.first().map(|w| w.start_ms).unwrap_or(0);
        let end_ms = words.last().map(|w| w.end_ms).unwrap_or(0);
        let text = words.iter().map(|w| w.text.clone()).collect::<Vec<_>>().join(" ");
        TranscriptSegment { start_ms, end_ms, text, words, speaker: None, track: None }
    }

    #[test]
    fn preview_limits_to_three_minutes_full_has_no_limit() {
        assert_eq!(limit_ms(Grant::Preview), Some(180_000));
        assert_eq!(limit_ms(Grant::Full), None);
    }

    #[test]
    fn short_recording_does_not_use_a_full_use() {
        assert!(!counts_as_full_use(Grant::Full, 180_000));
        assert!(counts_as_full_use(Grant::Full, 180_001));
        assert!(!counts_as_full_use(Grant::Preview, 600_000));
    }

    #[test]
    fn parse_sidecar_lines() {
        assert_eq!(parse_line("P 42\n"), Some(SidecarLine::Progress(42)));
        assert_eq!(parse_line("P 250"), Some(SidecarLine::Progress(100)));
        assert_eq!(parse_line("  T 1313 2309 0 "), Some(SidecarLine::Turn(turn(1313, 2309, 0))));
        assert_eq!(parse_line("DONE 2"), Some(SidecarLine::Done(2)));
        assert_eq!(parse_line("T 1 2"), None);
        assert_eq!(parse_line("T a b c"), None);
        assert_eq!(parse_line("P -1"), None);
        assert_eq!(parse_line("X 1"), None);
        assert_eq!(parse_line(""), None);
        assert_eq!(parse_line("T 1 2 3 4"), None);
    }

    fn ws(text: &str) -> Vec<TranscriptWord> {
        text.split(' ').enumerate().map(|(i, t)| word(t, i as u64 * 100, i as u64 * 100 + 90)).collect()
    }
    fn texts(g: &[(u32, Vec<TranscriptWord>)]) -> Vec<(u32, String)> {
        g.iter().map(|(id, w)| (*id, w.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" "))).collect()
    }

    #[test]
    fn snap_moves_tail_after_sentence_end() {
        let mut g = vec![(0, ws("zrealizowaliśmy je. No")), (1, ws("właśnie, a jak?"))];
        snap_to_sentences(&mut g);
        assert_eq!(texts(&g), [(0, "zrealizowaliśmy je.".into()), (1, "No właśnie, a jak?".into())]);
    }

    #[test]
    fn snap_moves_head_ending_previous_sentence() {
        let mut g = vec![(0, ws("na nowy")), (1, ws("rok. Mają marzenia."))];
        snap_to_sentences(&mut g);
        assert_eq!(texts(&g), [(0, "na nowy rok.".into()), (1, "Mają marzenia.".into())]);
    }

    #[test]
    fn snap_leaves_long_tails_and_merges() {
        // Ogon 4 słowa nie przechodzi do B; za to urwane zdanie A dostaje końcówkę „pięć.” z B.
        let mut g = vec![(0, ws("Tak. raz dwa trzy cztery")), (1, ws("pięć. Dalej."))];
        snap_to_sentences(&mut g);
        assert_eq!(texts(&g), [(0, "Tak. raz dwa trzy cztery pięć.".into()), (1, "Dalej.".into())]);
        // Krótkie zdanie innego mówcy po zakończonym zdaniu zostaje osobno.
        let mut g = vec![(0, ws("Dobrze.")), (1, ws("Tak.")), (0, ws("Idziemy."))];
        snap_to_sentences(&mut g);
        assert_eq!(g.len(), 3);
        // Urwana wypowiedź A dostaje końcówkę zdania z B, nawet całą grupę B.
        let mut g = vec![(0, ws("a zrealizowaliśmy")), (1, ws("je."))];
        snap_to_sentences(&mut g);
        assert_eq!(texts(&g), [(0, "a zrealizowaliśmy je.".into())]);
        // Odpowiedź po zakończonym zdaniu zostaje (także gdy B ma dalsze zdania).
        let mut g = vec![(0, ws("Dobrze.")), (1, ws("Tak. Idziemy dalej."))];
        snap_to_sentences(&mut g);
        assert_eq!(texts(&g), [(0, "Dobrze.".into()), (1, "Tak. Idziemy dalej.".into())]);
        let mut g = vec![(0, ws("Koniec. a")), (1, ws("b c.")), (1, ws("d."))];
        snap_to_sentences(&mut g);
        assert_eq!(texts(&g), [(0, "Koniec.".into()), (1, "a b c. d.".into())]);
    }

    #[test]
    fn speaker_at_inside_nearest_and_none() {
        let turns = [turn(0, 1000, 0), turn(2000, 3000, 1)];
        assert_eq!(speaker_at(500, &turns), Some(0));
        assert_eq!(speaker_at(1000, &turns), Some(0)); // 0 ms od końca pierwszej
        assert_eq!(speaker_at(1800, &turns), Some(1)); // bliżej drugiej (200 < 800)
        assert_eq!(speaker_at(1500, &turns), Some(0)); // remis 500/500 -> wcześniejsza
        assert_eq!(speaker_at(4500, &turns), None); // 1500 ms od końca: za daleko
        assert_eq!(speaker_at(10, &[]), None);
    }

    #[test]
    fn split_on_speaker_change() {
        let turns = [turn(0, 2000, 0), turn(2000, 5000, 1)];
        let s = seg(vec![word("Dzień", 0, 400), word("dobry.", 400, 900), word("Cześć,", 2100, 2500), word("witaj.", 2500, 3000)]);
        let out = split_by_speaker(vec![s], &turns);
        assert_eq!(out.len(), 2);
        assert_eq!((out[0].start_ms, out[0].end_ms, out[0].speaker), (0, 900, Some(0)));
        assert_eq!(out[0].text, "Dzień dobry.");
        assert_eq!((out[1].start_ms, out[1].end_ms, out[1].speaker), (2100, 3000, Some(1)));
        assert_eq!(out[1].text, "Cześć, witaj.");
        assert_eq!(out[1].words.len(), 2);
    }

    #[test]
    fn word_without_speaker_follows_previous_and_segment_without_words() {
        let turns = [turn(0, 1000, 0)];
        // "trzy" jest 4000 ms od wypowiedzi: brak mówcy -> mówca poprzedniego słowa.
        let s = seg(vec![word("raz", 0, 300), word("dwa", 300, 600), word("trzy", 5000, 5300)]);
        let out = split_by_speaker(vec![s], &turns);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].speaker, Some(0));
        assert_eq!(out[0].end_ms, 5300);

        let empty = TranscriptSegment { start_ms: 200, end_ms: 800, text: "x".into(), words: vec![], speaker: None, track: None };
        let out = split_by_speaker(vec![empty], &turns);
        assert_eq!(out[0].speaker, Some(0));
        assert_eq!(out[0].text, "x");
    }

    #[test]
    fn leading_word_without_speaker_takes_first_known() {
        let turns = [turn(3000, 4000, 2)];
        let s = seg(vec![word("eee", 0, 200), word("tak", 3100, 3400)]);
        let out = split_by_speaker(vec![s], &turns);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].speaker, Some(2));
        assert_eq!(out[0].text, "eee tak");
    }

    /// Nagranie z 2026-12-12: „Nie, to | życie, to konstans…” na początku segmentu, po skończonym zdaniu.
    #[test]
    fn short_unfinished_segment_start_goes_to_next_speaker() {
        let turns = [turn(0, 1450, 0), turn(1450, 9000, 2)];
        let question = seg(vec![word("Bez", 0, 400), word("zmian?", 400, 1000)]);
        let answer = || seg(vec![word("Nie,", 1000, 1300), word("to", 1300, 1440), word("życie,", 1450, 2000),
            word("to", 2000, 2200), word("konstans,", 2200, 2900), word("linia", 2900, 3200), word("prosta.", 3200, 4000)]);
        let out = split_by_speaker(vec![question, answer()], &turns);
        assert_eq!(out.iter().map(|s| (s.speaker, s.text.as_str())).collect::<Vec<_>>(),
            [(Some(0), "Bez zmian?"), (Some(2), "Nie, to życie, to konstans, linia prosta.")]);
        assert_eq!((out[1].start_ms, out[1].end_ms, out[1].words.len()), (1000, 4000, 7));

        // Poprzedni segment urwany w pół zdania: to może być jego dalszy ciąg, więc zostaje.
        let open = seg(vec![word("Jak", 0, 400), word("mówię,", 400, 1000)]);
        let out = split_by_speaker(vec![open, answer()], &turns);
        assert_eq!(out[1].text, "Nie, to");
        assert_eq!(out[1].speaker, Some(0));
    }
}
