import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";

export interface Track { id: number; label: string; language: string | null }
export interface Sound { preamp: number; bands: number[] }
export interface Saved { name: string; sound: Sound }
export interface Item { name: string; current: boolean }
export interface Snapshot {
  state: "idle" | "opening" | "playing" | "paused" | "ended" | "failed";
  time_ms: number; length_ms: number; title: string; volume: number; muted: boolean; rate: number;
  audio: Track[]; audio_id: number | null; subtitles: Track[]; subtitle_id: number;
  playlist: Item[]; 
  playlist_open: boolean; playlist_width: number; fullscreen: boolean; maximized: boolean; error: string | null;
  max_volume: number; aspect: string; adjust: number[]; picture_mode: string; audio_mode: string; sound: Sound;
  hdr_to_sdr: boolean; hdr: boolean; subtitle_delay_ms: number; audio_delay_ms: number; chapters: number[];
  music: boolean; path: string; shuffle: boolean; repeat: "off" | "all" | "one"; list: string;
}
export interface Settings {
  language: string;
  seek_step_seconds: number; audio_languages: string[]; subtitle_languages: string[];
  tmdb_enabled: boolean; tmdb_key: string;
  auto_resume: boolean; auto_next: boolean; max_volume: number; hardware_decoding: string;
  subtitle_font: string; subtitle_size: number; subtitle_color: string; subtitle_outline_color: string;
  subtitle_outline: number; subtitle_margin: number; audio_device: string | null; passthrough: boolean;
  ai_enabled: boolean; ai_endpoint: string; ai_model: string | null; ai_web_names: boolean;
  translator: string; subtitle_ollama_model: string | null; subtitle_claude_model: string; whisper_model: string | null;
}

export const send = (command: string, args: Record<string, unknown> = {}) => invoke(command, args);

/** What is said to this window: the film's player and the songs' each report to their own windows. */
export const hear = <T>(event: string, take: (payload: T) => void) =>
  getCurrentWebviewWindow().listen<T>(event, (e) => take(e.payload));

export const defaultSettings: Settings = {
  language: "auto", seek_step_seconds: 5, audio_languages: ["tha", "eng"], subtitle_languages: ["tha"], auto_resume: true, auto_next: true,
  max_volume: 100, hardware_decoding: "auto", subtitle_font: "Leelawadee UI", subtitle_size: 100, subtitle_color: "#FFFFFF",
  subtitle_outline_color: "#000000", subtitle_outline: 2, subtitle_margin: 40, audio_device: null, passthrough: false,
  ai_enabled: false, ai_endpoint: "http://localhost:11434", ai_model: null, ai_web_names: false,
  tmdb_enabled: false, tmdb_key: "", translator: "ollama", subtitle_ollama_model: null, subtitle_claude_model: "sonnet", whisper_model: null,
};

export const empty: Snapshot = {
  state: "idle", time_ms: 0, length_ms: 0, title: "", volume: 100, muted: false, rate: 1,
  audio: [], audio_id: null, subtitles: [], subtitle_id: -1, playlist: [], 
  playlist_open: false, playlist_width: 340, fullscreen: false, maximized: false, error: null,
  max_volume: 100, aspect: "auto", adjust: [1, 1, 1, 1], picture_mode: "standard", audio_mode: "normal", sound: { preamp: 0, bands: Array(10).fill(0) },
  hdr_to_sdr: false, hdr: false, subtitle_delay_ms: 0, audio_delay_ms: 0, chapters: [],
  music: false, path: "", shuffle: false, repeat: "off", list: "",
};

export const rates = [0.25, 0.5, 0.75, 1, 1.25, 1.5, 2];
export const aspects: [string, string][] = [["auto", "อัตโนมัติ"], ["16:9", "16:9"], ["4:3", "4:3"], ["21:9", "21:9"], ["fill", "ขยายเต็มจอ"]];
export const pictureModes: [string, string][] = [["standard", "มาตรฐาน"], ["cinema", "โรงหนัง"], ["vivid", "สีสด"], ["night", "กลางคืน"], ["bright", "ห้องสว่าง"], ["hdr", "ชดเชย HDR"]];
export const audioModes: [string, string][] = [["normal", "ปกติ"], ["speech", "เน้นเสียงพูด"], ["bass", "เน้นเบส"], ["loud", "ดังพิเศษ"], ["night", "กลางคืน"],
  ["pop", "ป๊อป"], ["rock", "ร็อก"], ["jazz", "แจ๊ส"], ["classical", "คลาสสิก"], ["electronic", "อิเล็กทรอนิกส์"], ["clear", "เสียงใส"]];

export function clock(ms: number): string {
  const total = Math.max(0, Math.floor(ms / 1000));
  const h = Math.floor(total / 3600), m = Math.floor((total % 3600) / 60), s = total % 60;
  const two = (n: number) => String(n).padStart(2, "0");
  return h ? `${h}:${two(m)}:${two(s)}` : `${m}:${two(s)}`;
}

export interface TrackInfo { title: string | null; artist: string | null; album: string | null; cover: string | null }
export interface Video { path: string; title: string }
export interface Card {
  key: string; title: string; category: string | null; hidden: boolean; series: boolean; videos: Video[]; progress: number[];
  file_title: string; named: boolean;
}
export interface Page { folders: string[]; missing: string[]; cards: Card[]; error: string | null; categories: string[] }
export const emptyPage: Page = { folders: [], missing: [], cards: [], error: null, categories: [] };
