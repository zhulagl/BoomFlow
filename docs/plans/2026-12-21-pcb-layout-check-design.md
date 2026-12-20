# BoomFlow PCB 电气与布局检查工具设计（初稿）

- 日期：2026-12-21
- 状态：设计稿（尚未实现；待评审确认后进入探针与开发）
- 基线：`dev` @ `bd36ee2`（封装检查 v1.1 / v2 已实现，PCB 检查表评审仍为需求稿）
- 目标环境：Windows 桌面端；Cadence Allegro PCB Editor SPB 17.4 + High Speed
- 建议工具 ID：`pcb-layout-check`（显示名：PCB 布局检查；中文也可称「PCB 电气与布局检查」）
- 关联文档：
  - `docs/plans/2026-12-17-design-qa-design.md`（现有板级规则与只读 SKILL 架构）
  - `docs/plans/2026-12-19-pcb-checklist-review-requirements.md`（公司检查表评审流程）
  - `docs/plans/2026-12-20-footprint-check-requirements.md`（封装几何检查及第 10 节器件型号/规格书后续需求）
  - `AGENTS.md`（shadcn/ui 与强制门禁约定）

---

## 0. 结论与定位

**可以设计并实现一个新的 PCB 检查工具，但不能把所有布局错误都交给它自动判定。** 新工具的职责是：

> 把「电源载流、DC-DC 布局、高速走线」等电气/布局要求显式配置成可版本化的规则模板，以只读方式采集当前 Allegro 板的实际几何/网络/叠层事实，执行确定性计算，输出可定位、可追溯的检查结果。

核心设计原则：

1. **确定性检查引擎为主**：尺寸、间距、线宽、路径长度、过孔数量、铜皮面积、跨分割等由确定性算法计算；AI 不参与数值判定，也不能作为最终通过依据。
2. **规则和数据分离**：当前板的几何/网络/叠层是事实；标准阈值、规范引用和期望值来自模板/项目配置，不硬编码臆造。
3. **缺失/不确定不通过**：缺少叠层参数、规则配置、器件角色映射、网络/对象或无法可靠测量时，输出 `unable` / `review` / `not_checked`，绝不静默判 `pass`。
4. **只读不写回**：只读 Allegro 数据，不修改 `.brd`、不写数据库对象、不留临时图形、不自动修复；高亮定位仅用只读聚焦并注册自动清理。
5. **与现有工具互补**：
   - `design-qa`：保留为通用板级体检（40 条内置规则、Profile、内置阈值）；
   - 新 `pcb-layout-check`：面向项目/公司工程规范模板的电气与布局规则检查（电源、DC-DC、高速），可复用 Design QA 已验证的只读规则实现；
   - `footprint-check`：专注封装几何与规格书/封装设计规范核对，不检查板级布局走线；
   - `pcb-checklist-review`（规划中）：公司 247 项检查表评审流程与签核层，可把新工具的确定性规则作为 `auto_rule` 的证据来源之一。

### 0.1 一期不做什么

- 不自动修改布局、走线、铜皮、约束或任何板文件；
- 不自动运行 DRC / DB Doctor / Online DRC，不把现有 DRC 标记为 0 当作通过；
- 不做 2D/3D 电磁场求解、热 CFD 或完整 SI/PI 签核；相关精确性能仍需专门仿真/实测；
- 不靠 AI 判断数值是否合格，不让 AI 自动修改模板或板设计；
- 不自动猜测 Buck/高速网络角色；角色映射必须来自模板配置或用户确认。

---

## 1. 第一性原理检查模型

任何一项 PCB 检查都归结为：

```text
实际事实（只读采集） + 标准要求（模板/规范 + 阈值） → 确定性比对 → 状态与证据
```

- **实际事实**：当前打开 Allegro 板上的器件、引脚/网络、走线段、过孔、铜皮、叠层、网络类/差分对、几何坐标等。
- **标准要求**：用户或公司规范配置的规则模板（例如某 Buck 的输入电容最大距离、某电源网络 2A 对应的最小线宽/过孔数、某高速差分对 90Ω±10% 与长度偏差）。
- **确定性比对**：由 Rust/SKILL 侧几何计算和规则公式完成；任何近似/缺失数据必须显式标注。
- **工程师决策**：工具结果用于定位与评审；正式签核仍由工程师完成。

