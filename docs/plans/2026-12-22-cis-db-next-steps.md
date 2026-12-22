# CIS 元件库录入后续任务计划

- 日期：2026-12-22
- 适用基线：`docs/plans/2026-12-21-cis-db-design.md`（Phase 0–4 已实现首版，10 条不同类型物料实库只读模拟通过，真实 INSERT 未执行）
- 当前状态：CIS 数据库录入的只读浏览、连接配置/DPAPI、批量粘贴解析、输入类型识别、物料编码建议、字段校验、单表查重、预览与 INSERT-only 事务代码已完成；**Phase 3 立创/EasyEDA 自动补全已实现（2026-12-22，详见 `2026-12-22-cis-db-phase3-autofill.md`）**；**Phase 4 规格书归档与本地封装复用首版已实现（2026-12-22，离线单测 + mock 联调，详见 `2026-12-22-cis-db-phase4-datasheet-footprint.md`；真实 NAS/LCSC 网络探针与桌面端验证待授权）**；**CIS-5 当前浏览/筛选结果导出 CSV/xlsx 已实现（2026-12-22，后端全量筛选导出 + 前端导出菜单，离线单测 + 浏览器 mock 联调）**；**Phase 5 离线验收加固已完成（2026-12-22，修复审查问题、87 项 CIS 单测、locale/contract 自动化测试与浏览器 mock 复验，见 `2026-12-22-cis-db-phase5-hardening.md`）**；`cargo test --lib cis_db` **87 passed / 2 ignored**，2 项忽略式实库只读测试（`probe_live_read_only_database`、`simulate_ten_new_components_live`）需凭据环境变量，真实 INSERT、真实 NAS/LCSC 与桌面端联调仍未执行（待授权）。

## 1. 优先级总览

| 顺序 | 任务 | 前置条件 | 核心产出 | 验收标准 |
|---:|---|---|---|---|
| 0（优先） | 受限账号真实写入验收 | 用户提供单独的 `SELECT + INSERT` 账号并明确授权 | 真实 INSERT 验收记录与问题修复 | 1 条/10 条写入、唯一键 1062、中文 GBK、事务回滚、只读拒绝均通过 |
| 1（已完成） | Phase 3 立创/EasyEDA 自动补全 | 可调用现有立创客户端；无写库权限也可开发 | 粘贴型号后的公共字段/分类参数自动预填与候选选择 | 10 条粘贴联调达到 1.6 字段规则，来源/依据可见（2026-12-22 完成，离线单测 + mock 联调） |
| 2（首版已完成） | Phase 4 规格书归档与已有封装复用 | Phase 3 完成；真实 NAS/本地封装库/LCSC 探针待授权 | 提交时规格书下载/校验/归档；封装索引匹配复用；应用侧存储设置 | 离线单测与 mock 联调通过（2026-12-22）；真实 NAS/LCSC 小样本与桌面端验证待补测 |
| 3（已完成） | CIS-5 当前浏览/筛选结果导出 CSV/xlsx | 只读浏览基础（无需写库） | 后端全量筛选导出命令；前端 CSV/xlsx 导出菜单并复用 `bom-export.ts` | Rust/前端单测、门禁与浏览器 mock 联调通过（2026-12-22）；真实库导出与桌面端保存对话框待补测 |
| 4（离线已完成，真实环境待授权） | Phase 5 验收加固 | Phase 0–4 及导出完成 | CIS-1~CIS-8 离线验收加固、UI/空态/窄屏/6 主题检查、locale/contract 测试、只读审查问题修复、文档收口 | 离线全部门禁与浏览器 mock 复验通过（2026-12-22，见 `2026-12-22-cis-db-phase5-hardening.md`）；真实写库/NAS/LCSC/桌面端验证待用户授权 |

## 2. 任务 0：受限账号真实写入验收（当前首要缺口）

### 2.1 前置条件

