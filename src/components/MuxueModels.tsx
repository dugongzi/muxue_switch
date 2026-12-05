import { lazy, Suspense, useLayoutEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { invoke } from "@tauri-apps/api/core";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { ChevronRight, LoaderCircle, Plus } from "lucide-react";
import { toast } from "@/lib/toast";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { getAppLabel } from "@/config/appConfig";
import { ProviderIconBox } from "@/components/ProviderIconBox";
import { hasIcon } from "@/icons/extracted";
import type { AppId } from "@/lib/api";
import type { Provider } from "@/types";

const EditProviderDialog = lazy(() =>
  import("@/components/providers/EditProviderDialog").then((module) => ({
    default: module.EditProviderDialog,
  })),
);

type Model = { name: string };
type Group = { id: number; name: string; platform: string; models: Model[] };
type Candidate = { id: AppId; requiresProxy: boolean };
type SaveResult = { app: AppId; providerId: string };
type DraftEditor = { draftId: string; app: AppId; provider: Provider };
type Step = "vendor" | "group" | "model" | "confirm";

const vendorLabels: Record<string, string> = {
  openai: "OpenAI",
  anthropic: "Anthropic",
  gemini: "Gemini",
  grok: "Grok",
};
const titles: Record<Step, string> = {
  vendor: "选择供应商",
  group: "选择分组",
  model: "选择模型",
  confirm: "确认添加到应用",
};

export function MuxueModels({
  visible,
  canEditProvider,
  onEditProvider,
}: {
  visible: boolean;
  canEditProvider: (app: AppId) => boolean;
  onEditProvider: (app: AppId, providerId: string) => void;
}) {
  const { t } = useTranslation();
  const queryClient = useQueryClient();
  const [open, setOpen] = useState(false);
  const [step, setStep] = useState<Step>("vendor");
  const [vendor, setVendor] = useState("");
  const [groupId, setGroupId] = useState<number>();
  const [model, setModel] = useState<Model>();
  const [draft, setDraft] = useState<{ id: string; apps?: Candidate[] }>();
  const attempt = useRef<{ id: string; selection: string }>();
  const busy = useRef(false);
  const [saving, setSaving] = useState(false);
  const [candidateError, setCandidateError] = useState<string>();
  const [editingApps, setEditingApps] = useState(false);
  const [selectedApps, setSelectedApps] = useState<AppId[]>([]);
  const [successes, setSuccesses] = useState<SaveResult[]>([]);
  const [editing, setEditing] = useState<DraftEditor>();
  const editor = useRef<DraftEditor>();
  const previewSession = useRef(0);
  const mounted = useRef(false);
  const [previewError, setPreviewError] = useState<string>();
  const [expired, setExpired] = useState(false);

  useLayoutEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
      previewSession.current += 1;
    };
  }, []);

  useLayoutEffect(() => {
    if (!visible) {
      previewSession.current += 1;
      editor.current = undefined;
      setEditing(undefined);
      setOpen(false);
    }
  }, [visible]);

  const catalog = useQuery({
    queryKey: ["muxue", "catalog"],
    queryFn: () => invoke<Group[]>("muxue_model_catalog"),
    enabled: false,
  });
  const vendors = new Map<string, Group[]>();
  for (const group of catalog.data ?? []) {
    if (!group.models.length) continue;
    const key = group.platform.trim().toLowerCase();
    const groups = vendors.get(key);
    if (groups) groups.push(group);
    else vendors.set(key, [group]);
  }
  const groups = vendors.get(vendor) ?? [];
  const group = groups.find((item) => item.id === groupId);
  const vendorLabel = (key: string) => vendorLabels[key] ?? (key || "其他");
  const completedApps = new Set(successes.map(({ app }) => app));
  const pendingApps = selectedApps.filter((app) => !completedApps.has(app));
  const nextApp = pendingApps[0];

  function handleExpiredDraft(error: unknown) {
    if (!String(error).includes("沐雪模型草稿已失效")) return false;
    setExpired(true);
    editor.current = undefined;
    setEditing(undefined);
    return true;
  }

  function openNew() {
    if (busy.current) return;
    if (expired) attempt.current = undefined;
    setDraft(undefined);
    setExpired(false);
    setCandidateError(undefined);
    setPreviewError(undefined);
    setSelectedApps([]);
    setStep("vendor");
    setVendor("");
    setGroupId(undefined);
    setModel(undefined);
    setEditingApps(false);
    setSuccesses([]);
    setOpen(true);
    void catalog.refetch();
  }

  async function loadCandidates(id: string) {
    const session = previewSession.current;
    setCandidateError(undefined);
    try {
      const apps = await invoke<Candidate[]>("muxue_model_candidates", {
        draftId: id,
      });
      if (!mounted.current || previewSession.current !== session) return;
      const preferred = vendor === "anthropic" ? "claude" : "codex";
      const recommended = apps.find((app) => app.id === preferred) ?? apps[0];
      setSelectedApps(recommended ? [recommended.id] : []);
      setDraft({ id, apps });
      setExpired(false);
    } catch (error) {
      if (mounted.current && previewSession.current === session) {
        setCandidateError(String(error));
        handleExpiredDraft(error);
      }
    }
  }

  async function create() {
    if (!group || !model || busy.current) return;
    const selection = JSON.stringify([group.id, model.name]);
    const id =
      attempt.current?.selection === selection
        ? attempt.current.id
        : crypto.randomUUID();
    attempt.current = { id, selection };
    const session = ++previewSession.current;
    busy.current = true;
    setSaving(true);
    try {
      await invoke("muxue_model_create", {
        groupId: group.id,
        model: model.name,
        draftId: id,
      });
      if (!mounted.current || previewSession.current !== session) return;
      setDraft({ id });
      setStep("confirm");
      await loadCandidates(id);
    } catch (error) {
      if (mounted.current && previewSession.current === session) {
        handleExpiredDraft(error);
        toast.error(String(error));
      }
    } finally {
      busy.current = false;
      if (mounted.current && previewSession.current === session)
        setSaving(false);
    }
  }

  async function retryCandidates() {
    if (!draft || busy.current) return;
    const session = previewSession.current;
    busy.current = true;
    setSaving(true);
    try {
      await loadCandidates(draft.id);
    } finally {
      busy.current = false;
      if (mounted.current && previewSession.current === session)
        setSaving(false);
    }
  }

  async function openDraftEditor(app: AppId) {
    if (!draft || busy.current || completedApps.has(app)) return;
    const session = ++previewSession.current;
    busy.current = true;
    setSaving(true);
    setPreviewError(undefined);
    try {
      const provider = await invoke<Provider>("muxue_model_prepare", {
        draftId: draft.id,
        app,
      });
      if (!mounted.current || previewSession.current !== session) return;
      editor.current = { draftId: draft.id, app, provider };
      setEditing(editor.current);
    } catch (error) {
      if (mounted.current && previewSession.current === session) {
        handleExpiredDraft(error);
        setPreviewError(String(error));
      }
    } finally {
      busy.current = false;
      if (mounted.current && previewSession.current === session)
        setSaving(false);
    }
  }

  function close() {
    if (busy.current) return;
    previewSession.current += 1;
    setOpen(false);
    if (draft && !expired) toast.success("Key 已保留，可稍后继续配置");
  }

  function closeEditor() {
    previewSession.current += 1;
    editor.current = undefined;
    setEditing(undefined);
    setEditingApps(false);
    setPreviewError(undefined);
  }

  async function submitEditor({ provider }: { provider: Provider }) {
    const current = editor.current;
    if (!current || busy.current) return;
    const session = previewSession.current;
    busy.current = true;
    setSaving(true);
    try {
      const providerId = await invoke<string>("muxue_model_save", {
        draftId: current.draftId,
        app: current.app,
        provider,
      });
      if (!mounted.current || previewSession.current !== session) return;
      void queryClient.invalidateQueries({
        queryKey: ["providers", current.app],
      });
      setSuccesses((items) => [
        ...items.filter((item) => item.app !== current.app),
        { app: current.app, providerId },
      ]);
      editor.current = undefined;
      setEditing(undefined);
      if (draft?.id === current.draftId) {
        const remaining = selectedApps.filter(
          (app) => ![...completedApps, current.app].includes(app),
        );
        if (!remaining.length) {
          setDraft(undefined);
          attempt.current = undefined;
          setOpen(false);
          toast.success("所选应用配置已添加，尚未启用");
        } else {
          setSelectedApps(remaining);
          setOpen(true);
          toast.success(
            `${getAppLabel(current.app)}配置已添加，请继续逐个编辑所选应用`,
          );
        }
      }
      setPreviewError(undefined);
    } catch (error) {
      if (mounted.current && previewSession.current === session) {
        handleExpiredDraft(error);
        setPreviewError(String(error));
      }
      throw error;
    } finally {
      busy.current = false;
      if (mounted.current && previewSession.current === session)
        setSaving(false);
    }
  }

  function choice(
    key: string,
    label: string,
    select: () => void,
    detail: string,
  ) {
    return (
      <Button
        key={key}
        variant="neutral"
        type="button"
        size="lg"
        disabled={saving}
        onClick={select}
        className="h-auto min-h-11 w-full justify-between gap-3 px-3 py-2.5 text-start"
      >
        <span className="flex min-w-0 items-center gap-3 whitespace-normal break-all">
          <ProviderIconBox icon={hasIcon(key) ? key : undefined} name={label} />
          {label}
        </span>
        {detail && (
          <span className="ml-auto shrink-0 text-xs text-fg-3">{detail}</span>
        )}
        <ChevronRight
          className="size-4 shrink-0 text-fg-3"
          aria-hidden="true"
        />
      </Button>
    );
  }

  const canCreate = step === "model" && !!model;
  const selected =
    draft?.apps?.filter((app) => selectedApps.includes(app.id)) ?? [];
  const description =
    step === "vendor"
      ? "选择要使用的模型供应商。"
      : step === "group"
        ? vendorLabel(vendor)
        : step === "model"
          ? `${vendorLabel(vendor)} / ${group?.name ?? ""}`
          : "配置会添加到所选应用的供应商列表，请前往对应应用手动启用。";

  return (
    <section
      className={`mx-auto flex w-full max-w-4xl flex-col gap-4 p-6 ${visible ? "" : "hidden"}`}
    >
      <div className="flex items-center justify-between gap-3">
        <div>
          <h2 className="text-lg font-semibold">
            {t("muxue.models", "沐雪模型")}
          </h2>
          <p className="text-sm text-fg-3">
            {t("muxue.intro", "创建模型 Key，并添加到兼容应用。")}
          </p>
        </div>
        <Button
          disabled={!visible}
          onClick={draft ? () => setOpen(true) : openNew}
        >
          {draft ? (
            "继续配置"
          ) : (
            <>
              <Plus size={16} />
              {t("muxue.newModel", "新建模型")}
            </>
          )}
        </Button>
      </div>
      {draft && !open && (
        <p className="text-sm text-fg-3">
          {t("muxue.savedKey", "Key 已保留，可稍后继续配置。")}
        </p>
      )}
      {successes.map(({ app, providerId }) => (
        <div
          key={app}
          className="flex items-center justify-between gap-3 rounded-control border border-border p-3 text-sm"
        >
          <span>
            {getAppLabel(app)}
            {t("muxue.inactive", "：已添加，尚未启用")}
          </span>
          {canEditProvider(app) && (
            <Button
              size="sm"
              variant="outline"
              onClick={() => {
                onEditProvider(app, providerId);
              }}
            >
              {t("provider.editProvider", "编辑供应商")}
            </Button>
          )}
        </div>
      ))}
      {editing && (
        <Suspense
          fallback={
            <p role="status">
              {t("muxue.openingEditor", "正在打开供应商编辑器…")}
            </p>
          }
        >
          <EditProviderDialog
            key={`${editing.draftId}:${editing.app}`}
            open
            provider={editing.provider}
            appId={editing.app}
            draftMode
            isCurrent={false}
            onOpenChange={(isOpen) => {
              if (!isOpen) closeEditor();
            }}
            onSubmit={submitEditor}
          />
        </Suspense>
      )}
      <Dialog
        open={visible && open && !editing}
        onOpenChange={(next) => {
          if (!next) close();
        }}
      >
        <DialogContent className="w-[calc(100%-2rem)] max-w-lg overflow-hidden">
          <DialogHeader className="border-b border-border px-5 py-4 sm:px-6">
            <DialogTitle>{titles[step]}</DialogTitle>
            <DialogDescription className="break-words">
              {description}
            </DialogDescription>
          </DialogHeader>
          <div className="min-h-0 flex-auto space-y-2 overflow-y-auto px-5 py-4 sm:px-6">
            {step === "vendor" &&
              (catalog.isFetching ? (
                <p role="status" className="text-sm text-fg-3">
                  {t("muxue.loadingProviders", "正在读取可用供应商…")}
                </p>
              ) : catalog.isError ? (
                <Button
                  variant="outline"
                  onClick={() => void catalog.refetch()}
                >
                  {t("muxue.retryProviders", "重新读取供应商")}
                </Button>
              ) : vendors.size ? (
                [...vendors].map(([key, items]) =>
                  choice(
                    key,
                    vendorLabel(key),
                    () => {
                      setVendor(key);
                      setGroupId(undefined);
                      setModel(undefined);
                      setStep("group");
                    },
                    `${items.length} 个分组`,
                  ),
                )
              ) : (
                <p className="text-sm text-fg-3">
                  {t("muxue.noModels", "当前账号没有可用模型。")}
                </p>
              ))}
            {step === "group" &&
              groups.map((item) =>
                choice(
                  String(item.id),
                  item.name,
                  () => {
                    setGroupId(item.id);
                    setModel(undefined);
                    setStep("model");
                  },
                  `${item.models.length} 个模型`,
                ),
              )}
            {step === "model" &&
              group?.models.map((item) => (
                <Button
                  key={item.name}
                  variant={model?.name === item.name ? "solid" : "neutral"}
                  aria-pressed={model?.name === item.name}
                  disabled={saving}
                  className="h-auto min-h-11 w-full justify-start whitespace-normal break-all px-3 py-2.5 text-start"
                  onClick={() => setModel(item)}
                >
                  <span className="flex items-center gap-3">
                    <ProviderIconBox
                      icon={
                        hasIcon(item.name)
                          ? item.name
                          : hasIcon(vendor)
                            ? vendor
                            : undefined
                      }
                      name={item.name}
                    />
                    {item.name}
                  </span>
                </Button>
              ))}
            {step === "confirm" && (
              <>
                <p className="flex items-center gap-3 break-all text-sm font-medium">
                  <ProviderIconBox
                    icon={
                      model && hasIcon(model.name)
                        ? model.name
                        : hasIcon(vendor)
                          ? vendor
                          : undefined
                    }
                    name={model?.name ?? ""}
                  />
                  {model?.name}
                </p>
                {!draft?.apps &&
                  (candidateError !== undefined ? (
                    <p role="alert" className="break-words text-sm text-danger">
                      {t("muxue.appsError", "读取兼容应用失败")}（
                      {candidateError}）
                    </p>
                  ) : (
                    <p role="status" className="text-sm text-fg-3">
                      {t("muxue.loadingApps", "正在读取兼容应用…")}
                    </p>
                  ))}
                {draft?.apps?.length === 0 && (
                  <p className="text-sm text-fg-3">
                    {t("muxue.noApps", "没有兼容此模型的应用。")}
                  </p>
                )}
                {editingApps
                  ? draft?.apps?.map((app) => (
                      <label
                        key={app.id}
                        className="flex items-center gap-3 rounded-control border border-border px-3 py-2.5 text-sm"
                      >
                        <input
                          type="checkbox"
                          disabled={saving}
                          checked={selectedApps.includes(app.id)}
                          onChange={(event) =>
                            setSelectedApps(
                              event.target.checked
                                ? [...selectedApps, app.id]
                                : selectedApps.filter((id) => id !== app.id),
                            )
                          }
                        />
                        <span className="flex-1">{getAppLabel(app.id)}</span>
                        <span className="text-xs text-fg-3">
                          {app.requiresProxy ? "需本地路由" : "直连"}
                        </span>
                      </label>
                    ))
                  : selected.map((app) => (
                      <div
                        key={app.id}
                        className="flex items-center justify-between gap-3 rounded-control border border-border px-3 py-2.5 text-sm"
                      >
                        <span>{getAppLabel(app.id)}</span>
                        <span className="text-xs text-fg-3">
                          {app.requiresProxy ? "需本地路由" : "直连"}
                        </span>
                      </div>
                    ))}
                <p className="text-xs text-fg-3">
                  {t(
                    "muxue.editOrder",
                    "多选应用会按列表顺序逐个打开同一个编辑器；保存成功后不会再次添加已完成应用。",
                  )}
                </p>
                {expired && (
                  <p role="alert" className="text-sm text-danger">
                    {t("muxue.expired", "草稿已失效，请重新创建模型 Key。")}
                  </p>
                )}
                {previewError && !expired && (
                  <p role="alert" className="break-words text-sm text-danger">
                    {previewError}
                  </p>
                )}
                {successes
                  .filter(({ app }) => completedApps.has(app))
                  .map(({ app }) => (
                    <p key={app} className="text-sm text-success-text">
                      {getAppLabel(app)}
                      {t("muxue.added", "：已添加")}
                    </p>
                  ))}
              </>
            )}
          </div>
          <DialogFooter className="flex-wrap border-t border-border px-5 py-3 sm:px-6">
            <Button variant="quiet" disabled={saving} onClick={close}>
              {draft ? "稍后配置" : "取消"}
            </Button>
            {step !== "vendor" && step !== "confirm" && (
              <Button
                variant="outline"
                disabled={saving}
                onClick={() => setStep(step === "group" ? "vendor" : "group")}
              >
                {t("muxue.previous", "上一步")}
              </Button>
            )}
            {canCreate && (
              <Button disabled={saving} onClick={() => void create()}>
                {saving && <LoaderCircle size={15} className="animate-spin" />}
                {t("muxue.matchApps", "创建 Key 并匹配应用")}
              </Button>
            )}
            {step === "confirm" && candidateError !== undefined && (
              <Button
                disabled={saving || expired}
                onClick={() => void retryCandidates()}
              >
                {t("muxue.retryApps", "重试读取应用")}
              </Button>
            )}
            {step === "confirm" &&
              !!draft?.apps?.length &&
              (editingApps ? (
                <>
                  <Button
                    variant="link"
                    disabled={saving || expired}
                    onClick={() => setEditingApps(false)}
                  >
                    {t("muxue.collapseApps", "收起应用")}
                  </Button>
                  <Button
                    disabled={saving || expired || !selectedApps.length}
                    onClick={() => setEditingApps(false)}
                  >
                    {t("muxue.confirmApps", "应用选择")}
                  </Button>
                </>
              ) : expired ? null : (
                <>
                  {nextApp && (
                    <Button
                      disabled={saving}
                      onClick={() => void openDraftEditor(nextApp)}
                    >
                      {successes.length
                        ? `${getAppLabel(nextApp)}：继续配置`
                        : `${getAppLabel(nextApp)}：配置并添加`}
                    </Button>
                  )}
                  <Button
                    variant="outline"
                    disabled={saving}
                    onClick={() => setEditingApps(true)}
                  >
                    {t("muxue.changeApps", "更改应用")}
                  </Button>
                </>
              ))}
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </section>
  );
}
