import { expect, it } from "vitest";
import { providerPresets } from "@/config/claudeProviderPresets";
import { claudeDesktopProviderPresets } from "@/config/claudeDesktopProviderPresets";
import { codexProviderPresets } from "@/config/codexProviderPresets";
import { geminiProviderPresets } from "@/config/geminiProviderPresets";
import { grokBuildProviderPresets } from "@/config/grokBuildProviderPresets";
import { opencodeProviderPresets } from "@/config/opencodeProviderPresets";
import { openclawProviderPresets } from "@/config/openclawProviderPresets";
import { piProviderPresets } from "@/config/piProviderPresets";
import { hermesProviderPresets } from "@/config/hermesProviderPresets";
import {
  createUniversalProviderFromPreset,
  universalProviderPresets,
} from "@/config/universalProviderPresets";
import { icons, iconUrls, iconList, hasIcon } from "@/icons/extracted";
import { iconMetadata } from "@/icons/extracted/metadata";
import de from "@/i18n/locales/de.json";
import en from "@/i18n/locales/en.json";
import ja from "@/i18n/locales/ja.json";
import ko from "@/i18n/locales/ko.json";
import ru from "@/i18n/locales/ru.json";
import tr from "@/i18n/locales/tr.json";
import zh from "@/i18n/locales/zh.json";
import zhTW from "@/i18n/locales/zh-TW.json";

function normalize(value: string) {
  return value.toLowerCase().replace(/[\s._()-]/g, "");
}

// Step 1 identities, including the actual names of separately exported plans.
// Do not match model IDs, provider categories or user-supplied configuration.
const retired = new Set(
  [
    "PackyCode",
    "APINebula",
    "AICodeMirror",
    "Modelflare",
    "hao.ai",
    "FennoAI",
    "RunAPI",
    "OpenModel",
    "GrooRoute Pro",
    "BuyToken",
    "SudoCode.chat",
    "AIGoCode",
    "Qiniu",
    "SubRouter",
    "Shengsuanyun",
    "88API",
    "APIKEY.FUN",
    "9527CODE",
    "TeamoRouter",
    "TeamoRouter Claude",
    "A6API",
    "SSSAiCode",
    "SoleAPI",
    "Micu",
    "Cubence",
    "CrazyRouter",
    "DMXAPI",
    "AllTokens",
    "AllTokens SI",
    "PatewayAI",
    "StringAI",
    "AICoding",
    "OspreyAI",
    "APIONE",
    "FastAIToken",
    "ClaudeCN",
    "RightCode",
    "XycAi",
    "TokenPlus",
    "FluxA Token Plan",
    "Compshare",
    "Compshare Coding Plan",
    "优云智算",
    "OpenCode Go",
    "SudoCode.us",
    "Code0",
    "CCSub",
    "Tu-zi",
    "CherryIN",
    "E-FlowCode",
    "OpenRouter",
    "TheRouter",
    "SoruxGPT",
    "SoruxGPT Coding Plan",
    "IKunCode",
    "RunToken",
    "YYLX",
    "TokenFlux",
    "AIComing",
    "Amux",
    "AiHubMix",
    "PIPELLM",
    "BotCF",
    "RelaxyCode",
    "NekoCode",
    "Soshow",
    "AICodeWith",
    "JieKou AI",
    "Vercel AI Gateway",
    "Hugging Face",
    "OpenCode Zen",
    "Command Code",
    "ClaudeAPI",
  ].map(normalize),
);
const retiredKeys = new Set([
  ...retired,
  "ucloud",
  "ucloudcoding",
  "fenno",
  "grooroute",
  "sudocode",
  "fluxa",
  "rc",
  "relaxcode",
  "jiekou",
  "pateway",
]);

const appPresetTables: Array<{
  app: string;
  presets: { name: string; partnerPromotionKey?: string }[];
  retained: string;
}> = [
  { app: "claude", presets: providerPresets, retained: "Claude Official" },
  {
    app: "desktop",
    presets: claudeDesktopProviderPresets,
    retained: "Claude Desktop Official",
  },
  { app: "codex", presets: codexProviderPresets, retained: "OpenAI Official" },
  {
    app: "gemini",
    presets: geminiProviderPresets,
    retained: "Google Official",
  },
  { app: "grok", presets: grokBuildProviderPresets, retained: "xAI (Grok)" },
  {
    app: "opencode",
    presets: opencodeProviderPresets,
    retained: "AWS Bedrock",
  },
  { app: "openclaw", presets: openclawProviderPresets, retained: "模力方舟" },
  { app: "pi", presets: piProviderPresets, retained: "Ollama" },
  { app: "hermes", presets: hermesProviderPresets, retained: "DeepInfra" },
];

for (const { app, presets, retained } of appPresetTables) {
  it(`${app} keeps ${retained} and exports no retired creation presets`, () => {
    expect(presets.map((p) => p.name)).toContain(retained);
    const matches = presets.filter(
      (p) =>
        retired.has(normalize(p.name)) ||
        retiredKeys.has(normalize(p.partnerPromotionKey ?? "")),
    );
    expect(matches.map((p) => p.name)).toEqual([]);
  });
}

for (const [language, locale] of Object.entries({
  de,
  en,
  ja,
  ko,
  ru,
  tr,
  zh,
  zhTW,
})) {
  it(`${language} omits retired promotion and preset labels`, () => {
    for (const section of [
      locale.providerForm.partnerPromotion,
      locale.providerForm.presets,
    ]) {
      expect(
        Object.keys(section).filter((key) => retiredKeys.has(normalize(key))),
      ).toEqual([]);
    }
    expect(locale.providerForm.presets.deepseek).toBeTruthy();
    expect(locale.providerForm.partnerPromotion.kimi).toBeTruthy();
  });
}

it("removes dedicated relay icons from both registries, the picker and metadata", () => {
  for (const keys of [
    Object.keys(icons),
    Object.keys(iconUrls),
    iconList,
    Object.keys(iconMetadata),
  ]) {
    expect(keys.filter((key) => retiredKeys.has(normalize(key)))).toEqual([]);
  }
  for (const key of ["anthropic", "newapi", "opencode"])
    expect(hasIcon(key), key).toBe(true);
});

it("preserves Google's official login marker", () => {
  expect(
    geminiProviderPresets.find((p) => p.name === "Google Official"),
  ).toMatchObject({
    category: "official",
    partnerPromotionKey: "google-official",
  });
});

it("excludes custom gateways from the preset picker", () => {
  expect(
    universalProviderPresets.some((p) => p.providerType === "custom_gateway"),
  ).toBe(false);
});

it("keeps user-supplied endpoints for the New API preset", () => {
  const providerType = "newapi";
  const preset = universalProviderPresets.find(
    (p) => p.providerType === providerType,
  );
  expect(preset).toBeDefined();
  const endpoint = "https://example.test/gateway";
  expect(
    createUniversalProviderFromPreset(preset!, "local", endpoint, "user-key"),
  ).toMatchObject({
    providerType,
    baseUrl: endpoint,
    apiKey: "user-key",
    apps: { claude: true, codex: true, gemini: true },
  });
});
