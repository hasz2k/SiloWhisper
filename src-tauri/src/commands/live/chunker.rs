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

/// Ile ostatnich rozpoznanych języków pamięta filtr.
pub const LANG_WINDOW: usize = 5;

/// Odrzuca kawałki w języku innym niż przeważający w ostatnich kawałkach (Whisper w trybie automatycznym
/// „słyszy” w muzyce np. koreański). Prawdziwa zmiana języka wygrywa po kilku kawałkach.
pub struct LangFilter {
    recent: std::collections::VecDeque<String>,
}

impl LangFilter {
    pub fn new() -> Self {
        Self { recent: std::collections::VecDeque::new() }
    }

    /// Czy pokazać kawałek w języku `lang`. Zawsze zapamiętuje `lang` (pusty kod: przepuść, nie zapamiętuj).
    pub fn accept(&mut self, lang: &str) -> bool {
        // 1) If lang is empty: return true and do not change self.recent.
        if lang.is_empty() {
            return true;
        }

        // 2) Find the dominant language among the entries in self.recent BEFORE adding lang:
        // the language with the highest count. It counts as dominant only if its count is at least 2.
        // If two languages tie for the highest count, there is no dominant language.
        let mut counts: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
        for recent_lang in self.recent.iter() {
            *counts.entry(recent_lang.as_str()).or_insert(0) += 1;
        }

        let mut dominant_lang: Option<&str> = None;
        let mut max_count = 0;
        let mut tie_count = 0;

        for (lang_key, &count) in counts.iter() {
            if count > max_count {
                max_count = count;
                dominant_lang = Some(*lang_key);
                tie_count = 1;
            } else if count == max_count {
                tie_count += 1;
            }
        }

        let has_dominant_lang = max_count >= 2 && tie_count == 1;

        // 3) accepted = (no dominant language) || (lang == dominant).
        let accepted = !has_dominant_lang || dominant_lang == Some(lang);

        // 4) Push lang to the back of self.recent; if the length is now greater than LANG_WINDOW, pop from the front.
        self.recent.push_back(lang.to_string());
        if self.recent.len() > LANG_WINDOW {
            self.recent.pop_front();
        }

        // 5) Return accepted.
        accepted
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
    fn lang_filter_rejects_outlier_after_majority() {
        let mut f = LangFilter::new();
        assert!(f.accept("ko"), "bez przewagi przepuszcza");
        assert!(f.accept("en"));
        assert!(f.accept("en"));
        assert!(!f.accept("ko"), "en ma przewagę 2:1");
        assert!(f.accept("en"));
        assert!(f.accept(""), "pusty kod przepuszcza");
    }

    #[test]
    fn lang_filter_follows_real_switch() {
        let mut f = LangFilter::new();
        for _ in 0..3 {
            assert!(f.accept("en"));
        }
        assert!(!f.accept("de"));
        assert!(!f.accept("de"));
        assert!(!f.accept("de"));
        // Okno 5: en, en, de, de, de → niemiecki przeważa.
        assert!(f.accept("de"));
        assert!(!f.accept("en"));
    }

    #[test]
    fn strip_repeat_keeps_short_single_word() {
        // Jedno krótkie słowo („i”, „a”) często powtarza się naturalnie.
        assert_eq!(strip_repeat("to jest i", "i dalej"), "i dalej");
    }
}
