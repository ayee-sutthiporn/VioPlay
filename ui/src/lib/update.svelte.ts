import { t } from "./i18n.svelte";
// One place knows about a newer version, for the banner and the settings alike.
import { listen } from "@tauri-apps/api/event";
import { send } from "./api";

export const update = $state({
  version: null as string | null, // the newer one, when there is one
  notes: "", // what changed in it
  note: "",
  percent: null as number | null, // while it is being fetched
});

export async function checkUpdate(asked = false) {
  if (update.percent !== null) return;
  if (asked) update.note = t("กำลังตรวจหา…");
  try {
    const found = (await send("check_update")) as { version: string; notes: string } | null;
    update.version = found?.version ?? null;
    update.notes = found?.notes ?? "";
    if (asked) update.note = update.version ? "" : t("เป็นเวอร์ชันล่าสุดแล้ว");
  } catch (e) {
    // on its own it keeps quiet: no network is not news
    if (asked) update.note = t("ตรวจหาไม่ได้: {e}", { e: String(e) });
  }
}

export async function installUpdate() {
  if (update.percent !== null) return;
  update.percent = 0;
  update.note = "";
  const stop = await listen<number>("update-progress", (e) => (update.percent = e.payload));
  try {
    // ends the app when the installer starts
    await send("install_update");
  } catch (e) {
    update.note = t("อัปเดตไม่สำเร็จ: {e}", { e: String(e) });
  }
  stop();
  update.percent = null;
}
