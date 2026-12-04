---
design_type: feature
created_at: 2026-12-04
---

# 沐雪登录接入设计

## Intent Contract

intent: 在 cc-switch 的沐雪登录入口接入沐雪站点网页登录，接收并安全持久化面板登录令牌。
constraints: 使用独立 Tauri 应用内窗口承载登录页；不实现分组/模型选择、创建 API Key 或供应商配置写入；不将令牌明文写入日志。
success_criteria: 用户可从沐雪登录页打开登录窗口、完成站点登录、令牌被应用安全保存并在主页面显示已登录状态；重新启动后可读取登录状态；退出登录可清除令牌。
risk_level: high

## Verification Contract

verify_steps:
  - run tests: 运行新增令牌存取与窗口流程相关 Rust 测试，以及项目现有前端类型检查。
  - check: 检查窗口关闭、登录成功、重复打开窗口、未登录状态、退出登录和敏感信息日志行为。
  - confirm: 登录令牌只由 Rust 安全存储管理，前端只获得登录状态，不回显令牌内容。

## Governance Contract

approval_gates: 用户批准本设计后才编写实施计划；用户批准实施计划后才修改代码。
rollback: 撤销新增的沐雪登录窗口、命令、凭据存取和页面状态改动，恢复现有空白入口。
ownership: 由当前项目维护者负责授权与凭据存储行为验收。

## Scope

| 范围 | 内容 |
|---|---|
| 包含 | 从 `muxueLogin` 页面启动独立 Tauri 登录窗口；在沐雪登录页观察登录/刷新响应中的令牌；令牌回传 Rust 后安全保存；前端显示登录状态和提供退出登录。 |
| 不包含 | 查询用户分组、模型选择、创建 API Key、自动新增/切换供应商、修改一般 OAuth 授权中心。 |

## Decisions

| # | 决策 | 选择 | 未选方案 |
|---|---|---|---|
| 1 | 登录页面呈现 | 独立 Tauri 应用内窗口 | 主窗口 iframe；系统外部浏览器 |
| 2 | 登录流程边界 | 获取、保存及清除面板登录令牌，并展示登录状态 | 同时实现完整分组和 API Key 创建流程 |
| 3 | 凭据管理 | Rust 命令负责安全存取；前端仅获取登录状态 | 前端持有或持久化令牌明文 |
| 4 | 令牌捕获 | 按 Aisupass 已有机制处理登录/刷新响应并回传 | 假设服务端有标准 OAuth 回调 |

## Surface

页面入口为现有 `muxueLogin` 全局页，新增登录状态、打开登录窗口和退出登录交互。Tauri 后端新增沐雪专用命令，负责读取/保存/删除令牌以及创建或聚焦登录窗口；登录窗口加载 `https://v2.muxueai.pro/login`，在允许的沐雪站点页面注入与 Aisupass 等价的响应观察脚本，通过受限桥接将令牌交给 Rust。凭据使用项目已有安全凭据存储模式；实施计划阶段需根据现有代码确认具体存储抽象和跨平台窗口脚本注入点。

## Risks & Open Questions

- Aisupass 使用 Android Flutter WebView；桌面 Tauri 的 WebView2、WKWebView 与 WebKitGTK 注入/桥接能力不同，实施计划需基于本项目已用 Tauri API确定可行接口。
- 登录脚本依赖站点当前 `/auth/login`、`/auth/refresh` 响应中的 `access_token` 字段及 Cookie 刷新行为。
- 令牌应在 Rust 侧验证窗口消息来源并限定脚本注入域名，防止其他页面伪造令牌回传。
- “安全保存”需复用项目已有凭据存储能力，不得退化为普通配置文件或前端存储。
