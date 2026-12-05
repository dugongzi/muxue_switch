import { expect, it } from "vitest";
import { renderHook } from "@testing-library/react";
import { opencodeProviderPresets } from "@/config/opencodeProviderPresets";
import { useApiKeyLink } from "@/components/providers/forms/hooks/useApiKeyLink";

it("falls back to the saved TokenPlus website without injecting a promotion", () => {
  const { result } = renderHook(() =>
    useApiKeyLink({
      appId: "opencode",
      category: "aggregator",
      selectedPresetId: null,
      presetEntries: opencodeProviderPresets.map((preset, i) => ({
        id: `opencode-${i}`,
        preset,
      })),
      formWebsiteUrl: "https://www.tokenplus.cn",
      formBaseUrl: "https://api.tokenplus.cn/v1/",
    }),
  );
  expect(result.current.websiteUrl).toBe("https://www.tokenplus.cn");
  expect(result.current.partnerPromotionKey).toBeUndefined();
});
