import type { PluginManifest } from "./PluginManifest";
import type { PluginPermission } from "./PluginPermission";

export type PluginInfo = { folder: string, manifest: PluginManifest | null, enabled: boolean, approved: Array<PluginPermission>, needsApproval: boolean, url: string | null, error: string | null, };
