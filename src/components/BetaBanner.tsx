import { getVersion } from "@tauri-apps/api/app";
import { useEffect, useState } from "react";
import { useLanguage } from "../LanguageContext";

export function BetaBanner() {
    const { t } = useLanguage();
    const [version, setVersion] = useState("");

    useEffect(() => {
        getVersion().then(setVersion).catch(() => {});
    }, []);

    const label = version ? `v${version}-beta` : "beta";
    return (
        <div className="beta-banner">
        <strong>{t("beta")}</strong>
        <span>
        {t("betaMessage").replace("{version}", label)}{" "}
        <a
        href="https://github.com/hasz2k/SiloWhisper/issues"
        target="_blank"
        rel="noreferrer"
        style={{ color: "var(--accent)" }}
        >
        GitHub
        </a>
        </span>
        </div>
    );
}
