import type { AppId } from "@/lib/api";
import { providerPresets } from "./claudeProviderPresets";
import { claudeDesktopProviderPresets } from "./claudeDesktopProviderPresets";
import { codexProviderPresets } from "./codexProviderPresets";
import { geminiProviderPresets } from "./geminiProviderPresets";
import { grokBuildProviderPresets } from "./grokBuildProviderPresets";
import { GROKBUILD_OFFICIAL_PROVIDER_ID } from "@/utils/providerCapabilities";
import { opencodeProviderPresets } from "./opencodeProviderPresets";
import { openclawProviderPresets } from "./openclawProviderPresets";
import { hermesProviderPresets } from "./hermesProviderPresets";
import { piProviderPresets } from "./piProviderPresets";
import { ompProviderPresets } from "./ompProviderPresets";
import { kimiProviderPresets } from "./kimiProviderPresets";
import { mcodeProviderPresets } from "./mcodeProviderPresets";
import { dshProviderPresets } from "./dshProviderPresets";
import {
  COPILOT_OFFICIAL_PRESET_ID,
  copilotProviderPresets,
} from "./copilotProviderPresets";
import { workbuddyProviderPresets } from "./workbuddyProviderPresets";
import { codebuddyProviderPresets } from "./codebuddyProviderPresets";
import { zcodeProviderPresets } from "./zcodeProviderPresets";

// IDs use the original catalog index, including any hidden entries.
const catalog: Partial<
  Record<AppId, [string, readonly { category?: string; hidden?: boolean }[]]>
> = {
  claude: ["claude-", providerPresets],
  "claude-desktop": ["claude-desktop-", claudeDesktopProviderPresets],
  codex: ["codex-", codexProviderPresets],
  gemini: ["gemini-", geminiProviderPresets],
  agy: ["gemini-", geminiProviderPresets],
  grokbuild: ["grokbuild-", grokBuildProviderPresets],
  opencode: ["opencode-", opencodeProviderPresets],
  openclaw: ["openclaw-", openclawProviderPresets],
  hermes: ["hermes-", hermesProviderPresets],
  pi: ["pi-", piProviderPresets],
  omp: ["pi-", ompProviderPresets],
  kimi: ["", kimiProviderPresets],
  mcode: ["", mcodeProviderPresets],
  dsh: ["", dshProviderPresets],
  copilot: ["", copilotProviderPresets],
  workbuddy: ["", workbuddyProviderPresets],
  codebuddy: ["", codebuddyProviderPresets],
  zcode: ["zcode-", zcodeProviderPresets],
};

export function isProviderCreationPreset(app: AppId, id?: string): boolean {
  if (!id) return false;
  if (app === "grokbuild" && id === GROKBUILD_OFFICIAL_PROVIDER_ID) return true;
  if (app === "copilot" && id === COPILOT_OFFICIAL_PRESET_ID) return true;
  if (app === "workbuddy" && id === "official") return true;
  const entry = catalog[app];
  if (!entry) return false;
  const [prefix, presets] = entry;
  return presets.some(
    (preset, index) =>
      id === `${prefix}${index}` &&
      !preset.hidden &&
      preset.category !== "custom",
  );
}
