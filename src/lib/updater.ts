import { invoke } from "@tauri-apps/api/core";
import { getVersion } from "@tauri-apps/api/app";

export interface UpdateInfo {
  currentVersion: string;
  availableVersion: string;
  notes?: string;
  /** 下载页地址（网盘）；点「前往下载」时用浏览器打开。 */
  url?: string;
}

/** 后端 `app_update::AppUpdateInfo`。 */
interface AppUpdateInfo {
  version: string;
  notes: string | null;
  url: string;
}

export async function getCurrentVersion(): Promise<string> {
  try {
    return await getVersion();
  } catch {
    return "";
  }
}

/**
 * 查询自建更新服务有没有新版本。
 *
 * 版本比较在 Rust 侧完成：后端读 `latest.json` 并和当前版本比对，有新版才返回信息。
 */
export async function checkForUpdate(): Promise<
  { status: "up-to-date" } | { status: "available"; info: UpdateInfo }
> {
  const currentVersion = await getCurrentVersion();
  const latest = await invoke<AppUpdateInfo | null>("check_app_update");

  if (!latest) {
    return { status: "up-to-date" };
  }

  const info: UpdateInfo = {
    currentVersion,
    availableVersion: latest.version,
    notes: latest.notes ?? undefined,
    url: latest.url,
  };
  return { status: "available", info };
}
