---
intent: 在 cc-switch 沐雪登录入口接入站点网页登录并安全保存面板令牌。
success_criteria: 用户可在独立应用内窗口登录、主页面显示登录状态、重启后状态可恢复并可退出清除令牌。
risk_level: high
auto_approve: false
---

## Steps

- [ ] **Step 1: 明确凭据存储适配点**
action: 检查 `src-tauri/src/services/agy_account/keychain.rs` 的 `SystemKeychain` 接口与各平台实现，确认可否以独立 service/account 命名存取任意沐雪令牌；检查命令注册和测试约定。新增沐雪专用封装，不改动 agy 既有 service/account。
loop: false
verify:
  type: shell
  command: cargo test --manifest-path src-tauri/Cargo.toml services::agy_account::keychain

gate: human

- [ ] **Step 2: 实现沐雪令牌后端命令**
action: 在 `src-tauri/src/commands/` 增加沐雪登录命令，提供读取是否已登录、保存令牌、清除令牌；注册到 `src-tauri/src/lib.rs`。敏感写入只由本地登录窗口完成，状态读取只返回布尔状态，不向主界面返回令牌。
loop: until 沐雪命令编译通过且令牌读写测试通过
max_iterations: 3
verify: cargo test --manifest-path src-tauri/Cargo.toml

gate: human

- [ ] **Step 3: 建立独立沐雪登录 WebView 窗口**
action: 按 `src-tauri/src/tray_panel.rs` 本地辅助窗口的创建与复用方式，在沐雪专用模块创建独立 Tauri 窗口，目标 URL 为 `https://v2.muxueai.pro/login`；限制导航和令牌处理到 `muxueai.pro` 域名，窗口重复打开时聚焦已有窗口。
loop: until 登录窗口创建、复用、关闭流程通过构建检查
max_iterations: 3
verify: cargo check --manifest-path src-tauri/Cargo.toml
gate: human

- [ ] **Step 4: 接入站点登录令牌回传**
action: 按 `Aisupass/lib/core/utils/ai_builtin_login_script.dart` 的登录/刷新响应捕获逻辑实现桌面窗口注入与消息回传；将令牌直接交 Rust 保存，不写日志、不经过主窗口状态/事件传输。站点响应匹配仅限 `/auth/login`、`/auth/refresh` 和 `/api/v1/auth/refresh`。
loop: until 脚本消息只在允许站点被接受且 Rust 安全存储测试通过
max_iterations: 3
verify:
  type: shell
  command: cargo test --manifest-path src-tauri/Cargo.toml

gate: human

- [ ] **Step 5: 接入主页面登录状态 UI**
action: 将 `src/App.tsx` 中 `muxueLogin` 空壳替换为登录状态、登录按钮和退出按钮；在 `src/lib/api/` 增加对应 Tauri API 封装；登录按钮打开独立窗口，状态只显示已登录/未登录，退出调用后端清除凭据。
loop: until 前端类型检查通过且页面交互调用对应命令
max_iterations: 3
verify: npm run type-check

gate: human

- [ ] **Step 6: 联合验证与人工登录验收**
action: 运行前端类型检查及 Rust 测试；启动桌面应用，在沐雪页执行打开窗口、登录后状态刷新、窗口关闭后重新打开、重启后状态恢复和退出清除；确认日志与主窗口消息不含令牌。
loop: false
verify:
  type: human-review
  check: 沐雪登录成功后页面显示已登录；退出后显示未登录；应用重启状态保持；检查应用日志无令牌明文。
gate: human
