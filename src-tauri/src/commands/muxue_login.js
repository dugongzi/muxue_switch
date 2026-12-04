(() => {
  if (window.top !== window || location.origin !== 'https://v2.muxueai.pro') return;
  // 每个新窗口只清一次站点的旧登录标记，不干扰本轮登录后的跳转。
  if (location.pathname === '/login' && sessionStorage.getItem('cc-switch-login-attempt') !== '__LOGIN_CALLBACK__') {
    localStorage.removeItem('auth_user');
    localStorage.removeItem('auth_token');
    sessionStorage.setItem('cc-switch-login-attempt', '__LOGIN_CALLBACK__');
  }
  let reported = false;
  function isLoginResponse(address) {
    try {
      const url = new URL(address, location.href);
      return url.origin === location.origin && /^\/api\/v1\/auth\/(?:login(?:\/2fa)?|refresh)\/?$/.test(url.pathname);
    } catch { return false; }
  }
  function finish(body) {
    const token = body?.data?.access_token;
    if (reported || typeof token !== 'string' || !token.trim()) return;
    reported = true;
    location.replace('__LOGIN_CALLBACK__#' + new URLSearchParams({ token }));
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
  // 站点已恢复会话但未经过登录响应时，使用其现有刷新接口。
  setTimeout(() => {
    if (!reported && localStorage.getItem('auth_user')) {
      fetch('/api/v1/auth/refresh', { method: 'POST', credentials: 'same-origin' })
        .then(r => r.ok ? r.json() : null).then(finish).catch(() => {});
    }
  }, 3000);
})();