### 1.1 状态定义与聚合

| 状态 | 含义 |
| :--- | :--- |
| `pass` | 规则启用、配置完整、实际检查了对象且全部满足阈值；无缺失/截断/不确定因素 |
| `fail` | 至少一个对象明确违反阈值或规则要求 |
| `review` | 可测量但属于估算/近似/几何语义存在歧义，需工程师确认（例如闭环铜皮路径不唯一、用解析公式估算阻抗） |
| `unable` | 缺少依赖数据或无法可靠读取/计算（例如无叠层介电参数、目标器件角色未映射、铜皮对象不可解析） |
| `not_checked` | 规则未启用/未配置/未运行，或没有实际执行检查对象 |

聚合优先级：`fail > review > unable > not_checked > pass`（与封装检查保持一致）。

强制防误报规则：**没有实际检查对象（`checkedCount == 0`）不得输出 `pass`**；配置不全或输入数据缺失时输出 `unable/not_checked`；结果被截断时不得仅凭截断结果判 `pass`（如无问题项也应输出 `review` 或说明截断状态）。每个规则必须返回 `checkedCount`、`truncated`、`limitations`。

### 1.2 证据与结果结构（建议）

```json
{
  "ruleId": "power_trace_width",
  "category": "power",
  "status": "fail",
  "summary": "3V3 网络上存在宽度不足的走线段",
  "standardReason": "template",
  "standardRefs": { "designSpec": "公司电源走线规范 v1.2 3.2 节" },
  "thresholds": { "currentA": 2.0, "copperOz": 1.0, "maxTempRiseC": 10.0, "requiredWidthMil": 15.2 },
  "checkedCount": 128,
  "truncated": false,
  "limitations": [],
  "findings": [
    {
      "refdes": "",
      "net": "3V3",
      "layer": "ETCH/TOP",
      "objectType": "cline",
      "xMm": 12.34,
      "yMm": 5.67,
      "actual": "width=8.0 mil",
      "required": "width>=15.2 mil",
      "detail": "...",
      "focus": { "kind": "bbox", "bbox": [12.0, 5.0, 13.0, 6.0] }
    }
  ]
}
```

所有规则发现必须包含可定位信息（网络/位号/层/坐标或 bbox）；工程参数统一用 mm/mil 显示，内部按 SKILL/Allegro 单位换算。

---

## 2. 与现有工具的关系与复用

| 层/工具 | 职责 | 与本工具关系 |
| :--- | :--- | :--- |
| Design QA | 通用 40 条规则、内置/工艺 Profile、高亮、报告 | 复用只读上下文与规则执行核心（或抽取共用无副作用执行器）；共享规则通过明确映射调用，不复制大段 SKILL；新工具独立命令/状态/事件，不覆盖 Design QA 的 `last_report`/进度/取消状态 |
| Quick Export | 只读上下文采集（叠层、板框、Film、器件等） | 复用已验证只读 Helper；不自动触发导出或写文件 |
| Footprint Check | 封装几何 vs 模板规格与设计规范 | 边界清晰：新工具不检查封装内部焊盘几何；封装几何问题留在 Footprint Check |
| PCB 检查表评审（规划） | 公司 247 项检查表的模板、证据、AI 建议、人工签核 | 新工具可作为自动规则提供者，将其规则 ID/结果作为 `auto_rule` 证据；不承担检查表流程/签字管理 |

**设计建议**：保留独立工具 UI/模板/报告，但将 Design QA 中的只读采样、几何工具函数、跨分割/残桩等规则提取为可复用共用核心，避免重复造 SKILL。若首期不改动 Design QA 现有行为，可在新工具中调用其只读入口并封装独立证据格式。

---

## 3. 工具架构与垂直切片

遵循现有 Tauri v2 + React 19 + Rust + SKILL 架构：

```text
tools/definitions.ts
  → views/pcb-layout-check/（懒加载 React 视图）
  → api/pcb-layout-check-api.ts（bindApiMethod / 事件订阅）
  → src-tauri/src/pcb_layout_check.rs（DTO/模板/调度/报告）
  → bridge.rs（现有 TCP+HMAC 桥，不改 Go 桥）
  → Cadence/allegro/tools/pcb_layout_check.il（或复用 design_qa.il 只读函数）
```

