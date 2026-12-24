# 剪贴板历史 / Clipboard History

OTools 的文本与图片历史面板。后台通过宿主原生事件采集；当前开发版将历史存进宿主统一数据与附件存储，由宿主管理可选的历史同步。插件不自行写入系统剪贴板；手动复制仍调用宿主 `copyText` / `copyImage`。

## 正式发行版

[剪贴板历史 v0.2.3 下载](https://github.com/ootools/otools-clipboard/releases/tag/plugin-otools-clipboard-v0.2.3)，最低宿主版本为 **OTools 0.9.27**，提供 macOS、Windows、Linux 的 x64 / arm64 六架构 `.oplg` 包。

v0.2.3 变化：修复历史记录较多时 `clipboard_list` 及变更命令统计刷新触发 `commandTimeout` 的问题。原生 `visit()` 每页读取条数由 20 提高到 200（搜索需全文时仍为 20），大幅减少跨进程回调；命令响应超时调整为 6000ms，置顶/删除/清空/更新设置先回包再刷新统计。兼容未升级的宿主：首次大页被拒时自动降级回 20 条分页。配套 **OTools 1.1.8**（放宽宿主 data API 分页上限至 200）可获得完整加速效果，旧宿主上仍可正常使用，但分页加速不会生效。

v0.2.2 变化：修复详情内容与复制按钮重叠；移除详情区“Enter 复制 · 方向键切换记录”提示，保留原有快捷键；统计横幅增加关闭按钮，可在“设置 → 外观 → 显示统计横幅”中重新开启，并记住显示状态。状态栏版本号随插件版本更新。

### 历史版本

[剪贴板历史 v0.2.0 下载](https://github.com/ootools/otools-clipboard/releases/tag/plugin-otools-clipboard-v0.2.0)，已上架插件市场，附六个平台/架构的 `.oplg` 包与 `SHA256SUMS`。最低宿主版本为 **OTools 0.9.1**；宿主正式版本由用户稍后发布，0.9.0及更早版本应拒绝安装。本次不发布宿主。

v0.2.0 变化：**界面按功能重排**——命令栏只保留搜索唯一焦点，历史改为按「今天 / 昨天 / 更早」分组的 48px 单行列表（取消等重卡片墙、彩色胶囊与常驻横幅），右侧为从属检视区（内容预览 + 圆点元信息 + 唯一「复制」主按钮），底部状态压成一行；筛选、置顶、日期收进浮层，保留策略/语言/主题/清空收进设置抽屉与二次确认。仅前端视觉与交互壳改动，原生 `clipboard_list` / `clipboard_clear` 契约不变。同步修复两处发布链路遗留：CI 删除已失效的 vendor SDK 编译步骤（SDK 已走 npm），市场接口测试更新到 0.3.0 的 `invoke` 契约。

[v0.1.3](https://github.com/ootools/otools-clipboard/releases/tag/plugin-otools-clipboard-v0.1.3)（日期筛选 · 区间清空）、[v0.1.2](https://github.com/ootools/otools-clipboard/releases/tag/plugin-otools-clipboard-v0.1.2)（布局优化）、[v0.1.1](https://github.com/ootools/otools-clipboard/releases/tag/plugin-otools-clipboard-v0.1.1)（首个市场版本）与 [v0.1.0](https://github.com/ootools/otools-clipboard/releases/tag/plugin-otools-clipboard-v0.1.0)（开发预览）保持不变。

## 使用与数据（v0.2.1+）

- 文本、时间和置顶状态使用 `clipboard.history.v1`，图片使用统一附件；记录暂停和保留规则使用仅本机的 `clipboard.local.v1`。关掉面板仍可采集。
- 首次打开后台存储时只读导入 `<pluginDataDir>/clipboard/history.sqlite3` 和旧 PNG，保留来源，不覆盖宿主已有记录或墓碑。缺图和超出记录大小限制的旧项目会提示未导入；补回缺图后可在下次启动重试。
- 同类型、同内容在本机可见历史中合并；保留首次时间及置顶状态，更新最后复制时间与次数。不同设备独立采集同一内容可能出现不同条目。
- 默认保留本机产生或导入的 500 条未置顶记录、30 天、256 MiB 有效内容。置顶计入内容量但不会自动删除。该预算不是实际磁盘配额，宿主可能为同步和冲突恢复保留不再出现在历史中的附件字节。
- 在宿主主动启用 `clipboard.history.v1` 后，内容和删除才会同步。历史同步不会写入系统剪贴板。当前配套宿主源码另有默认关闭的「本机剪切板接力」：两台支持接力的 macOS、Windows 或 Linux 设备加入并解锁同一加密库后，各自在宿主加密同步设置开启，只接力新复制的文本和图片。暂停记录会暂停接力。真实双机尚未验收，且不保证识别密码或验证码。
- v0.2.1+ 的最低宿主版本为 **0.9.27**，启动时会探测实际宿主原生数据能力；v0.2.0 仍适用上面的旧版本说明。
- 启动不采集已有系统剪贴板，恢复暂停也不会补录。Linux 接力支持具备 XFixes 的 X11，以及提供后台剪贴板 data-control 协议的单席位 Wayland。其他 Wayland 会话如可连接 XWayland，仍可保留 X11 历史采集，但不启用接力；无图形会话不可用。

## 本地开发

Node 22、pnpm 10.33.3、稳定 Rust 与 C 编译器（bundled SQLite）。默认开发面板 `http://127.0.0.1:6549`；原生 `autoReload` 关闭，重建原生库后由宿主停止/重启插件实例。

```bash
pnpm install --frozen-lockfile
pnpm --dir web run dev
cargo test --locked --manifest-path native/Cargo.toml --features legacy-test-fixtures
node scripts/build-native.mjs
pnpm build:web
node --test scripts/build.test.mjs scripts/packaging.test.mjs
```

独立 `native/Cargo.toml` 不加入宿主 workspace。Rust `panic=unwind`，FFI 的 invoke/free/on_event 沿用宿主缓冲区所有权约定，另导出 `otools_plugin_bind_data`，并使用当前 `ot-plugin-ffi` guard。vendored FFI 来源与授权缺口见 `vendor/host-crates/ot-plugin-ffi/PROVENANCE.txt`。

## 平台构建与打包

```bash
# 本机平台，显式架构 x64 / arm64；跨架构需自行准备目标工具链
node scripts/build-native.mjs --arch arm64
pnpm build:web
node scripts/pack-plugin.mjs --platform macos --arch arm64
node scripts/verify-plugin.mjs dist-pack/macos
```

| 平台 / 架构 | 构建源文件 | 包内宿主文件 | 包后缀 |
| --- | --- | --- | --- |
| macOS arm64 | `lib/macOS-arm64.dylib` | `lib/macOS.dylib` | `macos` |
| macOS x64 | `lib/macOS-x86_64.dylib` | `lib/macOS.dylib` | `macos-intel` |
| Windows x64 | `lib/Windows-x64.dll` | `lib/Windows.dll` | `windows` |
| Windows arm64 | `lib/Windows-arm64.dll` | `lib/Windows.dll` | `windows-arm` |
| Linux x64 | `lib/Linux-x64.so` | `lib/Linux.so` | `linux` |
| Linux arm64 | `lib/Linux-arm64.so` | `lib/Linux.so` | `linux-arm` |

本机架构同时生成宿主默认文件名别名；跨架构不覆盖本机别名。正式 `.oplg` 扁平包含 `plugin.json`、`logo.svg`、`dist/**` 和唯一对应平台库，移除 `devUrl` / `quickDev`，`native.autoReload=false`。缺少真实库或必须导出时打包失败，不创建残包。仅打显式平台包，不用缺库的合包伪装跨平台交付。

校验只在内存读取 ZIP、路径、大小、CRC 和摘要，不从不可信包解压或执行代码。`.github/workflows/build-plugin.yml` 只有测试、构建、打包和 Actions artifacts；**没有 Release、推送或市场发布**。编译库和包均被 Git 忽略。CI 定义不代表平台已经实际运行验证；本地验证平台见 `docs/native-progress.md`。

接口、限制和安全错误见 `docs/native-contract.md`。
