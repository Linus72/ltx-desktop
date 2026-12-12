import type { PluginKind } from "./PluginKind";
import type { PluginPermission } from "./PluginPermission";

export type PluginManifest = { id: string, name: string, version: string, api: number, type: PluginKind, entry: string, permissions: Array<PluginPermission>, };
