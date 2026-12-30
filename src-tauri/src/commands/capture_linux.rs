use super::AudioSource;
use crate::commands::capture_mix::{mix_wav_files, RATE};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::State;

pub const SUPPORTED: bool = true;
pub const MIX_SUPPORTED: bool = true;

/// Napisy na żywo czytają pliki nagrania w trakcie zapisu.
pub const LIVE_SUPPORTED: bool = true;

/// Pliki zapisywane teraz przez nagrywanie (dla napisów na żywo); pusto, gdy nic się nie nagrywa.
pub fn live_files(state: &CaptureState) -> Vec<PathBuf> {
    if let Some(mix) = lock(&state.mix).as_ref() {
        return vec![mix.mic_part.clone(), mix.sys_part.clone()];
    }
    if lock(&state.recorder).is_none() {
        return Vec::new();
    }
    lock(&state.output_path).iter().map(PathBuf::from).collect()
}

/// Drugi proces nagrywania mieszanego (mikrofon) i to, co trzeba posprzątać po zatrzymaniu.
pub struct MixSession {
    mic: Child,
    mic_part: PathBuf,
    sys_part: PathBuf,
    /// Karta słuchawek Bluetooth i jej profil sprzed nagrywania (do przywrócenia).
    restore_profile: Option<(String, String)>,
}

pub struct CaptureState {
    pub recorder: Mutex<Option<Child>>,
    pub output_path: Mutex<Option<String>>,
    pub mix: Mutex<Option<MixSession>>,
    /// Stan sprzed przełączenia dźwięku na wybrane wyjście (do przywrócenia po nagrywaniu).
    pub restore_default_sink: Mutex<Option<SinkRestore>>,
}

impl Default for CaptureState {
    fn default() -> Self {
        Self {
            recorder: Mutex::new(None),
            output_path: Mutex::new(None),
            mix: Mutex::new(None),
            restore_default_sink: Mutex::new(None),
        }
    }
}

/// Profil słuchawek Bluetooth z mikrofonem w jakości 16 kHz (mSBC). Bez wymuszenia
/// WirePlumber potrafi wybrać CVSD (8 kHz), co wyraźnie pogarsza transkrypcję.
const MSBC_PROFILE: &str = "headset-head-unit";

/// Z wyjścia `LC_ALL=C pactl list cards` wyciąga dla karty `card` aktywny profil
/// i nazwy profili z „available: yes”. None, gdy karty nie ma.
pub fn parse_card_profiles(text: &str, card: &str) -> Option<(String, Vec<String>)> {
    let lines = text.lines().collect::<Vec<_>>();
    let mut active_profile: Option<String> = None;
    let mut profiles_section_start = false;
    let mut found_card = false;
    let mut result_names: Vec<String> = Vec::new();

    for line in lines.iter() {
        let trimmed = line.trim();

        // Look for the card section start
        if !found_card && trimmed == format!("Name: {}", card) {
            found_card = true;
            continue;
        }

        // If we are inside a card section (after finding Name: card and before next Card #)
        if found_card {
            // Stop at the next "Card #" line
            if trimmed.starts_with("Card #") {
                break;
            }

            // Check for Active Profile:
            if trimmed.starts_with("Active Profile:") {
                profiles_section_start = false;
                let rest = trimmed.strip_prefix("Active Profile:").unwrap_or("");
                active_profile = Some(rest.trim().to_string());
                continue;
            }

            // Check for Profiles: section start
            if trimmed == "Profiles:" {
                profiles_section_start = true;
                continue;
            }

            // If we are in the profiles section, look for available profiles
            if profiles_section_start {
                // Stop at lines ending with ':' or starting with 'Active Profile:' (handled above)
                // A profile line looks like "name: description (... available: yes)"
                if trimmed.ends_with(':') {
                    profiles_section_start = false;
                    continue;
                }

                // Check if this is a valid profile line with available: yes
                if trimmed.ends_with("available: yes)") {
                    // Extract name (text before the first ':')
                    if let Some(name) = trimmed.split(':').next() {
                        result_names.push(name.trim().to_string());
                    }
                }
            }
        }
    }

    active_profile.map(|active| (active, result_names))
}