- 由用户在 MariaDB 侧准备**独立的受限写账号**：仅授予 `SELECT + INSERT`，不授予 `UPDATE`、`DELETE`、`DDL` 权限；不得使用高权限账号。
- 用户明确授权执行真实写入测试，并确认使用哪些受控记录/分类表；本次实现不自动创建写账号或测试数据。
- 应用内新增/修改对应连接配置并关闭“只读模式”；连接密码仅通过现有 DPAPI 机制保存，不进代码、日志或文档。

### 2.2 验收步骤

1. **账号权限验证**：连接测试确认 `SHOW GRANTS` 仅含 `SELECT`、`INSERT`，`can_insert=true`、`can_update=false`、`can_delete=false`；只读配置仍被命令层拒绝。
2. **单条写入**：选一张分类表写入 1 条新记录（含中文、`Ω`/`℃`/`±` 等 GBK 字符），验证自增 `ID`、字段值原样落库、默认占位字符串与 SQL NULL 的差异、编码正确。
3. **批量 10 条写入**：同一分类表一次写入 10 条新记录，验证自动物料编码连续递增、事务一次提交、返回逐行 ID、跳过的行不占用流水。
4. **唯一键与错误映射**：分别触发重复 `物料编码`、重复 `(原厂料号, 厂家)`，验证数据库唯一键错误映射为可读 `CIS_DB_DUPLICATE_KEY`/1062 提示；验证同批内重复行的应用层拦截。
5. **事务回滚**：构造一行成功、一行触发数据库错误（在授权范围内）或唯一键冲突，确认整批回滚、无部分写入。
6. **超限与只读**：11 条请求被 Rust 命令层拒绝；只读 profile 调用写命令被拒绝。
7. **数据复核与留档**：对比数据库实际行值与预览字段；将验收结果补充到设计文档/模拟报告；确认测试记录处理方式符合用户要求（仅 INSERT 账号无法删除，需在授权前约定记录留存或后续由管理员清理）。

### 2.3 风险与注意事项

- 因为账号无 `UPDATE/DELETE`，测试记录写入后不能由应用清理，必须先确认测试数据策略。
- 真实写入前确认 `sql_mode`、字符集与 `COLUMNS` 元数据仍与只读阶段一致；若 `电压保护.Part_Type` 等列类型变化，按 `information_schema` 动态结果为准。
- 若用户暂不提供写账号，本阶段保持挂起，不阻塞 Phase 3 开发。

## 3. 任务 1：Phase 3 立创/EasyEDA 自动补全（已完成，无写库）

- **状态**：2026-12-22 已实现并通过 Rust 单测（Phase 3 完成时 `cis_db` 56 passed / 2 ignored；Phase 5 加固后合计 87 passed / 2 ignored；`lcsc::client` 4 passed）、前端门禁（`check:ui`、`tsc --noEmit`、`npm run build`）、中英文 locale 一致性测试及 10 条粘贴 mock 联调（无写入；`commit` 调用计数 0）。
- **实现摘要**：新增 `cis_db_autofill_batch` 命令、`autofill.rs`、`autofill_catalog.rs`（映射目录版本 `2026-12-22.1`，覆盖 24 表）；`lcsc/client.rs` 搜索保留原始属性；前端录入对话框接入自动补全状态、候选单选列表、来源/依据徽标、规格书路径建议（不下载、不写字段）、候选切换与手工字段保护。详见 `2026-12-22-cis-db-phase3-autofill.md`。
- **数据源接入**：复用 `Frontend/src-tauri/src/lcsc/client.rs`、`parser_std.rs`、`fixer.rs`、`generator.rs` 的搜索与元件数据获取能力；为 CIS 增加后端命令，不修改 Go 桥和 Capture/Allegro 链路。
- **输入路由**：立创料号（`C`+数字）走立创料号定位；MPN 走精确匹配检索；规格描述不直接写入 `原厂料号`，只展示候选并等待用户确认。
- **候选与精确匹配**：唯一精确匹配自动填入公共字段；多候选/无结果提供人工选择或手工填写；记录 `厂家`、`原厂料号`、`立创料号`、`封装名`、`描述`、`Value`、`单价`、`库存`、`安装方式`（`SMT`/`插件`，不确定留空）等，并在界面标注来源/依据。
- **分类专有参数**：仅映射明确对应字段；无法确认的参数留空，不猜测；覆盖 24 张表的主要属性列。
- **`Schematic_Part` 与查重**：按 `<默认库路径前缀>\<原厂料号>` 预填（如 `IC\...`、`TVS\...`、`ESD\...`），同表重复时提示修改；仍允许人工修改。
- **`规格书` 与封装字段**：Phase 3 只给出建议/占位，不提前下载；`PCB_Footprint` 建议值按 1.6.5/1.6.6 规则生成或复用。
- **验收**：10 条粘贴联调（无写入），识别/匹配/候选/回填/来源标注/查重/`安装方式`/`Schematic_Part` 符合 1.6；新增 Rust 单测与前端 mock 联调；通过 `check:ui`、`tsc --noEmit`、`npm run build`。

