//! Decyzja, kiedy wysłać kawałek do Whispera, i usuwanie powtórzeń na styku kawałków.
//! Wszystkie długości to próbki 16 kHz.

const RATE: usize = 16_000;
/// Krótszego kawałka nie wysyłamy (Whisper gorzej radzi sobie z bardzo krótkim dźwiękiem).
pub const MIN_LEN: usize = 3 * RATE;
/// Dłuższego nie trzymamy: opóźnienie napisów nie może rosnąć.
pub const MAX_LEN: usize = 10 * RATE;
/// Cisza po mowie, po której kawałek jest gotowy.
pub const PAUSE: usize = RATE / 2;
/// Przy odrzucaniu ciszy zostawiamy końcówkę: może się w niej zaczynać mowa.
pub const KEEP_TAIL: usize = RATE / 2;

#[derive(Debug, PartialEq, Eq)]
pub enum Cut {
    /// Za mało dźwięku albo mowa trwa: czekamy na więcej.
    Wait,
    /// Sama cisza: tyle próbek z początku bufora wyrzucić.
    Drop(usize),
    /// Tyle próbek z początku bufora przepisać Whisperem.
    Emit(usize),
}

/// `speech`: przedziały mowy (początek, koniec) w buforze o długości `len`, z VAD.
pub fn choose_cut(len: usize, speech: &[(usize, usize)]) -> Cut {
    if len < MIN_LEN {
        return Cut::Wait;
    }
    let Some(last_end) = speech.iter().map(|&(_, e)| e.min(len)).max() else {
        return Cut::Drop(len.saturating_sub(KEEP_TAIL));
    };
    if len - last_end >= PAUSE && last_end + PAUSE / 2 <= MAX_LEN {
        return Cut::Emit((last_end + PAUSE / 2).min(len));
    }
    if len < MAX_LEN {
        return Cut::Wait;
    }
    // Za długo bez pauzy na końcu: tniemy w środku najdłuższej przerwy w mowie, ale nie dalej niż MAX_LEN.
    let gap = speech
        .windows(2)
        .map(|w| (w[0].1.min(len), w[1].0.min(len)))
        .filter(|&(a, b)| b > a && (a + b) / 2 <= MAX_LEN)
        .max_by_key(|&(a, b)| b - a);
    match gap {
        Some((a, b)) => Cut::Emit((a + b) / 2),
        None => Cut::Emit(MAX_LEN),
    }
}

/// Usuwa z początku `next` słowa (1–5), które powtarzają koniec `prev`.
pub fn strip_repeat(prev: &str, next: &str) -> String {
    let norm = |w: &str| w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
    let prev_words: Vec<String> = prev.split_whitespace().map(norm).filter(|w| !w.is_empty()).collect();
    let next_words: Vec<&str> = next.split_whitespace().collect();
    let next_norm: Vec<String> = next_words.iter().map(|w| norm(w)).collect();
    let max = 5.min(prev_words.len()).min(next_words.len());
    for k in (1..=max).rev() {
        if prev_words[prev_words.len() - k..] != next_norm[..k] {
            continue;
        }
        // Jedno krótkie słowo („i”, „a”) często powtarza się naturalnie: zostawiamy.
        if k == 1 && next_norm[0].chars().count() < 4 {
            break;
        }
        return next_words[k..].join(" ");
    }
    next.trim().to_string()
}

/// Co który kawałek rozpoznawać język na nowo, gdy jest już ustalony. Rozpoznawanie podwaja czas kawałka.
const REDETECT_EVERY: u32 = 4;

/// Języki nagrania z listy w programie (`src/lib/languages.ts`; zgodność sprawdza `scripts/check-languages.ts`).
const LISTED: [&str; 17] = ["pl", "en", "de", "es", "fr", "it", "pt", "nl", "cs", "sk", "uk", "ro", "hu", "sv", "da", "no", "tr"];
/// Pierwszy kawałek filmu Whisper uznał za walijski i zmyślił tekst (pewność 0,59; Windows, 2026-12-27). Zwykła mowa: od 0,83.
const UNSURE_BELOW: f32 = 0.7;

/// Język napisów na żywo. Ustala się po dwóch zgodnych rozpoznaniach z rzędu; potem Whisper dostaje go wprost,
/// a nowe rozpoznanie jest co `REDETECT_EVERY` kawałków. Pojedynczy kawałek w innym języku jest odrzucany
/// (Whisper „słyszy” w muzyce np. koreański), a drugi z rzędu w tym samym języku oznacza prawdziwą zmianę.
#[derive(Default)]
pub struct LangTracker {
    settled: Option<String>,
    last: Option<String>,
    /// Kawałki od ostatniego potwierdzenia ustalonego języka.
    since: u32,
}

impl LangTracker {
    /// Język dla następnego kawałka; `None`: niech Whisper rozpozna sam.
    pub fn next(&mut self) -> Option<String> {
        self.since += 1;
        self.settled.clone().filter(|_| self.since < REDETECT_EVERY)
    }

