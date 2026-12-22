# CIS 元件库 Phase 3 立创/EasyEDA 自动补全实现报告

- 日期：2026-12-22
- 范围：Phase 3「立创/EasyEDA 自动补全」（只读 LCSC 查询 + 应用侧预填/候选/来源标注；无任何数据库写入）
- 参数映射目录版本：`2026-12-22.1`

## 1. 实现范围

### 1.1 后端

- `Frontend/src-tauri/src/lcsc/client.rs`
  - 新增 `SearchProductDetail` 保留搜索接口的 `device_info.attributes`、`device_info.description`、`catalogName`、`pdfFileUrl`；原公共搜索结果映射逻辑保持不变。
  - 新增 `search_pro_lceda_detailed` / `search_pro_lceda_devices_detailed`；`parse_pro_search_detail` 解析属性并过滤空值/`-`，`parse_pro_device_detail` 把 `k:v;` 描述拆为属性。
- `Frontend/src-tauri/src/cis_db/autofill_catalog.rs`（新）
  - 版本化参数映射目录，覆盖全部 24 张分类表；公共 `工作温度`、`工作电压` 与各表专有属性（电阻 `Value`/精度/功率/耐压/温漂、电容、电感、二极管/TVS、连接器 PIN 数/排数/间距 等）。
  - 属性变换：`CleanTolerance`（去 `±`/`+/-`）、`PinCount`（`4P`→`4`）、`ConnectorRows`（`单排`→`1`）。
- `Frontend/src-tauri/src/cis_db/autofill.rs`（新）
  - `autofill_batch`：单批 ≤10 条查询；空查询/超限/空项返回明确错误码。
  - 只读加载目标表分类上下文（真实列、GBK 字符集、NAS 目录、默认前缀、规格书长度上限），不依赖 profile 读写开关，不执行任何写库 SQL。
  - 输入路由：`lcsc_code` 优先按立创料号搜索，未命中时回退 `fetch_component_raw`；`mpn` 走精确匹配检索；`spec_description` 仅返回候选，不自动写入 `原厂料号`。
  - 自动选择：仅唯一精确匹配自动预填；多精确匹配、只有近似候选、规格描述均返回 `needs_selection`；无结果为 `no_match`；单行查询失败为 `error`，不阻断整批。
  - 字段映射：公共字段（原厂料号/厂家/立创料号/封装名/描述/`Value`/单价/库存/供应商）+ 安装方式（`SMT`/`插件`，不确定留空并给出 `CIS_AUTOFILL_INSTALL_UNKNOWN` 警告）+ `PCB_Footprint` 规范化建议 + `Schematic_Part = <默认前缀>\<原厂料号>` + 按映射目录且仅对实际存在列生效的分类参数。
  - 来源/依据：`CisAutofillFieldSource` 含 `origin`（lcsc/internal/boomflow/manual/input）、`basis`（S2/T/I/S4）、`label`、`evidence`、`requiresDatasheetConfirmation`；单价/库存/供应商标记 T 且带 `unix:<查询时点>`；技术参数标记「待规格书确认」；后端只读元数据不落库。
  - 合法性：复用 `fields::validate_column_value`（GBK/长度/枚举/数值）与 `validate_schematic_part`；校验失败的字段跳过并加 `CIS_AUTOFILL_FIELD_REJECTED` 警告；禁止写入 `ID`、生成列、`3D`、`Pspice_Model`、`替代1/2`、`使用场景`、`规格书`、`物料编码`、`Part_Type`。
  - 规格书：只生成路径建议（`\硬件\器件资料库\<NAS目录>\<厂家规范化>\<型号规范化>\<型号规范化>.pdf`），Windows 非法字符替换为 `_`；无 NAS 目录、缺厂家/料号、超 255 或列上限分别返回 `missing_nas_dir`/`missing_identity`/`path_too_long`；不下载、不写入 `规格书` 字段。
  - 缓存与限速：应用数据目录 `cis_db/autofill-cache/` 缓存搜索详情（7 天 TTL），批次内串行查询并间隔 120ms；缓存仅写本地文件，不涉及数据库。