建议单独注册 `pcb-layout-check` 工具定义：`category: "allegro"` 或检查分组、`requiresBridge: "allegro"`、`layout: { flexFill: true, fullWidth: true }`；独立 Tauri 命令前缀如 `pcb_layout_check_*` 和独立进度事件如 `pcb-layout-check:progress`。不修改 Go 桥、不修改 Capture Tcl/SKILL。

### 3.1 运行数据流

1. 用户打开 Allegro `.brd`，进入工具选择/新建检查模板；
2. 加载模板（`app_data_dir/templates/pcb_layout_check/`，带 `schemaVersion`，原子写 + `.bak`）；
3. 点击「运行检查」后，Rust 发起只读快照采集（用户明确触发，不后台定时采集）；
4. SKILL 返回精简单行 JSON：板身份、单位/精度、dirty 状态、网络/器件/叠层、走线段/过孔/铜皮/网络类/差分对摘要；
5. Rust 校验快照与模板映射，按规则逐项计算并聚合状态；
6. 前端显示规则结果、问题明细、限制说明；点击定位发送只读聚焦到 Allegro；
7. 可导出 JSON/Markdown/HTML 报告；不写板目录、不改板。

### 3.2 持久化与安全

- 模板保存到 `app_data_dir/templates/pcb_layout_check/`：原子临时文件 + rename + `.bak`，保留 `schemaVersion`；解析失败显式报错，不把损坏文件覆盖为空。
- 导入/导出模板校验 JSON 结构、字段范围、路径安全；不执行模板中任何脚本/命令。
- 报告只写入用户选择路径，拒绝写入板目录；报告不嵌入板文件二进制、API Key 或巨量原始铜皮数据。
- 只读校验：采集前后通过 `axlDBIsDesignModified()`（`dsn->modified` 回退）确认设计未变脏；无临时图形/数据库对象残留；每次采集可在报告记录设计文件 mtime/size/hash（文件可读时）以便追溯。

---

## 4. 模板/Profile 数据模型（草案）

模板是「标准要求」的唯一载体；建议 `schemaVersion: 1`，允许导入导出 JSON。不要把标准阈值写死在代码中，除非是明确声明的通用物理计算常量（如单位换算/公式）。

