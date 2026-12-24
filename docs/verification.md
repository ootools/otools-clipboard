# 本次剪贴板插件验证记录

## v0.2.3（2026-12-24）

- 修复历史记录较多时 `clipboard_list` 与变更命令统计刷新触发 `commandTimeout` 的问题：命令超时 1700ms→6000ms、变更命令先回包再刷新统计；`visit()` 页大小 20→200（全文搜索仍 20），遇旧宿主 `invalidRequest` 自动降级回 20。
- 根目录 package、web package 与插件清单统一为 0.2.3；最低宿主版本维持 0.9.27，配套宿主 1.1.8（data API 分页上限 200）获得完整加速。
- 本地验证：原生 `cargo test --locked` 43/43 通过（含新增大页自动降级用例），release 构建通过；用真实 500 条历史实测 `clipboard_list` 仅 4 次 200 页回调、约 11.6ms（旧版需 25~32 次回调并撞上超时）。
- 发布沿用独立仓库六架构 CI 构建、生产包校验、GitHub Release 与插件市场的流程。

## v0.2.2（2026-12-06）

- 修复详情区内容与复制按钮重叠，移除详情区快捷键提示，保留快捷键功能。
- 统计横幅支持直接关闭，并可在设置的外观分组中恢复；本机保存显示状态，存储不可用时当前面板仍可切换。
- 根目录 package、web package 与插件清单统一为 0.2.2；状态栏读取 web package 版本，最低宿主版本维持 0.9.27。
- 本地验证：Web 85/85、原生 43/43、构建及打包脚本 12/12 通过；类型检查、前端构建和 git diff --check 通过。
- 发布沿用独立仓库六架构 CI 构建、生产包校验、GitHub Release 与插件市场的流程。

日期：2026-11-27。v0.2.0（界面按功能重排）正式 Release 并上架市场，接口返回 code200，公开列表确认 version 0.2.0、minOToolsVersion 0.9.1、packageMode 1 与六架构包地址；版本历史新增 0.2.0 / 2026-11-27。宿主 0.9.1 由用户稍后发布；本次未发布宿主。

