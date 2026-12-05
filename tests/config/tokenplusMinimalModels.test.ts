import { expect, it } from "vitest";
import { piProviderPresets } from "@/config/piProviderPresets";
import {
  getPiModelCatalogReference,
  piModelCatalog,
} from "@/config/piModelCatalog";
import { dshProviderPresets } from "@/config/dshProviderPresets";

it("propagates Nvidia's catalog limits from Pi into DSH", () => {
  const pi = piProviderPresets.find((p) => p.name === "Nvidia")!;
  const dsh = dshProviderPresets.find((p) => p.name === "Nvidia")!;
  expect(pi.settingsConfig.models.length).toBeGreaterThan(0);
  for (const model of pi.settingsConfig.models) {
    const ref = getPiModelCatalogReference(model)!;
    const caps = piModelCatalog[ref.catalogKey].capabilities;
    expect(model.contextWindow).toBe(caps.contextWindow);
    expect(model.maxTokens).toBe(caps.maxTokens);
    expect(dsh.settingsConfig.models[model.id].limit).toEqual({
      context: model.contextWindow,
      output: model.maxTokens,
    });
  }
});
