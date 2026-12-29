/// <reference types="vite/client" />
import { afterEach, expect, test } from "vitest";
import { i18n, notesFor, resolve, t } from "./i18n.svelte";
import { words } from "./words";

const thai = /[\u0e00-\u0e7f]/;
afterEach(() => (i18n.lang = "th"));

test("the chosen language wins, else the one Windows speaks, else English", () => {
  expect(resolve("zh", "th-TH")).toBe("zh");
  expect(resolve("auto", "th-TH")).toBe("th");
  expect(resolve("auto", "zh-TW")).toBe("zh");
  expect(resolve("auto", "ja-JP")).toBe("en");
});

test("translates, fills in values, and reads messages that come from the program", () => {
  expect(t("พบ {n} โมเดล", { n: 3 })).toBe("พบ 3 โมเดล");
  i18n.lang = "en";
  expect(t("พบ {n} โมเดล", { n: 3 })).toBe("3 models found");
  expect(t("ย้ายไม่ได้ 2 ไฟล์ (ไฟล์อาจเปิดอยู่ หรือมีชื่อซ้ำ)")).toContain("2 files");
  expect(t("ในไฟล์ tha")).toBe("In the file tha");
  expect(t("ffmpeg ไม่ตอบ")).toBe("ffmpeg is not responding");
  expect(t("Ollama ไม่ตอบ ตรวจว่าเปิดอยู่และมีโมเดลที่เลือก (ลองเปลี่ยนผู้แปลเป็น Ollama ในตั้งค่า)")).not.toMatch(thai);
  expect(t("Movie.mkv")).toBe("Movie.mkv");
});

test("release notes are shown in the reader's language when they are written in several", () => {
  const notes = "### th\n- ไทย\n\n### en\n- English\n\n### zh\n- 中文";
  expect(notesFor(notes, "en")).toBe("- English");
  expect(notesFor(notes, "zh")).toBe("- 中文");
  expect(notesFor("- one language", "en")).toBe("- one language");
});

const read = (found: Record<string, unknown>) => Object.entries(found) as [string, string][];
const pages = read(import.meta.glob("../**/*.{svelte,ts}", { query: "?raw", import: "default", eager: true }));
const program = read(import.meta.glob(["../../../src-tauri/src/*.rs", "../../../core/src/subtitle_job.rs"],
  { query: "?raw", import: "default", eager: true }));
const literals = (source: string) =>
  [...source.matchAll(/"((?:[^"\\\n]|\\.)*)"|`((?:[^`\\]|\\.)*)`/g)]
    .map((m) => m[1]?.replace(/\\"/g, '"') ?? m[2].replace(/\$\{[^}]*\}/g, ""))
    .filter((s) => thai.test(s));
/** What is left of the markup once everything computed is taken out: the text and attributes written as they show. */
function written(markup: string): string {
  const out = markup.replace(/\{[^{}]*\}/g, "");
  return out === markup ? out : written(out);
}

test("every Thai text of the pages has an English and a Chinese one", () => {
  const missing: string[] = [];
  expect(pages.length).toBeGreaterThan(15);
  for (const [file, whole] of pages.filter(([f]) => !/words\.ts$|\.test\.ts$/.test(f))) {
    const source = whole.replace(/<style[\s\S]*<\/style>/, "");
    for (const text of literals(source)) if (!words[text]) missing.push(`${file}: ${text}`);
    const markup = file.endsWith(".svelte") ? source.slice(source.indexOf("</script>")) : "";
    // the one label that is written in all three on purpose
    for (const line of written(markup).replace("Language · ภาษา · 语言", "").split("\n"))
      if (thai.test(line)) missing.push(`${file}: not translated on screen: ${line.trim()}`);
  }
  expect(missing).toEqual([]);
  for (const [key, [en, zh]] of Object.entries(words)) expect(`${en}${zh}`.replace(/ไทย/g, ""), key).not.toMatch(thai);
});

test("every Thai message of the program can be read in English", () => {
  i18n.lang = "en";
  expect(program.length).toBeGreaterThan(5);
  const left = program.flatMap(([, source]) => literals(source.split("#[cfg(test)]")[0]))
    .map((message) => message.replace(/\{[a-z_]*\}/g, "1"))
    .filter((message) => thai.test(t(message)));
  expect(left).toEqual([]);
});
