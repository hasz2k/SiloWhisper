// Sprawdza listę języków nagrania: nazwy w każdym języku interfejsu i kolejność.
// Uruchom: node scripts/check-languages.ts
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { languageName, MAIN_LANGUAGES, OTHER_LANGUAGES, otherLanguageOptions } from "../src/lib/languages.ts";

const all = [...MAIN_LANGUAGES, ...OTHER_LANGUAGES];
assert.equal(all.length, 17);
assert.equal(new Set(all).size, 17);
// Ta sama lista w napisach na żywo (Rust).
const rust = readFileSync(new URL("../src-tauri/src/commands/live/chunker.rs", import.meta.url), "utf8");
const listed = rust.match(/const LISTED: \[&str; \d+\] = \[([^\]]+)\]/)?.[1].match(/[a-z]{2}/g);
assert.deepEqual(listed, all);
// Decyzja właściciela: bez rosyjskiego.
assert.ok(!(all as readonly string[]).includes("ru"));
for (const lang of ["pl", "en", "de"] as const) {
  const options = otherLanguageOptions(lang);
  assert.equal(options.length, OTHER_LANGUAGES.length);
  // Brak nazwy: `Intl` zwraca sam kod.
  for (const o of options) assert.notEqual(o.name.toLowerCase(), o.code, `${lang}: ${o.code}`);
  assert.deepEqual(options.map((o) => o.name), options.map((o) => o.name).sort((a, b) => a.localeCompare(b, lang)));
}
assert.equal(otherLanguageOptions("pl").find((o) => o.code === "uk")?.name, "Ukraiński");
assert.equal(languageName("??", "pl"), "??");
console.log("Lista języków OK: 17 języków, nazwy pl, en, de");
