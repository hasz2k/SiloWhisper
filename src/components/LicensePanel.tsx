import { useState } from "react";
import { LicenseInfo, licenseActivate, licenseRemove } from "../lib/tauri";
import { useLanguage } from "../LanguageContext";

type Props = {
  license: LicenseInfo | null;
  onChange: (license: LicenseInfo | null) => void;
  onClose: () => void;
  /** Czy limity wersji darmowej działają (inny opis wersji darmowej). */
  limits?: boolean;
};

/** Okno licencji Pro: status, wklejenie klucza, usunięcie. Sprawdzanie podpisu odbywa się offline w Ruście. */
export function LicensePanel({ license, onChange, onClose, limits }: Props) {
  const { t } = useLanguage();
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function activate() {
    setBusy(true);
    setError(null);
    try {
      const info = await licenseActivate(text);
      setText("");
      onChange(info);
    } catch (e: any) {
      setError(e?.message ?? String(e));
    } finally {
      setBusy(false);
    }
  }

  async function remove() {
    setBusy(true);
    setError(null);
    try {
      await licenseRemove();
      onChange(null);
    } catch (e: any) {
      setError(e?.message ?? String(e));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="modal-overlay" role="dialog" aria-modal="true" aria-labelledby="license-title">
      <div className="modal">
        <div className="modal__header">
          <h2 id="license-title" className="modal__title">
            {t("licenseTitle")}
          </h2>
          <button className="btn" onClick={onClose} disabled={busy}>
            {t("modelsClose")}
          </button>
        </div>

        {license ? (
          <div className="license__status license__status--pro">
            <strong>{t("licensePro")}</strong>
            <div>
              {license.name} ({license.email})
            </div>
            <div className="license__meta">
              {t("licenseId")}: {license.id} · {t("licenseIssued")}: {license.issued}
            </div>
          </div>
        ) : (
          <div className="license__status">
            <strong>{t("licenseFree")}</strong>
            <div className="license__meta">{t(limits ? "licenseFreeLimitsOn" : "licenseFreeLimits")}</div>
          </div>
        )}

        {error && <div className="error">⚠ {error}</div>}

        {license ? (
          <button className="btn btn--danger" onClick={remove} disabled={busy}>
            {t("licenseRemove")}
          </button>
        ) : (
          <>
            <label className="vocabulary__label" htmlFor="license-input">
              {t("licensePasteLabel")}
            </label>
            <textarea
              id="license-input"
              className="vocabulary__input"
              rows={4}
              spellCheck={false}
              value={text}
              placeholder="SW1.…"
              onChange={(e) => setText(e.target.value)}
              disabled={busy}
            />
            <button className="btn btn--primary" onClick={activate} disabled={busy || !text.trim()}>
              {t("licenseActivate")}
            </button>
          </>
        )}
      </div>
    </div>
  );
}