- `Frontend/src-tauri/src/cis_db/fields.rs`：扩展 `infer_install_method` 覆盖 `DO-35/DO-41/DO-201` 等插件封装与中文「贴片/表面贴装/SMT/立贴/卧贴」等贴片描述。
- `Frontend/src-tauri/src/cis_db/mod.rs` 与 `lib.rs`：注册 Tauri 命令 `cis_db_autofill_batch(payload)`；`mod.rs` 中仅 `SELECT` 与本地文件缓存，无写库路径。
- `Frontend/src-tauri/src/cis_db/models.rs`：新增 `CisAutofillBatchPayload`、`CisAutofillFieldSource`、`CisAutofillDatasheetSuggestion`、`CisAutofillCandidate`、`CisAutofillRowResult`、`CisAutofillBatchResponse`。

### 1.2 前端

- `Frontend/src/features/boomflow/types.ts`、`api/cis-db-api.ts`：新增 Phase 3 DTO 与 `cisDbAutofillBatch` 绑定。
- `Frontend/src/features/boomflow/views/cis-db/entry-dialog.tsx`
  - 识别并生成录入行后并行/顺序触发起始批量的自动补全（期间显示查询状态，失败不阻断手工录入）。
  - 状态列与详情徽标：查询中/已匹配/待选择候选/无匹配/查询失败；行头显示自动补全汇总（已匹配/待选择/无匹配/查询失败）。
  - 候选用原生 `RadioGroup` + `ItemGroup`/`Item` 列表展示 LCSC 料号、原厂料号、厂家、精确/近似标记、封装、单价、库存、安装方式与候选警告；人工切换候选时只覆盖非手工来源字段，清空上一候选独有的自动字段，尊重用户已手工修改/清空的字段。
  - 字段级与详情来源区：显示来源与依据（如「立创 · S2 预填」「内部规则 · I 内部规范」「BoomFlow · I 内部规范」「立创 · T 查询时点」）及「待规格书确认」徽标，带证据 title/详情。
  - 规格书区只展示路径建议、长度/上限与提示，明确「本阶段不下载」；`规格书` 字段保持未填。
  - 预览后自动重新建议的 `物料编码`/`Schematic_Part` 同步写入来源标注；查重自动跳过/编辑/移除/清空时同步清理来源元数据。
  - 中英文 `cis-db.json` 同步新增 37 个自动补全文案 key，占位符一致。
- 所有 UI 仅使用 `components/ui` 原生 shadcn 原语（`Alert`、`Badge`、`ItemGroup`/`Item`、`RadioGroup`、`ScrollArea` 等），无 `.cn-*` 覆写、无硬编码控件高度、无原生横向滚动条；通过 `check:ui`。

## 2. 验证结果

### 2.1 Rust 单测

- `cargo test --lib cis_db`：**56 passed / 0 failed / 2 ignored**（Phase 3 完成时计数；Phase 5 加固后合计 87 passed / 2 ignored，2 项为既有实库只读测试，需要环境变量凭据，本次未运行）。
  - Phase 3 新增 11 项：24 表目录覆盖、电阻/连接器映射、安装方式留空警告、规格书路径与超长、GBK/字段校验拒绝、自动选择判定、行结果、component 回退、查询校验、映射目录变换。
- `cargo test --lib lcsc::client::tests`：**4 passed**（新增 2 项：搜索详情属性/描述/规格书保留；device 详情从 `k:v;` 描述解析属性）。
- `cargo check --bins`：通过（仅既有 warning）。

### 2.2 前端门禁

- `npm run check:ui`：Passed（107 files + index.css，0 violations）
- `npx tsc --noEmit`：通过
- `npm run build`：通过（仅既有 chunk size/plugin timing warning）
- `npm run test:footprint-check`：10 passed（含 `footprint-check.json` zh/en locale key 与占位符一致性；`cis-db.json` 的 locale parity 在 Phase 5 新增 `npm run test:cis-locale`，328 keys）

