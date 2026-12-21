// Sprawdza oznaczenie odpowiedzi asystenta AI w zapisywanym i kopiowanym tekście.
// Uruchom: node scripts/check-ai-label.ts
import assert from "node:assert/strict";
import { translations } from "../src/i18n.ts";
import { AI_MARKER, withAiLabel } from "../src/lib/aiLabel.ts";

for (const lang of ["pl", "en", "de"] as const) {
  const t = translations[lang];
  const out = withAiLabel("Treść\n\n", t, "Bielik 4.5B");
  assert.equal(out, `Treść\n\n---\n${t.aiGenerated.replace("{by}", "SiloWhisper, Bielik 4.5B")}\n${AI_MARKER}\n`, lang);
  // Bez nazwy modelu zostaje sama nazwa programu, bez wiszącego przecinka.
  assert.ok(withAiLabel("x", t, null).includes(t.aiGenerated.replace("{by}", "SiloWhisper")), lang);
  // „$&” w nazwie modelu nie może być potraktowane jako wzór zamiany.
  assert.ok(withAiLabel("x", t, "a$&b").includes("SiloWhisper, a$&b"), lang);
  assert.match(t.aiGenerated, lang === "de" ? /KI/ : /AI/);
}
assert.equal(AI_MARKER, "AI-Generated: true");
console.log("Oznaczenie AI OK: pl, en, de");