```json
{
  "schemaVersion": 1,
  "id": "plc_xxx",
  "name": "某项目电源与高速布局检查",
  "unit": "mm",
  "standardRefs": {
    "datasheet": { "document": "", "revision": "", "section": "", "page": "", "date": "", "notes": "" },
    "designSpec": { "document": "公司PCB布局规范", "version": "v1.2", "section": "", "page": "", "date": "", "notes": "" }
  },
  "stackup": {
    "source": "manual",
    "copperWeightOz": 1.0,
    "layers": [
      { "name": "TOP", "type": "signal", "copperOz": 1.0, "dielectricMm": 0.1, "dk": 4.2, "referenceLayer": "L2" },
      { "name": "L2", "type": "plane", "copperOz": 1.0, "dielectricMm": 0.2, "dk": 4.2, "referenceLayer": "" }
    ]
  },
  "powerNets": [
    {
      "key": "3v3",
      "net": "3V3",
      "currentA": 2.0,
      "maxTempRiseC": 10.0,
      "maxIrDropMv": 100.0,
      "layerConstraints": "any",
      "requiredViaCount": null,
      "rules": {
        "traceWidth": { "enabled": true, "standard": "IPC-2152-or-company-table", "sourceRef": "designSpec" },
        "copperBottleneck": { "enabled": true, "sourceRef": "designSpec" },
        "viaCapacity": { "enabled": true, "sourceRef": "designSpec" },
        "irDropEstimate": { "enabled": false, "sourceRef": "designSpec" }
      }
    }
  ],
  "dcDcBlocks": [
    {
      "key": "buck_u4",
      "name": "Buck U4",
      "refdes": "U4",
      "nets": { "vin": "VIN", "sw": "SW", "fb": "FB", "gnd": "GND", "vout": "3V3", "en": "EN", "bst": "BST" },
      "parts": { "inductor": "L2", "inputCap": "C10", "outputCap": "C11", "fbTop": "R1", "fbBottom": "R2", "bootCap": "C12" },
      "thresholds": {
        "inputCapMaxPinDistanceMm": 3.0,
        "inputCapToGndMaxPinDistanceMm": 3.0,
        "swMaxCopperAreaMm2": 12.0,
        "swToInductorMaxDistanceMm": 3.0,
        "fbTraceMaxLengthMm": 10.0,
        "fbMinClearanceToSwMm": 0.5,
        "fbMinClearanceToInductorMm": 0.5,
        "thermalMinViaCount": 4
      },
      "rules": {
        "inputCapProximity": { "enabled": true, "sourceRef": "designSpec" },
        "swGeometry": { "enabled": true, "sourceRef": "designSpec" },
        "fbIsolation": { "enabled": true, "sourceRef": "designSpec" },
        "thermalVias": { "enabled": true, "sourceRef": "designSpec" },
        "loopLength": { "enabled": true, "sourceRef": "datasheet" },
        "feedbackGround": { "enabled": false, "sourceRef": "designSpec" }
      }
    }
  ],
  "highSpeedClasses": [
    {
      "key": "usb_hs",
      "name": "USB HS",
      "kind": "diff",
      "positiveNet": "USB_DP",
      "negativeNet": "USB_DM",
      "referenceLayers": ["L2"],
      "targetImpedanceOhm": 90.0,
      "impedanceTolerancePct": 10.0,
      "withinPairSkewMm": 0.5,
      "maxViaCount": 2,
      "maxStubMm": 2.0,
      "minSpacingMm": 0.2,
      "rules": {
        "crossSplit": { "enabled": true },
        "testpointStub": { "enabled": true },
        "diffSkew": { "enabled": true, "sourceRef": "designSpec" },
        "diffGeometry": { "enabled": true, "sourceRef": "designSpec" },
        "impedanceEstimate": { "enabled": true, "sourceRef": "designSpec" },
        "crosstalkSpacing": { "enabled": true, "sourceRef": "designSpec" },
        "viaTransition": { "enabled": true, "sourceRef": "designSpec" }
      }
    }
  ]
}
```

### 4.1 配置校验与自动建议

- 模板校验：`schemaVersion`、网络/位号非空且存在、数值范围合法（电流/宽度/距离/阻抗 > 0）、目标网络与器件角色无冲突、规则阈值来源补齐；非法配置不允许运行。
- 网络/器件角色映射必须显式保存：可从板上网络名/网络类/差分对/器件属性给出**候选建议**（例如 `VIN`、`SW`、`FB`、`3V3`），但必须由用户确认；未映射规则输出 `unable`。
- 同一网络/器件被多个模板或规则组引用时允许，但在结果中标注规则来源；同模板内角色冲突视为校验错误。
- 模板可复制/重命名/删除/导入导出；是否草稿持久化可首期不做（运行结果只保留当前会话，模板持久化）。

---

## 5. 只读事实采集（SKILL 侧）

### 5.1 建议采集的数据集合

| 数据域 | 内容 | 用途 |
| :--- | :--- | :--- |
| `board.identity` | 设计名/路径、Allegro 版本、单位/精度、dirty 状态、快照指纹 | 追溯、只读校验 |
| `board.stackup` | 层名、铜厚（oz/mm）、介质厚度、Dk、参考层、层类型 | 载流线宽、阻抗估算、层约束；若 17.4 只读 API 不可得则标 `unavailable`，由模板手工填写 |
| `board.components` | 位号、封装名、符号名、坐标/旋转/镜像、属性（可选后续复用器件型号） | DC-DC 角色/定位，报告定位 |
| `board.pins` | 位号、引脚号/名、网络、坐标、层、padstack | 网络连接、器件引脚距离/散热过孔区域 |
| `board.nets` | 网络名、网络类、差分对关系/约束摘要、引脚连接 | 规则作用域与角色解析 |
| `board.clines` | 线段/路径、net、layer、width、端点/长度/bbox（必要时曲率/圆弧长度） | 线宽、长度匹配、间距、路径长度、跨分割 |
| `board.vias` | 网络、坐标、padstack/drill、起止层、是否盲埋 | 过孔数量/载流/换层/残桩判断 |
| `board.shapes` | net、layer、bbox/area/多边形摘要（按需裁剪） | 铜皮瓶颈、SW 铜皮面积、参考平面连续性；大列表限制样本并标 truncated |
| `board.drc_summary`（可选） | 现有 DRC 标记计数/样本，仅作信息，不证明 DRC 执行/通过 | 报告辅助；不作为自动通过依据 |

