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
import { ModelManager } from "./ModelManager";
import { formatGb } from "./ModelFit";

type Props = {
  /** null: silnika macOS nie ma na tym komputerze, więc nie pokazujemy wyboru. */
  engine: Engine | null;
  onEngine: (engine: Engine) => void;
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
  onClose: () => void;
};

/** Okno ustawień: modele, karta graficzna albo procesor, słownik i język programu. */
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
  const llmShownName =
    llmModels.find((m) => m.id === llmShown)?.name ??
    (llmShown.startsWith(OLLAMA_ID_PREFIX) ? `${llmShown.slice(OLLAMA_ID_PREFIX.length)} · Ollama` : llmShown);
  const llmInUseName = p.llmBackend?.ollama_model ?? p.llmBackend?.sidecar_model_name;

  function deviceOptions() {
    return (
      <>
        <option value="">{t("deviceAuto")}</option>
        {p.devices.map((d) => (
          <option key={d.id} value={d.id}>
            {d.name} ({formatGb(d.memory_gb)})
          </option>
        ))}
        <option value="cpu">{t("deviceCpu")}</option>
      </>
    );
  }

  if (manager) {
    return (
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
    );
  }

  return (
    <div className="modal-overlay" role="dialog" aria-modal="true" aria-labelledby="settings-title">
      <div className="modal settings">
        <div className="modal__header">
          <h2 id="settings-title" className="modal__title">{t("settingsTitle")}</h2>
          <button className="btn" onClick={p.onClose}>{t("modelsClose")}</button>
        </div>

        <section className="settings__section">
          <h3 className="settings__heading">{t("settingsTranscription")}</h3>
          {p.engine && (
            <div className="settings__row">
              <label htmlFor="set-engine">{t("engineLabel")}</label>
              <select id="set-engine" className="btn" value={p.engine} onChange={(e) => p.onEngine(e.target.value as Engine)}>
                <option value="whisper">{t("engineWhisper")}</option>
                <option value="apple">{t("engineApple")}</option>
              </select>
            </div>
          )}
          <div className="settings__row">
            <label htmlFor="set-model">{t("settingsModel")}</label>
            <select
              id="set-model"
              className="btn"
              value={p.activeModelId}
              onChange={(e) => p.onSelectModel(e.target.value)}
              disabled={installed.length === 0}
            >
              {installed.map((m) => (
                <option key={m.id} value={m.id}>{m.name}</option>
              ))}
            </select>
            <button className="btn" onClick={() => setManager("whisper")}>{t("settingsManage")}</button>
          </div>
          <div className="settings__row">
            <label htmlFor="set-device">{t("settingsDevice")}</label>
            <select id="set-device" className="btn" value={p.whisperDevice} onChange={(e) => p.onWhisperDevice(e.target.value)}>
              {deviceOptions()}
            </select>
          </div>
          <div className="vocabulary__hint">{t("settingsDeviceHint")}</div>
          <label className="settings__check">
            <input type="checkbox" checked={p.vadEnabled} onChange={p.onToggleVad} />
            {t("vadLabel")}
          </label>
          <div className="vocabulary__hint">{t("vadHint")}</div>
          <div className="vocabulary">
            <label className="vocabulary__label" htmlFor="set-vocabulary">{t("vocabularyLabel")}</label>
            <textarea
              id="set-vocabulary"
              className="vocabulary__input"
              rows={3}
              maxLength={2000}
              value={p.vocabulary}
              placeholder={t("vocabularyPlaceholder")}
              onChange={(e) => p.onVocabulary(e.target.value)}
            />
            <div className="vocabulary__hint">{t("vocabularyHint")}</div>
            {p.engine === "apple" && (
              <div className="vocabulary__hint vocabulary__hint--warn">⚠ {t("engineAppleNoVocabulary")}</div>
            )}
          </div>
        </section>

        <section className="settings__section">
          <h3 className="settings__heading">{t("settingsAssistant")}</h3>
          <div className="settings__row">
            <label htmlFor="set-llm">{t("settingsModel")}</label>
            <select
              id="set-llm"
              className="btn"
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
            <button className="btn" onClick={() => setManager("llm")}>{t("settingsManage")}</button>
          </div>
          {llmMissing && p.llmBackend !== null && (
            <div className="vocabulary__hint vocabulary__hint--warn" role="status">
              ⚠ {t(llmInUseName ? "settingsFallback" : "settingsNoFallback")
                .replace("{wanted}", () => llmShownName)
                .replace("{used}", () => llmInUseName ?? "")}
            </div>
          )}
          <div className="settings__row">
            <label htmlFor="set-llm-device">{t("settingsDevice")}</label>
            <select
              id="set-llm-device"
              className="btn"
              value={usesOllama ? "" : p.llmDevice}
              onChange={(e) => p.onLlmDevice(e.target.value)}
              disabled={usesOllama}
            >
              {usesOllama ? <option value="">{t("deviceOllama")}</option> : deviceOptions()}
            </select>
          </div>
          <div className="vocabulary__hint">{t(usesOllama ? "settingsOllamaHint" : "settingsAssistantHint")}</div>
          {p.llmBackend !== null && !p.llmBackend.ollama_running && (
            <div className="settings__row">
              <div className="vocabulary__hint">{t("settingsOllamaOff")}</div>
              <button
                className="btn"
                onClick={() => {
                  refreshLlmModels();
                  p.onRefreshLlm();
                }}
              >
                {t("settingsOllamaRetry")}
              </button>
            </div>
          )}
        </section>

        <section className="settings__section">
          <h3 className="settings__heading">{t("settingsProgram")}</h3>
          <div className="settings__row">
            <label htmlFor="set-lang">{t("settingsUiLanguage")}</label>
            <select id="set-lang" className="btn" value={lang} onChange={(e) => setLang(e.target.value as Lang)}>
              <option value="pl">🇵🇱 Polski</option>
              <option value="en">🇬🇧 English</option>
              <option value="de">🇩🇪 Deutsch</option>
            </select>
          </div>
        </section>
      </div>
    </div>
  );
}
