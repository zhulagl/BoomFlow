# BoomFlow 封装检查（Footprint Check）需求文档 v2

- 日期：2026-12-20
- 状态：v2 已实现（2026-12-20 按「规格书 / 封装设计规范」双标准依据矩阵扩展；v1.1 与 v2 均已实现，并通过自动化测试与真实 Allegro 17.4 / 桌面端验收）；器件型号与规格书获取关联为后续扩展需求（见第 10 节，尚未实现，仅完成 PCB 型号获取可行性实测与需求记录）
- 基线：`dev` @ `bd36ee2`（已合并 `upstream/main` v0.3.17 与发布后 CI/OTA 修复）
- 目标环境：Windows 桌面端；Cadence Allegro PCB Editor SPB 17.4 + High Speed
- 前序版本：v1.0 初版需求；v1.1 外露焊盘（EP）分类与作用域拆分（均已实现）
- 关联文档：
  - `docs/plans/2026-12-19-five-features-requirements.md`（全局约定 G-1 ~ G-8）
  - `docs/footprint-hub-architecture.md`（现有封装工作台、2D 几何渲染、规格书叠图与测量能力）
  - `docs/plans/2026-12-17-design-qa-design.md`（现有 PCB Design QA 规则体系与报告模式）

---

## 0. v2 结论摘要

| 项目 | v2 结论 |
| :--- | :--- |
| 工具形态 | **独立新工具「封装检查」**（`id: footprint-check`，首页「检查与发板交付」分组，`requiresBridge: "allegro"`，全宽工作台；复用封装工作台 2D 画布/叠图/测量组件） |
| 检查对象 | **当前打开的 Allegro 板上已放置的封装实例**（按器件/封装定义归组，覆盖该封装在板上的全部位号；`REF DES` 等实例级属性按位号逐一核对） |
| 标准依据 | **双标准依据**：① **规格书**（物理接口与本体）；② **封装设计规范**（丝印、位号字符、Origin 等封装库表达约定） |
| 标准依据矩阵 | 见第 1.1 节：焊盘大小/padstack、焊盘间距、定位孔大小与位置、机械引脚大小与位置、本体尺寸、3D 模型依据规格书；封装外框丝印、一脚标识丝印、位号字符、Origin 坐标依据封装设计规范 |
| 模板与截图 | 模板保存推荐规格、封装设计规范参数、标准来源引用与截图副本；支持 `schemaVersion: 2` 并兼容 v1 模板迁移 |
| 能力边界 | **只读检查与报告**：导出 JSON + Markdown；不修改 `.brd` / `.dra` / `.psm` / `.pad`、不自动修复、不写回 Allegro |
| 当前阶段 | v1.1 与 v2 均已实现，并通过自动化测试与真实 Allegro 17.4 / 桌面端只读验收 |

---

## 1. 标准依据与检查模型

### 1.1 检查对象—标准依据—数据载体矩阵

封装检查的每一项规则都有**唯一的标准依据来源**，不得混用：

| 序号 | 检查对象 | 标准依据 | Allegro 数据载体 / 对象 | v2 检查内容 | v1.1 状态 | v2 要求 |
| :---: | :--- | :--- | :--- | :--- | :--- | :--- |
| 1 | 焊盘大小（padstack） | **规格书** | Pin 的 Padstack 定义与焊盘几何（含钻孔/槽孔） | 电气外围/EP 焊盘的宽、高、形状、直径；通孔/槽孔的钻孔与槽孔尺寸；焊盘尺寸全量 min/max 判定 | 部分支持：外围/EP 宽高与形状、`holeDiameter` | 补齐通孔/槽孔尺寸语义与不可测量原因；机械引脚/定位孔尺寸分别归入第 3、5 项 |
| 2 | 焊盘间距 | **规格书** | 引脚/焊盘中心坐标、焊盘边界几何 | 外围引脚中心距 `pitch`、行/列跨距、总跨距；必要时增加相邻焊盘**边缘净距**与 EP 到外围焊盘净距（必须与中心距区分） | 部分支持：中心距与跨距 | 保留中心距/跨距；明确中心距与边缘净距不能互相替代，按规格书提供方式分别配置 |
| 3 | 定位孔大小 | **规格书** | 非电气/机械孔（NPTH/定位孔）Padstack 钻孔与槽孔几何 | 定位孔数量（可选）、直径/槽宽/槽长；逐孔全量 min/max 判定 | 未支持 | 新增；支持引脚号手动角色覆盖 |
| 4 | 定位孔位置 | **规格书** | 定位孔中心相对指定基准（origin/本体中心/pin1 等）的局部坐标 | 逐孔中心 X/Y 坐标、轴公差或径向公差；报告同时显示符号局部坐标与基准相对坐标 | 未支持 | 新增；基准必须显式声明 |
| 5 | 机械引脚大小和位置 | **规格书** | 非电气机械引脚（定位柱/固定脚/屏蔽脚/连接器机械脚）的焊盘/引脚几何与中心坐标 | 机械引脚数量（可选）、宽/高/直径/形状；逐引脚位置相对指定基准的 X/Y 与公差 | 仅识别为机械引脚并排除出电气统计 | 新增尺寸与位置检查；支持引脚号手动角色覆盖 |
| 6 | 本体尺寸（Place Bound、Package Geometry / Assembly） | **规格书** | `PACKAGE GEOMETRY/PLACE_BOUND_TOP/BOTTOM`、`PACKAGE GEOMETRY/ASSEMBLY_TOP/BOTTOM` 的 shape 轮廓 | 两层几何是否存在、X/Y 外廓尺寸（bbox 宽高）、形状/轮廓异常；本体中心偏移作为 Origin 检查输入 | 未支持 | 新增；两层分别测量与判定，缺失/歧义给明确状态 |
| 7 | 3D 模型 | **规格书** | 板内嵌符号或只读库中可解析的 3D 模型引用与元数据（实现前做 Allegro 17.4 只读探针） | 模型是否存在并关联、模型外形包络尺寸（X/Y/Z）、相对封装原点的位置/朝向/比例（可解析时） | 未支持 | 新增；无法取得模型数据时不得静默通过 |
| 8 | 封装外框丝印 | **封装设计规范** | `PACKAGE GEOMETRY/SILKSCREEN_TOP/BOTTOM` 的 shape / line | 外框丝印是否存在、线宽、外廓尺寸或相对本体偏移、与焊盘的最小净距（按设计规范配置） | 未支持 | 新增；符号级几何读取一次 |
| 9 | 一脚标识丝印 | **封装设计规范** | `PACKAGE GEOMETRY/SILKSCREEN_TOP/BOTTOM` 的 shape / line / 标记图形 | 一脚标识是否存在、标记类型（可选）、尺寸/线宽、相对 Pin 1 的距离/方向、与焊盘净距 | 未支持 | 新增；自动识别有歧义时允许模板手动指定 |
| 10 | 位号字符（REF DES：Silkscreen / Assembly） | **封装设计规范** | `REF DES/SILKSCREEN_TOP/BOTTOM`、`REF DES/ASSEMBLY_TOP/BOTTOM` 的附加文本（按板上每个位号实例） | 每实例是否存在、文本内容是否等于位号、层与器件所在面是否一致、字符高度/线宽/旋转/位置规则 | 未支持 | 新增；**按实例逐一核对**，任一位号失败则封装组失败并列出问题位号 |
| 11 | Origin 坐标 | **封装设计规范** | 符号局部原点 `(0,0)` 与本体中心/Place Bound 中心/Pin 1/焊盘阵列中心的相对关系 | 声明的 Origin 约定（本体中心、Place Bound 中心、Pin 1 或自定义）及允许偏移范围 | 未支持（仅使用局部坐标测量，不检查 Origin 约定） | 新增；位置类测量必须显式引用基准 |

> 说明：第 6 项的本体尺寸数值以规格书为准；设计规范可另行约定层使用与建库流程，但不在本矩阵中把尺寸来源改为设计规范。第 10 项 `REF DES` 文本是实例级属性，不能只按符号定义检查一次。

### 1.2 第一性原理检查模型

1. **事实与规范分离**：板文件只提供「实际几何/文本事实」；「应该是什么」只能来自规格书或封装设计规范，并经模板明确声明。
2. **来源唯一归属**：每个启用规则带 `source = datasheet | design_spec`，分别对应两类标准依据；同一对象不得同时归属两类依据。自定义参数由模板创建者显式选择来源。
3. **全称判定**：
   - 数值/尺寸/位置类规则仍采用「同类对象全部满足允许范围」才通过（`min ≥ L` 且 `max ≤ U`），中位数仅作描述；
   - 存在性/枚举/文本类规则按明确期望判定；
   - 多个对象（多个定位孔、多个机械引脚、多个位号实例）分别核对，聚合最差状态并列出问题对象。
4. **基准显式化**：定位孔/机械引脚位置检查必须指定坐标基准（`origin`、`body_center`、`place_bound_center`、`assembly_center`、`pin:<n>` 等）；基准几何缺失时不得自动猜测。
5. **缺失与不可测量区分**：
   - 数据可读但对象确实缺失（如要求丝印/Place Bound/3D 模型引用但不存在）→ `fail`（原因 `missing_geometry` 等）；
   - 数据源无法读取、几何无法可靠解析或存在分类歧义 → `unable` / `review`，绝不静默判通过；
   - 未配置期望值/未启用/未运行 → `not_checked`。
6. **可追溯**：报告保留标准来源、规则来源引用、测量值/极值对象、基准、问题位号、原因码、原始自动判定与人工覆盖。

