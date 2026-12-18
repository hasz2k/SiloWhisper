# Napisy na żywo (wersja testowa): projekt

Data: 2026-12-18. Zatwierdzone przez właściciela w rozmowie (projekt „gdybym sam projektował”).

## Cel i powód
Właściciel chce sprawdzić na Macu, czy transkrypcja w trakcie nagrywania (np. filmu z przeglądarki
albo odtwarzacza) jest użyteczna i czy Mac nadąża. To paczka testowa (SiloWhisper Beta), nie
gotowa funkcja do wydania. Na liście Pro w `docs/PLAN.md` funkcja nazywa się „Napisy na żywo”.

## Cele
- Przełącznik „Napisy na żywo (test)” przy nagrywaniu.
- Podczas nagrywania pod przyciskiem rośnie tekst, opóźnienie ok. 3–5 s.
- Silnik: Whisper z modelem wybranym w programie, kawałki cięte po pauzach (Silero VAD, już w programie),
  więc działa każdy język Whispera, w tym polski.
- Bez powtórzeń na stykach kawałków.
- Czas przetwarzania każdego kawałka widoczny w panelu (czy sprzęt nadąża).
- Po Stop wszystko jak dziś: plik WAV trafia do kolejki i dostaje pełną, dokładniejszą transkrypcję.

## Poza zakresem
- Natywny silnik Apple (SpeechTranscriber, tylko EN/DE): później jako druga opcja.
- Zapisywanie tekstu na żywo do historii albo eksport; tekst na żywo to tylko podgląd.
- Windows w tej paczce (może dojść później, kod ma to umożliwiać).
- Mówcy, słownik w trybie na żywo nie jest wymagany (można przekazać, jeśli tanio).

## Anty-cele
- Nagrywanie nie może się psuć ani gubić dźwięku przez tryb na żywo.
- Pełna transkrypcja po Stop nie może wyjść gorsza niż dziś.
- Program nie może się zawiesić, gdy sprzęt nie nadąża: wtedy kawałki są dłuższe albo opóźnienie rośnie.

## Ograniczenia
- Test na iMacu M1 z 8 GB (ssh mac-builder, budowa `scripts/build-mac.sh`), klika właściciel.
- Na czas pełnej transkrypcji po Stop model z trybu na żywo musi być już zwolniony (pamięć).

## Podejścia
1. **Czytanie rosnącego pliku WAV (wybrane).** Nagrywanie zostaje bez zmian. Osobny wątek co ok. 0,5 s
   doczytuje nowe próbki z pliku (lub dwóch plików przy nagraniu mieszanym), przelicza na 16 kHz,
   tnie po pauzach i przepisuje Whisperem. Plusy: nie rusza kodu nagrywania na 3 systemach; działa
   też na Linuksie (pw-record), więc da się to sprawdzić przed budową na Macu. Minus: zależy od tego,
   że plik jest zapisywany na bieżąco (bufor 8 KB, czyli ułamek sekundy).
2. Odgałęzienie próbek w funkcjach nagrywania (kanał w pamięci). Szybsze o ułamek sekundy, ale
   wymaga zmian w każdym z trzech modułów nagrywania, a na Linuksie nagrywa osobny proces.
3. Natywny SpeechTranscriber Apple: prawdziwie natychmiastowy, ale bez polskiego. Odłożone.

Wybór 1: najmniej ryzyka dla nagrywania i można testować na Linuksie.

## Jak to ma działać (decyzje)
- Kawałki nie zachodzą na siebie, więc nie ma podwójnego tekstu. Dodatkowo, gdy początek nowego
  tekstu powtarza koniec poprzedniego (do kilku słów), ta część jest usuwana.
- Cięcie: najwcześniej przy 3 s dźwięku. Kawałek idzie do Whispera, gdy po mowie jest pauza
  (ok. 0,5 s) albo gdy ma 10 s (wtedy cięcie w najdłuższej pauzie, a bez pauzy na 10 s).
  Sama cisza jest odrzucana i nie trafia do Whispera (ogranicza zmyślone napisy).
- Ciągłość: końcówka poprzedniego tekstu idzie do Whispera jako podpowiedź.
- Zdarzenie do interfejsu: tekst kawałka, długość dźwięku i czas przetwarzania.
- Stop: najpierw kończy się tryb na żywo (wątek, model), potem nagrywanie jak dziś.

## Zostawione budującemu
Nazwy plików i funkcji, dokładny wygląd panelu, progi dobrane w testach (po pomiarze na Linuksie i Macu).
