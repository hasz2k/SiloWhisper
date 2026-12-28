/**
 * Stały znacznik do odczytu maszynowego (art. 50 ust. 2 AI Act).
 * Nie tłumaczyć i nie zmieniać: po nim inne programy rozpoznają tekst od AI.
 */
export const AI_MARKER = "AI-Generated: true";

/** Zdanie „Wygenerowano przez AI (SiloWhisper, model)…” w języku interfejsu. */
export function aiNotice(t: { aiGenerated: string }, model: string | null): string {
  const by = model ? `SiloWhisper, ${model}` : "SiloWhisper";
  return t.aiGenerated.replace("{by}", () => by);
}

/**
 * Odpowiedź asystenta z oznaczeniem na końcu, do zapisu i kopiowania.
 * Tylko dla tekstu od AI; transkrypcja nie zmienia sensu wypowiedzi i nie wymaga oznaczenia.
 */
export function withAiLabel(text: string, t: { aiGenerated: string }, model: string | null): string {
  return `${text.trimEnd()}\n\n---\n${aiNotice(t, model)}\n${AI_MARKER}\n`;
}
