import { defineTool, type ToolDescriptor } from "@/features/boomflow/tools/types";

export const TOOL_DEFINITIONS: readonly ToolDescriptor[] = [
  // 1. Library & Preparation
  defineTool({
    id: "library-creator",
    title: "1-Click Library (LCSC)",
    titleKey: "constants:tools.libraryCreator.title",
    keyword: ".olb · Footprints · 3D",
    keywordKey: "constants:tools.libraryCreator.keyword",
    description: "Search LCSC parts to generate .olb, Allegro footprints & 3D STEP.",
    descriptionKey: "constants:tools.libraryCreator.description",
    tags: ["management", "schematic", "import"],
    category: "allegro",
    categories: ["capture", "allegro"],
    workflowGroup: "lib",
    searchAliases: "lcsc jlc jk 建库 立创 封装 3d step olb",
    icon: { lucide: "CircuitBoard", hugeicons: "ChipIcon", remixicon: "RiCpuLine" },
    isHero: true,
    requiresBridge: "both",
    loader: () =>
      import("@/features/boomflow/views/library-creator/library-creator-view").then((m) => ({
        default: m.LibraryCreatorView
      }))
  }),
  defineTool({
    id: "footprint-hub",
    title: "Footprint Workbench",
    titleKey: "constants:tools.footprintHub.title",
    keyword: "Browse · Diff · Audit",
    keywordKey: "constants:tools.footprintHub.keyword",
    description:
      "Browse local .dra/.psm thumbnails by pin count & pitch, overlay datasheet screenshots, visual diff two footprints, audit health issues, batch normalize, and light-edit .dra files.",
    descriptionKey: "constants:tools.footprintHub.description",
    tags: ["management", "graphics", "automation"],
    category: "allegro",
    workflowGroup: "lib",
    searchAliases: "footprint hub fz dra psm pad 封装 缩略图 体检",
    icon: { lucide: "LayoutGrid", hugeicons: "GridViewIcon", remixicon: "RiLayoutGridLine" },
    requiresBridge: "allegro",
    layout: { flexFill: true, fullWidth: true },
    loader: () =>
      import("@/features/boomflow/views/footprint-hub/footprint-hub-view").then((m) => ({
        default: m.FootprintHubView
      }))
  }),
  defineTool({
    id: "lib-path",
    title: "Library Paths",
    titleKey: "constants:tools.libPath.title",
    keyword: "psm · pad · step",
    keywordKey: "constants:tools.libPath.keyword",
    description:
      "Manage Allegro psmpath, padpath, steppath & devpath with priority ordering, missing-dir detection, and session/env modes.",
    descriptionKey: "constants:tools.libPath.description",
    tags: ["management"],
    category: "allegro",
    workflowGroup: "setup",
    searchAliases: "lib path lj psmpath padpath steppath 路径 封装库",
    icon: { lucide: "FolderCog", hugeicons: "FolderManagementIcon", remixicon: "RiFolderSettingsLine" },
    requiresBridge: "allegro",
    layout: { flexFill: true },
    loader: () =>
      import("@/features/boomflow/views/lib-path-view").then((m) => ({
        default: m.LibPathView
      }))
  }),
  defineTool({
    id: "env-shortcut",
    title: "ENV Shortcuts",
    titleKey: "constants:tools.envShortcut.title",
    keyword: "funckey · alias · env",
    keywordKey: "constants:tools.envShortcut.keyword",
    description:
      "Read your active Allegro pcbenv/env shortcuts (funckey & alias), record keys, detect conflicts, and apply changes live without restarting Allegro.",
    descriptionKey: "constants:tools.envShortcut.description",
    tags: ["management", "utility"],
    category: "allegro",
    workflowGroup: "setup",
    searchAliases: "env shortcut kj kjj funckey alias pcbenv 快捷键 热键",
    icon: { lucide: "Keyboard", hugeicons: "KeyboardIcon", remixicon: "RiKeyboardBoxLine" },
    requiresBridge: "allegro",
    layout: { flexFill: true },
    loader: () =>
      import("@/features/boomflow/views/env-shortcut-view").then((m) => ({
        default: m.EnvShortcutView
      }))
  }),

  // 2. Board Setup & Calculation
  defineTool({
    id: "color-preset",
    title: "PCB Color Tool",
    titleKey: "constants:tools.colorPreset.title",
    keyword: "AD · PADS · KiCad",
    keywordKey: "constants:tools.colorPreset.keyword",
    description:
      "One-click KiCad / AD / PADS / custom 192-color PCB themes with GND highlighting, transparency, board capture and rollback.",
    descriptionKey: "constants:tools.colorPreset.description",
    tags: ["graphics", "utility"],
    category: "allegro",
    workflowGroup: "setup",
    searchAliases: "color preset ps ys kicad ad pads 配色 颜色 主题",
    icon: { lucide: "Palette", hugeicons: "PaintBoardIcon", remixicon: "RiPaletteLine" },
    requiresBridge: "allegro",
    loader: () =>
      import("@/features/boomflow/views/color-preset-view").then((m) => ({
        default: m.ColorPresetView
      }))
  }),
  defineTool({
    id: "quick-grids",
    title: "Quick Grids",
    titleKey: "constants:tools.quickGrids.title",
    keyword: "mil / mm Presets",
    keywordKey: "constants:tools.quickGrids.keyword",
    description: "Quickly switch the working grid.",
    descriptionKey: "constants:tools.quickGrids.description",
    tags: ["utility"],
    category: "allegro",
    workflowGroup: "setup",
    searchAliases: "grid gd 格点 网格 mil mm",
    icon: { lucide: "Grid3x3", hugeicons: "GridIcon", remixicon: "RiGridLine" },
    requiresBridge: "allegro",
    loader: () =>
      import("@/features/boomflow/views/quick-grids-view").then((m) => ({
        default: m.QuickGridsView
      }))
  }),
  defineTool({
    id: "text-block",
    title: "Text Block Table",
    titleKey: "constants:tools.textBlock.title",
    keyword: "Text Block · Template · Import",
    keywordKey: "constants:tools.textBlock.keyword",
    description:
      "Edit, save and share standard Text Block tables, preview the diff against the current board, and apply updates in place or append missing blocks in one click.",
    descriptionKey: "constants:tools.textBlock.description",
    tags: ["management", "automation", "import"],
    category: "allegro",
    workflowGroup: "setup",
    searchAliases: "text block txt blk 字符块 文字块 文本表 字块 丝印 表格",
    icon: { lucide: "TableProperties", hugeicons: "Table01Icon", remixicon: "RiTableView" },
    requiresBridge: "allegro",
    layout: { flexFill: true, fullWidth: true },
    loader: () =>
      import("@/features/boomflow/views/text-block/text-block-view").then((m) => ({
        default: m.TextBlockView
      }))
  }),
  defineTool({
    id: "calculator",
    title: "Calculator",
    titleKey: "constants:tools.calculator.title",
    keyword: "Trace · Via Math",
    keywordKey: "constants:tools.calculator.keyword",
    description: "Quick PCB-related calculations.",
    descriptionKey: "constants:tools.calculator.description",
    tags: ["utility"],
    category: "allegro",
    workflowGroup: "setup",
    searchAliases: "calc jsq 计算器 换算 线宽 过孔",
    icon: { lucide: "Calculator", hugeicons: "Calculator01Icon", remixicon: "RiCalculatorLine" },
    requiresBridge: "none",
    loader: () =>
      import("@/features/boomflow/views/calculator-view").then((m) => ({
        default: m.CalculatorView
      }))
  }),

  // 3. Routing, Vias & Copper
  defineTool({
    id: "layer-view",
    title: "Quick Layer View",
    titleKey: "constants:tools.layerView.title",
    keyword: "Stackup · Films · Hotkeys",
    keywordKey: "constants:tools.layerView.keyword",
    description:
      "Flexible Allegro Visibility replacement with live RGB stackup matrix, persistent Numpad/custom hotkeys, artwork film preview, one-click color & artwork setup, and 25-step undo.",
    descriptionKey: "constants:tools.layerView.description",
    tags: ["graphics", "utility", "automation"],
    category: "allegro",
    workflowGroup: "route",
    searchAliases: "layer view visibility hc qc huanceng qieceng cengdie guanghui film solo 换层 切层 层叠 光绘 视图 快捷键",
    icon: { lucide: "Eye", hugeicons: "ViewIcon", remixicon: "RiEyeLine" },
    requiresBridge: "allegro",
    layout: { flexFill: true, fullWidth: true },
    loader: () =>
      import("@/features/boomflow/views/layer-view/layer-view").then((m) => ({
        default: m.LayerView
      }))
  }),
  defineTool({
    id: "diff-via-keepout",
    title: "Diff Via Keepout",
    titleKey: "constants:tools.diffViaKeepout.title",
    keyword: "Anti-Pad · Batch",
    keywordKey: "constants:tools.diffViaKeepout.keyword",
    description:
      "Create rounded anti-pad route keepouts for differential vias (click or board-wide batch).",
    descriptionKey: "constants:tools.diffViaKeepout.description",
    tags: ["automation"],
    category: "allegro",
    workflowGroup: "route",
    searchAliases: "diff via keepout cf wk antipad 差分 过孔 挖空 反焊盘",
    icon: { lucide: "Layers", hugeicons: "Layers01Icon", remixicon: "RiStackLine" },
    requiresBridge: "allegro",
    loader: () =>
      import("@/features/boomflow/views/diff-via-keepout-view").then((m) => ({
        default: m.DiffViaKeepoutView
      }))
  }),
  defineTool({
    id: "pad-corner-void",
    title: "Pad Corner Void",
    titleKey: "constants:tools.padCornerVoid.title",
    keyword: "Corner Cutout · Pick",
    keywordKey: "constants:tools.padCornerVoid.keyword",
    description:
      "Cut rounded rectangular voids or keepouts at the 4 corners of clicked or box-selected component pads (default 10×10 mil, R2.5 mil).",
    descriptionKey: "constants:tools.padCornerVoid.description",
    tags: ["automation"],
    category: "allegro",
    workflowGroup: "route",
    searchAliases: "pad corner void sj wk 焊盘 四角 挖空 避铜",
    icon: { lucide: "Crop", hugeicons: "CropIcon", remixicon: "RiCropLine" },
    requiresBridge: "allegro",
    loader: () =>
      import("@/features/boomflow/views/pad-corner-void-view").then((m) => ({
        default: m.PadCornerVoidView
      }))
  }),

  // 4. Silkscreen & Finishing
  defineTool({
    id: "drawing-number",
    title: "Drawing Number Silk",
    titleKey: "constants:tools.drawingNumber.title",
    keyword: "Drawing No. · Text Block · Top Silk",
    keywordKey: "constants:tools.drawingNumber.keyword",
    description:
      "Derive the drawing number from the active PCB file name, choose a Text Block, and place native text on the top silkscreen by pick or XY, with latest-add undo.",
    descriptionKey: "constants:tools.drawingNumber.description",
    tags: ["automation", "graphics"],
    category: "allegro",
    workflowGroup: "route",
    searchAliases: "drawing number dwgno tuhao 图号 丝印 text block v01 vxx",
    icon: { lucide: "FileText", hugeicons: "TextAlignLeftIcon", remixicon: "RiFileTextLine" },
    requiresBridge: "allegro",
    layout: { flexFill: true, fullWidth: true },
    loader: () =>
      import("@/features/boomflow/views/drawing-number/drawing-number-view").then((m) => ({
        default: m.DrawingNumberView
      }))
  }),
  defineTool({
    id: "xcross",
    title: "XCross Stackup Templates",
    titleKey: "constants:tools.xcross.title",
    keyword: "XCross · Stackup · Impedance",
    keywordKey: "constants:tools.xcross.keyword",
    description:
      "Edit layered XSection stackup and impedance templates, capture from the active board, preview layer and constraint differences, and apply with backup.",
    descriptionKey: "constants:tools.xcross.description",
    tags: ["automation", "management"],
    category: "allegro",
    workflowGroup: "setup",
    searchAliases: "xcross stackup impedance xsection 叠层 层叠 阻抗 模板 约束",
    icon: { lucide: "Layers", hugeicons: "Layers01Icon", remixicon: "RiStackLine" },
    requiresBridge: "allegro",
    layout: { flexFill: true, fullWidth: true },
    loader: () =>
      import("@/features/boomflow/views/xcross/xcross-view").then((m) => ({
        default: m.XCrossView
      }))
  }),
  defineTool({
    id: "constraint-manager",
    title: "Constraint Manager Templates",
    titleKey: "constants:tools.constraintManager.title",
    keyword: "Constraint Manager · Net Class · CSet",
    keywordKey: "constants:tools.constraintManager.keyword",
    description:
      "Edit physical, spacing and electrical CSets, net classes, class-class rules and diff pairs, preview pattern matches and board differences, then apply with backup and rollback snapshot.",
    descriptionKey: "constants:tools.constraintManager.description",
    tags: ["automation", "management"],
    category: "allegro",
    workflowGroup: "setup",
    searchAliases:
      "constraint manager netclass net class cset spacing physical electrical diffpair rules 约束 约束管理器 网络类 间距 规则 模板",
    icon: {
      lucide: "SlidersHorizontal",
      hugeicons: "SlidersHorizontalIcon",
      remixicon: "RiEqualizerLine"
    },
    requiresBridge: "allegro",
    layout: { flexFill: true, fullWidth: true },
    loader: () =>
      import("@/features/boomflow/views/constraint-manager/constraint-manager-view").then(
        (m) => ({
          default: m.ConstraintManagerView
        })
      )
  }),
  defineTool({
    id: "route-copy",
    title: "Cross-Board Route Copy",
    titleKey: "constants:tools.routeCopy.title",
    keyword: "DDR · Stackup · Dual PCB",
    keywordKey: "constants:tools.routeCopy.keyword",
    description:
      "Live dual-Allegro route transfer for DDR & high-speed buses: 2D overlay drag alignment, heterogeneous stackup & impedance width remapping, 5-level net inference, and 1-click Undo.",
    descriptionKey: "constants:tools.routeCopy.description",
    tags: ["automation", "graphics", "management"],
    category: "allegro",
    workflowGroup: "route",
    searchAliases: "route copy cross board ddr fz zx 跨板 复制走线 复用 高速 差分 叠层",
    icon: {
      lucide: "ArrowLeftRight",
      hugeicons: "ArrowLeftRightIcon",
      remixicon: "RiArrowLeftRightLine"
    },
    requiresBridge: "allegro",
    layout: { flexFill: true, fullWidth: true },
    loader: () =>
      import("@/features/boomflow/views/route-copy/route-copy-view").then((m) => ({
        default: m.RouteCopyView
      }))
  }),
  defineTool({
    id: "auto-refdes",
    title: "Auto RefDes Placement",
    titleKey: "constants:tools.autoRefdes.title",
    keyword: "RefDes · Avoid · Preview",
    keywordKey: "constants:tools.autoRefdes.keyword",
    description:
      "Fast Rust spatial-hash auto silkscreen RefDes placement avoiding pads, untented vias, bodies & crossings with interactive preview and 1-click Undo.",
    descriptionKey: "constants:tools.autoRefdes.description",
    tags: ["automation", "graphics", "manufacturing"],
    category: "allegro",
    workflowGroup: "route",
    searchAliases: "auto refdes silk wh sy zdbf 位号 丝印 自动摆放 避让 旋转 居中",
    icon: { lucide: "Sparkles", hugeicons: "SparklesIcon", remixicon: "RiSparklingLine" },
    requiresBridge: "allegro",
    layout: { flexFill: true, fullWidth: true },
    loader: () =>
      import("@/features/boomflow/views/auto-refdes/auto-refdes-view").then((m) => ({
        default: m.AutoRefDesView
      }))
  }),
  defineTool({
    id: "silk",
    title: "Silk Import Tool",
    titleKey: "constants:tools.silk.title",
    keyword: "Text · SVG · Marks",
    keywordKey: "constants:tools.silk.keyword",
    description: "Text to BMP or direct BMP import.",
    descriptionKey: "constants:tools.silk.description",
    tags: ["import", "graphics"],
    category: "allegro",
    workflowGroup: "route",
    searchAliases: "silk sy bmp svg logo 丝印 文字 导入",
    icon: { lucide: "Stamp", hugeicons: "StampIcon", remixicon: "RiInkBottleLine" },
    requiresBridge: "allegro",
    loader: () =>
      import("@/features/boomflow/views/silk-tool-view").then((m) => ({
        default: m.SilkToolView
      }))
  }),

  // 5. Manufacturing Output
  defineTool({
    id: "quick-export",
    title: "1-Click Gerber Export",
    titleKey: "constants:tools.quickExport.title",
    keyword: "Gerber · Drill · SMT · ZIP",
    keywordKey: "constants:tools.quickExport.keyword",
    description:
      "Pre-flight DFM check, smart Gerber/NC drill/dual-side PDF/DXF/IPC/SMT/iBOM batch export, JLCPCB/HQPCB/Protel auto-renaming & ZIP packaging, with live pipeline progress and verification.",
    descriptionKey: "constants:tools.quickExport.description",
    tags: ["export", "manufacturing"],
    category: "allegro",
    workflowGroup: "qa_output",
    searchAliases: "gerber cam gh drl drill smt zip 光绘 钻孔 出图 发板 工艺图",
    icon: { lucide: "FileDown", hugeicons: "FileExportIcon", remixicon: "RiFileDownloadLine" },
    requiresBridge: "allegro",
    layout: { flexFill: true, fullWidth: true },
    loader: () =>
      import("@/features/boomflow/views/quick-export-view").then((m) => ({
        default: m.QuickExportView
      }))
  }),
  defineTool({
    id: "ibom",
    title: "Interactive BOM (iBOM)",
    titleKey: "constants:tools.ibom.title",
    keyword: "PCB · BOM · HTML",
    keywordKey: "constants:tools.ibom.keyword",
    description:
      "Export and render Interactive HTML BOM directly from the bridged Allegro board or local .brd directories, with front/back views, net highlighting, assembly checklist, and standalone HTML export.",
    descriptionKey: "constants:tools.ibom.description",
    tags: ["export", "manufacturing", "graphics"],
    category: "allegro",
    workflowGroup: "qa_output",
    searchAliases: "ibom wh bom html 位号图 焊接 交互",
    icon: { lucide: "Map", hugeicons: "MapsIcon", remixicon: "RiMap2Line" },
    requiresBridge: "allegro",
    layout: { flexFill: true, fullWidth: true },
    loader: () =>
      import("@/features/boomflow/views/ibom/ibom-view").then((m) => ({
        default: m.IbomView
      }))
  }),
  defineTool({
    id: "pcb-diff",
    title: "PCB Diff Tool",
    titleKey: "constants:tools.pcbDiff.title",
    keyword: "All Layers · XOR · Report",
    keywordKey: "constants:tools.pcbDiff.keyword",
    description:
      "Compare two Allegro PCB designs across all outer & inner copper layers, silkscreen, soldermask, components, and nets with pixel-exact XOR overlay, swipe curtain, blink, side-by-side sync, and offline HTML report export.",
    descriptionKey: "constants:tools.pcbDiff.description",
    tags: ["management", "graphics", "manufacturing"],
    category: "allegro",
    workflowGroup: "qa_output",
    searchAliases: "pcb diff db xor 对比 改版 差异",
    icon: { lucide: "GitCompareArrows", hugeicons: "GitCompareIcon", remixicon: "RiGitBranchLine" },
    requiresBridge: "allegro",
    layout: { flexFill: true, fullWidth: true },
    loader: () =>
      import("@/features/boomflow/views/pcb-diff/pcb-diff-view").then((m) => ({
        default: m.PcbDiffView
      }))
  }),
  defineTool({
    id: "footprint-check",
    title: "Footprint Check",
    titleKey: "constants:tools.footprintCheck.title",
    keyword: "Board · Spec · Overlay · Report",
    keywordKey: "constants:tools.footprintCheck.keyword",
    description:
      "Read-only check of placed footprints on the active Allegro board against recommended land patterns and datasheet screenshots, with reusable spec templates, screenshot overlay calibration, manual records and JSON/Markdown reports.",
    descriptionKey: "constants:tools.footprintCheck.description",
    tags: ["management", "manufacturing", "automation"],
    category: "allegro",
    workflowGroup: "qa_output",
    searchAliases:
      "footprint check fpc fc pad land pattern recommended datasheet overlay 封装检查 封装核对 焊盘 规格书 叠图 推荐焊盘 模板 报告",
    icon: { lucide: "Ruler", hugeicons: "RulerIcon", remixicon: "RiRulerLine" },
    requiresBridge: "allegro",
    layout: { flexFill: true, fullWidth: true },
    loader: () =>
      import("@/features/boomflow/views/footprint-check/footprint-check-view").then((m) => ({
        default: m.FootprintCheckView
      }))
  }),
  defineTool({
    id: "design-qa",
    title: "PCB Design QA",
    titleKey: "constants:tools.designQa.title",
    keyword: "General · Package · Design · Elec · Process · SI · DFA",
    keywordKey: "constants:tools.designQa.keyword",
    description:
      "Full 40-rule PCB QA engine (General, Package, Design, Electrical, Process, Signal Integrity, Assembly DFA) with process profiles, exact layer focus, RefDes misplacement links, Undo-safe dangling cleanup, and HTML/MD reports.",
    descriptionKey: "constants:tools.designQa.description",
    tags: ["manufacturing", "automation", "management"],
    category: "allegro",
    workflowGroup: "qa_output",
    searchAliases: "qa dfm dfa si drc check 体检 规则 跨分割 孔环 检查",
    icon: { lucide: "FileSearch", hugeicons: "FileSearchIcon", remixicon: "RiFileSearchLine" },
    requiresBridge: "allegro",
    layout: { flexFill: true, fullWidth: true },
    loader: () =>
      import("@/features/boomflow/views/design-qa/design-qa-view").then((m) => ({
        default: m.DesignQaView
      }))
  }),

  // 6. Low-Frequency, Maintenance & Extension
  defineTool({
    id: "auto-via",
    title: "Auto Via",
    titleKey: "constants:tools.autoVia.title",
    keyword: "Net Via Matrix",
    keywordKey: "constants:tools.autoVia.keyword",
    description: "Automatically place vias on nets.",
    descriptionKey: "constants:tools.autoVia.description",
    tags: ["automation"],
    category: "allegro",
    workflowGroup: "route",
    searchAliases: "auto via zddk 自动 过孔 阵列",
    icon: { lucide: "Route", hugeicons: "Route02Icon", remixicon: "RiRouteLine" },
    badge: "maintenance",
    requiresBridge: "allegro",
    loader: () =>
      import("@/features/boomflow/views/auto-via-view").then((m) => ({
        default: m.AutoViaView
      }))
  }),
  defineTool({
    id: "export-symbol",
    title: "Export Symbol",
    titleKey: "constants:tools.exportSymbol.title",
    keyword: "Symbols & Pads",
    keywordKey: "constants:tools.exportSymbol.keyword",
    description: "Export symbols from Allegro.",
    descriptionKey: "constants:tools.exportSymbol.description",
    tags: ["import", "management"],
    category: "allegro",
    workflowGroup: "lib",
    searchAliases: "export symbol dc dra pad 导出 封装 提取",
    icon: { lucide: "FileOutput", hugeicons: "FileUploadIcon", remixicon: "RiFileTransferLine" },
    requiresBridge: "allegro",
    layout: { flexFill: true },
    loader: () =>
      import("@/features/boomflow/views/export-symbol-view").then((m) => ({
        default: m.ExportSymbolView
      }))
  }),
  defineTool({
    id: "add-dyn-shape",
    title: "Add Dynamic Shape",
    titleKey: "constants:tools.addDynShape.title",
    keyword: "Dynamic Copper",
    keywordKey: "constants:tools.addDynShape.keyword",
    description: "Add dynamic copper shapes.",
    descriptionKey: "constants:tools.addDynShape.description",
    tags: ["automation", "graphics"],
    category: "allegro",
    workflowGroup: "route",
    searchAliases: "dyn shape copper 铜皮 铺铜 动态",
    icon: { lucide: "Shapes", hugeicons: "ShapesIcon", remixicon: "RiShapesLine" },
    badge: "maintenance",
    requiresBridge: "allegro",
    loader: () =>
      import("@/features/boomflow/views/add-dyn-shape-view").then((m) => ({
        default: m.AddDynShapeView
      }))
  }),
  defineTool({
    id: "custom-skill",
    title: "Custom SKILL Host",
    titleKey: "constants:tools.customSkill.title",
    keyword: ".il UI Host",
    keywordKey: "constants:tools.customSkill.keyword",
    description:
      "Upload personal .il scripts to render axlForm UI in BoomFlow and execute live in Allegro.",
    descriptionKey: "constants:tools.customSkill.description",
    tags: ["automation", "management", "import"],
    category: "allegro",
    workflowGroup: "ext",
    searchAliases: "custom skill il cxt ile 脚本 自定义 托管",
    icon: { lucide: "Terminal", hugeicons: "ComputerTerminal01Icon", remixicon: "RiTerminalBoxLine" },
    badge: "beta",
    requiresBridge: "allegro",
    layout: { popoutable: true },
    loader: () =>
      import("@/features/boomflow/views/custom-skill-view").then((m) => ({
        default: m.CustomSkillView
      }))
  }),

  // 7. OrCAD Capture Tools
  defineTool({
    id: "capture-reannotate",
    title: "RefDes Reannotate",
    titleKey: "constants:tools.captureReannotate.title",
    keyword: "By Schematic Page",
    keywordKey: "constants:tools.captureReannotate.keyword",
    description: "Re-annotate reference designators by schematic page.",
    descriptionKey: "constants:tools.captureReannotate.description",
    tags: ["schematic", "automation"],
    category: "capture",
    searchAliases: "reannotate wh 位号 重标 编号 原理图",
    icon: { lucide: "SquarePen", hugeicons: "Edit02Icon", remixicon: "RiEditBoxLine" },
    requiresBridge: "capture",
    loader: () =>
      import("@/features/boomflow/views/capture-reannotate-view").then((m) => ({
        default: m.CaptureReannotateView
      }))
  }),
  defineTool({
    id: "capture-offpage",
    title: "Off-Page",
    titleKey: "constants:tools.captureOffpage.title",
    keyword: "Off-Page · Labels",
    keywordKey: "constants:tools.captureOffpage.keyword",
    description: "Add Off-Page connectors or wire + net labels for selected nets.",
    descriptionKey: "constants:tools.captureOffpage.description",
    tags: ["schematic", "automation"],
    category: "capture",
    searchAliases: "offpage ky 跨页 连接 标签",
    icon: { lucide: "Workflow", hugeicons: "WorkflowCircle01Icon", remixicon: "RiNodeTree" },
    requiresBridge: "capture",
    loader: () =>
      import("@/features/boomflow/views/capture-offpage-view").then((m) => ({
        default: m.CaptureOffpageView
      }))
  }),
  defineTool({
    id: "capture-part-annotation",
    title: "NC Marker",
    titleKey: "constants:tools.capturePartAnnotation.title",
    keyword: "NC/*** Prefix",
    keywordKey: "constants:tools.capturePartAnnotation.keyword",
    description: "Batch mark or clear NC/*** Value prefixes on selected parts.",
    descriptionKey: "constants:tools.capturePartAnnotation.description",
    tags: ["schematic", "automation"],
    category: "capture",
    searchAliases: "nc dnp kt 空贴 标记 快捷键",
    icon: { lucide: "BadgeMinus", hugeicons: "UnavailableIcon", remixicon: "RiProhibitedLine" },
    requiresBridge: "capture",
    loader: () =>
      import("@/features/boomflow/views/capture-part-annotation-view").then((m) => ({
        default: m.CapturePartAnnotationView
      }))
  }),
  defineTool({
    id: "capture-property-manager",
    title: "Property Manager & BOM",
    titleKey: "constants:tools.capturePropertyManager.title",
    keyword: "Edit · Locate · BOM",
    keywordKey: "constants:tools.capturePropertyManager.keyword",
    description:
      "Batch edit Capture part properties in an Excel-like table, click to locate, and export grouped BOM.",
    descriptionKey: "constants:tools.capturePropertyManager.description",
    tags: ["schematic", "management", "export"],
    category: "capture",
    searchAliases: "bom prop sx excel xlsx 属性 物料表 定位",
    icon: { lucide: "TableProperties", hugeicons: "Table01Icon", remixicon: "RiTableView" },
    requiresBridge: "capture",
    layout: { flexFill: true, fullWidth: true },
    loader: () =>
      import("@/features/boomflow/views/capture-property-manager-view").then((m) => ({
        default: m.CapturePropertyManagerView
      }))
  }),
  defineTool({
    id: "capture-cis-db",
    title: "CIS Component DB",
    titleKey: "constants:tools.cisDb.title",
    keyword: "cadencelib · Browse & batch entry",
    keywordKey: "constants:tools.cisDb.keyword",
    description:
      "Browse cadencelib classifications and component tables with local encrypted profiles, and insert new rows via single or batch-paste entry (max 10).",
    descriptionKey: "constants:tools.cisDb.description",
    tags: ["schematic", "management"],
    category: "capture",
    searchAliases: "cis db database cadencelib 元件库 器件库 数据库 物料 规格书 只读 录入 新增 批量 INSERT",
    icon: { lucide: "Database", hugeicons: "DatabaseIcon", remixicon: "RiDatabase2Line" },
    requiresBridge: "none",
    layout: { flexFill: true, fullWidth: true },
    loader: () =>
      import("@/features/boomflow/views/cis-db/cis-db-view").then((m) => ({
        default: m.CisDbView
      }))
  }),
  defineTool({
    id: "sch-diff",
    title: "Schematic Diff",
    titleKey: "constants:tools.schDiff.title",
    keyword: ".DSN · XOR · Netlist",
    keywordKey: "constants:tools.schDiff.keyword",
    description:
      "Offline native OrCAD .DSN schematic diff combining visual page comparison (XOR, swipe, blink, side-by-side), electrical BOM & netlist rename/N-drift detection, CIS variants, Capture live locate, and standalone HTML reports.",
    descriptionKey: "constants:tools.schDiff.description",
    tags: ["schematic", "management", "graphics"],
    category: "capture",
    searchAliases: "sch diff schematic dsn db xor netlist 原理图 对比 差异 改版 网表 变体",
    icon: { lucide: "GitCompareArrows", hugeicons: "GitCompareIcon", remixicon: "RiGitBranchLine" },
    requiresBridge: "none",
    layout: { flexFill: true, fullWidth: true },
    loader: () =>
      import("@/features/boomflow/views/sch-diff/sch-diff-view").then((m) => ({
        default: m.SchDiffView
      }))
  }),
  defineTool({
    id: "capture-hover-tooltip",
    title: "Hover Property Tooltip",
    titleKey: "constants:tools.captureHoverTooltip.title",
    keyword: "Native Tooltip · Props",
    keywordKey: "constants:tools.captureHoverTooltip.keyword",
    description:
      "Show PCB Footprint, Value, Description, and custom properties directly on OrCAD Capture hover.",
    descriptionKey: "constants:tools.captureHoverTooltip.description",
    tags: ["schematic", "utility"],
    category: "capture",
    searchAliases: "hover tooltip tip xf xuanfu shuxing 悬浮 提示 属性 气泡 鼠标",
    icon: { lucide: "MessageSquareText", hugeicons: "Comment01Icon", remixicon: "RiChatQuoteLine" },
    requiresBridge: "capture",
    loader: () =>
      import("@/features/boomflow/views/capture-hover-tooltip-view").then((m) => ({
        default: m.CaptureHoverTooltipView
      }))
  })
];
