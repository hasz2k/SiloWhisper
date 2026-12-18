# Panel ustawień i wybór urządzenia (projekt)

Zatwierdzony przez właściciela 2026-12-18.

**Po co:** Whisper brał zawsze pierwszą kartę, a w oknie głównym było za dużo przycisków naraz.

**Zakres**
- Jeden przycisk „⚙ Ustawienia” zamiast „Modele AI” i listy języka programu. Sekcje:
  - Transkrypcja: silnik (tylko macOS 26+), model, urządzenie, wycinanie ciszy, słownik nazw.
  - Asystent AI i tłumaczenie: model (GGUF albo Ollama), urządzenie.
  - Program: język interfejsu.
- W oknie głównym zostaje to, co zmienia się przy nagraniu: źródło, nagrywanie, napisy na żywo, tłumaczenie,
  język nagrania, mówcy, „Transkrybuj”.
- Urządzenie: „Automatycznie” (jak dotąd), konkretna karta albo „Tylko procesor”. Dotyczy plików i napisów na żywo.
- Wybór zapisujemy jako nazwę karty i numer wśród kart o tej samej nazwie (`GeForce GT 1030#0`), bo kolejność kart się zmienia.
- Zapisanej karty nie ma: program wraca do „Automatycznie” i pokazuje komunikat.
- Ollama sama wybiera kartę: pole urządzenia asystenta jest wtedy nieaktywne, z wyjaśnieniem.

**Poza zakresem:** sterowanie kartą Ollamy, kilka kart naraz, karta dla rozpoznawania mówców (działa na procesorze).

**Rozważone podejścia**
1. Okno ustawień nad programem, jak „Licencja” i „Historia” (wybrane: spójne, mało pracy).
2. Rozwijane „Więcej opcji” pod paskiem: okno główne dalej by puchło.
3. Osobne okno systemowe: więcej pracy i stanu do synchronizacji, bez korzyści.

**Technika**
- `commands/devices.rs`: lista przez `ggml_backend_dev_*` (ta sama kolejność co w `whisper_backend_init_gpu`).
  `whisper_rs::vulkan::list_devices` odpada: bez działającego Vulkana rzuca wyjątek C++ przez granicę FFI.
- llama-server: `--device VulkanN` po nazwie z `--list-devices`; procesor: `--device none -ngl 0`.

**Kolejność wdrożenia:** Linux beta teraz; Windows od pierwszej bety; na Macu dopiero w wersji finalnej (obecna beta zostaje).