/// Blokada odporna na „zatrucie” (panikę w innym wątku): stan nagrywania i tak trzeba posprzątać.
fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn pactl(args: &[&str]) -> Result<String, String> {
    let out = Command::new("pactl")
        .env("LC_ALL", "C")
        .args(args)
        .output()
        .map_err(|e| format!("Błąd uruchamiania pactl: {}", e))?;
    if !out.status.success() {
        return Err(format!("pactl {} zakończył się błędem", args.join(" ")));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn sink_exists(name: &str) -> bool {
    pactl(&["list", "sinks", "short"])
        .map(|t| t.lines().any(|l| l.split_whitespace().nth(1) == Some(name)))
        .unwrap_or(false)
}

/// Mikrofon słuchawek Bluetooth (`bluez_input.08:EB:…`): przełącza kartę na mSBC, jeśli ma taki profil,
/// i czeka, aż wyjście słuchawek powstanie od nowa (zmiana profilu je odtwarza).
/// Zwraca kartę i poprzedni profil do przywrócenia po nagraniu.
fn prepare_bluetooth_mic(mic: &str, sink: &str) -> Option<(String, String)> {
    let addr = mic.strip_prefix("bluez_input.")?.split('.').next()?.replace(':', "_");
    let card = format!("bluez_card.{addr}");
    let (active, available) = parse_card_profiles(&pactl(&["list", "cards"]).ok()?, &card)?;
    if active == MSBC_PROFILE || !available.iter().any(|p| p == MSBC_PROFILE) {
        return None;
    }
    pactl(&["set-card-profile", &card, MSBC_PROFILE]).ok()?;
    // Stare wyjście znika, nowe pojawia się pod tą samą nazwą: czekamy chwilę i sprawdzamy.
    std::thread::sleep(Duration::from_millis(700));
    let deadline = Instant::now() + Duration::from_secs(3);
    while sink.contains(&addr) && !sink_exists(sink) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(100));
    }
    Some((card, active))
}

/// Domyślne wyjście i położenie każdego strumienia (id strumienia, numer wyjścia) sprzed przełączenia.
pub struct SinkRestore {
    default_sink: String,
    streams: Vec<(String, String)>,
}