采集实现优先复用 `quick_export.il` / `design_qa.il` 已验证只读 Helper；新增 `pcb_layout_check.il` 只采必要字段，不复制大段已有逻辑。第一次实现前必须先做真实 Allegro 17.4 只读探针，确认叠层铜厚/介质/Dk、差分对、路径长度、铜皮多边形等 API 的实际返回结构和性能。所有数据按真实返回结构契约测试；禁止凭猜测调用 API。

### 5.2 快照与截断

- 每次点击运行生成新快照/运行 ID，记录时间、板指纹、dirty、对象统计。
- 对巨型板限制问题样本与完整对象列表长度；超出时标记 `truncated=true` 并附原因，不能仅凭截断后的样本判 `pass`。
- 采集/计算失败返回结构化错误并保留可读原因；单个规则失败不拖垮其他规则（逐规则 errset 隔离）。

---

## 6. 规则引擎与规则目录

### 6.1 引擎执行顺序

1. 校验模板与映射；
2. 解析网络/器件/差分对角色（未解析的直接 `unable`）；
3. 对每个启用规则独立执行确定性计算（隔离异常、超时/取消检查）；
4. 汇总规则状态与发现；
5. 生成定位信息与报告。

每个规则实现为纯只读的「输入事实 + 配置 → 结果」函数；SKILL 负责批量读取原始事实，复杂聚合/公式计算优先放 Rust 侧（便于测试、单位和可移植性）。

### 6.2 电源走线载流规则（`power` 类别）

| 规则 ID | 机制 | 判定与限制 |
| :--- | :--- | :--- |
| `power_trace_width` | 遍历模板指定电源网络实际连接的走线段（必要时按层/铜厚），根据模板标准表（公司降额表或声明的 IPC-2152 实现）计算所需最小线宽，比较每条线段实际线宽 | 任一段宽度不足 → `fail`；未配置电流/铜厚/标准或不确定层 → `unable`；必须标明标准与阈值 |
| `power_copper_bottleneck` | 提取该网络铜皮/多边形的实际最窄有效铜宽/颈缩，与要求宽度比较 | 无法解析铜皮几何或铜皮路径不唯一 → `review/unable`；不以 bbox 视觉推断替代真实几何 |
| `power_via_capacity` | 统计电源网络换层过孔数量、孔径/钻孔与层跨度；按模板过孔载流标准/所需数量检查 | 过孔数不足或单孔能力不足 → `fail`；缺过孔规格/阈值 → `unable`；需区分并联过孔与未连接过孔 |
| `power_ir_drop_estimate` | 可选的近似直流压降：按走线段长度/截面/铜厚与过孔等效电阻估算 `ΔV=I·R` | 结果为估算，必须标 `estimated=true` 与 `limitations`；一期默认关闭或只输出 `review`，不单独作为签核通过依据 |

边界：真实温升、铜厚实际分布、层压/散热条件、并联路径分流需热/电仿真或实测；规则只做规范阈值校核。当前 Design QA 的 `process_copper_trace_cap` 仅是外层铜厚最小工艺线宽，不等同于载流检查；新工具需实现独立的载流规则并声明标准来源。

### 6.3 DC-DC 布局规则（`dcdc` 类别）

模板必须显式给出 DC-DC 芯片位号、关键网络（VIN/SW/FB/GND/VOUT/EN/BST）和关键器件（电感、输入/输出电容、反馈分压、Bootstrap 电容）；支持 Buck/Boost/其他拓扑共用基础规则，首批优先验证 Buck。

