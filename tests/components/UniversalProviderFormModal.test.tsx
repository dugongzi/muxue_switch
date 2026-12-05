import { fireEvent, render } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { UniversalProviderFormModal } from "@/components/universal/UniversalProviderFormModal";
import type { UniversalProvider } from "@/types";

vi.mock("@/hooks/useDarkMode", () => ({
  useDarkMode: () => false,
}));

vi.mock("@/components/JsonEditor", () => ({
  default: ({ value }: { value: string }) => (
    <pre data-testid="json-editor">{value}</pre>
  ),
}));

vi.mock("@/components/ProviderIcon", () => ({
  ProviderIcon: () => null,
}));

vi.mock("@/components/common/FullScreenPanel", () => ({
  FullScreenPanel: ({
    isOpen,
    children,
    footer,
  }: {
    isOpen: boolean;
    children: React.ReactNode;
    footer?: React.ReactNode;
  }) =>
    isOpen ? (
      <div>
        {children}
        {footer}
      </div>
    ) : null,
}));

const makeProvider = (id: string, apiKey: string): UniversalProvider => ({
  id,
  name: `Provider ${id}`,
  providerType: "newapi",
  baseUrl: "https://api.example.com",
  apiKey,
  apps: { claude: true, codex: true, gemini: true },
  models: {},
});

describe("UniversalProviderFormModal state reset", () => {
  it("rejects a retired gateway template but saves the same type when editing", () => {
    const save = vi.fn();
    const legacy = {
      ...makeProvider("legacy", "test-key"),
      providerType: "custom_gateway",
    };
    const props = { isOpen: true, onSave: save, onClose: vi.fn() };
    const { rerender, getByRole } = render(
      <UniversalProviderFormModal
        {...props}
        initialPreset={{
          name: "Gateway",
          providerType: "custom_gateway",
          defaultApps: legacy.apps,
          defaultModels: {},
        }}
      />,
    );
    for (const [id, value] of [
      ["name", legacy.name],
      ["baseUrl", legacy.baseUrl],
      ["apiKey", legacy.apiKey],
    ]) {
      fireEvent.change(document.getElementById(id)!, { target: { value } });
    }
    fireEvent.click(getByRole("button", { name: /common.add|添加/ }));
    expect(save).not.toHaveBeenCalled();
    rerender(
      <UniversalProviderFormModal {...props} editingProvider={legacy} />,
    );
    fireEvent.click(getByRole("button", { name: /common.add|添加/ }));
    expect(save).toHaveBeenCalledWith(
      expect.objectContaining({ id: "legacy", providerType: "custom_gateway" }),
    );
  });

  it("resets showApiKey to password mode when switching providers or reopening", () => {
    const first = makeProvider("p1", "sk-first");
    const second = makeProvider("p2", "sk-second");

    const { rerender } = render(
      <UniversalProviderFormModal
        isOpen
        onClose={vi.fn()}
        onSave={vi.fn()}
        editingProvider={first}
      />,
    );

    const apiKeyInput = () =>
      document.getElementById("apiKey") as HTMLInputElement;
    expect(apiKeyInput()).toHaveAttribute("type", "password");

    const toggleButton = apiKeyInput().parentElement?.querySelector("button");
    expect(toggleButton).not.toBeNull();
    fireEvent.click(toggleButton!);
    expect(apiKeyInput()).toHaveAttribute("type", "text");

    rerender(
      <UniversalProviderFormModal
        isOpen
        onClose={vi.fn()}
        onSave={vi.fn()}
        editingProvider={second}
      />,
    );
    expect(apiKeyInput()).toHaveAttribute("type", "password");
    expect(apiKeyInput()).toHaveValue("sk-second");

    fireEvent.click(apiKeyInput().parentElement!.querySelector("button")!);
    expect(apiKeyInput()).toHaveAttribute("type", "text");

    rerender(
      <UniversalProviderFormModal
        isOpen={false}
        onClose={vi.fn()}
        onSave={vi.fn()}
        editingProvider={second}
      />,
    );
    rerender(
      <UniversalProviderFormModal
        isOpen
        onClose={vi.fn()}
        onSave={vi.fn()}
        editingProvider={second}
      />,
    );
    expect(apiKeyInput()).toHaveAttribute("type", "password");
  });
});
