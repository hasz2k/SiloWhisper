import { useCallback, useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { useLanguage } from "../LanguageContext";

// Ta sama lista jest w src-tauri/src/commands/queue.rs (MEDIA_EXTENSIONS).
const ACCEPTED = [".wav", ".mp3", ".flac", ".ogg", ".m4a", ".mp4", ".mkv", ".webm"];

type Props = {
  /** Kolejka ma już pliki: pole jest wtedy mniejsze. */
  hasItems: boolean;
  /** Ścieżki plików lub folderów; rozwija je App (expand_media_paths). */
  onPaths: (paths: string[]) => void;
  disabled?: boolean;
};

export function DropZone({ hasItems, onPaths, disabled }: Props) {
  const { t } = useLanguage();
  const [active, setActive] = useState(false);

  // Natywne przeciąganie Tauri: można upuścić wiele plików i foldery.
  useEffect(() => {
    let unlisten: (() => void) | undefined;

    getCurrentWebview()
    .onDragDropEvent((event) => {
      if (disabled) return;

      if (event.payload.type === "over") {
        setActive(true);
      } else if (event.payload.type === "drop") {
        setActive(false);
        if (event.payload.paths.length > 0) onPaths(event.payload.paths);
      } else {
        // leave lub cancelled
        setActive(false);
      }
    })
    .then((fn) => {
      unlisten = fn;
    });

    return () => {
      if (unlisten) unlisten();
    };
  }, [disabled, onPaths]);

  const handlePick = useCallback(async () => {
    if (disabled) return;
    const selected = await open({
      multiple: true,
      filters: [
        {
          name: "Audio / Wideo",
          extensions: ACCEPTED.map((e) => e.slice(1)),
        },
      ],
    });
    if (Array.isArray(selected) && selected.length > 0) onPaths(selected);
    else if (typeof selected === "string") onPaths([selected]);
  }, [disabled, onPaths]);

  const handlePickFolder = useCallback(
    async (e: React.MouseEvent) => {
      e.stopPropagation();
      if (disabled) return;
      const dir = await open({ directory: true, multiple: false });
      if (typeof dir === "string") onPaths([dir]);
    },
    [disabled, onPaths]
  );

  return (
    <div
    className={
      "dropzone" +
      (active ? " dropzone--active" : "") +
      (hasItems ? " dropzone--compact" : "")
    }
    onClick={handlePick}
    >
    {!hasItems && <div className="dropzone__icon">🎙️</div>}
    <div className="dropzone__text">
    <strong>{t("dropzoneTitle")}</strong>
    <br />
    {t("dropzoneOr")}
    {!hasItems && (
      <>
      <br />
      <span style={{ fontSize: 11 }}>{ACCEPTED.join(", ")}</span>
      </>
    )}
    </div>
    <button className="btn dropzone__folder" disabled={disabled} onClick={handlePickFolder}>
    {t("queueAddFolder")}
    </button>
    </div>
  );
}
