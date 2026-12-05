---
intent: 让沐雪成为唯一内置推广的中转服务入口，同时保留官方/厂商自营 API、通用网关、手动地址和用户已有配置。
success_criteria: 新建预设、促销链接/文案、品牌图标及 README 中不再推广其他经维护者确认的中转站或聚合路由平台；保留的预设地址映射正确，沐雪和通用能力不回归，旧供应商数据与兼容逻辑不变。
risk_level: medium
auto_approve: false
---

## Steps

- [ ] **Step 1: 维护者逐项确认清理清单**
action: 对照 `docs/designs/2026-12-05-muxue-only-relay-presets-design.md`，逐项审核拟删除候选，输出最终批准的移除/保留清单；未获明确确认的项目默认保留。拟删除候选包括 PackyCode、APINebula、AICodeMirror、Modelflare、hao.ai、FennoAI、RunAPI、OpenModel、GrooRoute Pro、BuyToken、SudoCode.chat、AIGoCode、Qiniu、SubRouter、Shengsuanyun、88API、APIKEY.FUN、9527CODE、TeamoRouter、A6API、SSSAiCode、SoleAPI、Micu、Cubence、CrazyRouter、DMXAPI、AllTokens、AllTokens SI、PatewayAI、StringAI、AICoding、OspreyAI、APIONE、FastAIToken、ClaudeCN、RightCode、XycAi、TokenPlus、FluxA Token Plan、Compshare/优云智算的当前预设、OpenCode Go、SudoCode.us、Code0、CCSub、Tu-zi、CherryIN、E-FlowCode、OpenRouter、TheRouter、SoruxGPT（含 Coding Plan）、IKunCode、RunToken、YYLX、TokenFlux、AIComing、Amux、AiHubMix、PIPELLM、BotCF、RelaxyCode、NekoCode、Soshow、AICodeWith、JieKou AI、Vercel AI Gateway、Hugging Face Inference Providers Router、OpenCode Zen、Command Code、ClaudeAPI。待审且默认保留：TokenFactory、PPIO、ClinePass、Genesis、模力方舟、Cloudflare AI Gateway、Baseten、DeepInfra、Nebius Token Factory、Groq、SambaNova、DigitalOcean、Fireworks AI、Together AI、Ollama Cloud，以及任何缺乏项目内转售/跨厂商路由证据的条目。保留沐雪、官方账号、厂商自营 API、本地推理服务、可自部署 NewAPI/自定义网关和手填地址。不得触碰已有供应商配置或删除 PackyCode 等旧配置兼容分支。
loop: false
verify:
  type: human-review
  check: 维护者明确批准每个拟删除候选；未批准或证据不足的候选已列为保留

gate: human

- [ ] **Step 2: 清理应用供应商预设表**
action: 按 Step 1 最终批准名单，从 `src/config/claudeProviderPresets.ts`、`src/config/claudeDesktopProviderPresets.ts`、`src/config/codexProviderPresets.ts`、`src/config/geminiProviderPresets.ts`、`src/config/grokBuildProviderPresets.ts`、`src/config/opencodeProviderPresets.ts`、`src/config/openclawProviderPresets.ts`、`src/config/piProviderPresets.ts`、`src/config/hermesProviderPresets.ts` 移除匹配的单个预设对象及专属新建/促销字段；不得移除整张表或派生客户端逻辑。同品牌的自营产品或通用入口只在获批范围内处理。同步更新受影响的预设断言，保留官方、自营、沐雪、手动地址及可自部署网关预设。
loop: until 所有获批移除预设均不再由源表导出，且保留项的 baseUrl、模型和相对顺序未改变
max_iterations: 3
verify:
  type: shell
  command: pnpm exec vitest run tests/config/claudeProviderPresets.test.ts tests/config/claudeDesktopProviderPresets.test.ts tests/config/codexChatProviderPresets.test.ts src/config/grokBuildProviderPresets.test.ts tests/config/piProviderPresets.test.ts tests/config/opencodeProviderPresets.test.ts tests/config/openclawProviderPresets.test.ts

- [ ] **Step 3: 移除预设搜索和分组残留**
action: 在 `src/config/presetSearchAliases.ts` 删除仅供获批移除项使用的搜索别名；在 `src/config/presetSortOrder.ts` 删除对应排序项；在 `src/config/presetFamilies.ts` 删除已无保留预设使用的家庭/套餐定义。保留 Kimi、智谱、AWS、火山、腾讯等共享分组，并检查其他引用和类型约束。
loop: until 获批移除品牌不再有仅供新建选择器使用的别名/排序项，且没有孤立的预设家庭定义
max_iterations: 3
verify: pnpm typecheck

