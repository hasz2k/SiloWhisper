import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import {
    deleteModel,
    downloadModel,
    getSystemInfo,
    listLlmModels,
    listModels,
    listOllamaModels,
    ModelKind,
    OllamaModelInfo,
    SystemInfo,
    WhisperModelInfo,
} from "../lib/tauri";
import { useLanguage } from "../LanguageContext";
import { modelNotes } from "../i18n";
import { Modal, Notice } from "./controls";
import { FitBadge, formatGb, SystemInfoLine } from "./ModelFit";

type Props = {
    /** "whisper" (domyślnie) lub "llm" — modele GGUF dla asystenta AI. */
    kind?: ModelKind;
    activeModelId: string;
    onSelectModel: (id: string) => void;
    onModelsChanged: (models: WhisperModelInfo[]) => void;
    onClose: () => void;
};

type ProgressPayload = {
    model_id: string;
    downloaded: number;
    total: number;
    percent: number;
};

export function ModelManager({
    kind = "whisper",
    activeModelId,
    onSelectModel,
    onModelsChanged,
    onClose,
}: Props) {
    const { t, lang } = useLanguage();
    const [models, setModels] = useState<WhisperModelInfo[]>([]);
    const [ollamaModels, setOllamaModels] = useState<OllamaModelInfo[]>([]);
    const [sys, setSys] = useState<SystemInfo | null>(null);
    const [downloadingId, setDownloadingId] = useState<string | null>(null);
    const [progress, setProgress] = useState<number>(0);
    const [error, setError] = useState<string | null>(null);

    const fetchList = kind === "llm" ? listLlmModels : listModels;
    // Whisper musi mieć zawsze co najmniej jeden model; LLM jest opcjonalny.
    const minInstalled = kind === "llm" ? 0 : 1;

    async function refresh() {
        const list = await fetchList();
        setModels(list);
        onModelsChanged(list);
    }

    useEffect(() => {
        refresh().catch((e) => setError(String(e)));
        getSystemInfo().then(setSys).catch(() => {});
        if (kind === "llm") listOllamaModels().then(setOllamaModels).catch(() => {});
    }, []);

    useEffect(() => {
        let unlisten: (() => void) | undefined;
        listen<ProgressPayload>("model-download-progress", (event) => {
            if (event.payload.model_id === downloadingId) {
                setProgress(event.payload.percent);
            }
        }).then((fn) => {
            unlisten = fn;
        });
        return () => {
            if (unlisten) unlisten();
        };
    }, [downloadingId]);

    async function handleDownload(id: string) {
        setDownloadingId(id);
        setProgress(0);
        setError(null);
        try {
            await downloadModel(id);
            await refresh();
            onSelectModel(id);
        } catch (e: any) {
            setError(e?.message ?? String(e));
        } finally {
            setDownloadingId(null);
        }
    }

    async function handleDelete(id: string) {
        setError(null);
        try {
            await deleteModel(id);
            const updated = await fetchList();
            setModels(updated);
            onModelsChanged(updated);
            if (activeModelId === id) {
                const nextInstalled = updated.find((m) => m.installed);
                if (nextInstalled) onSelectModel(nextInstalled.id);
            }
        } catch (e: any) {
            setError(e?.message ?? String(e));
        }
    }

    const installedCount = models.filter((m) => m.installed).length;

    const active = <span className="badge badge--done">{t("modelsActive")}</span>;

    return (
        <Modal title={t(kind === "llm" ? "llmModelsModalTitle" : "modelsModalTitle")} onClose={onClose} busy={downloadingId !== null} wide>
                <SystemInfoLine info={sys} />

                {error && <Notice kind="error">{error}</Notice>}

                {models.map((m) => (
                    <div key={m.id} className="model-row">
                        <div className="model-row__text">
                            <div>
                                <strong>{m.name}</strong>{" "}
                                <span className="hint">
                                    ({m.installed && m.installed_size_mb ? `${m.installed_size_mb} MB` : `~${m.approx_size_mb} MB`})
                                </span>
                            </div>
                            {modelNotes[lang][m.id] && <div className="hint">{modelNotes[lang][m.id]}</div>}
                            <div className="hint model-row__fit">
                                <span>{t("setupNeeds")} {formatGb(m.memory_gb, lang)}</span>
                                <FitBadge fit={m.fit} />
                            </div>
                        </div>
                        <div className="model-row__actions">
                            {downloadingId === m.id ? (
                                <span className="badge badge--running">{progress}%</span>
                            ) : m.installed ? (
                                <>
                                    {installedCount > minInstalled && (
                                        <button
                                            type="button"
                                            className="btn btn--ghost"
                                            disabled={downloadingId !== null}
                                            onClick={() => handleDelete(m.id)}
                                        >
                                            {t("modelsDelete")}
                                        </button>
                                    )}
                                    {m.id === activeModelId ? active : (
                                        <button type="button" className="btn" onClick={() => onSelectModel(m.id)}>
                                            {t("modelsUse")}
                                        </button>
                                    )}
                                </>
                            ) : (
                                <button
                                    type="button"
                                    className="btn"
                                    disabled={downloadingId !== null}
                                    onClick={() => handleDownload(m.id)}
                                >
                                    {t("modelDownloadShort")}
                                </button>
                            )}
                        </div>
                    </div>
                ))}

                {kind === "llm" && ollamaModels.length > 0 && (
                    <>
                        <div className="hint">{t("setupOllamaGroup")}</div>
                        {ollamaModels.map((m) => (
                            <div key={m.id} className="model-row">
                                <div className="model-row__text">
                                    <div>
                                        <strong>{m.name}</strong> <span className="hint">({formatGb(m.size_gb, lang)})</span>
                                    </div>
                                    <div className="hint model-row__fit">
                                        <span>{t("setupNeeds")} {formatGb(m.memory_gb, lang)}</span>
                                        <FitBadge fit={m.fit} />
                                    </div>
                                </div>
                                <div className="model-row__actions">
                                    {m.id === activeModelId ? active : (
                                        <button type="button" className="btn" onClick={() => onSelectModel(m.id)}>
                                            {t("modelsUse")}
                                        </button>
                                    )}
                                </div>
                            </div>
                        ))}
                    </>
                )}
        </Modal>
    );
}
