import { act, fireEvent, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { EditProviderDialog } from "@/components/providers/EditProviderDialog";
import type { Provider } from "@/types";
import { renderWithQueryClient } from "../utils/testQueryClient";

vi.mock("@/components/JsonEditor", () => ({
  default: ({
    id,
    value,
    onChange,
  }: {
    id?: string;
    value: string;
    onChange: (value: string) => void;
  }) => (
    <textarea
      id={id}
      aria-label={id}
      value={value}
      onChange={(event) => onChange(event.target.value)}
    />
  ),
}));

const provider: Provider = {
  id: "example-provider",
  name: "Example provider",
  settingsConfig: {
    kind: "custom",
    api: "openai-completions",
    options: { baseURL: "https://example.test/v1", apiKey: "test-key" },
    models: { "example-model": { name: "Example model" } },
  },
};

function deferred() {
  let resolve!: () => void;
  const promise = new Promise<void>((done) => {
    resolve = done;
  });
  return { promise, resolve };
}

describe("Muxue native editor", () => {
  const websiteUrl = "https://v2.muxueai.pro";
  const endpoint = provider.settingsConfig.options.baseURL;
  const muxue = { ...provider, websiteUrl, meta: { muxueEndpoint: endpoint } };

  it.each([true, false])(
    "hides connection fields with draftMode=%s but saves notes and models",
    async (draftMode) => {
      const onSubmit = vi.fn();
      renderWithQueryClient(
        <EditProviderDialog
          open
          draftMode={draftMode}
          appId="dsh"
          provider={muxue}
          onOpenChange={vi.fn()}
          onSubmit={onSubmit}
        />,
      );
      expect(
        screen.queryByLabelText("provider.websiteUrl"),
      ).not.toBeInTheDocument();
      expect(screen.queryByDisplayValue(endpoint)).not.toBeInTheDocument();
      expect(screen.queryByDisplayValue("test-key")).not.toBeInTheDocument();
      fireEvent.change(screen.getByLabelText("provider.notes"), {
        target: { value: "Edited notes" },
      });
      fireEvent.change(screen.getByDisplayValue("Example model"), {
        target: { value: "Edited model" },
      });
      fireEvent.click(screen.getByRole("button", { name: "common.save" }));
      await waitFor(() =>
        expect(onSubmit).toHaveBeenCalledWith(
          expect.objectContaining({
            provider: expect.objectContaining({
              websiteUrl,
              notes: "Edited notes",
              meta: { muxueEndpoint: endpoint },
              settingsConfig: expect.objectContaining({
                options: provider.settingsConfig.options,
                models: { "example-model": { name: "Edited model" } },
              }),
            }),
          }),
        ),
      );
    },
  );

  it.each([true, false])(
    "rejects an endpoint edit in raw JSON and leaves the form open with draftMode=%s",
    async (draftMode) => {
      const onSubmit = vi.fn();
      const onOpenChange = vi.fn();
      renderWithQueryClient(
        <EditProviderDialog
          open
          draftMode={draftMode}
          appId="dsh"
          provider={muxue}
          onOpenChange={onOpenChange}
          onSubmit={onSubmit}
        />,
      );
      const raw = screen.getByRole("textbox", {
        name: "mcode-settings-config",
      }) as HTMLTextAreaElement;
      fireEvent.change(raw, {
        target: {
          value: raw.value.replace(endpoint, "https://different.test/v1"),
        },
      });
      fireEvent.click(screen.getByRole("button", { name: "common.save" }));
      expect(await screen.findByRole("alert")).toHaveTextContent(
        "请求地址固定",
      );
      expect(onSubmit).not.toHaveBeenCalled();
      expect(onOpenChange).not.toHaveBeenCalled();
    },
  );

  it.each([true, false])(
    "rejects raw API key changes with draftMode=%s",
    async (draftMode) => {
      const onSubmit = vi.fn();
      const onOpenChange = vi.fn();
      renderWithQueryClient(
        <EditProviderDialog
          open
          draftMode={draftMode}
          appId="dsh"
          provider={muxue}
          onOpenChange={onOpenChange}
          onSubmit={onSubmit}
        />,
      );
      const raw = screen.getByRole("textbox", {
        name: "mcode-settings-config",
      }) as HTMLTextAreaElement;
      fireEvent.change(raw, {
        target: { value: raw.value.replace("test-key", "changed-key") },
      });
      fireEvent.click(screen.getByRole("button", { name: "common.save" }));
      expect(await screen.findByRole("alert")).toHaveTextContent("Key 固定");
      expect(onSubmit).not.toHaveBeenCalled();
      expect(onOpenChange).not.toHaveBeenCalled();
    },
  );

  it("keeps both address fields editable on ordinary providers", () => {
    renderWithQueryClient(
      <EditProviderDialog
        open
        appId="dsh"
        provider={provider}
        onOpenChange={vi.fn()}
        onSubmit={vi.fn()}
      />,
    );
    expect(screen.getByLabelText("provider.websiteUrl")).not.toHaveAttribute(
      "readonly",
    );
    expect(screen.getByDisplayValue(endpoint)).not.toHaveAttribute("readonly");
    expect(screen.getByDisplayValue("test-key")).toBeEnabled();
  });
});

describe.each(["dsh", "mcode"] as const)("%s editor sessions", (appId) => {
  it.each([true, false])(
    "can save after cancelling a pending edit and reopening (wait for exit: %s)",
    async (waitForExit) => {
      const previous = deferred();
      const current = deferred();
      const onSubmit = vi
        .fn()
        .mockReturnValueOnce(previous.promise)
        .mockReturnValueOnce(current.promise);
      const props = { appId, provider, onSubmit, onOpenChange: vi.fn() };
      const { rerender } = renderWithQueryClient(
        <EditProviderDialog open {...props} />,
      );

      fireEvent.click(screen.getByRole("button", { name: "common.save" }));
      await waitFor(() => expect(onSubmit).toHaveBeenCalledTimes(1));
      expect(
        screen.getByRole("button", { name: "common.save" }),
      ).toBeDisabled();
      fireEvent.click(screen.getByRole("button", { name: "common.cancel" }));
      expect(props.onOpenChange).toHaveBeenCalledWith(false);
      rerender(<EditProviderDialog open={false} {...props} />);
      if (waitForExit) {
        await waitFor(() =>
          expect(
            screen.queryByRole("button", { name: "common.save" }),
          ).not.toBeInTheDocument(),
        );
      }
      props.onOpenChange.mockClear();
      rerender(<EditProviderDialog open {...props} />);
      const save = await screen.findByRole("button", { name: "common.save" });
      expect(save).toBeEnabled();
      expect(screen.getByDisplayValue("Example model")).toBeEnabled();
      fireEvent.change(screen.getByDisplayValue("Example model"), {
        target: { value: "Edited model" },
      });
      fireEvent.click(save);
      await waitFor(() => expect(onSubmit).toHaveBeenCalledTimes(2));

      await act(async () => previous.resolve());
      expect(props.onOpenChange).not.toHaveBeenCalled();
      expect(save).toBeDisabled();
      expect(screen.getByDisplayValue("Edited model")).toBeDisabled();

      await act(async () => current.resolve());
      expect(props.onOpenChange).toHaveBeenCalledTimes(1);
      expect(props.onOpenChange).toHaveBeenCalledWith(false);
      expect(save).toBeEnabled();
      expect(
        onSubmit.mock.calls[1][0].provider.settingsConfig.models[
          "example-model"
        ].name,
      ).toBe("Edited model");
    },
  );

  it("keeps a different provider editable when the previous save completes", async () => {
    const previous = deferred();
    const props = {
      appId,
      provider,
      onSubmit: vi
        .fn()
        .mockReturnValueOnce(previous.promise)
        .mockResolvedValue(undefined),
      onOpenChange: vi.fn(),
    };
    const { rerender } = renderWithQueryClient(
      <EditProviderDialog open {...props} />,
    );
    fireEvent.click(screen.getByRole("button", { name: "common.save" }));
    await waitFor(() => expect(props.onSubmit).toHaveBeenCalledTimes(1));
    rerender(
      <EditProviderDialog
        open
        {...props}
        provider={{ ...provider, id: "other-provider", name: "Other provider" }}
      />,
    );
    const save = screen.getByRole("button", { name: "common.save" });
    expect(save).toBeEnabled();
    expect(screen.getByDisplayValue("Other provider")).toBeEnabled();
    await act(async () => previous.resolve());
    expect(props.onOpenChange).not.toHaveBeenCalled();
    await act(async () => fireEvent.click(save));
    expect(props.onSubmit).toHaveBeenCalledTimes(2);
    expect(props.onSubmit.mock.calls[1][0].provider).toMatchObject({
      id: "other-provider",
      name: "Other provider",
    });
    expect(props.onOpenChange).toHaveBeenCalledWith(false);
  });
});
