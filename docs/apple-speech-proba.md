# Próba silnika Apple (SpeechAnalyzer) a Whisper

Pomocnik: `sidecars/apple-speech` (Swift), build `scripts/build-apple-speech.sh` na Macu.

## 2026-12-15: pierwsze uruchomienie (Mac mini, macOS 27.3, Swift 6.4.2)

- Build bez błędów (17 s), plik 156 KB.
- `check`: `en-US` → ok, `de-DE` → needs-download (macOS pobierze przy pierwszym użyciu), `pl-PL` → unsupported.
- Mowa z syntezatora `say` (EN, 6 s): tekst poprawny, interpunkcja i liczby („9.30”), **czasy słów są** (start/koniec każdego słowa) oraz pewność słowa (0,41–1,0). Czas: 0,7 s.

## Do zrobienia: porównanie na prawdziwych nagraniach (decyduje właściciel)

Zestaw (2026-12-15): 3 nagrania EN i 3 DE z LibriVox z tekstem wzorcowym, w
`/mnt/dysk-sda/SiloWhisper-proba-apple` (opis w README tam). WER liczy `scripts/wer.py`.
Do tego najlepiej jedno własne nagranie rozmowy (nazwy ze słownika). Oba silniki:

| Nagranie | Silnik | Czas | WER | Czasy słów | Nazwy ze słownika |
|---|---|---|---|---|---|
| | Whisper | | | tak | |
| | Apple | | | tak | brak słownika |
