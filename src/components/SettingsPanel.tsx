import { useEffect, useState } from "react";
import type { Lang } from "../i18n";
import { useLanguage } from "../LanguageContext";
import {
  type ComputeDevice,
  type Engine,
  type LlmBackendStatus,
  listLlmModels,
  listOllamaModels,
  type OllamaModelInfo,
  OLLAMA_ID_PREFIX,
  type WhisperModelInfo,
} from "../lib/tauri";
import { Notice, Switch } from "./controls";
import { ModelManager } from "./ModelManager";
import { RecordingsCard } from "./RecordingsCard";
import { formatGb } from "./ModelFit";

type Props = {
  engine: Engine;
  /** Silnik macOS działa na tym komputerze, więc jest na liście. */
  appleAvailable: boolean;
  onEngine: (engine: Engine) => void;
  /** Czy model Parakeet jest pobrany; null = jeszcze sprawdzamy. */
  parakeetReady: boolean | null;
  /** Postęp pobierania w procentach; null = nic się nie pobiera. */
  parakeetDownload: number | null;
  parakeetError: string | null;
  onDownloadParakeet: () => void;
  onDeleteParakeet: () => void;
  models: WhisperModelInfo[];
  activeModelId: string;
  onSelectModel: (id: string) => void;
  onModelsChanged: (models: WhisperModelInfo[]) => void;
  devices: ComputeDevice[];
  whisperDevice: string;
  onWhisperDevice: (id: string) => void;
  llmDevice: string;
  onLlmDevice: (id: string) => void;
  vadEnabled: boolean;
  onToggleVad: () => void;
  vocabulary: string;
  onVocabulary: (value: string) => void;
  llmBackend: LlmBackendStatus | null;
  /** Zapisany wybór użytkownika; brak = model wybiera program. */
  activeLlmId: string | undefined;
  onSelectLlm: (id: string) => void;
  onRefreshLlm: () => void;
  /** Trwa nagrywanie albo transkrypcja: nagrań nie wolno wtedy usuwać. */
  busy: boolean;
};