### 1.3 与 v1.1 的关系

- v1.1 已有的板快照、模板、截图叠图、自动测量、EP 分类、状态聚合、报告与只读约束全部保留。
- v2 只扩展标准依据矩阵中的新对象与新规则，不改变「规格书/工程规范数值不内置臆造」「模板是直接验收依据」「只读不写回」的原则。
- v1.1 的 EP 未配置告警机制扩展为通用的**未覆盖类别告警**：检测到 EP、定位孔、机械引脚、本体几何、3D 模型、丝印或位号对象，但模板未配置该类任何检查项时，在界面与报告给出明确提示（不静默跳过；告警不自动改变已配置规则的 pass/fail 判定，报告汇总单独列出）。

---

## 2. 目标与定位

### 2.1 目标

在 BoomFlow 中提供只读工具 **「封装检查」**（`id: footprint-check`），帮助硬件/PCB 工程师在布局后、评审前或旧板复核时，对照两类依据完整检查当前 Allegro 板上实际使用的封装：

- **对照规格书**：焊盘大小（padstack）、焊盘间距、定位孔大小与位置、机械引脚大小与位置、本体尺寸（Place Bound / Assembly）、3D 模型；
- **对照封装设计规范**：封装外框丝印、一脚标识丝印、位号字符（Silkscreen / Assembly）、Origin 坐标；
- 输出可筛选、可定位、可追溯、可导出的只读报告，并支持团队规格模板复用。

### 2.2 与现有工具的边界

| 工具 | 现有定位 | 与「封装检查」的关系 |
| :--- | :--- | :--- |
| 封装工作台（`footprint-hub`） | 本地 `.dra` / `.psm` / `.pad` 封装库浏览、12 项库体检、规格书叠图、双封装 Visual Diff、轻量编辑 | 复用 2D Canvas、叠图校准与测距组件；本工具以**当前板上已放置封装实例**为对象，不修改库文件 |
| PCB Design QA（`design-qa`） | 40 条通用 PCB 规则（线宽、间距、孔环、跨分割、DFA、板级位号避让等） | 不重复通用 PCB 规则与跨器件板级 DFA；本工具专注「封装 vs 规格书/封装设计规范」的模板化一致性检查。封装内丝印/位号/Origin 规则归本工具；跨器件丝印避让、器件间干涉仍归 Design QA/DFA |
| 一键建库（`library-creator`） | 立创检索并生成 `.olb` / 封装 / 3D | 不在本工具内建库、生成或修复封装；后续可作为“建库前检查”扩展 |
| PCB 对比 / iBOM / Gerber | 其他交付环节 | 无直接耦合 |

> 说明：v2 已纳入与封装表达直接相关的封装设计规范项（封装外框丝印、一脚标识、位号字符、Origin）；其他公司 PCB 设计规范（线宽、间距、叠层、跨分割、DFA 等）仍不在本工具范围。

### 2.3 核心流程

1. 打开 Allegro 设计并进入「封装检查」；工具只读读取当前板上下文、已放置器件、封装符号几何、机械/定位特征、附加文本与可用的 3D 模型元数据。
2. 按封装名归组展示板上封装；可搜索位号、筛选状态与标准来源。
3. 选择封装组，查看 2D 封装图（支持焊盘、Place Bound、Assembly、Silkscreen、Ref Des 图层显隐）与自动测量/识别结果。
4. 为该封装绑定/新建 v2 模板：分别填写规格书类参数与封装设计规范类参数、标准引用、截图叠图与必要的对象角色/标记覆盖。
5. 运行检查，得到带标准来源标注的逐项结果与汇总状态。
6. 查看整板/封装组/实例级明细，记录人工结论，导出 JSON / Markdown 报告。
7. 不写回任何板文件或封装库；退出后除本地模板及其截图副本外不保留板数据。

---

## 3. 用户与典型场景

### 3.1 目标用户

- 硬件/PCB 工程师：核对器件封装焊盘、机械特征、本体与规格书一致，并检查封装库表达符合公司封装设计规范。
- 建库/封装库管理员：批量复核板上封装符号的丝印、位号字符、Origin 与 3D 模型规范。
- 评审人员：导出按标准来源分类的只读检查报告作为评审与追溯记录。

### 3.2 典型场景

1. **规格书完整核对**：QFN/BGA/连接器/0402 等封装对照规格书检查 padstack、中心距/边缘净距、定位孔、机械引脚、本体尺寸与 3D 模型。
2. **封装设计规范评审**：检查封装外框丝印、一脚标识、位号字符（Silkscreen/Assembly）与 Origin 约定。
3. **旧板/外部板复核**：按封装归组检查并导出整板报告。
4. **团队模板复用**：保存含规格书引用、设计规范引用、参数与截图的模板，后续项目自动按封装名匹配复用。
5. **异常定位**：从超差项/问题位号定位到具体焊盘、定位孔、机械引脚、丝印图形或位号文本实例。

---

## 4. 功能需求

### FC-1 工具入口与板上下文

- 作为独立新工具「封装检查」接入首页：`id: footprint-check`、`requiresBridge: "allegro"`、`layout: { flexFill: true, fullWidth: true }`，归入「检查与发板交付」分组。
- 只读读取当前打开 Allegro `.brd` 的上下文：
  - 设计名称、设计路径（如有）、设计单位与精度；
  - 保存/修改状态（供报告标注，不作阻断条件）；
  - 读取时间与板数据快照标识。
- 桥接不可用、未打开 PCB、处于器件符号编辑器或当前不是 `LAYOUT` 设计时，显示明确空态/错误提示，不执行写入。
- 提供「刷新当前板」；刷新后若设计路径/名称变化清空不匹配结果；同一设计被修改后显示旧快照过期提示。

### FC-2 板载封装读取、归组与浏览

- 读取当前板全部**已放置器件**及其符号/封装定义，按封装名（忽略大小写）归组；每组包含：
  - 封装名、位号列表与数量、所在层分布、电气引脚数、安装类型；
  - 符号/封装几何（按唯一符号定义读取一次，再映射到全部位号）：
    - 电气外围/EP 焊盘几何、Padstack 钻孔/槽孔信息；
    - 定位孔与机械引脚候选及其角色；
    - `PACKAGE GEOMETRY/PLACE_BOUND_TOP/BOTTOM`、`PACKAGE GEOMETRY/ASSEMBLY_TOP/BOTTOM` 的外廓与形状；
    - `PACKAGE GEOMETRY/SILKSCREEN_TOP/BOTTOM` 的外框与一脚标识候选图形；
    - 符号 Origin `(0,0)` 与本体/焊盘/Pin 1 的相对关系；
    - 3D 模型引用/元数据及其可解析性；
  - 实例级属性（按位号读取）：`REF DES/SILKSCREEN_*`、`REF DES/ASSEMBLY_*` 附加文本及其层、内容、高度、线宽、旋转、位置；
  - 已绑定规格与检查状态。
- 支持按封装名/位号搜索；按状态、安装类型、标准来源筛选；问题优先排序。
- 封装详情展示：
  - 2D 封装图可分层显隐焊盘、Place Bound、Assembly、Silkscreen、Ref Des 文本与 3D 占位/元数据状态；
  - 对象表：引脚/焊盘表展示角色（外围、EP、机械引脚、定位孔）及属性；几何层摘要；实例位号文本表；Origin/基准信息；
  - 可下钻查看位号实例位置/旋转/镜像。
- 机械符号/无电气引脚符号（如安装孔、Mark 点、非封装图形）独立分类或可筛选排除，不静默丢弃。
- 几何读取以**当前板内嵌符号定义**为准，可解析时展示库路径供参考；不要求磁盘 `.dra/.psm` 必须存在或最新；3D 模型若必须只读访问库文件，按第 6 节探针约定执行。
- 对无法解析/有歧义的对象给出明确原因与角色候选，支持模板手动覆盖。

### FC-3 标准依据模板（v2）

模板用于保存可复用的检查标准、规则与截图副本，字段随 `schemaVersion: 2` 扩展：

- 基本字段：`id`、`schemaVersion`、`name`、`footprintName`（或匹配表达式）、`description`、`mountType`、`pinCountExpected`、`unit`（默认 `mm`，支持 `mil`）、`referenceImages[]`、`createdAt`、`updatedAt`；
- 标准来源引用（可填，随模板导出与报告展示）：
  - `standardRefs.datasheet`：文档名称、版本/修订、章节/页码、日期、备注；
  - `standardRefs.designSpec`：规范名称、版本、章节、日期、备注；
- 角色覆盖：`pinRoleOverrides`：
  - `exposedPinNumbers[]`（沿用 v1.1）；
  - `mechanicalPinNumbers[]`（新增，手动指定机械引脚）；
  - `locatingHolePinNumbers[]`（新增，手动指定定位孔）；
  - 对无法映射到引脚号的独立机械孔/定位孔对象，支持等价的稳定几何选择器（层 + 相对基准的几何特征）作为覆盖，不保存会话内临时对象句柄；
  - 校验：去空白、大小写不敏感去重、条目数与长度限制（沿用并扩展 256 条 × 64 字符上限）；同一引脚不得同时归入互相冲突的角色，冲突在模板编辑/保存时报错；
- 参数列表 `parameters[]`：每行包含：
  - `key` / 显示名称 / `source: "datasheet" | "design_spec"` / 类别与对象作用域；
  - `kind`：`numeric`、`enum`、`boolean`、`text`、`point`（新增 X/Y 位置）、`model3d`（或等价的 3D 结构化类型）；
  - 期望值 / 最小~最大值 / 公差 / 单位 / 是否启用 / 备注；
  - 位置类参数带 `datum` 与可选 `pinNumbers[]`；
  - 文本/类目类参数支持允许值集合；