| 规则 ID | 机制 | 判定与限制 |
| :--- | :--- | :--- |
| `dcdc_input_cap_proximity` | 测量输入电容焊盘到芯片 VIN 引脚、到芯片 GND 引脚/散热焊盘的几何距离/板级路径长度 | 超过模板阈值 → `fail`；铜皮路径不可解析时可用明确声明的直线距离并在 `limitations` 标明 |
| `dcdc_sw_geometry` | 计算 SW 网络铜皮面积/外接走线长度、SW 焊盘到电感焊盘距离/路径长度；检查 SW 节点是否满足面积与长度上限 | 超限 → `fail`；铜皮面积不可可靠测量 → `unable`；面积算法需在探针阶段验证并写入规则说明 |
| `dcdc_fb_isolation` | 测量 FB 网络走线与 SW 网络铜皮/电感本体的最小间距；测量 FB 走线长度、反馈分压电阻到 FB 引脚距离；检查 FB 是否进入禁止区域/电感下方 | 违反阈值 → `fail`；无法区分多边形/层时 → `review/unable` |
| `dcdc_thermal_vias` | 统计芯片 EP/散热焊盘区域内的散热过孔数量、孔径或连接 GND 情况 | 数量不足 → `fail`；区域/焊盘不可解析或过孔标准缺失 → `unable`；可配置是否要求连接指定 GND 铜皮 |
| `dcdc_loop_length` | 测量输入电容回路/输出去耦路径（如输入电容 GND 到芯片 GND/EP）的板级路径长度 | 超限 → `fail`；路径不唯一/经过平面铜皮时 → `review` 并说明近似 |
| `dcdc_feedback_ground`（后续） | 检查 FB 分压地是否与芯片 GND 存在干净的 Kelvin 连接、是否远离大电流开关地路径 | 拓扑语义复杂，首期标 `review/not_checked`，二期实现；不允许猜测 |

边界：DC-DC 环路电感、EMI、纹波、稳定性、瞬态响应、效率、电感饱和与温升需芯片手册布局指南、仿真/实测确认；工具只按模板/规范检查可量化的布局条件。自动从网络名/器件名猜角色只作为界面建议，不自动启用规则。

### 6.4 高速信号走线规则（`highspeed` 类别）

| 规则 ID | 机制 | 判定与限制 |
| :--- | :--- | :--- |
| `hs_cross_split` | 复用 `si_cross_plane` 的参考平面跨分割检查（或共享实现），支持按高速网络/差分对作用域过滤 | 落在跨缝区域且长度/范围超限 → `fail`；参考层/铜皮不可解析 → `unable` |
| `hs_testpoint_stub` | 复用 `si_testpoint_stub`：检查测试点分支/残桩长度 | 超过阈值 → `fail`；无测试点对象按 `checkedCount` 规则处理 |
| `hs_length_match` | 按总线/网络组计算每条网络走线长度（Rust 汇总 clines/vias），按模板阈值检查组内最大-最小长度差/目标长度偏差 | 超差 → `fail`；组映射缺失 → `unable`；长度需要按层延时因子时需叠层 Dk/传播延时参数，否则明确按几何长度 |
| `hs_diff_skew` | 对差分对两条网络计算长度差/等效延时差，检查对内 skew | 超差 → `fail`；差分对未定义或网络映射不完整 → `unable` |
| `hs_diff_geometry` | 检查差分对线宽、间距、耦合段连续性、对称过孔等与模板/设计约束的一致性 | 违反阈值 → `fail`；间距测量在弯曲/不一致段无法可靠计算 → `review` |
| `hs_impedance_estimate` | 根据叠层（介质厚度/Dk/铜厚）、线宽/间距/参考层计算单端或差分阻抗估算，比较目标阻抗±公差 | **一期只做估算**：采用明确标注的解析公式/校准 profile；结果输出 `review` + measured estimate，或仅在模板/探针确认公式适用时允许 pass/fail；缺叠层字段 → `unable`；高精度签核需 2D/3D 场求解器（后续集成或外部工具） |
| `hs_crosstalk_spacing` | 计算高速网络与相邻网络/不同层重叠的间距、3W 或模板最小间距；检查与敏感/时钟/模拟网络的距离 | 违反 → `fail`；无法确定相邻对象/层重叠 → `review/unable` |
| `hs_via_transition` | 统计高速走线换层次数、过孔 stub/盲埋过孔长度、跨参考层变化；检查换层数量/返回路径规则 | 超限 → `fail`；残桩长度需层叠/过孔结构数据，缺失 → `unable` |
| `hs_reference_continuity` | 检查换层后新参考层是否存在、参考平面是否连续；结合 `hs_cross_split` | 参考层缺失/不连续 → `fail`；叠层参考关系未配置 → `unable` |

