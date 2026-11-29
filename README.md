# Airport Canvas for macOS

Rust 核心 + SwiftUI / AppKit 原生 macOS 机场平面图编辑器。基于 [Airport Canvas](https://github.com/RXLX-CHINA/Airport-Canvas) 的工程格式、功能设计和 ZSQD 示例重新实现，采用与原项目一致的 **GPL-3.0-only** 协议。

这是独立的 macOS 移植项目，不是原作者发布的官方 Mac 版本。当前版本为 **0.10.0 预览版**，已提供主要绘图工作流，但尚未达到 Windows 版全部功能与几何细节的等价程度。

![Native macOS editor](docs/editor.png)

[查看 0.2 的机位、连接与孔洞示例](docs/showcase.png)

## 安装

从 [Releases](https://github.com/Levi-Tan/Airport-Canvas-macOS/releases) 下载 `AirportCanvas-macOS-arm64.zip`，解压后把 **Airport Canvas.app** 拖到「应用程序」。支持 Apple Silicon、macOS 14 及以上，无需安装 Rust、Python 或其他运行环境。

发布包采用本地临时签名，尚未通过 Apple Developer ID 公证。如果系统阻止首次启动，请在「系统设置 → 隐私与安全性」允许打开。

## 已实现

- 原生三栏工作区：工具 / 可搜索对象列表 / 图层、矢量画布和属性检查器；系统深浅色外观，中英文界面。
- 跑道、停止道、圆角滑行道、机坪、近 / 远机位、服务车道、航站楼、建筑、除冰坪、地面标识和方向标记牌的绘制与编辑。
- 选择、多选、拖动、节点编辑、节点 / 网格吸附、45° 方向约束、复制 / 粘贴、副本、删除、旋转、缩放、撤销 / 重做和路线中点分割。节点模式右键可插入 / 删除节点或平滑曲线。
- 76 项参数化地面标识目录：跑道条纹 / 中线 / 瞄准点 / 接地带、A/B 等待线、文字面板、双线 / 增强中线、机坪填线区、道路与关闭标志。检查器随类型显示线宽、间距、字高等参数；保存原版 `mark_type`，提供可编辑目录示例。
- 独立 A/B/C/D 引入线、无引导停止板、消防栓井、尾流警示、道路箭头与直升机安全线；双行 MAX SPAN 面板兼容旧工程文本数值，ICAO 辅助引入箭头与实心引入变体。
- 机坪配套候选标记组：按首边方向布置 14 类组件，检查完整足迹与机坪孔洞，空间不足自动跳过；单步撤销 / 重做、原版 ACP 组合层级、组合选择 / 旋转 / 副本 / 解组。组件仍可单独编辑，候选布局不代表规范审核通过。
- 五种机坪车辆位预设、廊桥区域与回位圆（填线避让圆边）、车辆中转区虚线排布、临时等待区边缘文字；提供可编辑机坪细节示例。
- 跑道航向编号、入口标线、瞄准点、停止道、关闭标志；A/B/C/D 机位引入构型、左右侧设置、安全包络、廊桥及作业区、多机型停止线。
- 两次点击中线建立可编辑的路线连接，支持直线 / 切线贝塞尔曲线、控制柄拖动、双向、道面与引导线显示。母线修改后连接端点、附着标识和机位入口联动；分割路线重分配绑定桩号。
- 远机位出口绑定滑行道：左右 / 双向切线分支、分叉偏移、自绘局部节点与出口桩号；节点模式下提供画布控制柄（可直接拖动分叉点与自绘出口节点，末节点自动吸附滑行道中线，右键支持插入 / 删除出口节点），拐角圆滑采用与原版一致的圆弧倒角自适应采样；母线修改后出口联动，分割重分配绑定，解绑与编辑支持单步撤销；新增原生设置面板和四构型示例。
- 机坪与建筑的并集 / 交集 / 差集，支持孔洞与分离区域、组合移动及撤销。孔洞会保存为 Windows ACP 可读取的简单面，Mac 合并渲染边界并正确处理孔洞选择。道肩先于所有道面绘制，路口边线按相邻道面裁切。
- F5 标识、F6 彩色滑行道网络、F7 灯光、F8 模拟航图；基于原工程 movement 记录生成可编辑方向标记牌。
- 跑道边灯 / 中线灯 / 入口灯、滑行道边灯 / 中线灯、进近灯和 PAPI 示意；灯距与显示开关可编辑，支持动画与 GIF 导出。
- 航图基准点、风向标、热点；A4 / A3 / A5 / Letter / 自动纸张、横竖向、当前视口裁切、机场名称 / ICAO / 频率 / 图号 / 日期 / 注记 / 署名、指北针、比例尺、图例与整页 PDF / PNG。
- ACP 打开、保存、另存为和内置 ZSQD 示例。工程采用 Rust `serde_json::Value` 编辑，保留未修改的原字段；完整对象属性编辑器可查看和修改嵌套字段。
- 位图底图导入、实际宽度校准和工程内嵌保存；PNG / SVG / PDF / GIF 导出，PSD / PPTX 分层导出与五模式 ZIP 打包；ACP Finder 文件关联；偏好与画布快捷键保存。

## 使用

1. 「文件 → 远机位引出线示例」查看双向、左侧、右侧和自绘出口；选中机位后在检查器点击「绑定引出线至滑行道…」，再点击目标中线，或用「引出线设置…」编辑桩号、分叉与节点。「文件 → 机坪配套组合示例」查看自动布置的 14 类候选组件；选中机坪后用「机场 → 添加机坪配套候选标记组」生成，选中任一成员后用「选择组合成员」整组编辑。「文件 → 机坪标识示例」查看车辆位、廊桥与回位圆等细节。「文件 → 打开 ZSQD 示例」探索已有机场；「文件 → 标识目录示例」查看新增参数化标识；「文件 → 机位与连接示例」演示 A/B/C/D 机位、曲线连接和带孔洞的机坪。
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

当前版本重写了交互与渲染器，**读取并保留 ACP 字段不代表已经执行所有字段对应的 Windows 业务逻辑**。特别是复杂路口的全部规范圆角和反向引导分支、完整逻辑分段拓扑、组合机位及子对象约束、扩展机坪标识、专用字形和部分标志细节、规则审阅、原版全部页内布局配置与动态灯光构型仍未完整迁移。旧工程可以打开和继续编辑，但画面不会与 Windows 版逐像素一致。

新路线可通过「连接路线」工具建立 movement 记录，再生成方向牌。绑定入口位于「机场 → 绑定来源」，机坪布尔运算位于「机场 → 道面布尔运算」；差集以最后点击的主对象减去其余选区。审阅仅检查无效宽度与跑道长宽关系。原版自定义快捷键配置文件导入尚未提供。PSD / PPTX 以相邻对象绘制批次保存图层并保留叠放顺序，PPTX 图层为可独立移动的 PNG 图片对象，不是可逐节点编辑的矢量形状。导出按实际绘图元素（含旋转文字与底图）计算边界，使用图幅最长边 2% 的自适应边距（1–100 m），各格式使用相同范围。支持透明背景；ZIP 包含五种模式各自的 PNG / SVG / PDF、ACP 源工程及清单。SVG 内嵌位图底图，保留透明度与旋转。排版读取并回写原版 `chart_f8` 的机场信息、四类频率、图号、版次、生效日期、变更注记与纸张方向，保留未知字段；Mac 特有的裁切与图内元素选项保存在 `meta.macos_chart_layout`。自动纸张按图形比例生成页面，不复刻原版全部页内布局。

0.2 修正了新建工程和底图的 ACP 结构。新示例和 Mac 保存的工程已通过上游 `AirportScene` 数据模型校验。建筑和远机位按原版基础类型保存；尚无直接原版对应物的 Mac 自由灯光、标记牌和注记保存在 `meta.macos_objects`，由 Mac 恢复，Windows 不显示这些专用元素。这种兼容性不代表两个版本的渲染完全一致。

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

验证使用包含 167 个对象的 ZSQD 工程，检查未修改字段的 ACP 往返、属性修改后撤销、五种 PNG / SVG 视图、PDF、整页航图与 16 帧 GIF；另检查差集面积及孔洞保存 / 选择、连接和标识联动、桩号重分配及上游模型读取。没有进行长时间或大规模压力测试。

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

Airport Canvas for macOS is an independent native port with a Rust document/geometry core and a SwiftUI/AppKit editor. The 0.10.0 preview supports editable ACP projects, the bundled ZSQD example, airport drafting, node editing, five display modes, schematic lighting, chart layout, calibrated backgrounds, and PNG/SVG/PDF/GIF export. Requires macOS 14 or newer. Apple Silicon binaries are available in Releases; Intel Macs can build from source.

This preview does **not** yet reproduce all Windows topology, extended apron markings, specialized lettering, compound stand configurations, rule checking, or all chart settings. Version 0.10 adds canvas handles for remote stand exits (drag the fork point or custom exit vertices directly in Nodes mode, snap the last vertex to taxiway centerlines, and insert/delete exit vertices from the context menu) and ports circular fillet corner smoothing with adaptive cubic evaluation matching upstream `curve_model`. Version 0.9 adds bound remote stand exits with left/right/both tangent branches, fork offsets, custom local vertices, native settings, split reassignment and undo. Version 0.8 adds a 14-component candidate apron kit with full footprint containment (including pavement holes), one-step undo, ACP organizational groups, group selection, independent duplicates and ungrouping. Candidate layouts still need manual review. Version 0.7 adds shared adaptive export bounds including rotated labels and reference images, and reads/writes original chart metadata, frequencies, A5 paper and orientation while preserving unknown fields. Version 0.6 adds apron vehicle bay presets, bridge home-circle hatch clearance, transfer rows and perimeter labels, with 76 catalog entries and an editable detail sheet. Version 0.5 expands the catalog to 70 templates, including standalone lead-ins, unguided stop boards, hydrants and jet-blast warnings, and updates MAX SPAN panels and ICAO arrows. Version 0.4 adds PSD/PPTX layers, transparent exports and a ZIP containing all five view modes with ACP source. PPTX layers are separate raster picture objects. Version 0.3 adds 61 parameterized marking templates, a native catalog and type-specific inspector. Version 0.2 adds route connections, Bezier handles, associative editing, polygon booleans with holes, A/B/C/D stand approaches and configurable aircraft stop lines. Unknown ACP fields are preserved, but preservation does not imply feature parity. The interface supports English and Simplified Chinese through Settings. Source and binaries are distributed under **GPL-3.0-only**, matching the original project by 刃下狼血.