- 按标准依据分组编辑：模板编辑器分为「规格书检查」与「封装设计规范检查」两区（窄屏用 Tabs），参数选择器按来源与对象分组列出内置参数；自定义参数创建时必须显式选择归属来源；
- 模板提供「用当前实测值回填」辅助按钮（同 v1.1，不自动当作推荐值通过）；
- 规格匹配、复制、删除、导入/导出规则沿用 v1.1；
- 模板持久化沿用 `app_data_dir/templates/footprint-check/` 的原子写入、`.bak`、图片副本与安全校验约定；
- **schema 兼容与迁移**：
  - 打开 v1（`schemaVersion: 1`）模板时自动在内存中迁移：已有电气参数映射为 `source: "datasheet"`（v1 自定义参数默认 `datasheet` 且可编辑来源），`exposedPinNumbers` 保留，新增角色覆盖与 v2 参数默认空/未配置；
  - 保存迁移后的模板升级为 `schemaVersion: 2`，旧文件保留为 `.bak`；
  - 导入接受 schemaVersion 1（迁移）与 2；拒绝未知/不兼容版本；导出输出当前 schemaVersion 2；
  - 旧模板未配置的新增类别不得被自动当作通过；打开时提示尚未配置 v2 规则。

### FC-4 规格书截图叠图核对

- 沿用 v1.1 全部截图载入、持久化、多图管理、叠图参数保存与两点校准能力。
- 叠图/测距可用于新增对象的人工核对（本体轮廓、丝印、位号、定位孔/机械引脚位置），并支持在画布上切换显示新增几何层。
- 叠图仅作为人工目视对照与记录依据，不自动修改推荐参数或自动判定 pass/fail；人工结论进入报告但不覆盖自动测量项结果。
- 一期不解析 PDF、不做 OCR/自动尺寸识别。

### FC-5 自动测量、识别与比对（v2 全量）

#### 5.1 通用规则

- 每个内置参数有唯一 `source`：
  - **规格书类**：焊盘大小/padstack、焊盘间距、定位孔大小/位置、机械引脚大小/位置、本体尺寸、3D 模型；
  - **封装设计规范类**：封装外框丝印、一脚标识丝印、位号字符、Origin 坐标。
- 数值类参数支持两种期望表达：`nominal ± tolerance` 或 `min ~ max`；未填写期望值的启用参数为 `not_checked`；默认 `±0.05 mm` 仅为新建数值参数初始建议，用户可改，不作为隐藏标准。
- 同一角色/类别的多个对象（多个焊盘、定位孔、机械引脚等）采用全称判定：**全部对象满足允许范围才 pass**；报告给出极值对象/问题对象。
- 位置类参数支持逐对象/指定引脚期望坐标（相对显式 `datum`），支持轴公差（X/Y 各允许偏差）或径向公差；未覆盖的角色对象给出未覆盖告警。
- 单位换算与显示精度沿用 v1.1（mm/mil）；旋转/镜像归一化；无法可靠解析的几何不得猜测，输出 `review`/`unable` 及原因码。
- 符号级几何（焊盘、Padstack、本体、丝印、定位孔/机械引脚）按唯一封装符号计算一次；实例级属性（`REF DES` 文本）按每个位号单独核对。

#### 5.2 规格书类检查项

| 参数/规则键（建议命名） | 对象与测量定义 | v2 说明 |
| :--- | :--- | :--- |
| `pinCount`、`mountType` | 全部电气引脚数（含 EP）、安装类型 SMD/PTH/MIX | 沿用 v1.1 |
| `padWidth` / `padHeight` / `padShape` | 外围电气焊盘局部宽/高/形状（旋转归一化，min/max/中位+极值焊盘） | 沿用 v1.1 |
| `exposedPadWidth` / `exposedPadHeight` / `exposedPadShape` | EP 焊盘单独的宽/高/形状统计 | 沿用 v1.1 |
| `holeDiameter` | 通孔焊盘钻孔直径（可解析时） | 沿用并明确槽孔输出 |
| `slotLength` / `slotWidth` | 槽孔焊盘槽长/槽宽（可解析时） | v2 新增槽孔尺寸语义；无法解析标 `unable/review` |
| `pitch`、`rowSpan`、`colSpan`、`overallSpanX/Y` | 外围引脚中心距、行/列中心跨距、总跨距 | 沿用 v1.1（中心距定义）；与边缘净距区分 |
| `padEdgeGap` | 外围相邻电气焊盘边缘到边缘的最小净距 | v2 新增，适用于规格书给间隙而非中心距时；不能替代 `pitch` |
| `exposedPadGap` | EP 边缘到最近外围焊盘边缘的净距（规格书明确给出时） | v2 新增 |
| `locatingHoleCount` | 定位孔数量（可选） | v2 新增 |
| `locatingHoleDiameter` / `locatingHoleSlotLength` / `locatingHoleSlotWidth` | 定位孔直径或槽孔尺寸；同类全量 min/max | v2 新增；支持 `locatingHolePinNumbers[]` 或稳定几何选择器覆盖 |
| `locatingHolePosition`（`kind: point`） | 定位孔中心相对 `datum` 的 X/Y；按引脚/对象配置期望与公差 | v2 新增；支持逐孔规则 |
| `mechanicalPinCount` | 机械引脚数量（可选） | v2 新增 |
| `mechanicalPinWidth` / `mechanicalPinHeight` / `mechanicalPinDiameter` / `mechanicalPinShape` | 机械引脚焊盘/引脚尺寸与形状（槽孔机械脚可复用槽长/槽宽语义） | v2 新增；按可用几何输出尺寸/形状，不可确定时标 `unable/review` |
| `mechanicalPinPosition`（`kind: point`） | 机械引脚中心相对 `datum` 的 X/Y；按引脚配置期望与公差 | v2 新增；支持逐引脚规则与 `mechanicalPinNumbers[]` 覆盖 |
| `placeBoundPresent` / `placeBoundWidth` / `placeBoundHeight` | `PLACE_BOUND_TOP/BOTTOM` 是否存在、外廓 bbox 宽高 | v2 新增；缺失时按存在性规则 fail |
| `assemblyBodyPresent` / `assemblyBodyWidth` / `assemblyBodyHeight` | `PACKAGE GEOMETRY/ASSEMBLY_TOP/BOTTOM` 本体轮廓是否存在、外廓宽高 | v2 新增；与 Place Bound 分别检查 |
| `model3dPresent` | 3D 模型是否关联且引用可解析 | v2 新增；缺失/不可读分别 fail/unable |
| `model3dEnvelopeX/Y/Z` | 可解析 3D 模型的外形包络尺寸 | v2 新增；数据不可用标 `unable`，不静默跳过 |
| `model3dOffsetX/Y/Z` / `model3dRotation` / `model3dScale` | 模型相对封装原点的位置/朝向/比例（可解析时） | v2 新增；支持模板配置期望与公差 |

**规格书类对象识别与基准规则：**

- **焊盘/间距**：沿用 v1.1 的电气外围/EP 角色与归一化；`pitch` 是中心距，`padEdgeGap` 是边到边净距，二者分别独立配置与展示。
- **定位孔/机械引脚角色识别**：
  - 自动识别依据 Padstack 钻孔/非电气属性、引脚类型与模板/设计结构；自动分类存在歧义时给出候选并允许 `locatingHolePinNumbers[]` / `mechanicalPinNumbers[]` 手动覆盖；
  - 角色覆盖后的测量与逐对象表同步重算，并在报告标注覆盖来源；
  - 定位孔与机械引脚不混入电气焊盘统计；机械引脚也不得被静默丢弃。
- **位置基准**：位置类参数的 `datum` 必须显式填写，可选 `origin`、`body_center`、`place_bound_center`、`assembly_center`、`pin:<n>`；默认建议 `body_center` 但不隐式生效。基准不可计算时状态为 `unable`/`review` 并说明原因；报告同时显示符号局部坐标与基准相对坐标。
- **本体尺寸**：分别读取 Place Bound 与 Assembly 层的 shape 轮廓并计算外廓 bbox；按封装符号实际使用的面/镜像规则选择 `*_TOP` 或 `*_BOTTOM` 子类，不对不使用的另一面误报；层缺失、多个不连续轮廓或非闭合歧义按存在性/`review` 规则处理，不猜测；两层结果不相互替代。
- **3D 模型**：实现前必须在 Allegro 17.4 上以只读探针确认可用数据源（板内嵌符号、只读库文件或元数据）；可取得时检查关联与几何元数据，无法取得时 `model3dPresent` 之外的所有 3D 几何规则为 `unable` 并给出原因码，绝不默认通过。

#### 5.3 封装设计规范类检查项