## 4. 任务 2：Phase 4 规格书归档与已有封装复用（首版已完成，待真实环境补测）

- **状态**：2026-12-22 已实现首版并通过 Rust 单测（Phase 4 完成时 `cis_db` 72 passed / 2 ignored；Phase 5 加固后合计 87 passed / 2 ignored；`lcsc::client` 4 passed）、`cargo check --bins`、前端门禁（`check:ui`、`tsc --noEmit`、`npm run build`）、10 项 locale 一致性测试及 Phase 4 浏览器 mock 联调；**未向真实共享 NAS 写入、未执行真实 LCSC 下载小样本、未执行真实数据库 INSERT**。详见 `2026-12-22-cis-db-phase4-datasheet-footprint.md`；Phase 5 加固（非法料号拦截、原子归档暂存、bundle 封装链/缓存时间、跨目录封装多候选等）见 `2026-12-22-cis-db-phase5-hardening.md`。
- **实现摘要**：新增 `cis_db/datasheet.rs`、`cis_db/footprint_index.rs`、`cis_db/settings.rs`，Tauri 命令 `cis_db_get_storage_settings`/`cis_db_save_storage_settings`；`footprint_hub.rs` 提供 CIS 只读封装库检测/扫描，`autofill.rs` 接入本地封装匹配与提交时 URL 解析，`entry.rs` 预览返回 `datasheetPlan`、提交时归档规格书并返回 `datasheetResults`；前端新增存储设置对话框，并在录入对话框展示/采用本地封装候选、预览规格书计划、展示提交归档结果。
- **规格书路径**：按 1.6.4 构造相对路径 `\硬件\器件资料库\<NAS目录>\<厂家>\<型号文件夹>\<原厂料号>.pdf`；型号文件夹/PDF 文件名统一取规范化后的 `原厂料号`，`厂家`/`原厂料号` 仅路径片段替换 Windows 非法字符（数据库字段保存原文）；超过 `varchar(255)` 提示人工简化，不截断。
- **下载与归档**：提交时才下载到本地临时区，校验 `%PDF` 后归档 NAS，固定命名 `原厂料号.pdf`；目标已有有效 PDF 时复用且不覆盖；下载/归档失败、无渠道或 NAS 不可用时留空并提示人工补充，不阻断保存；任务结束清理临时区；预览/自动补全不下载。应用侧存储设置默认 NAS 根 `\\192.168.10.100\仪器研发部\研发资料类`。
- **已有封装复用（1.6.6）**：只读扫描本地 `.dra/.psm` 名称并复用 Footprint Hub 缓存 `pin_count`（不启动 Allegro、不创建或修改封装文件）；精确同名优先复用；规范化别名 + 引脚数确认一致后复用；多候选/无缓存几何列出候选由用户确认；同名不同几何禁止覆盖并生成区分新名称（如 `SOT-23_3P`）并提示；未配置本地封装库时提示「无法校验已有封装」并仅给 BoomFlow 生成建议值；CIS 本身不创建 `.dra/.psm`。
- **待补测/未做**：真实 NAS 可达性/权限/写入探测、真实 LCSC 下载链接抽样与 `%PDF` 校验、桌面端实际提交联调（需用户授权）；当前浏览/筛选结果导出已由 CIS-5 导出任务实现（整表导入仍不在一期范围）。

