import { expect, it } from "vitest";
import { claudeDesktopProviderPresets } from "@/config/claudeDesktopProviderPresets";

it("keeps the official Kimi coding endpoint mapping", () => {
  const preset = claudeDesktopProviderPresets.find(
    (p) => p.name === "Kimi For Coding",
  );
  expect(preset).toMatchObject({
    category: "cn_official",
    baseUrl: "https://api.kimi.com/coding/",
    mode: "proxy",
  });
});
