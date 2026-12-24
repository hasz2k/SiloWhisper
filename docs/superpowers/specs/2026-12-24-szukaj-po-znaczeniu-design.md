# Szukaj po znaczeniu (Pro): projekt

Data: 2026-12-24. Status: główne decyzje zatwierdzone przez właściciela (na końcu). Kod dopiero po wydaniu 0.5.2.
Pomiary: `/mnt/dysk-sda/proba-pytania/WYNIKI.md` (poza repo).

## Cel i powód
Dzisiejsze szukanie w Historii wymaga wszystkich wpisanych słów i wskazuje całą transkrypcję. Użytkownik pamięta sens
rozmowy, a nie słowa. Ma wpisać zwykłe pytanie i dostać 5 najlepszych fragmentów z nazwą nagrania, datą i czasem,
a kliknięcie ma otworzyć transkrypcję w tym miejscu. Program pokazuje tylko prawdziwy tekst, więc niczego nie zmyśla.
Wszystko działa lokalnie.

## Co wiemy z próby
| Zbiór | Metoda | Właściwy fragment |
|---|---|---|
| 10 nagrań (72 fragmenty) | słowa + e5 | 16/16 w pierwszych 8 |
| 85 nagrań (2300 fragmentów) | słowa + e5 | 9/16 w pierwszych 8 |
| 85 nagrań | słowa + e5 + reranker | 13/16 w pierwszych 5 |
| 85 nagrań, 16 nowych pytań | słowa + e5 + reranker | 13/16 w pierwszych 5, 14/16 w pierwszych 8 |

Reranker (drugi model, układa 40 kandydatów) jest potrzebny przy dużej historii; kosztuje ok. 2,4 s na pytanie na
Radeonie RX 5500 XT. Niesprawdzone: angielski i niemiecki, procesor bez karty, Mac, Windows, podpisy mówców.

## Zakres
- Przełącznik w Historii: „Słowa” (jak dziś, za darmo) i „Znaczenie” (Pro). „Znaczenie” szuka po Enterze.
- 5 wyników: nazwa, data, czas początku, mówca (jeśli jest), tekst fragmentu, przycisk „Otwórz w tym miejscu”.
- Wersja darmowa: 3 wyszukiwania, potem zachęta do Pro (licznik jak w `usage.rs`, nowe `Feature::SemanticSearch`).
  Liczy się tylko udane wyszukiwanie z wynikami. Po limicie „Znaczenie” zostaje widoczne, ale Enter pokazuje
  `ProUpsell` zamiast wyników i nie uruchamia modeli; „Słowa” działają dalej bez zmian.
- Jedno pobranie pary modeli (768 MB) istniejącym menedżerem, z rozmiarem widocznym przed zgodą.
- Teksty pl/en/de.

**Poza zakresem:** odpowiedź AI nad wynikami (osobny etap, niżej), odtwarzanie dźwięku, wyszukiwanie w plikach spoza Historii.

## Podejścia
1. **Słowa + e5 + reranker (wybrane).** Jedyny układ bliski progu przy dużej historii.
2. Słowa + samo e5: 132 MB zamiast 768 MB, ale 9/16 przy 85 nagraniach.
3. Większy model wektorowy (bge-m3, embeddinggemma-2): z rerankerem ten sam wynik, więcej miejsca.

## Modele
| Rola | Plik | Rozmiar | Licencja | SHA-256 |
|---|---|---|---|---|
| wektory | multilingual-e5-small Q8 | 132 439 008 B | MIT | e011debc…0a877c93 |
| układanie | bge-reranker-v2-m3 Q8 (gpustack) | 635 676 416 B | Apache-2.0 | a43c7c9b…cf1aaa1d3 |

E5 wymaga przedrostków `passage: ` i `query: `. Nowy `ModelKind::Search`, żeby modele nie pojawiły się na liście
asystenta. Przed wdrożeniem potwierdzić źródło pliku e5 i obie licencje u źródła.

## Dane
- **Osobny plik `search-index.sqlite3`** obok `history.sqlite3`. Podniesienie `SCHEMA_VERSION` historii zablokowałoby
  powrót do starszej wersji programu (`migrate` odrzuca nowszy schemat). Indeks można zawsze zbudować od nowa.
- `chunks(id, transcript_id, start_ms, end_ms, speaker, text, model, vector BLOB)` i FTS5 z obciętymi końcówkami słów.
- Fragment: ok. 200 słów, zakładka 40, z całych segmentów. Wektor: 384 liczby f32, czyli 1,5 KB; 2300 fragmentów to
  3,5 MB, więc zwykłe porównanie wszystkich wystarczy, bez dodatkowej biblioteki.
