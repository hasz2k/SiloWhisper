// Sprawdza zapis poprawek w tle. Uruchom: node scripts/check-autosave.ts
import assert from "node:assert/strict";
import { AutoSaver } from "../src/lib/autosave.ts";

const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));
const log: string[] = [];
let mode: "ok" | "fail" | "gone" = "ok";
const saver = new AutoSaver<string>(
  async (id, data) => {
    await wait(5);
    if (mode === "fail") throw new Error("dysk");
    log.push(`${id}:${data}`);
    return mode === "ok";
  },
  (id, state) => log.push(`${id} ${state}`),
  20
);
const take = () => log.splice(0);

// Kilka zmian pod rząd: jeden zapis, ostatnia wersja.
saver.schedule(1, "a");
saver.schedule(1, "b");
await wait(60);
assert.deepEqual(take(), ["1 saving", "1 saving", "1:b", "1 saved"]);

// Zmiana nagrania przed zapisem: każdy wpis dostaje własny tekst.
saver.schedule(1, "c");
saver.schedule(2, "d");
assert.equal(await saver.flush(), true);
assert.deepEqual(take(), ["1 saving", "2 saving", "1:c", "1 saved", "2:d", "2 saved"]);

// Zmiana w trakcie zapisu: „zapisano” dopiero po nowszej wersji.
saver.schedule(1, "e");
const first = saver.flush();
await wait(1);
saver.schedule(1, "f");
await first;
assert.equal(await saver.flush(), true);
assert.deepEqual(take(), ["1 saving", "1 saving", "1:e", "1:f", "1 saved"]);

// Błąd: zmiana czeka i zapisuje się przy następnej próbie.
mode = "fail";
saver.schedule(1, "g");
assert.equal(await saver.flush(), false);
mode = "ok";
assert.equal(await saver.flush(), true);
assert.deepEqual(take(), ["1 saving", "1 error", "1:g", "1 saved"]);

// Wpis usunięty: bez ponawiania.
mode = "gone";
saver.schedule(1, "h");
assert.equal(await saver.flush(), true);
assert.equal(await saver.flush(), true);
assert.deepEqual(take(), ["1 saving", "1:h", "1 gone"]);
console.log("zapis poprawek OK");