### 2.3 前端 10 条粘贴 mock 联调（无写入）

使用临时 Vite 浏览器 harness（测试后已删除），在 `window.boomflowApi` 内存 mock 上挂载真实 `CisEntryDialog`，粘贴 10 条并走完整「解析 → 编码建议 → 自动补全 → 候选选择 → 查重 → 预览」流程：

| # | 粘贴输入 | 类型 | 结果 |
|---:|---|---|---|
| 1 | `C105579` | 立创料号 | 唯一精确匹配，自动预填公共字段 + 分类参数 + 来源/S2/证据 + 规格书路径建议 |
| 2 | `RC0603FR-0747KL` | MPN | 唯一精确匹配，自动预填 |
| 3 | `ERJ-3EKF1002V` | MPN | 匹配成功；查重命中既有原厂料号，自动跳过并清空物料编码 |
| 4 | `10kΩ 0603 ±1%` | 规格描述 | 2 个近似候选；人工选择第 1 个后回填 |
| 5 | `RC0603FR-0710KL` | MPN | 2 个精确候选同 MPN 不同厂家；人工切换第 2 个（UNI-ROYAL 厚声），字段/来源/规格书路径随候选更新 |
| 6 | `AC0603FR-0710KL` | MPN | 匹配成功；安装方式不确定留空并显示警告，规格书仅建议 |
| 7 | `4.7kΩ 0402 5%` | 规格描述 | 2 个近似候选；人工选择第 1 个 |
| 8 | `NO_SUCH_MPN_XYZ` | MPN | 无匹配，保留手工填写空间并人工跳过 |
| 9 | `C999999` | 立创料号 | 查询失败（单行错误不阻断整批），显示错误消息并人工跳过 |
| 10 | `RC0402FR-0710KL` | MPN | 唯一精确匹配，自动预填 |

联调断言：

- 自动补全汇总：已匹配 5 条、待选择 3 条、无匹配 1 条、查询失败 1 条；共 10 条查询。
- 详情如行 5：来源区列出 `原厂料号`（立创 · S2 预填）、`Part_Type`（内部规则 · I）、`物料编码`（内部规则 · I）、`PCB_Footprint`（BoomFlow · I）等，技术参数带「待规格书确认」。
- 规格书建议区展示路径、长度 `71 / 255` 字符与说明；`规格书` 输入保持为空（未下载、未写入）。
- 人工选择候选后预览通过：待写入 7 条（跳过 3 条：自动跳过 1 + 人工跳过 2）；预览为缺失的 物料编码 重新分配 `2-1-0004` 等并标注来源；`校验通过`、`确认写入 7 条` 按钮启用。
- `cisDbCommitEntries` mock 调用计数保持 **0**；未调用任何写库/提交命令；未连接数据库。
- 浏览器控制台无运行时错误；`规格书` 未提前填值；安装方式留空行正确保留空白与警告。

## 3. 未做/边界（交 Phase 4/后续）

1. 真实 NAS 下载、`%PDF` 校验、本地临时区归档与 `规格书` 字段写入属 Phase 4，本阶段未实现。
2. 本地封装库扫描、复用匹配与确认属 Phase 4；本阶段 `PCB_Footprint` 仅给出规范化建议值，未校验本地库是否存在同名封装。
3. 本次验证为离线 Rust 单测 + 浏览器 mock 联调，未执行真实 LCSC 网络批量查询与真实 Tauri 桌面端 10 条联调；真实数据库写入仍需任务 0 的受限账号授权。
4. 分类参数映射目录为首版（版本 `2026-12-22.1`），后续可按真实 LCSC 属性样本扩充别名与变换；未匹配/不确定属性留空且标注待规格书确认。
5. 未修改只读副本、源数据库表结构、账号与任何历史数据；仅删除本地 Cargo 可再生的 `target/debug/incremental` 构建缓存以释放磁盘空间。