- **Prywatność:** `history_delete` i `history_clear` usuwają też fragmenty. Kolejność: najpierw indeks, potem historia.
  Gdy indeksu nie da się wyczyścić, użytkownik widzi błąd, a wpis zostaje. Przy starcie wyszukiwania sprzątanie
  fragmentów bez wpisu. Indeksowanie w tle po zapisaniu wpisu sprawdza, czy ten nadal istnieje, i w razie czego
  usuwa jego fragmenty (usunięcie w trakcie indeksowania). Po `history_clear` także `VACUUM` indeksu.

## Działanie
1. Pierwsze użycie: pobranie modeli, potem indeksowanie historii w tle z paskiem „12 z 85” i przyciskiem Anuluj.
   Indeksowanie zapisuje po jednym wpisie, więc po przerwaniu rusza dalej.
2. Nowy wpis: indeksowany przy najbliższym wyszukiwaniu, nie zaraz po transkrypcji. Dzięki temu nie zabiera karty
   Whisperowi.
3. Pytanie: słowa (50) i wektory (50) → łączenie RRF → 40 kandydatów → reranker → 5 wyników. Z sąsiednich, nakładających
   się fragmentów zostaje jeden.
4. Dwa procesy llama-server (`--embedding` i `--reranking`). `spawn_sidecar` dostaje dodatkowe argumenty zamiast
   drugiej kopii kodu. Procesy żyją 5 minut od ostatniego pytania; zamyka je też start transkrypcji, nagrywania,
   napisów na żywo lub asystenta oraz wyjście z programu.
5. Transkrypcja, nagrywanie albo asystent w toku: „Znaczenie” jest chwilowo niedostępne z wyjaśnieniem, „Słowa” działają.
6. „Otwórz w tym miejscu”: `onOpen(id, startMs)`; widok transkrypcji przewija do segmentu i na chwilę go podświetla.
   Dziś widok nie umie przewinąć do segmentu, to nowa część.

## Błędy
- Model nie wstaje lub brak pamięci: komunikat i wyniki zwykłego szukania słów.
- Reranker zawodzi, a e5 działa: wyniki bez układania, z dopiskiem „wyniki przybliżone”.
- Uszkodzony indeks: usunąć plik i zbudować ponownie. Historia nie jest ruszana.
- Uszkodzone segmenty wpisu: indeksować sam tekst, bez czasu; przycisk otwiera początek.

## Testy
- Rust: podział na fragmenty (brak segmentów, jeden długi segment, zakładka), RRF, sklejanie sąsiadów, usuwanie z obu
  baz, wznowienie po przerwaniu, limit darmowy, zapis i odczyt wektora.
- Próba: ten sam zbiór przez kod z programu ma dać co najmniej 13/16 w pierwszych 5.
- Przed wdrożeniem interfejsu: po 10 pytań na angielskich i niemieckich nagraniach oraz czas bez karty graficznej.
  Gdy pytanie trwa bez karty ponad 15 s, reranker dostaje 15 kandydatów zamiast 40, a jakość mierzymy ponownie.
- Ręcznie: Linux, Mac, Windows.

## Kroki
1. Fragmenty, osobna baza i usuwanie (bez modeli) z testami.
2. Modele, serwery i pomiar na zbiorze próby, w tym angielski, niemiecki i procesor.
3. Komendy, limit darmowy, indeksowanie w tle.
4. Interfejs i przewijanie do miejsca.
5. Bety na trzech systemach.

## Następny etap: odpowiedź AI nad wynikami (osobna zgoda)
Próba 2 (24 nowe pytania, 85 nagrań): model odpowiada krótko, a cytat dobiera program rerankerem na zdaniach.
PLLuM 4B: 13/16 dobrych, 3 błędne, 8/8 „Nie znalazłem”, 4,2 s. Gemma 4 E4B: 12/16, 2 błędne, 8/8, 2,4 s.
Skłonność ku Gemmie 4 E4B: Apache-2.0 i mniej błędnych odpowiedzi; PLLuM 4B ma bazę Gemma 3, której warunki trzeba
wyjaśnić. Błędy powstają, gdy właściwego miejsca nie ma wśród wyników: odpowiedź musi więc zawsze pokazywać nagranie,
z którego pochodzi, i mieć oznaczenie treści AI.

## Decyzje właściciela (2026-12-24)
1. 768 MB dodatkowych modeli: tak.
2. 3 darmowe wyszukiwania, potem Pro: tak.
