import type { PluginManifest } from "./PluginManifest";

export type PluginInspect = { token: string, manifest: PluginManifest, files: number, bytes: number, replaces: string | null, };