## 5. 任务 3（已完成）：CIS-5 当前浏览/筛选结果导出 CSV/xlsx

- **状态**：2026-12-22 已实现并通过离线验证；**只读 SELECT，不产生任何数据库写入**。真实库大表导出与桌面端 Tauri 保存对话框尚未执行，待 Phase 5 在授权只读连接上补测。
- **后端**：`browse.rs` 抽取排序/方向/搜索条件构造公共逻辑，新增 `export_table`：复用当前表的动态列、排序列/方向白名单、全列 `CAST AS CHAR LIKE` 搜索与 GBK 预校验，不分页返回全部筛选结果；单次上限 50000 条，超过时返回 `CIS_DB_EXPORT_TOO_LARGE`（提示缩小搜索条件），不静默截断。新增 `CisExportTablePayload`/`CisExportTableResponse` 与 Tauri 命令 `cis_db_export_table` 并注册；新增 `browse.rs` 4 项单测。
- **前端**：新增 `views/cis-db/cis-db-export.ts`，复用 `lib/bom-export.ts` 的 `buildCsvContent`（UTF-8 BOM + RFC4180 转义）与 `buildXlsxBytes`（零依赖 OpenXML ZIP）；生成文件名 `cis_<表名>_<YYYYMMDD_HHmmss>.<csv|xlsx>` 并净化非法路径字符；Tauri 下用 `@tauri-apps/plugin-dialog` 的 `save` 选择路径后调用 `coreApi.writeTextFile`/新增的 `coreApi.writeBinaryFile`（`write_binary_file`），浏览器下用 Blob 下载。`browse-panel.tsx` 工具栏新增导出 DropdownMenu（全部筛选条数、CSV/Excel 项），`cis-db-view.tsx` 以当前 `appliedSearch`/`sortBy`/`sortDir` 调用 `cisDbExportTable` 并显示成功/错误提示；中英文 `cis-db.json` 文案同步。
- **验证**：CIS-5 完成时 `cargo test --lib cis_db` 76 passed / 2 ignored（Phase 5 加固后合计 87 passed / 2 ignored）；`cargo check --bins`；`npm run check:ui`（108 files，0 violations）、`npx tsc --noEmit`、`npm run build`；`npm run test:cis-export` 4 passed（导出矩阵、文件名净化、CSV BOM/转义、xlsx ZIP）；`npm run test:footprint-check` 10 passed（含 `footprint-check.json` locale parity）；浏览器 mock 联调验证导出菜单条数、CSV 字节 BOM/换行/转义、筛选+排序参数、xlsx 过滤内容、超限错误提示、400px 窄屏无横向溢出和控制台无错误。
- **边界**：整表文件导入仍不在一期范围；跨分类合并导出未实现（当前仅当前表当前筛选结果）；真实数据库导出性能/上限与桌面端保存对话框待补测。

## 6. 任务 4：Phase 5 验收加固（离线已完成，真实环境待授权）

