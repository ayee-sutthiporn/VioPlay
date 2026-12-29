export type Action = [string, Record<string, unknown>] | null;

export function action(code: string, ctrl: boolean, step: number): Action {
  if (code === "ArrowLeft" || code === "ArrowRight") {
    return ["seek_by", { ms: (code === "ArrowLeft" ? -1 : 1) * (ctrl ? 60 : step) * 1000 }];
  }
  if (ctrl) return code === "KeyO" ? ["pick_file", {}] : null;
  const plain: Record<string, Action> = {
    Space: ["toggle", {}], KeyM: ["toggle_mute", {}], Home: ["seek_to", { ms: 0 }],
    KeyF: ["toggle_fullscreen", {}], Enter: ["toggle_fullscreen", {}], NumpadEnter: ["toggle_fullscreen", {}],
    KeyG: ["delay_subtitle", { ms: -100 }], KeyH: ["delay_subtitle", { ms: 100 }],
    KeyJ: ["delay_audio", { ms: -100 }], KeyK: ["delay_audio", { ms: 100 }],
    ArrowUp: ["volume_by", { step: 5 }], ArrowDown: ["volume_by", { step: -5 }],
    KeyA: ["cycle_audio", {}], KeyS: ["cycle_subtitle", {}], Escape: ["escape", {}],
    PageDown: ["step", { offset: 1 }], PageUp: ["step", { offset: -1 }],
    KeyL: ["playlist", {}], KeyP: ["picture", {}], KeyV: ["cycle_aspect", {}],
    BracketLeft: ["rate_by", { step: -1 }], BracketRight: ["rate_by", { step: 1 }], Backslash: ["set_rate", { rate: 1 }],
  };
  return plain[code] ?? null;
}

/** The sections of the settings, in the order Ctrl + 1, 2, 3… reach them. */
export const sectionNames = ["ทั่วไป", "วิดีโอ", "เสียง", "ซับ", "AI", "ปุ่มลัด", "เกี่ยวกับ"];

/** "open" for the settings as they were, a number for one section, null for any other key. */
export function settingsKey(code: string, ctrl: boolean): "open" | number | null {
  if (!ctrl) return null;
  if (code === "Comma") return "open";
  const number = Number(/^(?:Digit|Numpad)([1-9])$/.exec(code)?.[1] ?? 0);
  return number >= 1 && number <= sectionNames.length ? number - 1 : null;
}

/** What the settings show as the list of keys: [keys, what they do]. */
export const shortcuts: [string, [string, string][]][] = [
  ["ขณะดู", [
    ["Space", "เล่น / หยุด"], ["Enter · F", "เต็มจอ"], ["← →", "ข้ามถอยหลัง / ไปหน้า (กด Ctrl ค้าง = 1 นาที)"],
    ["↑ ↓", "ระดับเสียง"], ["M", "ปิดเสียง"], ["PageUp · PageDown", "ตอนก่อนหน้า / ถัดไป"], ["Home", "กลับไปต้นเรื่อง"], ["A", "เปลี่ยนเสียง"], ["S", "เปลี่ยนซับ"],
    ["G  H", "ซับเร็วขึ้น / ช้าลง"], ["J  K", "เสียงเร็วขึ้น / ช้าลง"], ["[  ]  \\", "ความเร็ว ช้าลง / เร็วขึ้น / ปกติ"],
    ["V", "อัตราส่วนภาพ"], ["P", "ปรับภาพและเสียง"], ["L", "รายการเล่น"], ["Esc", "ออกจากเต็มจอ / กลับหน้าหลัก"],
  ]],
  ["ทั่วไป", [
    ["Ctrl + O", "เปิดไฟล์"], ["Ctrl + F", "ค้นหาชื่อเรื่อง"], ["Ctrl + ,", "เปิดตั้งค่า"], ["Ctrl + 1 … 7", "เปิดตั้งค่าตามหมวด"],
    ["Ctrl + S", "บันทึกการตั้งค่า"],
  ]],
];
