export type SaveState = "saving" | "saved" | "error" | "gone";

/**
 * Zapis chwilę po ostatniej zmianie. Zapisy idą po kolei, a każdy wpis trzyma własną oczekującą wersję,
 * więc zmiana nagrania w trakcie zapisu nie pomyli tekstów.
 */
export class AutoSaver<T> {
  private pending = new Map<number, T>();
  private timer: ReturnType<typeof setTimeout> | undefined;
  private running: Promise<boolean> = Promise.resolve(true);
  private save: (id: number, data: T) => Promise<boolean>;
  private onState: (id: number, state: SaveState, error?: unknown) => void;
  private delay: number;

  /** `save` zwraca false, gdy wpisu już nie ma: takiej zmiany nie ponawiamy. */
  constructor(
    save: (id: number, data: T) => Promise<boolean>,
    onState: (id: number, state: SaveState, error?: unknown) => void,
    delay = 500
  ) {
    this.save = save;
    this.onState = onState;
    this.delay = delay;
  }

  schedule(id: number, data: T): void {
    this.pending.set(id, data);
    this.onState(id, "saving");
    clearTimeout(this.timer);
    this.timer = setTimeout(() => void this.flush(), this.delay);
  }

  /** Zapisuje od razu wszystko, co czeka. false: coś się nie zapisało i dalej czeka. */
  flush(): Promise<boolean> {
    clearTimeout(this.timer);
    this.running = this.running.then(() => this.drain());
    return this.running;
  }

  private async drain(): Promise<boolean> {
    for (const [id, data] of [...this.pending]) {
      let state: SaveState;
      let error: unknown;
      try {
        state = (await this.save(id, data)) ? "saved" : "gone";
      } catch (e) {
        state = "error";
        error = e;
      }
      // Nowsza wersja, która przyszła w trakcie, ma własny zapis i własny stan.
      if (this.pending.get(id) !== data) continue;
      if (state !== "error") this.pending.delete(id);
      this.onState(id, state, error);
    }
    return this.pending.size === 0;
  }
}
