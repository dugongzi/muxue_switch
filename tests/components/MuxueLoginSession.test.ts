import { readFileSync } from "node:fs";
import { runInNewContext } from "node:vm";
import { expect, it, vi } from "vitest";

function simulateRecharge(
  path = "/purchase?tab=subscription#plans",
  expired = false,
) {
  const origin = "https://v2.muxueai.pro";
  const location = new URL(path, origin);
  let memorySession = !expired;
  const reads: string[] = [];
  const currentRoute = { value: { fullPath: path, path: location.pathname } };
  const replace = vi.fn(async (next: string) => {
    await Promise.resolve();
    location.href = new URL(memorySession ? next : "/login", origin).href;
    currentRoute.value = {
      fullPath: location.pathname + location.search + location.hash,
      path: location.pathname,
    };
    if (memorySession) reads.push(location.pathname);
  });
  const router = { currentRoute, replace };
  const window = { alert: vi.fn() };
  const context = {
    window,
    location,
    document: {
      querySelector: () => ({
        __vue_app__: { config: { globalProperties: { $router: router } } },
      }),
    },
    URLSearchParams,
  };
  const refresh = () =>
    runInNewContext(
      readFileSync("src-tauri/src/commands/muxue_recharge_refresh.js", "utf8"),
      context,
    );
  const hardReload = () => {
    memorySession = false;
    return replace(path);
  };
  return { refresh, hardReload, reads, replace, location, window };
}

it("reproduces cold restore failure and remounts checkout on the first and subsequent menu refresh", async () => {
  const cold = simulateRecharge();
  await cold.hardReload();
  expect(cold.location.pathname).toBe("/login");
  const site = simulateRecharge();
  await Promise.all([site.refresh(), site.refresh()]);
  await site.refresh();
  expect(site.reads).toEqual(["/orders", "/purchase", "/orders", "/purchase"]);
  expect(site.location.href).toBe(
    "https://v2.muxueai.pro/purchase?tab=subscription#plans",
  );
});

it("honors login redirects and never remounts payment callbacks", async () => {
  const expired = simulateRecharge("/purchase", true);
  await expired.refresh();
  expect(expired.location.pathname).toBe("/login");
  expect(expired.replace).toHaveBeenCalledTimes(1);
  for (const path of [
    "/purchase?wechat_resume_token=test",
    "/payment/result",
    "/payment/stripe",
  ]) {
    const site = simulateRecharge(path);
    await site.refresh();
    expect(site.replace).not.toHaveBeenCalled();
    expect(site.window.alert).toHaveBeenCalled();
  }
});

it("refreshes the backup document by GET and leaves foreign payment pages alone", async () => {
  const address =
    "https://www.yuque.com/ababa-haoqq/ykpku4/tgnr1zsnpleavhoz?singleDoc";
  const script = readFileSync(
    "src-tauri/src/commands/muxue_recharge_refresh.js",
    "utf8",
  );
  for (const url of [address, "https://example.org/payment"]) {
    const location = Object.assign(new URL(url), { replace: vi.fn() });
    await runInNewContext(script, { location, window: { alert: vi.fn() } });
    if (url === address) expect(location.replace).toHaveBeenCalledWith(address);
    else expect(location.replace).not.toHaveBeenCalled();
  }
});

const script = readFileSync("src-tauri/src/commands/muxue_login.js", "utf8");

it("lets the site finish writing its user and returning from login before closing", async () => {
  const origin = "https://v2.muxueai.pro";
  const location = {
    origin,
    pathname: "/login",
    href: `${origin}/login`,
    replace: vi.fn(),
  };
  const storage = new Map<string, string>();
  const callbacks: Array<() => void> = [];
  const window = {
    top: null as unknown,
    fetch: vi.fn().mockResolvedValue({
      ok: true,
      url: `${origin}/api/v1/auth/login`,
      clone: () => ({
        json: async () => ({ data: { access_token: "synthetic" } }),
      }),
    }),
  };
  window.top = window;
  const schedule = (fn: () => void) => callbacks.push(fn);
  runInNewContext(script, {
    window,
    location,
    URL,
    URLSearchParams,
    XMLHttpRequest: class {},
    localStorage: {
      getItem: (k: string) => storage.get(k),
      removeItem: (k: string) => storage.delete(k),
    },
    sessionStorage: { getItem: () => null, setItem: () => {} },
    setTimeout: schedule,
  });
  await window.fetch();
  await new Promise<void>((resolve) => setImmediate(resolve));
  expect(location.replace).not.toHaveBeenCalled();
  storage.set("auth_user", "synthetic user");
  callbacks.splice(0).forEach((fn) => fn());
  expect(location.replace).not.toHaveBeenCalled();
  location.pathname = "/dashboard";
  callbacks.splice(0).forEach((fn) => fn());
  expect(location.replace).toHaveBeenCalledTimes(1);
  expect(location.replace).toHaveBeenCalledWith(
    "__LOGIN_CALLBACK__#token=synthetic",
  );
});
