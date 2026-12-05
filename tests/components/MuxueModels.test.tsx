import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, expect, it, vi } from "vitest";
import { toast } from "@/lib/toast";
import type { Provider } from "@/types";
import { MuxueModels } from "@/components/MuxueModels";

vi.mock("@/components/providers/EditProviderDialog", () => ({
  EditProviderDialog: ({
    provider,
    onOpenChange,
    onSubmit,
  }: {
    provider: Provider;
    onOpenChange: (open: boolean) => void;
    onSubmit: (payload: { provider: Provider }) => Promise<void>;
  }) => (
    <div>
      <button onClick={() => void onSubmit({ provider })}>common.save</button>
      <button onClick={() => onOpenChange(false)}>common.cancel</button>
      <button onClick={() => onOpenChange(false)}>返回供应商列表</button>
    </div>
  ),
}));
vi.mock("@/lib/toast", () => ({ toast: { success: vi.fn(), error: vi.fn() } }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

const ipc = vi.mocked(invoke);
const onEditProvider = vi.fn();
const candidates = [
  { id: "claude", requiresProxy: true },
  { id: "codex", requiresProxy: false },
];

beforeEach(() => {
  vi.clearAllMocks();
  ipc.mockReset().mockResolvedValueOnce([
    {
      id: 8,
      name: "OpenAI 分组",
      platform: "OpenAI",
      models: [{ name: "demo", formats: ["openai_chat", "openai_responses"] }],
    },
    {
      id: 9,
      name: "Claude 分组",
      platform: "anthropic",
      models: [{ name: "other" }],
    },
  ]);
});

function setup() {
  const user = userEvent.setup();
  render(
    <QueryClientProvider client={new QueryClient()}>
      <MuxueModels
        visible
        canEditProvider={() => true}
        onEditProvider={onEditProvider}
      />
    </QueryClientProvider>,
  );
  return async (name: string | RegExp) =>
    user.click(await screen.findByRole("button", { name }));
}

async function selectOpenAIModel(click: ReturnType<typeof setup>) {
  await click("新建模型");
  await click(/^OpenAI 1/);
  await click(/OpenAI 分组/);
  await click("demo");
}

it("先选供应商，再展示对应分组和模型，无需选择统一协议", async () => {
  const click = setup();
  expect(ipc).not.toHaveBeenCalled();
  await click("新建模型");
  expect(ipc).toHaveBeenCalledWith("muxue_model_catalog");
  expect(screen.getByRole("dialog", { name: "选择供应商" })).toBeVisible();
  await click(/^OpenAI 1/);
  expect(screen.getByRole("dialog", { name: "选择分组" })).toBeVisible();
  expect(
    screen.queryByRole("button", { name: /Claude 分组/ }),
  ).not.toBeInTheDocument();
  await click("上一步");
  await click(/^Anthropic/);
  await click(/Claude 分组/);
  expect(
    screen.queryByRole("button", { name: "demo" }),
  ).not.toBeInTheDocument();
  await click("other");
  expect(screen.getByRole("dialog", { name: "选择模型" })).toBeVisible();
  expect(screen.queryByText(/接口协议/)).not.toBeInTheDocument();
  expect(
    screen.getByRole("button", { name: "创建 Key 并匹配应用" }),
  ).toBeEnabled();
  expect(ipc).toHaveBeenCalledTimes(1);
});

it("建 Key 失败时重用草稿 ID，候选读取失败时只重读候选", async () => {
  const click = setup();
  await selectOpenAIModel(click);
  expect(screen.getByRole("dialog", { name: "选择模型" })).toBeVisible();
  ipc
    .mockRejectedValueOnce("offline")
    .mockResolvedValueOnce(null)
    .mockRejectedValueOnce("candidates offline");
  await click("创建 Key 并匹配应用");
  expect(toast.error).toHaveBeenCalledWith("offline");
  const { draftId } = ipc.mock.calls[1][1] as { draftId: string };
  await click("创建 Key 并匹配应用");
  expect(await screen.findByRole("alert")).toHaveTextContent(
    "candidates offline",
  );
  await click("稍后配置");
  expect(screen.getByText("Key 已保留，可稍后继续配置。")).toBeVisible();
  await click("继续配置");
  ipc.mockResolvedValueOnce(candidates);
  await click("重试读取应用");
  const dialog = screen.getByRole("dialog", { name: "确认添加到应用" });
  expect(await within(dialog).findByText("Codex")).toBeVisible();
  expect(within(dialog).getByText("直连")).toBeVisible();
  const createArgs = { groupId: 8, model: "demo", draftId };
  expect(ipc.mock.calls.slice(1)).toEqual([
    ["muxue_model_create", createArgs],
    ["muxue_model_create", createArgs],
    ["muxue_model_candidates", { draftId }],
    ["muxue_model_candidates", { draftId }],
  ]);
});

it("没有档位输入，继续配置后只重试失败应用，成功项按应用和记录打开编辑入口", async () => {
  const click = setup();
  await selectOpenAIModel(click);
  ipc.mockResolvedValueOnce(null).mockResolvedValueOnce(candidates);
  await click("创建 Key 并匹配应用");
  await click("更改应用");
  expect(screen.getByRole("checkbox", { name: /Codex.*直连/ })).toBeChecked();
  await userEvent.click(
    screen.getByRole("checkbox", { name: /Claude.*需本地路由/ }),
  );
  expect(screen.queryByRole("textbox")).not.toBeInTheDocument();
  await click("应用选择");
  ipc.mockResolvedValueOnce({
    id: "draft-provider",
    name: "Muxue demo",
    settingsConfig: {
      auth: { OPENAI_API_KEY: "muxue-model-key" },
      config:
        '[model_providers.custom]\nbase_url = "https://v2.muxueai.pro/v1"\n',
    },
    websiteUrl: "https://muxueai.pro",
    meta: { muxueEndpoint: "https://v2.muxueai.pro/v1" },
  });
  await click("Codex：配置并添加");
  expect(ipc).toHaveBeenLastCalledWith("muxue_model_prepare", {
    draftId: expect.any(String),
    app: "codex",
  });
  expect(
    await screen.findByRole("button", { name: "common.save" }),
  ).toBeVisible();
  expect(ipc).not.toHaveBeenCalledWith("muxue_model_save", expect.anything());
  await click("返回供应商列表");
  expect(screen.getByRole("dialog", { name: "确认添加到应用" })).toBeVisible();
  ipc.mockResolvedValueOnce({
    id: "draft-provider-2",
    name: "Muxue demo",
    settingsConfig: {
      auth: { OPENAI_API_KEY: "muxue-model-key" },
      config:
        '[model_providers.custom]\nbase_url = "https://v2.muxueai.pro/v1"\n',
    },
    websiteUrl: "https://muxueai.pro",
    meta: { muxueEndpoint: "https://v2.muxueai.pro/v1" },
  });
  await click("Codex：配置并添加");
  ipc.mockResolvedValueOnce("p1");
  await click("common.save");
  expect(ipc).toHaveBeenLastCalledWith("muxue_model_save", {
    draftId: expect.any(String),
    app: "codex",
    provider: expect.objectContaining({ id: "draft-provider-2" }),
  });
  expect(await screen.findByText("Codex：已添加，尚未启用")).toBeVisible();
  expect(
    screen.getByRole("button", { name: /Claude：继续配置/ }),
  ).toBeVisible();
  ipc.mockResolvedValueOnce({
    id: "draft-provider-3",
    name: "Muxue demo",
    settingsConfig: {
      env: {
        ANTHROPIC_AUTH_TOKEN: "muxue-model-key",
        ANTHROPIC_BASE_URL: "https://v2.muxueai.pro/v1",
      },
    },
    websiteUrl: "https://muxueai.pro",
    meta: { muxueEndpoint: "https://v2.muxueai.pro/v1" },
  });
  await click(/Claude：继续配置/);
  ipc.mockResolvedValueOnce("p2");
  await click("common.save");
  expect(
    await screen.findAllByRole("button", { name: "编辑供应商" }),
  ).toHaveLength(2);
  expect(onEditProvider).not.toHaveBeenCalled();
  const codex = screen.getByText("Codex：已添加，尚未启用").parentElement!;
  await userEvent.click(
    within(codex).getByRole("button", { name: "编辑供应商" }),
  );
  expect(onEditProvider).toHaveBeenCalledWith("codex", "p1");
  const { draftId } = ipc.mock.calls[1][1] as { draftId: string };
  expect(ipc.mock.calls.slice(1)).toEqual([
    ["muxue_model_create", { groupId: 8, model: "demo", draftId }],
    ["muxue_model_candidates", { draftId }],
    ["muxue_model_prepare", { draftId, app: "codex" }],
    ["muxue_model_prepare", { draftId, app: "codex" }],
    [
      "muxue_model_save",
      {
        draftId,
        app: "codex",
        provider: expect.objectContaining({ id: "draft-provider-2" }),
      },
    ],
    ["muxue_model_prepare", { draftId, app: "claude" }],
    [
      "muxue_model_save",
      {
        draftId,
        app: "claude",
        provider: expect.objectContaining({ id: "draft-provider-3" }),
      },
    ],
  ]);
});