| 参数/规则键（建议命名） | 对象与测量定义 | v2 说明 |
| :--- | :--- | :--- |
| `silkOutlinePresent` | 对应面 `PACKAGE GEOMETRY/SILKSCREEN_*` 外框丝印是否存在 | v2 新增；缺失按 fail/unable 语义 |
| `silkOutlineLineWidth` | 外框丝印线宽（min/max 或标称±公差） | v2 新增；仅对可解析线宽图形 |
| `silkOutlineWidth` / `silkOutlineHeight` | 外框丝印外廓 bbox 宽/高 | v2 新增；按设计规范配置 |
| `silkOutlineBodyOffset`（可选） | 外框相对本体/Place Bound 外廓的偏移范围 | v2 新增；规范要求时启用 |
| `silkOutlinePadClearance` | 外框丝印与最近焊盘/焊盘图形的最小净距 | v2 新增；用于避免丝印压焊盘 |
| `pin1MarkerPresent` | 一脚标识丝印是否存在 | v2 新增 |
| `pin1MarkerType`（可选） | 一脚标识类型/形状类别（按设计规范枚举） | v2 新增；仅几何可明确判定时给出 |
| `pin1MarkerLineWidth` / `pin1MarkerSize` | 标识线宽与尺寸（bbox/直径等，按可用几何） | v2 新增；不可确定标 `review/unable` |
| `pin1MarkerPosition`（`kind: point`） | 标识相对 Pin 1/本体的距离、方向或坐标（按规范配置） | v2 新增；自动识别歧义时允许模板手动指定稳定几何选择器 |
| `pin1MarkerPadClearance` | 一脚标识与最近焊盘的最小净距 | v2 新增 |
| `refdesSilkPresent` / `refdesAssemblyPresent` | 每个位号实例在对应 `REF DES/SILKSCREEN_*`、`REF DES/ASSEMBLY_*` 是否存在文本 | v2 新增；按实例逐一检查 |
| `refdesTextMatchesRefdes` | 文本内容是否等于实例位号、位于器件所在面/层 | v2 新增；内容错误/层错误/缺失分别给原因 |
| `refdesTextHeight` / `refdesTextLineWidth` | 位号字符高度与线宽 | v2 新增；实例级测量，任一位号失败列出位号 |
| `refdesRotation` | 位号字符旋转角/允许朝向集合 | v2 新增；按设计规范枚举/范围 |
| `refdesPlacement`（可选） | 位号相对本体/Place Bound 的位置规则（如必须在 Place Bound 内/与焊盘净距） | v2 新增；按设计规范配置 |
| `originConvention` | Origin 约定枚举：`body_center`、`place_bound_center`、`assembly_center`、`pin1`、`custom` | v2 新增；检查符号原点与约定锚点的偏移 |
| `originOffsetX` / `originOffsetY` | 约定锚点相对符号原点 `(0,0)` 的期望偏移/公差（支持范围） | v2 新增；默认期望 `(0,0)`，仅作新建建议，模板可改 |

**设计规范类对象识别规则：**

- **封装外框丝印**：按符号使用的面读取 `PACKAGE GEOMETRY/SILKSCREEN_TOP/BOTTOM` 的 shape/line；区分外框与一脚标识（见下），外框候选识别不清或单层缺失时输出原因；线宽/外廓/净距不可解析时不得猜测。
- **一脚标识丝印**：基于 Pin 1 位置、层、与丝印图形/线段的相对关系及设计规范模板配置自动识别候选；存在多候选/无候选时给出 `review`，模板可通过稳定选择器（层 + 相对基准的几何特征，不保存会话内临时句柄）手动指定标识图形；下一模板复用到不同符号时选择器无法匹配需明确提示。
- **位号字符**：读取板上每个位号实例附着的 `REF DES/SILKSCREEN_*`、`REF DES/ASSEMBLY_*` 文本对象，核对存在性、文本内容、所在层/面、字符高度、线宽、旋转与位置规则；同一封装组内按位号逐一评估，报告中展示 `instanceResults` 与问题位号列表。文本对象的实例级差异不得被符号级缓存覆盖。
- **Origin 坐标**：符号局部原点固定为 `(0,0)`；工具测量本体中心、Place Bound 中心、Assembly 中心、焊盘阵列中心、Pin 1 相对原点的偏移，并按模板声明的 `originConvention` 约定锚点与 `originOffsetX/Y`（锚点相对原点的期望偏移与公差；默认期望 `(0,0)`）进行判定；所需锚点几何缺失时 `unable/review`。

#### 5.4 状态、告警与覆盖

- 状态定义沿用 v1.1：`pass`、`fail`、`review`、`unable`、`not_checked`；新增类别同样遵循聚合优先级：`fail > review > unable > not_checked > pass`。
- 新增典型原因码：
  - `missing_geometry`（要求存在但对象缺失）；
  - `ambiguous_geometry` / `ambiguous_silkscreen_marker` / `ambiguous_pin_role`；
  - `datum_unavailable`；
  - `model3d_unavailable` / `model3d_unparseable`；
  - `multiple_refdes_failures` / `refdes_text_mismatch` / `refdes_layer_mismatch`；
  - `unconfigured_category`（检测到对象类别但模板未配置该类任何检查项）。
- 未覆盖类别告警：当板上检测到 EP、定位孔、机械引脚、本体几何、3D 模型、封装丝印或位号字符，而模板未启用该类任何规则时，在详情页与报告显示明确告警；报告汇总保留告警计数，告警不静默吞掉、也不把未配置规则当作通过。
- 支持人工覆盖个别比较项判定（必填原因），保留自动原始判定与覆盖记录；模板参数编辑/导入校验失败不得保存。

### FC-6 检查结果与只读报告（v2）

- **整板汇总**：在 v1.1 基础上增加：
  - 按标准来源（规格书 / 封装设计规范）统计已检查项与问题项数量；
  - 未覆盖类别告警计数；对象类别覆盖摘要（焊盘、间距、定位孔、机械引脚、本体、3D、外框丝印、一脚标识、位号、Origin）。
- **封装组明细**：
  - 每个比较项显示标准来源徽标、对象类别、期望/实测/偏差/公差/状态、极值对象或问题对象；
  - 位置类项显示 `datum`、局部坐标与基准相对坐标；
  - 位号字符项支持展开查看每个位号实例的结果与问题位号；
  - 3D 模型项显示模型引用状态与不可用原因；
  - 显示未覆盖告警、标准引用（规格书/设计规范文档版本章节）、叠图人工结论与备注。
- **筛选与定位**：
  - 按状态、封装名、位号、安装类型、标准来源、对象类别筛选；
  - 点击比较项/对象行在工具内 2D 画布高亮对应焊盘、定位孔、机械引脚、本体/丝印图形或位号文本；一期不写回 Allegro、不发送板内高亮/选中命令。
- **报告导出**：
  - JSON：完整结构化结果，含标准来源、对象类别、基准坐标、实例级 `instanceResults`、原因码、告警、标准引用、模板与测量详情、时间戳、软件版本；
  - Markdown：整板汇总（含按标准来源统计）、逐封装明细与问题清单、未覆盖告警、人工结论；
  - 不生成 HTML/CSV/Excel；不自动保存检查历史；只写入用户选择的导出路径，不写入板目录；报告不包含截图副本。

### FC-7 只读与安全

- 全流程只读：不修改 `.brd`、不修改 `.dra/.psm/.pad`、不写入 `.boomflow_backup`、不调用任何应用/回滚/编译命令；不向 Allegro 发送修改类命令；SKILL 读取全部使用 `errset`/`getd` 保护、仅返回单行 JSON；大结果通过 ASCII 临时路径交换。
- 新增读取范围仍严格只读：本体/Assembly/Silkscreen 图形、附着的 `REF DES` 文本、机械/定位孔属性、3D 模型引用与只读元数据；读取库文件仅限用户当前板解析出的只读路径，不写回、不重生成模型。
- 模板与截图存储安全规则沿用 v1.1：仅写入 `app_data_dir/templates/footprint-check/`，原子写入 + `.bak`，截图仅接受校验后的 PNG/JPEG/WebP/BMP，路径只允许规范化后的相对 `storedFile`，拒绝路径穿越；导入不执行任何脚本内容。
- 3D 模型数据不可访问时不得尝试修改/关联模型或调用外部服务；只输出 `unable` 原因。

### FC-8 界面、主题与国际化

- 严格遵循 `AGENTS.md` 的纯官方 shadcn/ui 规范，覆盖 6 套主题（`vega`/`nova`/`lyra`/`maia`/`mira`/`luma`）明暗模式与 `400px` 窄侧栏；
- 窄屏下使用原生 `Tabs` 在封装列表/详情、规格模板（「规格书检查」/「封装设计规范检查」）/叠图/报告间切换；
- 模板编辑器按标准来源分区与分组参数选择器；新增位置/布尔/3D/丝印/位号/Origin 字段的校验提示与空态；
- 2D 画布增加图层显隐（Place Bound、Assembly、Silkscreen、Ref Des），保持既有焊盘/封装图交互；
- 中英双语 i18n key 完全对齐（含新增标准来源、对象类别、原因码、告警文案）；沿用图标桥接与 `IconPlaceholder` 规范。

### FC-9 性能与稳定性

- 符号级几何（焊盘、Padstack、本体层、丝印、定位孔/机械引脚、Origin 锚点）按唯一符号定义读取/计算一次并缓存于当前板快照；实例级 `REF DES` 文本在同一快照批量读取，避免逐位号重复桥接调用；
- 大板（数千位号、数百封装）读取、分组与文本核对不阻塞界面，提供加载状态/进度与取消；
- 3D 模型元数据按需/缓存读取，解析失败或超限时快速返回 `unable`，不得卡死或造成大内存占用；
- 刷新当前板后缓存失效；桥接断开/重连、切换设计/符号编辑器时清理或标记结果过期，禁止展示不匹配旧结果。

---

## 5. 数据模型草案（v2）

> 字段名为需求级命名，最终序列化字段按项目 Rust/TS 约定在实现时细化；语义不得缩减。

