# Testers wanted: NVIDIA graphics cards

[English](#english) · [Polski](#polski) · [Deutsch](#deutsch)

---

## English

SiloWhisper uses **Vulkan** for GPU acceleration on Linux and Windows. It has been tested on AMD and Intel graphics, but the only NVIDIA card so far is a **GeForce GT 1030**, where it works. If you have another one, a 15-minute test helps a lot, whether the app works or not.

**Especially useful:**
- **Laptops with two graphics chips** (Intel or AMD + NVIDIA). We want to know which one the app uses.
- Common cards such as GTX 1650/1660 or RTX 3060/4060, and older ones (GTX 10xx).
- Fast cards (RTX 4080/4090/50xx): their speed results will help us plan live transcription.
- Windows 11, which has not been tested yet either.

**How to test**
1. Install the latest version from [Releases](https://github.com/hasz2k/SiloWhisper/releases).
2. In the setup screen download the **small** and **large-v3-turbo** models.
3. Take any recording of about 10 minutes (it never leaves your computer). Transcribe it with each model and time it with a stopwatch, from clicking start until the text is complete.
4. Optionally, run a summary with the AI assistant and tell us whether it worked.
5. Click **📋 Copy logs**. It copies a report about your system (OS, graphics card, which devices Vulkan sees). The report contains **no recordings and no transcripts**.

**How to share the results**

Open an [issue](https://github.com/hasz2k/SiloWhisper/issues/new) titled `[Test] <your graphics card>` and include:
- the report from **📋 Copy logs** and your NVIDIA driver version,
- the length of the recording and the time for each model,
- whether your fan or GPU load went up during transcription (if you checked),
- anything that went wrong, even small things.

Thank you! Every result goes into the README so others know what to expect.

---

## Polski

SiloWhisper używa **Vulkana** do przyspieszania na karcie graficznej pod Linuksem i Windows. Program był testowany na kartach AMD i Intel, a z kart NVIDIA tylko na **GeForce GT 1030**, gdzie działa. Jeśli masz inną kartę NVIDIA, 15-minutowy test bardzo nam pomoże, niezależnie od tego, czy program działa.

**Szczególnie przydatne:**
- **Laptopy z dwiema kartami** (Intel albo AMD + NVIDIA). Chcemy wiedzieć, której używa program.
- Popularne karty, np. GTX 1650/1660, RTX 3060/4060, oraz starsze (GTX 10xx).
- Szybkie karty (RTX 4080/4090/50xx): ich wyniki pomogą zaplanować transkrypcję na żywo.
- Windows 11, który też nie był jeszcze testowany.

**Jak przetestować**
1. Zainstaluj najnowszą wersję z [Releases](https://github.com/hasz2k/SiloWhisper/releases).
2. Na ekranie startowym pobierz modele **small** i **large-v3-turbo**.
3. Weź dowolne nagranie o długości około 10 minut (nie opuszcza ono Twojego komputera). Przepisz je każdym modelem i zmierz czas stoperem, od kliknięcia startu do gotowego tekstu.
4. Opcjonalnie zrób streszczenie asystentem AI i napisz, czy zadziałało.
5. Kliknij **📋 Kopiuj logi**. Program skopiuje raport o systemie (system, karta graficzna, jakie urządzenia widzi Vulkan). Raport **nie zawiera nagrań ani transkrypcji**.

**Jak podzielić się wynikami**

Otwórz [zgłoszenie](https://github.com/hasz2k/SiloWhisper/issues/new) z tytułem `[Test] <Twoja karta graficzna>` i dołącz:
- raport z **📋 Kopiuj logi** i wersję sterownika NVIDIA,
- długość nagrania i czas dla każdego modelu,
- czy podczas transkrypcji rosło obciążenie karty albo obroty wentylatora (jeśli masz jak to sprawdzić),
- wszystko, co nie działało, nawet drobiazgi.

Dziękujemy! Każdy wynik trafi do README, żeby inni wiedzieli, czego się spodziewać.

---

## Deutsch

SiloWhisper nutzt unter Linux und Windows **Vulkan** für die Beschleunigung auf der Grafikkarte. Getestet wurde mit AMD- und Intel-Grafik, von NVIDIA aber nur mit einer **GeForce GT 1030**, dort funktioniert es. Wenn du eine andere hast, hilft uns ein 15-minütiger Test sehr, egal ob die App funktioniert oder nicht.

**Besonders hilfreich:**
- **Laptops mit zwei Grafikchips** (Intel oder AMD + NVIDIA). Wir möchten wissen, welchen die App nutzt.
- Verbreitete Karten wie GTX 1650/1660 oder RTX 3060/4060 sowie ältere (GTX 10xx).
- Schnelle Karten (RTX 4080/4090/50xx): Ihre Messwerte helfen uns bei der Planung der Live-Transkription.
- Windows 11, das ebenfalls noch nicht getestet wurde.

**So testest du**
1. Installiere die neueste Version unter [Releases](https://github.com/hasz2k/SiloWhisper/releases).
2. Lade im Startbildschirm die Modelle **small** und **large-v3-turbo** herunter.
3. Nimm eine beliebige Aufnahme von etwa 10 Minuten (sie verlässt deinen Computer nicht). Transkribiere sie mit jedem Modell und stoppe die Zeit, vom Klick auf Start bis zum fertigen Text.
4. Optional: Lass den KI-Assistenten eine Zusammenfassung schreiben und sag uns, ob es geklappt hat.
5. Klicke auf **📋 Logs kopieren**. Die App kopiert einen Bericht über dein System (Betriebssystem, Grafikkarte, welche Geräte Vulkan sieht). Der Bericht enthält **keine Aufnahmen und keine Transkripte**.

**So teilst du die Ergebnisse**

Öffne ein [Issue](https://github.com/hasz2k/SiloWhisper/issues/new) mit dem Titel `[Test] <deine Grafikkarte>` und füge hinzu:
- den Bericht aus **📋 Logs kopieren** und deine NVIDIA-Treiberversion,
- die Länge der Aufnahme und die Zeit für jedes Modell,
- ob die Auslastung der Grafikkarte oder der Lüfter während der Transkription gestiegen ist (falls du darauf geachtet hast),
- alles, was nicht funktioniert hat, auch Kleinigkeiten.

Danke! Jedes Ergebnis kommt ins README, damit andere wissen, was sie erwarten können.