边界：眼图、插损/回损、串扰、反射、EMI、时序裕量等真实 SI 性能需场求解/IBIS/实测；`hs_impedance_estimate` 不得被描述为 SI 签核。高速规则的目标值来自模板/协议预设/叠层，模板必须记录来源。

### 6.5 规则可靠性约束

- 每个规则独立 `errset` 隔离，单条异常不影响其他规则；错误返回结构化 `error` + 原因（`unable` 或独立 error 状态在 UI 明确显示）。
- 无规则启用或无对象检查 → `not_checked`；缺失输入 → `unable`；估算/近似/无法唯一解析 → `review`。
- 规则版本化（规则 ID + 实现版本写入报告），阈值/公式/来源可追溯；同规则在模板中必须显示实际生效阈值。
- 取消/超时后不产生部分 `pass` 结论；结果样本截断时按 6.1 规则处理。

---

## 7. AI 的边界（可选，后期）

- **一期/二期确定性核心不调用 AI**：所有数值比较、规则裁定、状态聚合均由 Rust/SKILL 完成。
- 后续可选的 AI 辅助（需单独设计并获用户确认）：
  1. 对结构化报告/发现做自然语言摘要、风险解释、整改建议；
  2. 从规格书/公司规范 PDF 中提取参数草稿（带页码/引用），由工程师确认后填入模板；禁止自动信任或自动启用规则；
  3. 对检查表评审的 `board_evidence` 项提供建议（见 `pcb-checklist-review` 文档）。
- AI 输出必须经过 schema/引用校验，不改变确定性规则的 `fail` 结果、不作为最终状态；所有 AI 请求需现有设置/隐私外发确认，可完全关闭。

---

## 8. UI 与报告

### 8.1 页面布局

- 桌面双栏（遵循 `AGENTS.md`）：左侧模板库/规则分类与覆盖率，右侧规则配置/运行/结果（`<768px` 用原生 Tabs 切换）。
- 工具根元素不加额外 `p-*`/`px-*`/`py-*`（由 `AppContent` 提供外框），使用原生 `Card`/`Tabs`/`Item`/`ScrollArea`/`Field` 等 shadcn 组件；6 主题亮暗、400px 窄栏无横向滚动条。
- 模板编辑：
  - 基本信息与标准引用；
  - 叠层（可手工填写，若探针支持从板读取则显示来源/差异）；
  - 电源网络列表（网络选择/候选建议、电流/温升/压降/规则开关）；
  - DC-DC 模块（位号、网络/器件角色映射、阈值、规则开关；未解析字段明确提示）；
  - 高速网络类/差分对（网络选择、目标阻抗/公差/等长/残桩/间距/规则开关）；
  - 规则总览（校验错误/警告、来源引用、启用状态）。
- 运行与结果：
  - 「运行检查」触发只读快照，显示运行进度/取消、板身份与快照时间；
  - 概览按类别（电源/DC-DC/高速）与状态统计；规则列表显示状态、`checkedCount`、现代阈值来源、限制说明；
  - 问题明细表支持筛选/展开，显示网络/位号/层/坐标/实测 vs 要求/规则依据；定位按钮只读高亮（SessionScope 自动清理）；
  - 导出 JSON Markdown HTML 报告，包含模板身份/版本/hash、标准引用、板快照指纹、每规则阈值/结果/限制/问题坐标；报告不得将 `review/unable/not_checked` 显示为通过；不写板目录。

---

## 9. 实施阶段与验收标准

### Phase 0：真实 Allegro 17.4 只读探针（必须先做）

- 验证并记录叠层读取（层名、铜厚 oz/mm、介质厚度、Dk、参考层、层类型）在真实板的返回形式及缺失字段处理；
- 验证 clines/圆弧长度、vias（层跨度/钻孔）、铜皮面积/瓶颈多边形、pins/padstack、网络类/差分对/约束摘要读取方式与性能；
- 验证读取过程不改变 dirty 状态、不产生临时对象，操作前后板文件哈希/大小/mtime 不变；
- 形成 `vec`/JSON 合同样本与 fallback 规则：哪些字段不可得则模板手工输入/规则 `unable`。