### 5.1 板载封装读取结果（扩展）

```json
{
  "designName": "demo.brd",
  "designPath": "C:/work/demo.brd",
  "units": "mils",
  "accuracy": 1,
  "designModified": false,
  "capturedAt": 1766200000000,
  "groups": [
    {
      "footprintName": "QFN50P500X500X80-33N",
      "refdes": ["U10"],
      "layers": ["TOP"],
      "pinCount": 33,
      "mountType": "SMD",
      "pins": [
        { "number": "1", "role": "peripheral", "padstack": "SR0R25X0R70" },
        { "number": "33", "role": "exposed", "padstack": "SQ3R20" }
      ],
      "locatingHoles": [],
      "mechanicalPins": [],
      "packageGeometry": {
        "placeBound": { "present": true, "bbox": {} },
        "assembly": { "present": true, "bbox": {} },
        "silkscreen": { "outlineCandidates": [], "pin1MarkerCandidates": [] }
      },
      "origin": {
        "bodyCenterOffset": { "x": 0.0, "y": 0.0 },
        "placeBoundCenterOffset": { "x": 0.0, "y": 0.0 },
        "pin1Offset": { "x": -2.46, "y": 1.75 }
      },
      "model3d": { "present": false, "status": "unavailable", "reason": "model3d_unavailable" },
      "instanceTexts": [
        {
          "refdes": "U10",
          "silkscreen": { "present": true, "text": "U10", "layer": "REF DES/SILKSCREEN_TOP", "height": 0.8, "lineWidth": 0.12, "rotation": 0 },
          "assembly": { "present": true, "text": "U10", "layer": "REF DES/ASSEMBLY_TOP", "height": 0.8, "lineWidth": 0.12, "rotation": 0 }
        }
      ]
    }
  ]
}
```

### 5.2 标准依据模板（`schemaVersion: 2`）

```json
{
  "schemaVersion": 2,
  "id": "fcs_xxx",
  "name": "QFN-32 5x5 封装检查模板",
  "footprintName": "QFN32_0R50_5X5",
  "description": "Datasheet Rev.B + Company Footprint Design Spec v1.3",
  "mountType": "SMD",
  "pinCountExpected": 33,
  "unit": "mm",
  "standardRefs": {
    "datasheet": { "document": "Device Datasheet", "revision": "Rev.B", "section": "Package Drawing / Land Pattern", "page": "12", "date": "2026-01-01" },
    "designSpec": { "document": "Footprint Design Spec", "version": "v1.3", "section": "Silkscreen / RefDes / Origin", "date": "2026-01-01" }
  },
  "pinRoleOverrides": {
    "exposedPinNumbers": ["33"],
    "mechanicalPinNumbers": [],
    "locatingHolePinNumbers": []
  },
  "parameters": [
    {
      "key": "padWidth",
      "source": "datasheet",
      "kind": "numeric",
      "expected": 0.25,
      "tolerance": 0.05,
      "min": null,
      "max": null,
      "unit": "mm",
      "enabled": true,
      "notes": ""
    },
    {
      "key": "locatingHolePosition",
      "source": "datasheet",
      "kind": "point",
      "pinNumbers": ["MH1"],
      "datum": "body_center",
      "expected": { "x": 0.0, "y": 0.0 },
      "tolerance": { "x": 0.1, "y": 0.1 },
      "radialTolerance": null,
      "unit": "mm",
      "enabled": true
    },
    {
      "key": "model3dEnvelopeX",
      "source": "datasheet",
      "kind": "numeric",
      "expected": 5.0,
      "tolerance": 0.2,
      "unit": "mm",
      "enabled": true
    },
    {
      "key": "silkOutlineLineWidth",
      "source": "design_spec",
      "kind": "numeric",
      "expected": 0.15,
      "tolerance": 0.03,
      "unit": "mm",
      "enabled": true
    },
    {
      "key": "pin1MarkerPresent",
      "source": "design_spec",
      "kind": "boolean",
      "expected": true,
      "enabled": true
    },
    {
      "key": "refdesTextHeight",
      "source": "design_spec",
      "kind": "numeric",
      "expected": 0.8,
      "tolerance": 0.1,
      "unit": "mm",
      "enabled": true
    },
    {
      "key": "originConvention",
      "source": "design_spec",
      "kind": "enum",
      "expectedText": "body_center",
      "enabled": true
    },
    {
      "key": "originOffsetX",
      "source": "design_spec",
      "kind": "numeric",
      "expected": 0.0,
      "tolerance": 0.1,
      "unit": "mm",
      "enabled": true
    }
  ],
  "referenceImages": []
}
```

> 位置类参数可配置多个逐对象规则；`pinNumbers` 与角色覆盖共同决定对象归属。布尔/枚举/文本/点/3D 类型的具体字段在实现时细化，但必须具备 `source`、启用开关、期望与原因展示能力。

### 5.3 检查结果（扩展）

```json
{
  "footprintName": "QFN32_0R50_5X5",
  "specId": "fcs_xxx",
  "specName": "QFN-32 5x5 封装检查模板",
  "refdes": ["U10"],
  "status": "fail",
  "sourceSummary": { "datasheet": { "pass": 8, "fail": 1, "unable": 0 }, "design_spec": { "pass": 4, "fail": 1, "unable": 1 } },
  "comparisons": [
    {
      "key": "padWidth",
      "source": "datasheet",
      "category": "padstack",
      "kind": "numeric",
      "expected": { "nominal": 0.25, "tolerance": 0.05 },
      "measured": { "min": 0.25, "max": 0.25, "median": 0.25, "extreme": "8" },
      "status": "pass"
    },
    {
      "key": "refdesTextHeight",
      "source": "design_spec",
      "category": "refdes",
      "kind": "numeric",
      "expected": { "nominal": 0.8, "tolerance": 0.1 },
      "measured": { "min": 0.6, "max": 0.8, "median": 0.8, "extreme": "U10" },
      "instanceResults": [
        { "refdes": "U10", "layer": "REF DES/SILKSCREEN_TOP", "measured": 0.6, "status": "fail", "reason": "out_of_tolerance" }
      ],
      "status": "fail"
    },
    {
      "key": "model3dEnvelopeX",
      "source": "datasheet",
      "category": "model3d",
      "kind": "numeric",
      "expected": { "nominal": 5.0, "tolerance": 0.2 },
      "measured": null,
      "status": "unable",
      "reason": "model3d_unavailable"
    }
  ],
  "warnings": [
    { "code": "unconfigured_category", "category": "locating_hole", "message": "检测到定位孔但未配置定位孔检查规则" }
  ],
  "overlayReview": null
}
```

### 5.4 原因码与告警约定

- 状态：`pass` / `fail` / `review` / `unable` / `not_checked`；
- 聚合优先级：`fail > review > unable > not_checked > pass`；
- 存在性规则（如 `...Present`）在数据可读且对象确实缺失时判 `fail`（`missing_geometry` / `missing_refdes` / `model3d_missing` 等）；
- 数据读取/解析受限（API 不可用、3D 数据不可访问、几何歧义、基准不可计算）判 `unable` 或 `review`，必须携带原因码，禁止默认为 `pass`；
- 未覆盖类别统一产生 `unconfigured_category` 告警并显示在界面与报告汇总中；告警不自动改变已配置规则判定，但报告必须可见。

---

## 6. 技术实现约定（v2 扩展）

- **垂直切片沿用 v1.1**：`tools/definitions.ts` → 懒加载 `views/footprint-check/` → `api/footprint-check-api.ts` → Rust `src-tauri/src/footprint_check.rs` → `bridge.rs` → Allegro SKILL `Cadence/allegro/tools/footprint_check.il`；不改 Go 桥、不修改 Capture Tcl/SKILL。
- **SKILL 只读提取扩展**（实现前需按 G-7 做真实 Allegro 17.4 最小探针）：
  - 封装符号几何：已有电气焊盘/Padstack 读取扩展槽孔、机械/定位孔属性；读取 `PACKAGE GEOMETRY/PLACE_BOUND_*`、`PACKAGE GEOMETRY/ASSEMBLY_*`、`PACKAGE GEOMETRY/SILKSCREEN_*` 的图形/bbox/线宽（现有 Design QA 已通过 `dsn->symbols` / `sym->children` 读取 PLACE_BOUND/SILKSCREEN，可作为探针起点）；
  - 实例级文本：从已放置器件/附着文本读取 `REF DES/SILKSCREEN_*`、`REF DES/ASSEMBLY_*` 的内容、层、位置、旋转、高度、线宽（现有 Design QA 已使用 `axlDBGetAttachedText(sym)` 读取 `REF DES` 文本，需验证 ASSEMBLY 字段完整属性）；
  - Origin/锚点：基于符号局部坐标计算本体/Place Bound/Assembly/焊盘阵列/Pin 1 相对 `(0,0)` 的偏移；
  - 3D 模型：先探针确认当前 Allegro 17.4 / `.brd` / 内嵌符号 / 只读库内 3D 模型引用与元数据可获得性；不可获得时返回明确 `model3d_unavailable` 结构，不修改模型关联；
  - 所有新增读取使用 `errset`/`getd` 保护，纯 ASCII SKILL，单行 JSON 返回状态，大结果走 `util::ascii_temp_dir()` 临时文件；只读命令不得调用修改 API；
  - 一次快照尽量批量返回，避免逐位号多次桥接调用。
