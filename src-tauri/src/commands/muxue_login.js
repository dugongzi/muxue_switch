(() => {
  if (window.top !== window || location.origin !== 'https://v2.muxueai.pro') return;
  let reported = false;
  let pendingToken;
  function reportAfterReturn() {
    // The site writes its user summary before its router enters the dashboard.
    if (/^\/(?:dashboard|profile|admin\/[^/]+)\/?$/.test(location.pathname) && localStorage.getItem('auth_user')) {
      reported = true;
      location.replace('__LOGIN_CALLBACK__#' + new URLSearchParams({ token: pendingToken }));
      pendingToken = undefined;
      return;
    }
    setTimeout(reportAfterReturn, 150);
  }
  function isLoginResponse(address) {
    try {
      const url = new URL(address, location.href);
      return url.origin === location.origin && /^\/api\/v1\/auth\/(?:login(?:\/2fa)?|refresh)\/?$/.test(url.pathname);
    } catch { return false; }
  }
  function finish(body) {
    const token = body?.data?.access_token;
    if (reported || typeof token !== 'string' || !token.trim()) return;
    const waiting = pendingToken !== undefined;
    pendingToken = token;
    if (!waiting) reportAfterReturn();
  }
  const fetch = window.fetch.bind(window);
  window.fetch = async (...args) => {
    const response = await fetch(...args);
    if (response.ok && isLoginResponse(response.url)) response.clone().json().then(finish).catch(() => {});
    return response;
  };
  const send = XMLHttpRequest.prototype.send;
  XMLHttpRequest.prototype.send = function (...args) {
    this.addEventListener('load', () => {
      if (this.status < 200 || this.status >= 300 || !isLoginResponse(this.responseURL)) return;
      try { finish(this.responseType === 'json' ? this.response : JSON.parse(this.responseText)); } catch {}
    }, { once: true });
    return send.apply(this, args);
  };
})();