### Phase 1（MVP）

- 新工具注册、模板持久化、独立 API/Rust 模块/SKILL 只读采集；
- 模板校验与网络/器件角色显式映射（支持板上候选建议，不自动启用）；
- 规则：`power_trace_width`、`power_copper_bottleneck`、`power_via_capacity`、DC-DC `input_cap_proximity`/`sw_geometry`/`fb_isolation`/`thermal_vias`（`loop_length` 可放 Phase 2）；
- 结果 UI（统计、问题明细、定位、限制说明）与 JSON/Markdown/HTML 报告；
- 验收：
  - 造已知违规的几何/规则 fixture 或受控测试样本，规则分别命中 `fail/pass/review/unable/not_checked`；`checkedCount==0` 不出现 `pass`；
  - 真板 `IM600-MAIN-PCB-V01-001.brd` 采集成功且只读（hash/size/mtime、dirty 不变，无临时图形）；
  - 前端 `npm run check:ui`、`npx tsc --noEmit`、`npm run build` 通过。

### Phase 2

- 高速规则完整组：复用 `hs_cross_split`/`hs_testpoint_stub`，实现 `hs_length_match`、`hs_diff_skew`、`hs_diff_geometry`、`hs_crosstalk_spacing`、`hs_via_transition`、`hs_reference_continuity`、`hs_impedance_estimate`（估算/review 语义）；
- 可选估算规则 `power_ir_drop_estimate`、DC-DC `loop_length`、`feedback_ground`（拓扑分析需单独探针/验收）；
- 性能裁剪与截断策略、更多 fixture 测试。

### Phase 3（可选）

- 集成外部/2D 场求解器进行阻抗/SI/IR 精度提升；
- 为 `pcb-checklist-review` 提供规则 ID 作为 `auto_rule` 证据；
- 结合器件型号/规格书需求（`2026-12-20-footprint-check-requirements.md` 第 10 节）自动关联标准引用；
- 可选 AI 报告摘要与模板草稿确认流程。

---

## 10. 待确认问题

1. 新工具是否采用独立页面 `pcb-layout-check`（本设计建议），还是作为 Design QA 的扩展规则包/Tab？
2. 载流线宽采用公司降额表还是 IPC-2152 的哪一套系数？是否会提供公司标准表/配置样例？
3. 叠层信息是否可在目标 Allegro 17.4 环境稳定只读获取？如不可以，是否接受手工填写叠层模板（这是可行性关键探针）。
4. 高速阻抗一期是否接受「估算 + review」而不作为签核通过依据？还是要求直接接入场求解器？
5. 需要预置哪些高速协议模板（USB/HDMI/DDR/以太网等）还是完全由用户填写？
6. 与 `pcb-checklist-review` 的映射关系：新规则 ID 是否直接作为公司检查表 `auto_rule` 的来源？（建议是）
7. DC-DC 角色和关键网络由用户模板选择；是否接受首版不做自动拓扑识别，仅提供候选网络/位号建议？
8. 报告语言/格式与现有多语言 i18n 范围：首版中英文均需支持，还是先中文后英文？

---

## 11. 参考实现位置

- Design QA 规则与只读上下文：`Cadence/allegro/tools/design_qa.il`、`Frontend/src-tauri/src/design_qa.rs`、`Frontend/src/features/boomflow/views/design-qa/`、`docs/plans/2026-12-17-design-qa-design.md`
- Quick Export 只读上下文/器件属性：`Cadence/allegro/tools/quick_export.il`、`Frontend/src-tauri/src/quick_export.rs`
- 封装检查 v2（结构/报告/国际化参考）：`Frontend/src-tauri/src/footprint_check.rs`、`Frontend/src/features/boomflow/views/footprint-check/`、`docs/plans/2026-12-20-footprint-check-requirements.md`
- 公司检查表评审需求：`docs/plans/2026-12-19-pcb-checklist-review-requirements.md`
- UI 与工程约定：`AGENTS.md`