- **模板与数据**：
  - Rust 侧实现 `schemaVersion: 2` 结构、v1 读取迁移、字段校验、角色覆盖校验、导入导出与原子落盘；前端不直接拼接磁盘路径；
  - 复用既有截图/叠图存储与模板匹配逻辑；新增模板标准引用、分组、位置/3D/设计规范规则字段；
  - 封装设计规范默认数值不硬编码，由模板显式填写；数值类默认 `±0.05 mm` 仅作新建建议（沿用 v1.1）。
- **测试要求**：
  - Rust 单测：新增 padstack 槽孔/边缘净距、定位孔/机械引脚尺寸与位置/基准、本体双层 bbox、3D 元数据缺失/可解析、丝印外框/一脚标识、实例级 refdes 文本、Origin 约定、位置公差与逐对象判定、角色覆盖、原因码/告警聚合、v1→v2 模板迁移与存储/导入校验；
  - 前端纯逻辑测试：标准来源分组、筛选、状态聚合、实例级结果展示与报告生成；
  - 真实 Allegro 17.4 只读探针：在测试封装/测试板上验证全部新增数据字段可读性、缺失/歧义处理与只读性（操作前后板文件哈希/时间戳不变）；使用带已知缺陷的测试封装覆盖 fail/review/unable 路径；
  - 前端改动通过 `npm run check:ui`、`npx tsc --noEmit`、`npm run build`；沿用中英 locale key 对齐检查。

---

## 7. 非目标（Non-goals）

- 自动修复、重生成封装、替换板内封装、修改 `.brd` / `.dra` / `.psm` / `.pad` 或 3D 模型；
- 写回 Allegro、板内高亮/选中/定位命令（仅工具内 2D 画布高亮）；
- 扫描/清理整个本地封装库、重复 Footprint Workbench 的 12 项库体检；
- 通用 PCB 规则检查（线宽/间距/孔环/跨分割/叠层/DFA 等）及跨器件板级丝印/位号避让、器件间干涉/3D 装配碰撞检查（归现有 Design QA/DFA 范畴）；
- PDF 数据手册自动解析、OCR/自动尺寸识别、从截图自动提取推荐参数、AI/大模型评审；
- 自动生成/修改/绑定 3D 模型，3D 干涉/热/结构仿真；
- 从本地参考封装库自动选择并做几何 diff、参数化建库；
- 自动访问网络/立创下载规格书、截图云同步；
- BOM/CIS 库核对、器件实物核对、物料编码/封装映射检查；
- 模板审批流/电子签核（仅保存标准引用与版本信息，不做审批状态机）；
- 其他与封装表达无关的公司 PCB 设计规范条款自动执行。

---

## 8. 验收标准（v2）

1. **标准依据分离**：模板编辑器、参数选择器、检查详情与报告均明确标识每个参数的来源（规格书 / 封装设计规范）；自定义参数必须选择来源；报告可按来源汇总。
2. **规格书类对象覆盖**：在测试板上对 QFN、0402、含定位孔/机械引脚的连接器或测试封装完成：
   - padstack 尺寸/形状/槽孔/钻孔测量与判定；
   - 中心距与跨距沿用 v1.1，边缘净距/EP 净距可独立配置与判定；
   - 定位孔大小与位置（逐孔、显式基准）测量与判定，支持引脚号角色覆盖；
   - 机械引脚大小/位置（逐引脚、显式基准）测量与判定，支持引脚号角色覆盖；
   - Place Bound 与 Assembly 本体层的存在性、宽高测量与判定；
   - 3D 模型存在/关联与可解析几何规则按实际数据源输出 pass/fail/unable 及原因，数据不可用时不误判通过。
3. **封装设计规范类对象覆盖**：在测试封装上完成：
   - 封装外框丝印存在性、线宽、外廓/净距规则；
   - 一脚标识存在性、类型/尺寸/线宽/位置/净距及歧义处理与手动指定；
   - `REF DES/SILKSCREEN_*` 与 `REF DES/ASSEMBLY_*` 按位号实例的存在、文本、层/面、高度、线宽、旋转、位置规则，问题位号可列出与定位；
   - Origin 约定与偏移检查，位置类报告同时显示局部坐标与基准相对坐标。
4. **对象识别与边界**：自动识别歧义输出 `review` 并给出原因；缺失但数据可读的对象按存在性 fail；无法读取/解析标 `unable/review`；检测到未配置类别时产生 `unconfigured_category` 告警并在 UI/报告可见；不静默跳过、不误判 pass。
5. **模板兼容与持久化**：v1 `schemaVersion: 1` 模板可打开并自动迁移（旧参数归为规格书、新增项未配置），保存升级为 v2 并保留 `.bak`；v2 导出/导入、复制、删除、截图副本与原子存储正确；未知 schemaVersion 被拒绝且不破坏现有模板。
6. **报告与定位**：JSON/Markdown 报告包含按来源汇总、对象类别、基准坐标、实例级结果/问题位号、原因码、告警与标准引用；状态/封装/位号/来源/类别筛选与 2D 画布定位正确；报告不写入板目录、不含截图副本。
7. **只读保证**：全流程不修改 `.brd`/封装库/3D 模型；操作前后板文件哈希、大小、时间戳不变；不调用写入类命令或模型关联命令。
8. **质量门槛**：中英文 locale key 对齐；6 主题明暗与 400px 窄屏无溢出；`npm run check:ui`、`npx tsc --noEmit`、`npm run build`、Rust 单测全部通过；真实 Allegro 17.4 只读探针通过（含新增层/文本/3D 数据字段）。

---

## 9. 版本记录与实现前探针项

### 9.1 版本记录

| 版本 | 日期 | 说明 |
| :--- | :--- | :--- |
| v1.0 | 2026-12-20 | 初始需求：只读封装检查、模板+截图、FC-5 全量自动测量、报告导出；已实现 |
| v1.1 | 2026-12-20 | 真板验收后修订：外露焊盘 EP 与外圈焊盘作用域拆分、EP 参数、角色覆盖与未配置告警；已实现 |
| v2 | 2026-12-20 | 按「规格书 / 封装设计规范」双标准依据矩阵扩展完整封装检查对象与 schemaVersion 2；已实现（3D 模型元数据在只读快照中不可得，按约定降级为 `unable` + `model3d_unavailable`） |
| 后续扩展（型号与规格书关联） | 2026-12-20 | 记录「器件型号与规格书获取关联」后续需求：完成真实 Allegro 板器件型号属性可行性探针与分阶段开发指引；待实现（见第 10 节） |

### 9.2 实现前必须完成的 Allegro 17.4 只读探针

- `PACKAGE GEOMETRY/PLACE_BOUND_*`、`PACKAGE GEOMETRY/ASSEMBLY_*`、`PACKAGE GEOMETRY/SILKSCREEN_*` 的图形/线宽/bbox 读取方式与实际返回结构；
- 机械引脚/定位孔的引脚类型、Padstack 钻孔/槽孔/NPTH 属性与自动分类可靠性；
- 无引脚号的独立机械孔/定位孔对象获取方式及稳定几何选择器可行性；
- 逐实例 `REF DES/SILKSCREEN_*`、`REF DES/ASSEMBLY_*` 文本对象读取方式及旋转/线宽/高度属性；
- Symbol Origin `(0,0)` 与本体/Place Bound/Pin 1 局部坐标读取与镜像规则；
- 3D 模型引用/元数据在板内嵌符号与只读库中的可获得性与格式；确认前所有 3D 检查必须安全降级为 `unable` 并给出原因码。

探针结论（2026-12-20，真实板 `IM600-MAIN-PCB-V01-001.brd`）：板内符号几何（`PLACE_BOUND` / `ASSEMBLY` / `SILKSCREEN`）、逐实例 `REF DES` 文本与符号局部坐标均可只读读取；3D 模型元数据在当前只读 SKILL 快照中不可得，`model3d*` 检查按约定安全降级为 `unable` + `model3d_unavailable`。

---

## 10. 后续扩展需求（待实现）：器件型号与规格书获取关联

> 记录日期：2026-12-20。本节为后续开发需求与实测结论记录，**尚未实现**；不改变 v1.1 / v2 已交付功能。实现前先按本节阶段拆分，先完成阶段一，再进入阶段二。

### 10.1 背景与目标

- v2 现状：
  - `standardRefs.datasheet` 只是模板中人工填写的文本引用（document / revision / section / page / date / notes），没有真正关联 PDF 文件、来源 URL 或哈希；
  - 模板仅按 `footprintName`（即 `component->package`）绑定；
  - `fc_read_board` 快照只读取 `refdes` / `footprintName` / `symbolName` / 几何 / 文本，不读取 `MPN`、`PART_NUMBER`、`VALUE` 等器件型号属性；
  - Footprint Check 没有任何联网检索或下载规格书的能力。
- 目标：补充「PCB 器件型号获取 → 按型号获取规格书 → 规格书与模板/检查结果关联」链路，使「规格书标准依据」可追溯。
- **实现顺序（必须遵守）**：先完成**阶段一：从 PCB 文件获取器件型号**并验证稳定；再做**阶段二：通过型号获取规格书**。没有可信型号，规格书检索只能建立在猜测上。

### 10.2 阶段一（重点）：如何在 PCB 文件中获取器件型号

#### 10.2.1 读取路径与可行性结论

