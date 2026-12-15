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