- [ ] **Step 4: 清理八种语言中的推广与预设名称**
action: 在 `src/i18n/locales/de.json`、`src/i18n/locales/en.json`、`src/i18n/locales/ja.json`、`src/i18n/locales/ko.json`、`src/i18n/locales/ru.json`、`src/i18n/locales/tr.json`、`src/i18n/locales/zh-TW.json`、`src/i18n/locales/zh.json` 删除获批移除且不再被保留功能引用的 `providerForm.partnerPromotion` 和 `providerForm.presets` 条目。保留 `google-official` 等认证语义字段、沐雪及厂商/官方入口文案；不删除仍被保留功能引用的通用键。
loop: until 八份 locale 文件均可解析，获批移除项无新建流程促销文案，保留功能所需键仍存在
max_iterations: 3
verify: pnpm typecheck

- [ ] **Step 5: 清理中转站图标注册及专属素材**
action: 在 `src/icons/extracted/index.ts` 同步移除获批品牌的 `icons`、`iconUrls` 和 `iconList` 注册，在 `src/icons/extracted/metadata.ts` 删除对应 `iconMetadata` 项；只删除 `src/icons/extracted/` 和 `assets/partners/` 中确认仅供这些品牌使用的图像。逐项检查导入和其他调用方，保留 `muxueai`、官方/厂商图标、通用图标、通用网关资源及有其他用途的素材。确保旧卡引用未知图标时由现有 `ProviderIcon` 逻辑回退，不改写旧卡记录。
loop: until 新建图标选择器不再提供获批移除品牌图标，删除资源无残余引用，沐雪和保留图标仍注册
max_iterations: 3
verify:
  type: shell
  command: pnpm exec vitest run tests/icons/themeAdapt.test.ts tests/components/ProviderIcon.test.tsx tests/components/ProviderIcon.customIcon.test.tsx tests/components/ProviderPresetSelector.test.tsx

- [ ] **Step 6: 删除各语言 README 中的推广项**
action: 在 `README.md`、`README_DE.md`、`README_JA.md`、`README_KO.md`、`README_RU.md`、`README_TR.md`、`README_ZH-TW.md`、`README_ZH.md` 的赞助/合作展示中删除 Step 1 确认移除的中转服务与聚合路由平台条目，以及对应的注册链接/图片引用。保留沐雪、官方厂商/自营 API、开源通用网关及获批保留项，不删除整个合作区。
loop: until 八份 README 均无获批移除品牌推广项，所有保留的图片引用目标均存在
max_iterations: 3
verify:
  type: human-review
  check: 检查八份 README 的差异，确认只移除了获批品牌推广行，保留行及其图片/链接仍有效

gate: human

- [ ] **Step 7: 更新测试并验证兼容边界**
action: 更新受预设变更影响的测试和 `tests/components/ProviderForm.presetRows.golden.test.tsx` 对应快照；移除仅断言获批清理入口可见/可推广的断言，增加回归断言验证沐雪、官方/厂商自营 API、手动自定义行、可自部署网关和预设地址映射仍正确。保留 Rust Gemini/Codex 历史 PackyCode 兼容测试及 Google Official 认证字段。检索获批品牌残留并逐项区分用户数据兼容、模型知识、余额识别等非推广用途与应清理的新建入口。
loop: until 受影响测试通过、保留边界有回归覆盖，且每处品牌残留均已确认用途
max_iterations: 3
verify:
  type: shell
  command: pnpm exec vitest run tests/config tests/components/ProviderPresetSelector.test.tsx tests/components/ProviderForm.presetRows.golden.test.tsx tests/icons/themeAdapt.test.ts tests/components/ProviderIcon.test.tsx

- [ ] **Step 8: 运行整体验证与维护者验收**
action: 运行 `pnpm typecheck`、`pnpm test:unit` 和 `pnpm format:check`；检查最终差异仅涉及获批范围的预设、推广文案/链接、图标资源与测试；使用独立测试数据确认旧卡未知图标回退、官方/自营入口、手动地址及沐雪入口可用。若发现用户配置被改写或非目标供应商被过滤，停止并回滚该部分。
loop: false
verify:
  - type: shell
    command: pnpm typecheck
  - type: shell
    command: pnpm test:unit
  - type: shell
    command: pnpm format:check
  - type: human-review
    check: 检查最终差异与 UI 验收，确认旧卡及用户配置未被迁移/改写，沐雪、官方/自营供应商和手动地址仍可用

gate: human
