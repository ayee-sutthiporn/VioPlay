// The kinds of file the app opens (core/src/playlist.rs says the same).
export const videos = ["mp4", "mkv", "avi", "mov"];
export const audios = ["mp3", "flac", "m4a", "aac", "wav", "ogg", "opus", "wma"];

const ends = (path: string, kinds: string[]) => kinds.some((kind) => path.toLowerCase().endsWith(`.${kind}`));
export const isAudio = (path: string) => ends(path, audios);
export const isMedia = (path: string) => ends(path, videos) || ends(path, audios);
