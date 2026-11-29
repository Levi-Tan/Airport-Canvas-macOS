# Airport Canvas for macOS

Rust 核心 + SwiftUI / AppKit 原生 macOS 机场平面图编辑器。基于 [Airport Canvas](https://github.com/RXLX-CHINA/Airport-Canvas) 的工程格式、功能设计和 ZSQD 示例重新实现，采用与原项目一致的 **GPL-3.0-only** 协议。

这是独立的 macOS 移植项目，不是原作者发布的官方 Mac 版本。当前版本为 **0.1.0 预览版**，已提供主要绘图工作流，但尚未达到 Windows 版全部功能与几何细节的等价程度。

![Native macOS editor](docs/editor.png)

## 安装

从 [Releases](https://github.com/Levi-Tan/Airport-Canvas-macOS/releases) 下载 `AirportCanvas-macOS-arm64.zip`，解压后把 **Airport Canvas.app** 拖到「应用程序」。支持 Apple Silicon、macOS 14 及以上，无需安装 Rust、Python 或其他运行环境。

发布包采用本地临时签名，尚未通过 Apple Developer ID 公证。如果系统阻止首次启动，请在「系统设置 → 隐私与安全性」允许打开。

## 已实现

- 原生三栏工作区：工具 / 可搜索对象列表 / 图层、矢量画布和属性检查器；系统深浅色外观，中英文界面。
- 跑道、停止道、圆角滑行道、机坪、近 / 远机位、服务车道、航站楼、建筑、除冰坪、地面标识和方向标记牌的绘制与编辑。
- 选择、多选、拖动、节点编辑、节点 / 网格吸附、45° 方向约束、复制 / 粘贴、副本、删除、旋转、缩放、撤销 / 重做和路线中点分割。节点模式右键可插入 / 删除节点或平滑曲线。
- 跑道航向编号、入口标线、瞄准点、停止道、关闭标志、机位引入线 / 停止线 / 安全线，以及机位廊桥示意。
- F5 标识、F6 彩色滑行道网络、F7 灯光、F8 模拟航图；基于原工程 movement 记录生成可编辑方向标记牌。
- 跑道边灯 / 中线灯 / 入口灯、滑行道边灯 / 中线灯、进近灯和 PAPI 示意；灯距与显示开关可编辑，支持动画与 GIF 导出。
- 航图基准点、风向标、热点；A4 / A3 / Letter、横竖向、当前视口裁切、机场名称 / ICAO / 频率 / 图号 / 日期 / 注记 / 署名、指北针、比例尺、图例与整页 PDF / PNG。
- ACP 打开、保存、另存为和内置 ZSQD 示例。工程采用 Rust `serde_json::Value` 编辑，保留未修改的原字段；完整对象属性编辑器可查看和修改嵌套字段。
- 位图底图导入、实际宽度校准和工程内嵌保存；PNG / SVG / PDF / GIF 导出；ACP Finder 文件关联；偏好与画布快捷键保存。

## 使用

1. 「文件 → 打开 ZSQD 示例」探索已有机场，或新建工程。
2. 在左侧选绘图工具，点击画布放置节点，按 **Return** 或双击完成。按 **Esc** / 右键取消；单点工具点击即完成。
3. 用选择工具拖动对象，**Shift 点击**多选；切换节点工具后拖动端点或折线顶点。右侧检查器修改参数。
4. 用 **⌘S** 保存 ACP。「导出」可输出当前视图；F8 的「航图排版」可输出整页航图。

| 操作 | 快捷键 / 手势 |
| --- | --- |
| 选择 / 节点 / 跑道 / 滑行道 | V / N / R / T（可在设置中自定义） |
| 适合窗口 | F 或 ⌘0 |
| 放大 / 缩小 | 滚轮、捏合手势或 ⌘+ / ⌘− |
| 平移 | 触控板双指、空格拖动、Option 拖动或中键拖动 |
| 标识 / 网络 / 灯光 / 航图 | F5 / F6 / F7 / F8（Mac 可能需同时按 fn） |
| 完成 / 取消 | Return / Esc |
| 45° 方向约束 | 绘制时按住 Shift |
| 新建 / 打开 / 保存 / 另存为 | ⌘N / ⌘O / ⌘S / ⇧⌘S |
| 撤销 / 重做 / 副本 | ⌘Z / ⇧⌘Z / ⌘D |

## 与原项目的差异

当前版本重写了交互与渲染器，**读取并保留 ACP 字段不代表已经执行所有字段对应的 Windows 业务逻辑**。特别是复杂路口布尔道面、原版自动转弯引导与逻辑分段拓扑、机位 A/B/C/D 精细构型、绑定对象联动、标准标志完整目录、规则审阅、原版排版配置与动态灯光构型仍未完整迁移。旧工程可以打开和继续编辑，但画面不会与 Windows 版逐像素一致。

目前的方向牌生成使用工程已有的 movement 连接记录；新画的独立路线不会自动建立该记录。审阅仅检查无效宽度与跑道长宽关系。分层 PSD / PPTX、多模式 ZIP、任意形状道面布尔运算、原版自定义快捷键配置文件导入尚未提供。Mac 排版参数保存在 `meta.macos_chart_layout`，原版 `chart_f8` 字段保留。

模拟航图和灯光用于学习、场景设计与制图，不用于实际航空导航。

## 源码构建

需要 macOS 14+、Xcode Command Line Tools（Swift 5.9+）和 Rust stable。

```sh
xcode-select --install
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
bash scripts/build-macos.sh
open 'dist/Airport Canvas.app'
```

构建脚本编译 Rust 静态库并链接原生 Swift 应用，复制示例、许可证和本地化资源，临时签名并生成当前 CPU 架构的 ZIP。Intel Mac 可从源码在本机构建；本次发布二进制在 Apple Silicon Mac 上构建和验证。

```sh
# 一次 ACP 引擎检查
cargo test --locked

# 可选：打开实际 App，验证示例、撤销和五种视图的导出
AIRPORT_CANVAS_VERIFY=/tmp/airport-check \
  'dist/Airport Canvas.app/Contents/MacOS/AirportCanvas'
cat /tmp/airport-check/result.txt
```

验证使用包含 167 个对象的 ZSQD 工程，检查未修改字段的 ACP 往返、属性修改后撤销、五种 PNG / SVG 视图、PDF、整页航图与 16 帧 GIF。没有进行长时间或大规模压力测试。

## 结构与许可

| 目录 | 内容 |
| --- | --- |
| `core/` | Rust ACP 文档、撤销、几何生成、绘图指令和 SVG |
| `macOS/Sources/` | SwiftUI 窗口、AppKit 画布、属性与导出、航图排版 |
| `macOS/Bridge/` | Rust / Swift C ABI |
| `macOS/Resources/` | 中英文本地化 |
| `Examples/` | 上游 ZSQD ACP 示例 |
| `scripts/` | 构建、应用图标生成 |

原项目作者：**刃下狼血 / RXLX-CHINA**。上游参考提交：`1c1e2e497c6de28bfb6bdc24aa3ba7f0c7dfb30c`。原 README 保留于 `reference/UPSTREAM_README.md`，许可正文见 [LICENSE](LICENSE)，归属与依赖见 [NOTICE](NOTICE)。发行二进制时应同时提供对应源代码和构建脚本。

## English

Airport Canvas for macOS is an independent native port with a Rust document/geometry core and a SwiftUI/AppKit editor. The 0.1.0 preview supports editable ACP projects, the bundled ZSQD example, airport drafting, node editing, five display modes, schematic lighting, chart layout, calibrated backgrounds, and PNG/SVG/PDF/GIF export. Requires macOS 14 or newer. Apple Silicon binaries are available in Releases; Intel Macs can build from source.

This preview does **not** yet reproduce all Windows topology, markings, stand configurations, rule checking, layered exports or chart settings. Unknown ACP fields are preserved, but preservation does not imply feature parity. The interface supports English and Simplified Chinese through Settings. Source and binaries are distributed under **GPL-3.0-only**, matching the original project by 刃下狼血.
