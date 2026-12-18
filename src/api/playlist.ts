/**
 * Thin, typed bindings to the playlist persistence commands. The webview
 * owns the queue mutations and writes the whole document back after every
 * one; Rust only stores it (dedupes identical snapshots and debounces the
 * disk write).
 */
import { invoke } from "@tauri-apps/api/core";

/** The persisted queue document, mirroring `src-tauri/src/playlist.rs`. */
export type PlaylistDoc = {
  /** Queue items in play order, as absolute media paths. */
  items: string[];
  /** Position of the playing item; -1 when nothing in the queue plays. */
  index: number;
  /** "off" | "all" | "one". */
  loopMode: string;
  /** Whether shuffled play order is on (the order itself is not persisted). */
  shuffleEnabled: boolean;
};

/** Reads the persisted queue (boot pull). */
export const getPlaylist = (): Promise<PlaylistDoc> => invoke("get_playlist");

/**
 * Replaces the stored queue with this snapshot. Send the full document —
 * a partial one would read as wiping the fields it omits.
 */
export const savePlaylist = (doc: PlaylistDoc): Promise<void> =>
  invoke("save_playlist", { doc });
