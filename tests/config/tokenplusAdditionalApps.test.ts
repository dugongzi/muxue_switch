import { expect, it } from "vitest";
import { ompProviderPresets } from "@/config/ompProviderPresets";
import { mcodeProviderPresets } from "@/config/mcodeProviderPresets";
import { dshProviderPresets } from "@/config/dshProviderPresets";
import {
  kimiProviderPresets,
  kimiConfigSchema,
} from "@/config/kimiProviderPresets";

for (const [app, presets, retained] of [
  ["omp", ompProviderPresets, "Nvidia"],
  ["mcode", mcodeProviderPresets, "Microsoft Foundry"],
  ["dsh", dshProviderPresets, "Microsoft Foundry"],
  ["kimi", kimiProviderPresets, "Nvidia"],
] as const) {
  it(`${app} retains ${retained} and excludes TokenPlus`, () => {
    const names = presets.map((p) => p.name);
    expect(names).toContain(retained);
    expect(names).not.toContain("TokenPlus");
  });
}
it("projects retained Nvidia models into valid Kimi configuration", () => {
  const config = kimiProviderPresets.find(
    (p) => p.name === "Nvidia",
  )?.settingsConfig;
  expect(kimiConfigSchema.safeParse(config).success).toBe(true);
  expect(Object.keys(config?.models ?? {})).toHaveLength(3);
});