/** Ekran ustawień: modele, karta graficzna albo procesor, słownik i język programu. */
export function SettingsPanel(p: Props) {
  const { t, lang, setLang } = useLanguage();
  const [manager, setManager] = useState<"whisper" | "llm" | null>(null);
  const [llmModels, setLlmModels] = useState<WhisperModelInfo[]>([]);
  const [ollamaModels, setOllamaModels] = useState<OllamaModelInfo[]>([]);

  /** Listy modeli są już wczytane: dopiero wtedy wiadomo, że wybranego modelu brakuje. */
  const [llmListsReady, setLlmListsReady] = useState(false);

  async function refreshLlmModels() {
    const [llm, ollama] = await Promise.allSettled([listLlmModels(), listOllamaModels()]);
    if (llm.status === "fulfilled") setLlmModels(llm.value);
    if (ollama.status === "fulfilled") setOllamaModels(ollama.value);
    setLlmListsReady(true);
  }
  useEffect(() => {
    refreshLlmModels();
    p.onRefreshLlm();
  }, []);

  const installed = p.models.filter((m) => m.installed);
  const installedLlm = llmModels.filter((m) => m.installed);
  const usesOllama = p.llmBackend?.active_backend === "ollama";
  const llmInUse = usesOllama
    ? OLLAMA_ID_PREFIX + (p.llmBackend?.ollama_model ?? "")
    : (installedLlm.find((m) => m.name === p.llmBackend?.sidecar_model_name)?.id ?? "");
  // Lista pokazuje zapisany wybór, także gdy chwilowo działa model zapasowy; bez wyboru: model używany przez program.
  const llmShown = p.activeLlmId ?? llmInUse;
  const llmKnown = [...installedLlm, ...ollamaModels].some((m) => m.id === llmShown);
  const llmMissing = llmListsReady && p.activeLlmId !== undefined && !llmKnown;
  // Wybrany model jest, ale program go nie wczyta, bo zatrzymałby komputer.
  const llmTooLarge =
    p.activeLlmId !== undefined && p.activeLlmId !== llmInUse && [...installedLlm, ...ollamaModels].some((m) => m.id === p.activeLlmId && m.fit === "insufficient");
  const llmShownName =
    llmModels.find((m) => m.id === llmShown)?.name ??
    (llmShown.startsWith(OLLAMA_ID_PREFIX) ? `${llmShown.slice(OLLAMA_ID_PREFIX.length)} · Ollama` : llmShown);
  const llmInUseName = p.llmBackend?.ollama_model ?? p.llmBackend?.sidecar_model_name;

  const deviceName = (d: ComputeDevice) => `${d.name} (${formatGb(d.memory_gb, lang)})`;
  const whisperDevices: { id: string; name: string; note?: string; slow?: boolean }[] = [
    { id: "", name: t("deviceAuto"), note: p.devices[0] ? t("deviceAutoNote").replace("{device}", () => p.devices[0].name) : undefined },
    ...p.devices.map((d) => ({ id: d.id, name: d.name, note: formatGb(d.memory_gb, lang) })),
    { id: "cpu", name: t("deviceCpu"), note: t("deviceCpuNote"), slow: true },
  ];

  return (
    <>
      <header className="page__header">
        <div>
          <h1>{t("settingsTitle")}</h1>
          <p>{t("settingsSubtitle")}</p>
        </div>
      </header>

      <div className="settings">
        <section className="card settings__card" aria-labelledby="set-speech">
          <h2 id="set-speech">{t("navSpeech")}</h2>
          <label className="field">
            <span className="field__label">{t("engineLabel")}</span>
            <select className="select" value={p.engine} disabled={p.parakeetDownload !== null} onChange={(e) => p.onEngine(e.target.value as Engine)}>
              <option value="whisper">{t("engineWhisper")}</option>
              <option value="parakeet">{t("engineParakeet")}</option>
              {p.appleAvailable && <option value="apple">{t("engineApple")}</option>}
            </select>
          </label>
          {p.engine === "parakeet" && (
            <>
              <div className="hint">{t("parakeetHint")}</div>
              {p.parakeetDownload !== null ? (
                <Notice>{t("parakeetDownloading").replace("{p}", String(p.parakeetDownload))}</Notice>
              ) : p.parakeetReady === false ? (
                <Notice
                  kind="warn"
                  action={<button type="button" className="btn btn--sm btn--accent" onClick={p.onDownloadParakeet}>{t("parakeetDownload")}</button>}
                >
                  {t("parakeetNotInstalled")}
                </Notice>
              ) : p.parakeetReady ? (
                <Notice action={<button type="button" className="btn btn--sm" onClick={p.onDeleteParakeet}>{t("parakeetDelete")}</button>}>
                  {t("parakeetInstalled")}
                </Notice>
              ) : null}
              {p.parakeetError && <Notice kind="error">{p.parakeetError}</Notice>}
              <div className="hint">{t("parakeetWhisperStill")}</div>
            </>
          )}
          <div className="field">
            <label className="field__label" htmlFor="set-model">{t("settingsModel")}</label>
            <div className="field__row">
              <select
                id="set-model"
                className="select"
                value={p.activeModelId}
                onChange={(e) => p.onSelectModel(e.target.value)}
                disabled={installed.length === 0}
              >
                {installed.map((m) => (
                  <option key={m.id} value={m.id}>{m.name}</option>
                ))}
              </select>
              <button type="button" className="btn" onClick={() => setManager("whisper")}>{t("settingsManage")}</button>
            </div>
          </div>
          <fieldset className="options">
            <legend className="field__label">{t("settingsDevice")}</legend>
            {whisperDevices.map((d) => (
              <label key={d.id} className="option">
                <input type="radio" name="whisper-device" checked={p.whisperDevice === d.id} onChange={() => p.onWhisperDevice(d.id)} />
                <span className="option__text">
                  <strong>{d.name}</strong>
                  {d.note && <span className="hint">{d.note}</span>}
                </span>
                {d.slow && <span className="badge badge--warn">{t("deviceSlower")}</span>}
              </label>
            ))}
          </fieldset>
          <div className="hint">{t("settingsDeviceHint")}</div>
          <div className="settings__split">
            <Switch label={t("vadLabel")} checked={p.vadEnabled} onChange={p.onToggleVad} />
            <div className="hint">{t("vadHint")}</div>
          </div>
        </section>

        <div className="settings__column">
          <section className="card settings__card" aria-labelledby="set-ai">
            <h2 id="set-ai">{t("settingsAssistant")}</h2>
            <div className="field">
              <label className="field__label" htmlFor="set-llm">{t("settingsModel")}</label>
              <div className="field__row">
                <select
                  id="set-llm"
                  className="select"
                  value={llmShown}
                  onChange={(e) => p.onSelectLlm(e.target.value)}
                  disabled={installedLlm.length + ollamaModels.length === 0}
                >
                  {!llmKnown && (
                    <option value={llmShown} disabled>
                      {llmMissing
                        ? t("settingsModelMissing").replace("{model}", () => llmShownName)
                        : llmShown
                          ? llmShownName
                          : p.llmBackend === null
                            ? "…"
                            : t("headerNoAi")}
                    </option>
                  )}
                  {installedLlm.map((m) => (
                    <option key={m.id} value={m.id}>{m.name}</option>
                  ))}
                  {ollamaModels.map((m) => (
                    <option key={m.id} value={m.id}>{m.name} · Ollama</option>
                  ))}
                </select>
                <button type="button" className="btn" onClick={() => setManager("llm")}>{t("settingsManage")}</button>
              </div>
            </div>
            {llmTooLarge && p.llmBackend !== null && (
              <Notice kind="warn">
                {t(llmInUseName ? "settingsTooLarge" : "settingsTooLargeNone")
                  .replace("{wanted}", () => llmShownName)
                  .replace("{used}", () => llmInUseName ?? "")}
              </Notice>
            )}
            {llmMissing && p.llmBackend !== null && (
              <Notice kind="warn">
                {t(llmInUseName ? "settingsFallback" : "settingsNoFallback")
                  .replace("{wanted}", () => llmShownName)
                  .replace("{used}", () => llmInUseName ?? "")}
              </Notice>
            )}
            {p.llmBackend !== null && !p.llmBackend.ollama_running && (
              <Notice
                action={
                  <button
                    type="button"
                    className="btn btn--sm"
                    onClick={() => {
                      refreshLlmModels();
                      p.onRefreshLlm();
                    }}
                  >
                    {t("settingsOllamaRetry")}
                  </button>
                }
              >
                {t("settingsOllamaOff")}
              </Notice>
            )}
            <label className="field">
              <span className="field__label">{t("settingsDevice")}</span>
              <select
                className="select"
                value={usesOllama ? "" : p.llmDevice}
                onChange={(e) => p.onLlmDevice(e.target.value)}
                disabled={usesOllama}
              >
                {usesOllama ? (
                  <option value="">{t("deviceOllama")}</option>
                ) : (
                  <>
                    <option value="">{t("deviceAuto")}</option>
                    {p.devices.map((d) => (
                      <option key={d.id} value={d.id}>{deviceName(d)}</option>
                    ))}
                    <option value="cpu">{t("deviceCpu")}</option>
                  </>
                )}
              </select>
            </label>
            <div className="hint">{t(usesOllama ? "settingsOllamaHint" : "settingsAssistantHint")}</div>
          </section>

          <section className="card settings__card" aria-labelledby="set-words">
            <h2 id="set-words">{t("vocabularyLabel")}</h2>
            <textarea
              className="input"
              aria-labelledby="set-words"
              rows={4}
              maxLength={2000}
              value={p.vocabulary}
              placeholder={t("vocabularyPlaceholder")}
              onChange={(e) => p.onVocabulary(e.target.value)}
            />
            <div className="hint">{t("vocabularyHint")}</div>
            {p.engine === "apple" && <Notice kind="warn">{t("engineAppleNoVocabulary")}</Notice>}
            {p.engine === "parakeet" && <Notice kind="warn">{t("parakeetNoVocabulary")}</Notice>}
          </section>

          <RecordingsCard busy={p.busy} />

          <section className="card settings__card" aria-labelledby="set-program">
            <h2 id="set-program">{t("settingsProgram")}</h2>
            <label className="field">
              <span className="field__label">{t("settingsUiLanguage")}</span>
              <select className="select" value={lang} onChange={(e) => setLang(e.target.value as Lang)}>
                <option value="pl">Polski</option>
                <option value="en">English</option>
                <option value="de">Deutsch</option>
              </select>
            </label>
          </section>
        </div>
      </div>

      {manager && (
        <ModelManager
          kind={manager}
          activeModelId={manager === "llm" ? llmShown : p.activeModelId}
          onSelectModel={manager === "llm" ? p.onSelectLlm : p.onSelectModel}
          onModelsChanged={(list) => {
            if (manager === "whisper") p.onModelsChanged(list);
            else p.onRefreshLlm();
          }}
          onClose={() => {
            setManager(null);
            refreshLlmModels();
            p.onRefreshLlm();
          }}
        />
      )}
    </>
  );
}