/// Strumienie odtwarzania: (id, numer wyjścia) z `pactl list sink-inputs short`.
fn sink_inputs() -> Vec<(String, String)> {
    pactl(&["list", "sink-inputs", "short"])
        .map(|t| {
            t.lines()
                .filter_map(|l| {
                    let mut cols = l.split_whitespace();
                    Some((cols.next()?.to_string(), cols.next()?.to_string()))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Wybrane wyjście inne niż domyślne: przełącza na nie dźwięk systemu (jak ręcznie w mikserze),
/// żeby słychać i nagrywać to samo. Przenosi też strumienie przypięte do innych wyjść.
fn switch_default_sink(sink: &str) -> Option<SinkRestore> {
    let current = pactl(&["get-default-sink"]).ok()?;
    if current == sink || current.is_empty() {
        return None;
    }
    let streams = sink_inputs();
    pactl(&["set-default-sink", sink]).ok()?;
    for (id, _) in &streams {
        let _ = pactl(&["move-sink-input", id, sink]);
    }
    Some(SinkRestore { default_sink: current, streams })
}

/// Przywraca domyślne wyjście i odsyła strumienie tam, gdzie grały przed nagrywaniem.
/// Strumienie, które w tym czasie powstały albo zniknęły, zostają, jak są.
fn restore_default_sink(state: &CaptureState) {
    let Some(r) = lock(&state.restore_default_sink).take() else {
        return;
    };
    let _ = pactl(&["set-default-sink", &r.default_sink]);
    for (id, sink) in &r.streams {
        let _ = pactl(&["move-sink-input", id, sink]);
    }
}

fn spawn_pw_record(target: &str, capture_sink: bool, path: &PathBuf) -> Result<Child, String> {
    let mut cmd = Command::new("pw-record");
    cmd.arg("--target").arg(target);
    if capture_sink {
        cmd.arg("-P").arg("{ stream.capture.sink = true }");
    }
    cmd.args(["--format", "s16", "--rate", &RATE.to_string(), "--channels", "1"])
        .arg(path)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Nie można uruchomić pw-record: {}", e))
}

/// Zatrzymuje pw-record sygnałem SIGINT (wtedy domyka nagłówek WAV) i czeka na koniec.
fn stop_child(child: &mut Child) {
    unsafe {
        libc::kill(child.id() as i32, libc::SIGINT);
    }
    let _ = child.wait();
}

/// Nagrywanie mikrofonu i dźwięku systemowego naraz: dwa procesy pw-record,
/// po zatrzymaniu pliki są miksowane w jeden (stop_system_capture).
pub fn start_mixed_capture(
    system_id: Option<String>,
    mic_id: String,
    state: &CaptureState,
) -> Result<(), String> {
    let mut recorder_guard = lock(&state.recorder);
    if recorder_guard.is_some() {
        return Err("Nagrywanie już trwa".to_string());
    }

    let sink = match system_id.as_deref() {
        None | Some("default-system") => pactl(&["get-default-sink"])?,
        Some(id) => id.strip_suffix(".monitor").unwrap_or(id).to_string(),
    };
    if sink.is_empty() {
        return Err("Nie można znaleźć domyślnego wyjścia audio".to_string());
    }
    let mic = if mic_id == "default-mic" {
        pactl(&["get-default-source"])?
    } else {
        mic_id
    };
    if mic.is_empty() || mic.ends_with(".monitor") {
        return Err("Wybierz mikrofon do nagrywania mieszanego".to_string());
    }

    // Najpierw profil słuchawek (ich wyjście powstaje wtedy od nowa), dopiero potem przenosimy dźwięk:
    // przeglądarka pauzuje film, gdy jego wyjście znika.
    let restore_profile = prepare_bluetooth_mic(&mic, &sink);
    eprintln!("[capture] mieszane: mikrofon={mic} wyjście={sink} profil_do_przywrócenia={restore_profile:?}");

    let dir = crate::commands::recordings::dir();
    // Nazwa z czasem startu: gdy miksowanie się nie uda, następne nagranie nie skasuje surowych plików.
    let id = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    let mic_part = dir.join(format!("silowhisper-mix-mic-{id}.wav"));
    let sys_part = dir.join(format!("silowhisper-mix-sys-{id}.wav"));

    // Najpierw mikrofon: jego otwarcie może jeszcze przełączyć profil słuchawek.
    let mut mic_child = match spawn_pw_record(&mic, false, &mic_part) {
        Ok(c) => c,
        Err(e) => {
            if let Some((card, profile)) = &restore_profile {
                let _ = pactl(&["set-card-profile", card, profile]);
            }
            return Err(e);
        }
    };
    // Słuchawki bez mSBC: WirePlumber przełącza profil dopiero teraz i odtwarza wyjście słuchawek.
    // Przechwytywanie wyjścia podpinamy po przełączeniu, inaczej nagrałoby ciszę.
    let bt_addr = match restore_profile {
        None => mic.strip_prefix("bluez_input.").map(|a| a.replace(':', "_")),
        Some(_) => None,
    };
    if bt_addr.is_some_and(|addr| sink.contains(&addr)) {
        std::thread::sleep(Duration::from_millis(1500));
        let deadline = Instant::now() + Duration::from_secs(3);
        while !sink_exists(&sink) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    *lock(&state.restore_default_sink) = switch_default_sink(&sink);
    let sys_child = match spawn_pw_record(&sink, true, &sys_part) {
        Ok(c) => c,
        Err(e) => {
            stop_child(&mut mic_child);
            let _ = std::fs::remove_file(&mic_part);
            restore_default_sink(state);
            if let Some((card, profile)) = &restore_profile {
                let _ = pactl(&["set-card-profile", card, profile]);
            }
            return Err(e);
        }
    };

    *recorder_guard = Some(sys_child);
    *lock(&state.output_path) =
        Some(super::capture_file().to_string_lossy().into_owned());
    *lock(&state.mix) = Some(MixSession {
        mic: mic_child,
        mic_part,
        sys_part,
        restore_profile,
    });
    Ok(())
}

pub fn list_audio_sources() -> Result<Vec<AudioSource>, String> {
    let mut sources = vec![
        AudioSource {
            id: "default-system".to_string(),
            name: "Default system audio".to_string(),
            kind: "system".to_string(),
        },
        AudioSource {
            id: "default-mic".to_string(),
            name: "Default microphone".to_string(),
            kind: "mic".to_string(),
        },
    ];

    if let Ok(output) = Command::new("pactl").args(["list", "sources"]).output() {
        if output.status.success() {
            let stdout = String::from_utf8_lossy(&output.stdout);
            let mut current_name: Option<String> = None;
            let mut current_desc: Option<String> = None;

            for line in stdout.lines() {
                let trimmed = line.trim();
                if trimmed.starts_with("Source #") {
                    if let (Some(id), Some(desc)) = (current_name.take(), current_desc.take()) {
                        let kind = if id.ends_with(".monitor") {
                            "system"
                        } else {
                            "mic"
                        };
                        sources.push(AudioSource {
                            id,
                            name: desc,
                            kind: kind.to_string(),
                        });
                    }
                } else if let Some(rest) = trimmed.strip_prefix("Name:") {
                    current_name = Some(rest.trim().to_string());
                } else if let Some(rest) = trimmed.strip_prefix("Description:") {
                    current_desc = Some(rest.trim().to_string());
                }
            }

            if let (Some(id), Some(desc)) = (current_name, current_desc) {
                let kind = if id.ends_with(".monitor") {
                    "system"
                } else {
                    "mic"
                };
                sources.push(AudioSource {
                    id,
                    name: desc,
                    kind: kind.to_string(),
                });
            }
        }
    }

    Ok(sources)
}

pub fn start_system_capture(
    source_id: Option<String>,
    state: State<CaptureState>,
) -> Result<(), String> {
    let mut recorder_guard = lock(&state.recorder);

    if recorder_guard.is_some() {
        return Err("Nagrywanie już trwa".to_string());
    }

    let selected = source_id.unwrap_or_else(|| "default-system".to_string());

    let (target_node, capture_sink) = if selected == "default-system" {
        let output = Command::new("pactl")
            .arg("get-default-sink")
            .output()
            .map_err(|e| format!("Błąd uruchamiania pactl: {}", e))?;
        let sink_name = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if sink_name.is_empty() {
            return Err("Nie można znaleźć domyślnego wyjścia audio".to_string());
        }
        (sink_name, true)
    } else if selected == "default-mic" {
        let output = Command::new("pactl")
            .arg("get-default-source")
            .output()
            .map_err(|e| format!("Błąd uruchamiania pactl: {}", e))?;
        let mic_name = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if mic_name.is_empty() {
            return Err("Nie można znaleźć domyślnego mikrofonu".to_string());
        }
        (mic_name, false)
    } else if let Some(sink) = selected.strip_suffix(".monitor") {
        // Konkretne wyjście: na czas nagrywania przełączamy na nie dźwięk systemu.
        *lock(&state.restore_default_sink) = switch_default_sink(sink);
        (sink.to_string(), true)
    } else {
        (selected, false)
    };

    let temp_path = super::capture_file();
    let path_str = temp_path.to_string_lossy().to_string();

    let mut cmd = Command::new("pw-record");
    cmd.arg("--target").arg(&target_node);
    if capture_sink {
        cmd.arg("-P").arg("{ stream.capture.sink = true }");
    }
    let child = cmd
        .arg("--format")
        .arg("s16")
        .arg("--rate")
        .arg("16000")
        .arg("--channels")
        .arg("1")
        .arg(&path_str)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| {
            restore_default_sink(&state);
            format!("Nie można uruchomić pw-record: {}", e)
        })?;

    *recorder_guard = Some(child);
    *lock(&state.output_path) = Some(path_str);

    Ok(())
}

pub fn stop_system_capture(state: State<CaptureState>) -> Result<String, String> {
    stop_capture(&state)
}

fn stop_capture(state: &CaptureState) -> Result<String, String> {
    // Blokada tylko na czas zabrania procesu: miksowanie długiego nagrania jej nie trzyma.
    let Some(mut child) = lock(&state.recorder).take() else {
        return Err("Nagrywanie nie jest aktywne".to_string());
    };
    stop_child(&mut child);
    let session = lock(&state.mix).take();
    let path = lock(&state.output_path).take();

    if let Some(mut s) = session {
        stop_child(&mut s.mic);
        let Some(path) = path.clone() else {
            restore_default_sink(state);
            if let Some((card, profile)) = &s.restore_profile {
                let _ = pactl(&["set-card-profile", card, profile]);
            }
            return Err("Brak ścieżki do pliku".to_string());
        };
        let result = mix_wav_files(&s.mic_part, &s.sys_part, std::path::Path::new(&path));
        if result.is_ok() {
            let _ = std::fs::remove_file(&s.mic_part);
            let _ = std::fs::remove_file(&s.sys_part);
        }
        // Najpierw odsyłamy strumienie na ich wyjścia, potem zmieniamy profil słuchawek
        // (zmiana profilu na chwilę usuwa wyjście słuchawek).
        restore_default_sink(state);
        if let Some((card, profile)) = &s.restore_profile {
            let _ = pactl(&["set-card-profile", card, profile]);
        }
        result.map_err(|e| {
            format!(
                "{e}. Surowe nagrania zostały w {} i {}",
                s.mic_part.display(),
                s.sys_part.display()
            )
        })?;
    }
    restore_default_sink(state);
    path.ok_or_else(|| "Brak ścieżki do pliku".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const CARDS: &str = "Card #67
\tName: bluez_card.08_EB_ED_FF_09_B9
\tDriver: module-bluez5-device.c
\tProfiles:
\t\toff: Off (sinks: 0, sources: 0, priority: 0, available: yes)
\t\ta2dp-sink: High Fidelity Playback (A2DP Sink, codec AAC) (sinks: 1, sources: 0, priority: 133, available: yes)
\t\theadset-head-unit-cvsd: Headset Head Unit (HSP/HFP, codec CVSD) (sinks: 1, sources: 1, priority: 5, available: yes)
\t\theadset-head-unit: Headset Head Unit (HSP/HFP, codec mSBC) (sinks: 1, sources: 1, priority: 6, available: no)
\tActive Profile: a2dp-sink
\tPorts:
\t\theadset-output: Headset (type: Headset, priority: 0, latency offset: 0 usec, available: yes)
Card #70
\tName: bluez_card.F4_4E_FD_50_BB_34
\tProfiles:
\t\ta2dp-sink: High Fidelity Playback (A2DP Sink, codec SBC) (sinks: 1, sources: 0, priority: 130, available: yes)
\tActive Profile: a2dp-sink
";

    /// Prawdziwe nagrywanie mieszane przez PipeWire: wirtualne wyjście z tonem 440 Hz + domyślny mikrofon.
    /// Uruchamiaj ręcznie: cargo test mixed_capture_records_system_audio -- --ignored --nocapture
    #[test]
    #[ignore]
    fn mixed_capture_records_system_audio() {
        let module = pactl(&["load-module", "module-null-sink", "sink_name=silowhisper_test"]).unwrap();
        let tone = std::env::temp_dir().join("silowhisper-tone.wav");
        let spec = hound::WavSpec { channels: 1, sample_rate: RATE, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
        let mut w = hound::WavWriter::create(&tone, spec).unwrap();
        for i in 0..RATE * 4 {
            let v = (i as f32 * 440.0 * std::f32::consts::TAU / RATE as f32).sin() * 16000.0;
            w.write_sample(v as i16).unwrap();
        }
        w.finalize().unwrap();
        std::thread::sleep(Duration::from_millis(500));

        let state = CaptureState::default();
        let default_before = pactl(&["get-default-sink"]).unwrap();
        let started = start_mixed_capture(Some("silowhisper_test.monitor".into()), "default-mic".into(), &state);
        let mut player = Command::new("pw-play").args(["--target", "silowhisper_test"]).arg(&tone).spawn().unwrap();
        std::thread::sleep(Duration::from_secs(3));
        let stopped = stop_capture(&state);
        let _ = player.kill();
        let _ = player.wait();
        let default_after = pactl(&["get-default-sink"]).unwrap();
        let _ = pactl(&["unload-module", &module]);
        started.unwrap();
        let out = stopped.unwrap();

        let samples: Vec<i16> = hound::WavReader::open(&out).unwrap().samples::<i16>().map(|s| s.unwrap()).collect();
        let rms = (samples.iter().map(|&s| (s as f64).powi(2)).sum::<f64>() / samples.len() as f64).sqrt();
        println!("plik {out}, {:.1} s, rms {rms:.0}", samples.len() as f64 / RATE as f64);
        assert!(samples.len() > RATE as usize * 2, "nagranie za krótkie");
        // Ton jest wyrównywany do RMS 3000 (capture_mix::TARGET_RMS); cisza dałaby prawie 0.
        assert!(rms > 2000.0, "brak tonu z wirtualnego wyjścia (rms {rms:.0})");
        assert_eq!(default_before, default_after, "domyślne wyjście nie zostało przywrócone");
    }

    #[test]
    fn parses_active_and_available_profiles() {
        let (active, avail) = parse_card_profiles(CARDS, "bluez_card.08_EB_ED_FF_09_B9").unwrap();
        assert_eq!(active, "a2dp-sink");
        assert_eq!(avail, vec!["off", "a2dp-sink", "headset-head-unit-cvsd"]);
    }

    #[test]
    fn second_card_and_missing_card() {
        let (active, avail) = parse_card_profiles(CARDS, "bluez_card.F4_4E_FD_50_BB_34").unwrap();
        assert_eq!(active, "a2dp-sink");
        assert_eq!(avail, vec!["a2dp-sink"]);
        assert!(parse_card_profiles(CARDS, "bluez_card.00").is_none());
        // Nazwa karty musi pasować w całości, nie jako przedrostek.
        assert!(parse_card_profiles(CARDS, "bluez_card.08_EB").is_none());
    }
}
