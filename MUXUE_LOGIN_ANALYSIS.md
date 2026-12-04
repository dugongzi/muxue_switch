# 沐雪登录逻辑

## Aisupass 调用流程

```text
内置登录页
  → Android WebView 打开沐雪登录页
  → 页面脚本监听登录/刷新请求并取得 access_token
  → JS Bridge 将令牌传回应用
  → 保存面板登录令牌
  → 查询可用分组
  → 用户选择厂商、分组、模型
  → 使用面板令牌创建 API Key
  → 保存 API Key 和模型配置，并设为当前配置
```

### 登录令牌获取

Aisupass 打开 `https://v2.muxueai.pro/login`。注入脚本包装 XHR/fetch，监听 `/auth/login`、`/auth/refresh` 响应中的 `access_token`。未捕获到令牌时，脚本会使用页面 Cookie 请求 `/api/v1/auth/refresh`。令牌通过 `AiBuiltinBridge` 回传。

### 登录后 API 调用

- 面板 API 请求使用 `Authorization: Bearer <token>`。
- 登录后查询用户和可用分组。
- 创建 API Key 时提交名称和 `group_id`，请求带 `Idempotency-Key`。
- 创建所得 API Key 被写入模型供应商配置；面板登录令牌单独保存。

## Aisupass 源码位置

- `lib/features/ai/presentation/pages/ai_builtin_login_page.dart`：WebView、JS Bridge、流程编排。
- `lib/core/utils/ai_builtin_login_script.dart`：注入脚本和令牌捕获。
- `lib/features/ai/presentation/controllers/ai_builtin_login_controller.dart`：登录后流程协调。
- `lib/features/ai/data/datasources/ai_builtin_query_datasource.dart`：用户与分组查询。
- `lib/features/ai/data/datasources/ai_builtin_action_datasource.dart`：创建 API Key 等写接口。
- `lib/core/network/api_client.dart`：Bearer 鉴权和响应处理。
- `lib/features/ai/presentation/providers/ai_builtin_action_provider.dart`：凭据保存和供应商配置写入。
- `lib/features/ai/domain/constants/builtin_ai_config.dart`：站点地址、接口路径和存储键。

## cc-switch 对应入口

cc-switch 已有 `muxueLogin` 侧栏入口，但对应页面目前只显示标题和空内容；Rust 侧没有沐雪面板登录实现。

- 侧栏入口：`src/components/shell/Sidebar.tsx`
- 页面分支：`src/App.tsx`
- 授权前端 API：`src/lib/api/auth.ts`
- 授权流程 UI：`src/components/settings/AuthCenterPanel.tsx`、`src/components/providers/forms/hooks/useManagedAuth.ts`
- Rust 授权命令：`src-tauri/src/commands/auth.rs`
- Tauri 命令注册：`src-tauri/src/lib.rs`

## 迁移时对应关系

| Aisupass 职责 | cc-switch 可落位置 |
|---|---|
| 登录页与流程 UI | 现有 `muxueLogin` 页面分支 |
| Web 登录令牌回传 | 沐雪登录专用前端/Rust 命令链 |
| 面板查询与创建 Key | 沐雪专用 API 调用实现 |
| 创建后写入供应商配置 | 复用 cc-switch 现有 Provider 添加/配置流程 |

以上为代码静态分析结果；没有在此文档中加入未从代码确认的服务端行为。