- **状态**：2026-12-22 完成离线验收加固；**未连接数据库、未执行真实 INSERT、未访问共享 NAS、未调用真实 LCSC 网络**。详见 `2026-12-22-cis-db-phase5-hardening.md`。
- **逐项验收 CIS-1 ~ CIS-8（离线）**：
  - CIS-1 连接配置/DPAPI/测试连接：权限解析改为按 `SHOW GRANTS` 的库/表作用域统计，仅全局或当前库授权计入，跨库 `INSERT` 不再误报；测试连接加入请求序号防切换配置竞态；保存/删除期间配置对话框阻止关闭。
  - CIS-2 分类/浏览：24 张分类表白名单服务端强制过滤（排除 `物料编码分类`/`tmpprts` 等）；列内省新增 `COLUMN_COMMENT` 并在表头 `title` 与字段说明展示；分类面板展示并支持搜索 `备注`；表头排序默认 `ID` 大小写不敏感并返回真实列名；GBK/LIKE 转义及 50000 条导出上限保留。
  - CIS-3/5/7 录入/保存：安装方式模板默认占位清空并提示人工确认，历史同义词归一、非法值仍拦截；`规格书` 占位料号不调用归档器；提交临时区按 UUID 隔离；仅 INSERT、≤10 条、单事务回滚、只读拒绝等既有测试保持通过。
  - CIS-4 编码建议/备注：分类备注在分类面板展示搜索，录入对话框既有 `classificationWarningTitle`/共用前缀提示保留。
  - CIS-6 自动补全：bundle `search_meta` 仅接受精确料号、封装链对齐生成器（`packageDetail/title` → `c_para.package` → `meta.package_name`，`PKG_`/`FP_` 兜底）、立创料号搜索与 bundle 容错互补、搜索缓存与 bundle 使用原始查询时间戳；逐行返回进度事件并在前端实时刷新行状态与 `completed/total`；任意自动补全字段手动清空后切换候选不再被回填；来源标签全量本地化。
  - CIS-8 安全：24 张表白名单、只允许 INSERT、单次 ≤10、GBK 严格预校验、占位料号拦截、原子归档、路径片段净化与 Windows 保留名处理继续保持通过；导出 CSV 公式注入与 `write_binary_file` 大文件性能列入残余风险。
- **自动化与浏览器复验**：`cis_db` **87 passed / 2 ignored**、`lcsc::client` 4 passed、`cargo check --bins`；`check:ui` 0 violations、`tsc --noEmit`、`build`；`test:cis-export` 4、`test:cis-locale` 328 keys、`test:cis-contract` 16 commands、`test:footprint-check` 10。浏览器 mock 24 组合主题/明暗/宽度矩阵及最终专项 harness（进度、清空保护、安装提示、备注/注释、英文来源）通过；临时 harness/launch 配置与服务已清理/停止。
- **文档收口**：更新设计文档、Phase 3/4 报告测试计数说明、本任务计划，并新增 `2026-12-22-cis-db-phase5-hardening.md` 记录残余风险与待授权真实环境清单。

## 7. 待用户确认事项

1. 是否提供仅 `SELECT + INSERT` 的受限写账号并授权真实写入验收；受控测试记录的分类表与留存/清理方式。
2. ~~是否先并行启动 Phase 3~~（已于 2026-12-22 启动并完成，仅离线单测与浏览器 mock 联调，无写库）。
3. ~~Phase 4 的 NAS 访问方式/凭据，以及本地封装库目录位置~~：首版已在应用侧「存储设置」提供默认 NAS 根目录与 DRA/PSM 目录配置，并支持回退 Footprint Hub 本地配置/Cadence 环境探测；真实 NAS 写入与真实 LCSC 下载探针待用户授权。当前筛选结果导出已实现；如需要跨分类合并导出为单张文件，另行确认。

## 8. 每次变更后的门禁

```pwsh
Set-Location Frontend
npm run check:ui
npx tsc --noEmit
npm run build
npm run test:cis-export
npm run test:cis-locale
npm run test:cis-contract
npm run test:footprint-check
cargo test --manifest-path src-tauri/Cargo.toml --lib cis_db
```

涉及实库只读验证时，使用环境变量提供只读账号密码，不把密码写入仓库/文档/测试代码；真实 INSERT 仅在任务 0 授权后执行。真实 NAS/LCSC 探针同样需用户明确授权后进行，不向共享 NAS 写入未授权内容。
