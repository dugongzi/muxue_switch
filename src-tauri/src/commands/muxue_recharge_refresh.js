(async () => {
  // Recheck the live document: a payment redirect can race the menu click.
  if (location.origin === "https://www.yuque.com" &&
      location.pathname === "/ababa-haoqq/ykpku4/tgnr1zsnpleavhoz") {
    location.replace("https://www.yuque.com/ababa-haoqq/ykpku4/tgnr1zsnpleavhoz?singleDoc");
    return;
  }
  if (location.origin !== "https://v2.muxueai.pro" ||
      !["/purchase", "/orders"].includes(location.pathname) ||
      [...new URLSearchParams(location.search).keys()].some(key => !["tab", "group"].includes(key))) {
    window.alert("为避免重复提交，请使用当前页面提供的操作。");
    return;
  }
  const busy = Symbol.for("cc-switch.recharge-refresh");
  if (window[busy]) return;
  window[busy] = true;
  try {
    const router = document.querySelector("#app")?.__vue_app__?.config.globalProperties.$router;
    const original = location.pathname + location.search + location.hash;
    if (!router || router.currentRoute.value.fullPath !== original) {
      window.alert("页面尚未就绪或不支持安全刷新。");
      return;
    }
    // Replacing the same route reuses its component. Visit a read-only sibling
    // first so Vue remounts the original page and runs its own data loader.
    const sibling = location.pathname === "/purchase" ? "/orders" : "/purchase";
    if (await router.replace(sibling)) return;
    if (router.currentRoute.value.fullPath !== sibling) return; // auth redirect
    await router.replace(original);
  } catch {
    window.alert("刷新失败，请稍后重试。");
  } finally {
    delete window[busy];
  }
})();