- **结论：可行。** 当前架构通过已打开的 Allegro `.brd` 设计对象只读 API（`axlDBGetDesign()`）访问器件属性，不直接解析 `.brd` 二进制。原始 `.brd` 文件中也能直接搜到型号字符串（如 `TLV75515PDQNR`），但不应依赖二进制/文本串匹配；应以 Allegro DB 对象属性为准。
- 现有 `Cadence/allegro/tools/footprint_check.il` 的 `boomflow_FootprintCheck_ReadBoard()` 目前只读 `c->package`（封装名）、`c->name`（位号）、`sym->name` 等；需扩展读取组件属性。
- 现有 `Quick Export` 与 `iBOM` 已有成熟读取方式可参考/复用：
  - `Cadence/allegro/tools/quick_export.il` 的 `boomflow_QTE_CompProp()`：先读实例属性 `comp->prop`，为空再读器件定义属性 `comp->compdef->prop`；已探测的字段别名：
    - VALUE：`VALUE` / `Value` / `value` / `PART_VALUE`
    - MPN：`MPN` / `PART_NUMBER` / `MANUFACTURER_PART_NUMBER` / `MFR_PN`
    - 厂商：`MANUFACTURER` / `MFR` / `VENDOR`
    - 立创料号：`LCSC` / `LCSC_PART` / `JLCPCB_PART` / `SUPPLIER_PART` / `LCSC_NO`
  - `Cadence/allegro/tools/ibom_export.il` 的 `boomflow_ibom_writeComponents()`：实例属性覆盖 compdef 属性，合并 `comp->deviceType` / `comp->partNumber`。

#### 10.2.2 真实板实测结论（2026-12-20）

- 探针环境：Allegro PCB Editor 17.4 当前打开 `IM600-MAIN-PCB-V01-001.brd`；216 个 placed symbols、51 symbol defs、58 padstacks。
- 只读验证：探针前后板文件 SHA-256 `68AF9AE7E00AAD79DA1748A1E919CD14F44EEAFCC27430BA896E1331D1C6D954`、大小 `11802064`、mtime `2026-12-16 23:33:15 +0800` 均未变化，无新增 `.boomflow_backup`。
- 属性读取结果：

| 读取位置 / 字段 | 结果 | 说明 |
| :--- | :--- | :--- |
| `comp->compdef->prop` → `VALUE` | 216 / 216 非空 | 当前板型号主来源；IC/连接器/部分器件为真实 MPN 或型号，阻容感/磁珠等为参数规格串 |
| `comp->compdef->prop` → `PART_NAME` | 216 / 216 非空 | 常为内部器件类型/逻辑名（如 `LDO_10`、`DCDC_BUCK6`、`CAP_NP_0`），部分 IC 与 MPN 相同（如 `FSV9522`、`BQ27220YZFR`），不能无条件当 MPN |
| `comp->prop`（实例属性） | 0 / 216 有属性 | 当前板所有属性都在 compdef；其他板可能有实例级属性，必须优先读实例再回退 compdef |
| `comp->partNumber` | 0 / 216 非空 | 当前板不可用；可作为未来回退字段 |
| `comp->deviceType` | 216 / 216 非空 | 组合串（如 Y1：`XTAL_4_XTAL4_3R20X2R50_SM_27.12MHZ/20PF`），不适合直接作为 MPN，仅作辅助 |
| `comp->value`（直接字段） | 首颗为 nil（不可依赖） | 需经 `comp->prop` / `compdef->prop` 读取，或复用现有 Helper |
| 原始 `.brd` 文本搜索 | 可搜到 `TLV75515PDQNR` 等字符串 | 证明信息存在，但不作为实现方案 |

- 真实板样本（来自 41 个 distinct packages 中的代表器件）：

| 位号 | package | compdef VALUE | compdef PART_NAME | 判定 |
| :--- | :--- | :--- | :--- | :--- |
| U10 | QFN32_0R50_5X5 | FSV9522 | FSV9522 | 高置信 MPN |
| U9 | X2SON-4-EP | TLV75515PDQNR | LDO_10 | VALUE 为高置信 MPN |
| U1 | QFN24_0R50_4X4_EP | SGM41513YTQF24G/TR | SGM41513YTQF24G/TR | 高置信 MPN |
| U6 | ESP32-S31-WROOM-1-18R0X25R5 | ESP32-S31-WROOM-1 | ESP32-S31-WROOM-1 | 高置信 MPN |
| J9 | CON10X2_0R5_SM_M | DF12NB(3.0)-20DP-0.5V(51) | CON10x2_1 | 高置信 MPN |
| J7 | CON13_1_0R3_SM | FH35C-13S-0.3SHW(50) | CON13_1 | 高置信 MPN |
| R80 | R0805 | 1.33R/1% | res | 参数规格串，非唯一 MPN |
| C53 | C0402 | 18pF/C0G/50V | CAP_NP_0 | 参数规格串，非唯一 MPN |
| L7 | PL2_4R10X4R10H3_SM | 6.8uH/5.1A | IND | 参数规格串，非唯一 MPN |
| B8 | FB0402 | 120R/1A | FERRITE_BEAD | 参数规格串，非唯一 MPN |
| Y1 | XTAL4_3R20X2R50_SM | 27.12MHz/20pF | XTAL_4 | 参数规格串，非唯一 MPN |

- 结论：
  1. **型号属性没有统一标准字段**；不同公司/网表流程可能使用 `MPN`、`PART_NUMBER` 或 `VALUE`，因此必须实现别名字段优先级并记录来源字段。
  2. **阻容感/磁珠等无源器件通常没有唯一 MPN**；其 `VALUE` 是参数规格。仅靠 PCB 文件只能识别到「参数规格 + 封装」；后续规格书关联应显示「无明确 MPN / 需 BOM/ERP/人工指定」，不得伪装成已识别 MPN。
  3. **封装名 ≠ 器件型号**：同一个 `footprintName` 可能对应多个 MPN/规格书（当前板 41 个 distinct packages 对应 216 个器件）；模板与规格书绑定必须优先按型号/料号，封装名只能作为回退或分组维度。

#### 10.2.3 型号识别字段优先级与分类（实现约定）

1. 读取顺序：
   - 实例级 `comp->prop` → 器件定义级 `comp->compdef->prop` → 直接字段 `comp->partNumber` / `comp->value`（按可用性）。
   - 使用通用大小写不敏感别名查找（可复用 `boomflow_QTE_CompProp` 思路，或抽取共用 SKILL helper；保持纯 ASCII、`errset` 容错、只读不修改设计）。
2. 规范化字段（建议）：
   - `rawValue`（VALUE）、`partName`（PART_NAME）、`mpn`（显式 MPN 字段优先，否则按候选分类）、`manufacturer`、`lcscPart`、`deviceType`（辅助）、`propertySource`（如 `instance:MPN` / `compdef:VALUE`）、`confidence`。
3. `confidence` 分类建议：
   - `explicit_mpn`：命中 `MPN` / `PART_NUMBER` / `MANUFACTURER_PART_NUMBER` / `MFR_PN` 等显式字段；
   - `lcsc_code`：命中 LCSC/JLCPCB/供应商料号字段（`C\d+` 优先）；
   - `value_candidate`：仅 `VALUE` / `PART_NAME` 且看起来像 IC/连接器型号（可用于检索候选，但 UI 标注「候选，需确认」）；
   - `parametric_value`：`VALUE` 符合阻容感/磁珠/晶振等参数规格形态（如 `10k/1%`、`4.7uF/X7R/25V`、`6.8uH/5.1A`）→ 不作为唯一 MPN；
   - `none`：无可用字段。
4. 每个实例允许手工修正型号并标记 `manual_override` 来源；不要将自动推断结果写回 PCB 或模板默认值（除非用户明确保存）。

#### 10.2.4 Footprint Check 快照与数据模型扩展（待开发）

- `footprint_check.il`：在 `boomflow_fc_instance_json(comp)` 中增加组件属性读取（按上述 Helper），输出每实例字段（建议 `partValue`、`partName`、`mpn`、`manufacturer`、`lcscPart`、`deviceType`、`partSource`、`partConfidence`）；保持原有 `refdes` / `layer` / `xMm` / `yMm` / `rotationDeg` / `mirrored` / `texts` 不变。`boomflow_fc_group_json` 仍需保持代表符号的几何/pins；实例级型号字段放在 `instances[]`。
- Rust `footprint_check.rs`：给 `SkillInstance` / `FcInstance` 增加带 `#[serde(default)]` 的可选字段，保证旧快照兼容；组级可派生去重后的 `componentParts` 摘要与冲突标记（同一封装组内多个 MPN/参数值）。
- TypeScript `types.ts` / `footprint-check-model.ts`：同步类型、归一化与展示 helper；阶段一先只展示/采集，不改变模板 schema。
- 只读约束不变：只通过 `axlDBGetProperties` 等读取属性；不调用任何写入/保存/修改命令；不向板目录写入文件；每次实现/验收后校验板文件哈希/大小/mtime 不变。

#### 10.2.5 阶段一 UI 与使用方式（建议）

- 检查视图组内按位号列出：`型号/参数规格（VALUE）`、`PART_NAME`、`MPN（识别结果+置信度）`、`厂商`、`LCSC 料号`、来源字段；同一封装组内多个不同型号时标注多型号及数量统计。
- 无源器件参数串显示为「参数规格（无唯一 MPN）」并提供手工指定入口。
- 模板编辑/绑定区域可只读展示板上型号；正式 MPN 绑定规则见阶段二。
- 报告 JSON/Markdown 增加零件型号摘要与来源字段/置信度，明确标注自动识别/人工确认；未识别不得当作通过。

#### 10.2.6 阶段一验收标准

