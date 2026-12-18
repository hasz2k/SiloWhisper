# Tłumaczenie napisów na żywo (wersja testowa): projekt

Data: 2026-12-18. Zatwierdzone przez właściciela („ok robimy”). Rozszerza `2026-12-18-napisy-na-zywo-design.md`.

## Cel i powód
Test na Macu pokazał, że Whisper z narzuconym innym językiem niż mówiony czasem tłumaczy, a czasem przepisuje
oryginał (log z 2026-12-18: dwa nagrania „de”, jedno po niemiecku, drugie po angielsku). Właściciel chce prawdziwego
tłumaczenia napisów na żywo lokalnym modelem AI (Bielik lub Qwen), który program już ma w asystencie.

## Cele
- Wybór „Tłumacz na: wył. / polski / angielski / niemiecki” obok przełącznika napisów; domyślnie wył., zapamiętany.
- Przy włączonym tłumaczeniu Whisper na żywo rozpoznaje język sam (auto) i przepisuje wiernie.
- Każdy kawałek idzie do modelu AI wybranego w panelu asystenta (ten sam wybór co podsumowania: Ollama albo GGUF
  przez llama-server); kawałek już w języku docelowym nie idzie do modelu.
- Oryginał pojawia się od razu, przyszarzony; tłumaczenie go zastępuje. Stopka: czas Whispera i czas tłumaczenia.
- Model nie nadąża: zaległe kawałki tłumaczone razem jednym zapytaniem.
- Model ładuje się razem z napisami; Stop zamyka model (zabija llama-server) przed pełną transkrypcją.
- Błąd modelu: oryginał zostaje, komunikat w panelu, nagrywanie trwa.

## Poza zakresem
Tłumaczenie pełnej transkrypcji po Stop, eksport tłumaczenia, limity wersji darmowej.

## Podejścia
1. **Whisper wiernie + osobny model AI tłumaczy (wybrane).** Jakość tłumaczenia z modelu językowego, działa na każdy
   z trzech języków, korzysta z istniejącego kodu asystenta.
2. Whisper z narzuconym językiem (stan obecny): darmowe, ale przypadkowe (log z testu).
3. Wbudowane tłumaczenie Whispera (`translate`): tylko na angielski.

## Decyzje
- Język źródłowy: z Whispera (`full_lang_id_from_state`), przy auto.
- Tłumaczenie w osobnym zadaniu async; wątek napisów wysyła mu kawałki kanałem i nie czeka.
- Zdarzenia: `live-caption` dostaje `id` (kolejny numer w sesji) i `lang`; nowe `live-translation`
  `{ ids: [u64], text, processMs }` (jedno tłumaczenie może pokryć kilka kawałków, wtedy tekst przypisany do ostatniego
  id, a wcześniejsze z listy znikają z widoku).
- Prompt: system „Translate the speech transcript fragment into <język>. Output only the translation, nothing else.”;
  w treści poprzedni przetłumaczony fragment jako kontekst (nie do tłumaczenia) i bieżący tekst. Temperatura 0,2,
  bez strumieniowania, Ollama z `think: false`.
- Zalecany model na Macu 8 GB: Qwen 2.5 3B (Bielik 4.5B Q8 z Whisperem medium się nie zmieści).

## Kroki (wykonanie w tej sesji)
1. `summarize.rs`: udostępnić w crate wybór backendu, uruchomienie llama-servera i zapytanie bez strumieniowania.
2. `live/translate.rs`: zadanie tłumaczące (kanał, łączenie zaległości, prompt), testy czystych funkcji
   (łączenie, budowa promptu, odczyt odpowiedzi Ollama/OpenAI).
3. `live/mod.rs`: id i język w `Caption`, auto przy tłumaczeniu, start/stop tłumacza, test na Linuksie z Bielikiem.
4. Interfejs: wybór języka, oryginał/tłumaczenie w panelu, tłumaczenia PL/EN/DE.
5. Przegląd pomocnikiem, Beta na Maca.