    /// Wynik rozpoznania (po `next` równym `None`). Zwraca, czy pokazać kawałek. Pusty kod: pokaż, nie zapamiętuj.
    /// Zanim język się ustali, odrzuca niepewny kawałek w języku spoza listy.
    pub fn detected(&mut self, lang: &str, sure: Option<f32>) -> bool {
        if lang.is_empty() {
            return true;
        }
        let repeated = self.last.as_deref() == Some(lang);
        self.last = Some(lang.to_string());
        if repeated || self.settled.as_deref() == Some(lang) {
            self.settled = Some(lang.to_string());
            self.since = 0;
            return true;
        }
        self.settled.is_none() && (LISTED.contains(&lang) || sure.is_none_or(|p| p >= UNSURE_BELOW))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: usize = RATE;

    #[test]
    fn short_buffer_waits() {
        assert_eq!(choose_cut(2 * S, &[(0, 2 * S)]), Cut::Wait);
    }

    #[test]
    fn silence_only_drops_all_but_tail() {
        assert_eq!(choose_cut(4 * S, &[]), Cut::Drop(4 * S - KEEP_TAIL));
    }

    #[test]
    fn pause_after_speech_emits() {
        assert_eq!(choose_cut(4 * S, &[(0, 3 * S)]), Cut::Emit(3 * S + S / 4));
    }

    #[test]
    fn speech_until_end_waits() {
        assert_eq!(choose_cut(5 * S, &[(0, 5 * S)]), Cut::Wait);
    }

    #[test]
    fn max_len_cuts_in_longest_gap() {
        let speech = [(0, 4 * S), (4 * S + 6 * S / 10, 10 * S)];
        assert_eq!(choose_cut(10 * S, &speech), Cut::Emit(4 * S + 3 * S / 10));
    }

    #[test]
    fn max_len_without_gap_cuts_at_max() {
        assert_eq!(choose_cut(10 * S + S / 2, &[(0, 10 * S + S / 2)]), Cut::Emit(10 * S));
    }

    #[test]
    fn backlog_is_cut_into_max_len_pieces() {
        // Sprzęt nie nadąża i bufor urósł: kawałek i tak nie może przekroczyć MAX_LEN.
        let speech = [(0, 4 * S), (4 * S + 6 * S / 10, 15 * S)];
        assert_eq!(choose_cut(20 * S, &speech), Cut::Emit(4 * S + 3 * S / 10));
        assert_eq!(choose_cut(20 * S, &[(0, 15 * S)]), Cut::Emit(10 * S));
    }

    #[test]
    fn speech_end_past_buffer_is_clamped() {
        // VAD dokleja margines, więc koniec mowy może wypaść za buforem.
        assert_eq!(choose_cut(5 * S, &[(0, 5 * S + 100)]), Cut::Wait);
    }

    #[test]
    fn strip_repeat_removes_overlap() {
        assert_eq!(strip_repeat("Ala ma kota.", "ma kota i psa"), "i psa");
        assert_eq!(strip_repeat("", "x"), "x");
        assert_eq!(strip_repeat("Ala", "Ola ma"), "Ola ma");
        assert_eq!(strip_repeat("To jest Kraków.", "Kraków, miasto"), "miasto");
    }

    #[test]
    fn language_settles_and_is_rechecked() {
        let mut t = LangTracker::default();
        for _ in 0..2 {
            assert_eq!(t.next(), None);
            assert!(t.detected("en", None));
        }
        for _ in 0..3 {
            assert_eq!(t.next().as_deref(), Some("en"));
        }
        assert_eq!(t.next(), None, "co czwarty kawałek rozpoznaje na nowo");
        assert!(t.detected("en", None));
        assert_eq!(t.next().as_deref(), Some("en"));
    }

    #[test]
    fn unsure_first_chunk_in_an_unlisted_language_is_hidden() {
        let mut t = LangTracker::default();
        assert!(!t.detected("cy", Some(0.59)), "zmyślony walijski");
        assert!(t.detected("en", Some(0.59)), "język z listy zostaje, nawet niepewny");
        assert!(LangTracker::default().detected("ru", Some(0.9)), "pewna mowa spoza listy zostaje");
        let mut t = LangTracker::default();
        assert!(!t.detected("cy", Some(0.6)) && t.detected("cy", Some(0.6)), "drugi z rzędu: prawdziwy język");
    }

    #[test]
    fn stray_language_is_rejected_but_a_real_switch_wins() {
        let mut t = LangTracker::default();
        assert!(t.detected("ko", None), "nic nie ustalone: przepuszcza");
        assert!(t.detected("en", None) && t.detected("en", None));
        for _ in 0..3 {
            t.next();
        }
        assert_eq!(t.next(), None);
        assert!(!t.detected("ko", None), "pojedynczy obcy kawałek");
        assert_eq!(t.next(), None, "po obcym kawałku sprawdza od razu");
        assert!(t.detected("en", None));
        assert!(!t.detected("de", None));
        assert!(t.detected("de", None), "drugi z rzędu: prawdziwa zmiana");
        assert_eq!(t.next().as_deref(), Some("de"));
        assert!(t.detected("", None), "pusty kod przepuszcza");
    }

    #[test]
    fn strip_repeat_keeps_short_single_word() {
        // Jedno krótkie słowo („i”, „a”) często powtarza się naturalnie.
        assert_eq!(strip_repeat("to jest i", "i dalej"), "i dalej");
    }
}