- 真实板 `IM600-MAIN-PCB-V01-001.brd` 上执行 `fc_read_board` 后：
  - 216 个实例均返回 `VALUE` / `PART_NAME` 原始字段与来源（当前板 `compdef`），不丢实例；
  - U10 → `FSV9522`、U9 → `TLV75515PDQNR`、J9 → `DF12NB(3.0)-20DP-0.5V(51)` 等 IC/连接器被识别为候选/高置信 MPN；
  - R80 / C53 / L7 / B8 等参数规格被标为 `parametric_value`，不误报为 MPN；
  - 原有封装检查结果与快照字段不回归；板文件哈希/大小/mtime 前后一致；
  - Rust 单测 + SKILL JSON 合同测试覆盖：实例属性优先、compdef 回退、显式 MPN 别名、无源参数分类、缺失属性降级。
- 实现时建议额外构造小型 `.brd`/SKILL 快照 fixture 覆盖「实例属性覆盖 compdef」「显式 MPN 字段」「无属性器件」，避免只针对当前板字段名硬编码。

### 10.3 阶段二：通过型号获取规格书并关联模板

> 仅在阶段一型号采集稳定后再实施；以下是需求与开发指导，本次不实现。

#### 10.3.1 获取来源与优先级

1. **本地文件/URL（最高优先级，离线可用）**：用户手工选择本地 PDF 或输入厂商/供应商 URL；保存引用与哈希，保证离线可复现。
2. **立创/LCSC（项目已有能力）**：
   - `lcscFetchComponent({ lcscCode })` 可获取 `LcscComponentIr`（含 `mpn`、`manufacturer`、`datasheetUrl`、`productUrl` 等）；
   - `searchExternal({ query, ... })`（Rust `external_search.rs`）支持多来源搜索（Ultra Librarian、SnapEDA、SZLCSC、ComponentSearchEngine），结果包含 `mpn`、`manufacturer`、`datasheetUrl`、`detailUrl`、`lcscCode` 等；
   - `lcscOpenDatasheet(...)` / `lcsc::client::download_datasheet_pdf_to_path` 已具备 PDF 下载能力（当前用于 Library Creator 的库目录 `Datasheet`）；封装检查应复用下载/校验逻辑，但改存到自己的受控 `app_data` 缓存目录，不写板目录。
3. **厂商官网/公开来源（后续可选）**：现有来源无结果时由用户提供 URL；不要依赖非受控抓取或猜测 URL。
4. 所有来源返回候选后必须按 `mpn` 精确匹配（大小写不敏感；后缀/包装差异需显式规则）；多候选/低置信度要求用户确认，不自动选定。

#### 10.3.2 规格书获取流程（建议）

1. 使用阶段一得到的 `mpn` / `lcscPart` 作为查询键；无唯一 MPN 时显示不可自动检索，允许用户手工输入 MPN/LCSC 编号或上传 PDF。
2. 调用现有搜索能力，展示候选（来源、MPN、厂商、描述、datasheetUrl、是否精确匹配）；用户确认一份。
3. 通过受控下载器下载 PDF：
   - 仅接受 `%PDF` 魔数（现有 `download_datasheet_pdf_to_path` 已有校验）；
   - 限制文件大小/超时；处理重定向；HTML 拦截页不保存为 PDF；
   - 计算 SHA-256，保存到 `app_data_dir/footprint-check/datasheets/<sha256>.pdf`（或受控子目录），原子写入并记录元数据；
   - 不写入 `.brd` 目录；不执行下载文件；不把 PDF 嵌入报告（报告只带引用/哈希/链接/版本）。
4. 生成 `datasheet` 元数据：`status`、`document`、`revision`、`page/section`、`source`（manual / lcsc / external_search）、`sourceUrl`、`localFile`（相对路径）、`sha256`、`fileSize`、`retrievedAt`、`linkedMpn`、`linkedBy`（auto / manual）。无法确认版本时留空/标 `unknown`，不要臆造。
5. 与模板关联：
   - 模板增加目标器件绑定信息（建议 `partBindings` 或扩展模板元数据）：支持 MPN/LCSC 编号与 `footprintName` 回退；一个模板可关联多个 MPN，或一个 datasheet 资产可被多个模板引用；
   - 同一封装组出现多个不同 MPN 且模板只绑定其中一个时，检查结果给出 `part_not_bound` / `multiple_part_numbers` 等警告（不静默通过）；
   - 保留 `standardRefs.datasheet` 并扩展/关联到受控 datasheet 资产（保留 document/revision/section/page/date/notes 字段兼容 v2）；导出/导入模板需保持路径安全并校验哈希/附着策略。

#### 10.3.3 规格书解析/参数提取（后续可选，不属于「获取」前置）

- 项目已有 `ai_recognizer.rs`（支持 Claude/OpenAI，多图/PDF 输入；当前提取 `partName`、`packageType`、尺寸与引脚定义，供 Library Creator 使用）和手工截图叠图能力。
- 若未来增加从规格书自动提取推荐焊盘/公差参数：必须将 AI/OCR 结果作为**待确认草稿**，显示来源页码/截图，由工程师确认后才写入模板参数；禁止无人确认直接作为 pass/fail 依据。
- 本阶段（获取与关联）不要求自动解析 PDF 内容；先实现定位、下载、缓存、版本/哈希记录与模板关联。

#### 10.3.4 失效/边界处理

- 无 MPN（无源器件/未填属性）：不自动检索；允许人工输入 MPN/LCSC/上传 PDF。
- 无网络/超时/来源失败：记录具体来源错误，不阻塞手工上传/手工引用；离线时可用本地缓存。
- 多候选/型号相近（后缀/厂商不同）：必须用户确认；未确认保持 `unresolved`。
- URL 返回 HTML/登录页/付费墙：判为下载失败并提示换来源/手动上传，不缓存为 PDF。
- 规格书版本未知/修订变更：保留历史缓存哈希；模板引用固定哈希，检测到不同哈希时提示版本变化，不自动替换。
- 与封装模板冲突：按阶段一 + 绑定规则给出警告/`review`/`not_checked`，不得静默通过。

#### 10.3.5 阶段二验收标准（后续）

- 给定识别出 MPN 的器件（如 `FSV9522`、`TLV75515PDQNR`），用户可从立创/外部搜索获取候选并下载真实 PDF；缓存文件以 SHA-256 命名、验证 `%PDF`、元数据完整、不写板目录。
- 无网络/无匹配/无 MPN 时提供明确错误状态与手工 PDF 上传/手工引用路径；本地 PDF 关联在离线环境可用。
- 模板可关联规格书资产（含/不含 PDF 文件），导入导出/复制/删除安全；报告显示规格书来源、版本、链接/哈希和未绑定警告。
- 全过程不改 `.brd` / `.dra` / `.psm` / `.pad`；自动化测试覆盖：字段别名与实例优先、无源识别、候选精确匹配、下载校验失败、缓存路径安全、模板关联冲突。

### 10.4 开发拆分建议（供后续排期）

1. **A（阶段一，优先）**：抽取/复用 SKILL 属性读取 Helper → 扩展 `footprint_check.il` 实例 JSON → Rust/TS 类型与归一化 → 检查视图显示型号/参数规格/置信度 → 单测与真板只读验收。
2. **B（阶段二前段）**：设计 `partBindings` + datasheet 资产数据模型与本地缓存目录；实现手工上传/URL/模板关联和报告字段；保持 v2 模板兼容。
3. **C（阶段二后段）**：接现有 `searchExternal` / `lcsc` 搜索与下载器，实现「按型号搜索候选 → 确认 → 下载/缓存 → 关联」；失败降级与离线缓存。
4. **D（可选增强）**：基于现有 `ai_recognizer` 的规格书参数草稿提取与人工确认流程。

### 10.5 待确认问题

- 其他实际项目板上型号字段分布（instance prop vs compdef prop、自定义属性名）是否需要支持可配置字段别名/映射表？
- 无源器件是否需要接入 BOM/ERP 的 MPN，还是仅显示「参数规格 + 无唯一 MPN」即可？
- 同一封装名对应多个 MPN 时，模板绑定模型采用「模板绑多个 MPN」还是「按 MPN 派生模板变体」？
- 规格书缓存保留周期、删除/重新下载、是否允许用户配置缓存根目录？
- 是否支持「一个位号对应多个可选料号（AVL）」以及 DNP 器件处理（可复用 Quick Export 的 DNP 判定）？

### 10.6 关联现有实现位置（复用参考）

- PCB 属性读取：`Cadence/allegro/tools/quick_export.il` 的 `boomflow_QTE_CompProp`（约 2255 行）、`Cadence/allegro/tools/ibom_export.il` 的 `boomflow_ibom_writeComponents`（约 1385 行起）。
- 当前封装检查快照：`Cadence/allegro/tools/footprint_check.il` 的 `boomflow_fc_instance_json`、`boomflow_FootprintCheck_ReadBoard`；Rust `Frontend/src-tauri/src/footprint_check.rs` 的 `SkillInstance` / `FcInstance` / `FcTemplate` / `FcStandardRefs`。
- 立创/外部搜索/下载：`Frontend/src-tauri/src/lcsc/client.rs`（`SearchProductMeta`、`download_datasheet_pdf_to_path`）、`Frontend/src-tauri/src/commands/lcsc_cmds.rs`（`lcsc_open_datasheet`）、`Frontend/src-tauri/src/external_search.rs`、`Frontend/src/features/boomflow/api/lcsc-api.ts`。
- 现有 AI 识别：`Frontend/src-tauri/src/ai_recognizer.rs`（当前输出 partName / package / dimensions / pins，仅作后续草稿参考）。
