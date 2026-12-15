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

### Wyniki 2026-12-15

Apple: Mac mini, macOS 27.3, pomocnik z `sidecars/apple-speech`. Whisper: model medium (największy
pobrany), Linux, Radeon RX 5500 XT przez Vulkan, ta sama droga co w programie (dekodowanie, VAD,
Whisper; test `real_model_file_with_vad`, build debug). Sprzęt jest różny, więc czasy są orientacyjne.

| Nagranie | Długość | WER Apple | WER Whisper | Czas Apple | Czas Whisper |
|---|---|---|---|---|---|
| EN Straw, Coal and Bean | 3:47 | 3,0% | 2,4% | 5 s | 61 s |
| EN Old Sultan | 5:57 | 2,5% | 1,9% | 8 s | 90 s |
| EN Gift of the Magi | 13:22 | 4,9% | 5,3% | 16 s | 213 s |
| DE Sterntaler | 2:48 | 4,7% | 3,3% | 21 s* | 57 s |
| DE Rotkäppchen | 8:32 | 6,9% | 5,2% | 4 s | 152 s |
| DE Rumpelstilzchen | 8:41 | 8,6% | 8,4% | 6 s | 178 s |
| **Razem EN** (3498 słów) | 23:06 | **4,0%** | **4,0%** | 29 s | 364 s |
| **Razem DE** (2307 słów) | 20:01 | **7,3%** | **6,3%** | 31 s | 387 s |

\* z pobraniem modelu niemieckiego przy pierwszym użyciu.

Wnioski:
- Angielski: remis (4,0% i 4,0%). Niemiecki: Whisper lepszy o 1 punkt.
- Apple jest łącznie około 12 razy szybszy (na plik od 3 do 38 razy, na innym sprzęcie) i nie wymaga pobierania modelu Whispera (medium to 1,5 GB).
- Oba silniki dają czasy słów.
- Apple nie ma słownika nazw (Whisper ma podpowiedź), działa tylko od macOS 26 i nie zna polskiego.
- Uwaga do wzorca: lektor Rotkäppchen nie czytał drugiego zakończenia baśni; wzorzec przycięty
  (oba silniki kończą na „…die Mutter verboten hat”).

## 2026-12-15: wybór silnika przy pierwszym uruchomieniu i słownik

Apple ma dwa moduły (sprawdzone na Macu, macOS 27.3; sonda Swift poza repo):

| | SpeechTranscriber (nowy) | DictationTranscriber (starszy) | Whisper medium |
|---|---|---|---|
| Języki | 47, w tym EN, DE, FR, ES, IT; **bez polskiego** | 58, **z polskim** (pl-PL już zainstalowany) | wszystkie |
| WER EN (3 nagrania) | 4,0% | 11,5% (403/3498) | 4,0% |
| WER DE (3 nagrania) | 7,3% | 15,1% (349/2307) | 6,3% |
| WER PL (Grabiński, 15 min) | brak | 19,8% | 10,3% |
| Słownik | **nie działa** (contextualStrings bez efektu) | działa częściowo, do 100 fraz | podpowiedź (initial prompt) |
| Czasy słów | tak | tak | tak |

Test słownika (contextualStrings):
- SpeechTranscriber, EN: „Sofronie” 0/2 bez słownika i 0/2 ze słownikiem (pisze „Soffranie”). Zgodnie z dokumentacją Apple
  słownik jest tylko dla DictationTranscriber.
- DictationTranscriber, EN: „Sofronie” 0/2 → 2/2, „Della” 13/20 → 15/20.
- DictationTranscriber, PL: „Horsku” 0/3 → 0/3 (pisze „Hor”); odmiana przez przypadki osłabia słownik.

Wnioski:
- Wybór silnika ma sens tylko dla EN/DE (i innych języków SpeechTranscriber). Dla polskiego Apple daje dwa razy więcej błędów niż Whisper.
- Obejście słownika: poprawka po transkrypcji, niezależna od silnika. Słowa z niską pewnością (Apple podaje ją
  dla każdego słowa), bardzo podobne do hasła ze słownika („Soffranie” ≈ „Sofronie”), zamieniane na hasło.
  Do zbadania: odmiana polska i fałszywe zamiany.
