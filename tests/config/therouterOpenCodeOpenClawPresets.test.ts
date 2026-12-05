import { expect, it } from "vitest";
import { OPENCODE_PRESET_MODEL_VARIANTS } from "@/config/opencodeProviderPresets";

it("keeps Google OpenCode preset model ids unique", () => {
  const models = OPENCODE_PRESET_MODEL_VARIANTS["@ai-sdk/google"];
  const ids = models.map((model) => model.id);
  expect(new Set(ids).size).toBe(ids.length);
  expect(models.filter((model) => model.id === "gemini-3.6-flash")).toEqual([
    expect.objectContaining({
      name: "Gemini 3.6 Flash",
      variants: {
        minimal: expect.any(Object),
        low: expect.any(Object),
        medium: expect.any(Object),
        high: expect.any(Object),
      },
    }),
  ]);
});