v0.2.0 下载：[plugin-otools-clipboard-v0.2.0](https://github.com/ootools/otools-clipboard/releases/tag/plugin-otools-clipboard-v0.2.0)。本次仅前端视觉与交互壳改动，原生契约不变；发布使用提交 0f3eab9 的六架构 CI [45950327043](https://github.com/ootools/otools-clipboard/actions/runs/45950327043) 产物（web + 六架构 native + package 全绿），下载后独立校验清单、架构与 SHA256，六平台 verify 均 verified:true；Release 8 个资产（6 oplg + SHA256SUMS + logo.svg）远端摘要与本地一致。本地验证：Web 75/75、原生 26/26、脚本单测 12/12、类型检查与本机 macOS arm64 打包 verified:true。同步修复两处发布链路遗留：CI 删除已失效的 vendor SDK 编译步骤（SDK 已走 npm otools-plugin-sdk@^0.3.0，此前自 11-16 起 web job 连续失败），市场接口测试更新到 0.3.0 的 window.otools.invoke（apiVersion>=2）契约。

## 历史记录

日期：2026-11-14。v0.1.3（日期筛选、类型胶囊、区间清空）正式Release并上架市场，接口返回code200，公开列表确认version0.1.3、minOToolsVersion0.9.1、packageMode1与六架构包地址。宿主0.9.1由用户稍后发布；本次未发布宿主。

v0.1.3下载：[plugin-otools-clipboard-v0.1.3](https://github.com/otools/otools-clipboard/releases/tag/plugin-otools-clipboard-v0.1.3)。本次原生代码有改动（list/clear时间窗），发布使用该版本提交 e337458 的六架构CI [43606503862](https://github.com/ootools/otools-clipboard/actions/runs/43606503862) 产物（全绿），下载后独立校验清单、架构与SHA256；Release远程摘要核验通过。市场上架前置校验沿用Release资产API摘要比对，令牌仅进程内使用、未输出。

v0.1.2（布局优化）与 v0.1.1（最低版本门槛）的发布验证记录保留于下文。

发布验证：[build-plugin / 43360966873](https://github.com/ootools/otools-clipboard/actions/runs/43360966873)，精确源码 `25e05b4b74638a3c9afa0cda190d38c9a2b35736`。Web、macOS/Windows/Linux x64与arm64全部测试/构建/打包通过；产物下载后再次独立校验各归档、摘要、平台架构及原生导出。

预览下载：[plugin-otools-clipboard-v0.1.0](https://github.com/ootools/otools-clipboard/releases/tag/plugin-otools-clipboard-v0.1.0)。当前正式宿主v0.9.0不具备事件能力，预览请配套使用 `ootools/OTools@8db4e9a3` 或后续开发构建。

## 已实际验证

- 插件 Web：`pnpm test` 68/68，`pnpm typecheck` 通过，Vite 构建通过。
- 插件原生：`cargo test --locked --manifest-path native/Cargo.toml` 50/50；FFI、SQLite、图片、暂停、队列、损坏保护、停止屏障均有回归；本机 clippy `-D warnings` 在评审前版本通过，最终两项原生修复另经50/50与release构建验证。
- 构建/包脚本：12/12；真实 macOS arm64 dylib 的 invoke/free/on_event 三导出检查；实际 `.oplg` 的 ZIP、清单、平台库及 SHA256 校验通过。
- 宿主事件核心：21/21；共享 FFI helper：14/14，另一个文档示例测试明确 ignored。
- 宿主原生插件/身份范围回归：8 passed（两个本文手动集成测试在此普通范围内ignored，已另行显式运行通过；原有外部 codeg smoke未执行）；宿主插件列表范围20/20；开发绑定/打包相关测试9/9。`park::core::tests` 筛选没有匹配测试，不把其0-test退出0算作安装/卸载验证。
- 宿主 `cargo check -p OTools`、`vue-tsc --noEmit` 通过；未改相关的既有 Rust warnings 仍存在。
- 真实宿主 core + 最终 macOS 插件库（隔离 `OTOOLS_HOME`）：文本+PNG事件→2条SQLite历史、重复计数、暂停忽略、停止/重启持久化、shutdown通过。
- **真实系统剪贴板闭环**：macOS arboard 写入人工文本/图片，经共享 ClipboardWatcher、on_event 与实际 dylib 写历史，面板从未创建；基线不导入、图片读取与停止通过。测试只将原剪贴板全部格式备份在内存，结束后恢复；若期间有用户新复制则不覆盖。
- 浏览器人工样例 GUI：布局与可读性、关键词搜索、图片分类与预览、置顶、默认保留设置对话框、取消、复制缺少宿主的准确提示已验证。Browser role/DOM点击通道超时，真实可见位置 CUA 点击可用，未声称所有 GUI 动作都覆盖。

宿主测试代码：

- `otools/src-tauri/src/platform/native_plugins/integration_tests.rs`
- `otools/src-tauri/src/platform/native_plugins/system_clipboard_tests.rs`

手动集成复跑（只在测试环境执行；系统测试会短暂写入人工剪贴板）：

```bash
OTOOLS_CLIPBOARD_NATIVE_LIB=/absolute/path/to/lib/macOS.dylib \
  cargo test -p OTools --lib real_clipboard_plugin_receives_background_events \
  -- --ignored --test-threads=1

OTOOLS_CLIPBOARD_NATIVE_LIB=/absolute/path/to/lib/macOS.dylib \
  cargo test -p OTools --lib system_watcher_captures_real_text \
  -- --ignored --test-threads=1
```

## 未覆盖 / 发布边界

- Windows、Linux、macOS Intel 已在CI运行原生测试与构建，并产出经独立核验的发行包；真实图形桌面剪贴板事件验收仍仅macOS arm64完成。
- Linux v1 当前 arboard/X11 配置支持 X11/XWayland；纯 Wayland 明确不支持。
- 未安装、重启或停止用户正在运行的 `/Applications/OTools.app`，因此完整桌面宿主 startup UI→安装/禁用/卸载→事件服务的 GUI端到端未覆盖。现有运行应用不是改后构建，不能直接使用新事件协议。
- 周期维护的真实计时和断电/强制进程崩溃恢复未做长期实验；事务、损坏保护与手动 flush 回归已验证。
- 默认历史保存在本地，未加密、不识别密码，不保证轮询间隔内所有中间复制均被捕获。
- 回调/命令超时不意味着运行中的原生代码或SQLite事务被强制取消；调用者需要重新查询实际状态。
- v0.1.1根据用户确认设置 `minOtoolsVersion: "0.9.1"`，插件先上架、宿主由用户稍后发布；0.9.0及更早宿主应拒绝安装。本次不发布宿主。

## 本地产物

`dist-pack/macos/otools-clipboard-0.1.0-macos.oplg`，包内为 macOS arm64 `lib/macOS.dylib`。包旁 `SHA256SUMS` 是当前产物摘要的唯一准确来源；重建后不要沿用旧 hash。

独立只读评审确认7项P2缺陷，全部经失败回归→修复→全套通过：暂停期间宿主排队事件不补录、快速禁用/重新启用恢复订阅、开发重绑定使用packid、原生sequence重复复制更新历史、普通notFound不污染采集健康、完整图片请求有界合并、32MP统一为32,000,000。修复后重新构建面板/原生库、实际macOS包并校验；真实dylib与系统剪贴板两项闭环均重新运行通过。

暂停恢复边界采用事件observed timestamp，恢复所在毫秒及更早事件保守跳过；时钟突变也可能保守跳过。完整PNG选择最多1个运行中与1个最新等待项，缩略图仍最多3并发。
