export type Action = [string, Record<string, unknown>] | null;

export function action(code: string, ctrl: boolean, step: number): Action {
  if (code === "ArrowLeft" || code === "ArrowRight") {
    return ["seek_by", { ms: (code === "ArrowLeft" ? -1 : 1) * (ctrl ? 60 : step) * 1000 }];
  }
  if (ctrl) return code === "KeyO" ? ["pick_file", {}] : null;
  const plain: Record<string, Action> = {
    Space: ["toggle", {}], KeyM: ["toggle_mute", {}], KeyF: ["toggle_fullscreen", {}], Home: ["seek_to", { ms: 0 }],
    KeyG: ["delay_subtitle", { ms: -100 }], KeyH: ["delay_subtitle", { ms: 100 }],
    KeyJ: ["delay_audio", { ms: -100 }], KeyK: ["delay_audio", { ms: 100 }],
    ArrowUp: ["volume_by", { step: 5 }], ArrowDown: ["volume_by", { step: -5 }],
    KeyA: ["cycle_audio", {}], KeyS: ["cycle_subtitle", {}], Escape: ["escape", {}],
  };
  return plain[code] ?? null;
}
