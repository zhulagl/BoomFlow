# CIS 元件库数据库录入（capture-cis-db）技术方案与开发计划

- 日期：2026-12-21
- 状态：Phase 0/1 只读基础与 10 条不同类型物料模拟新建测试已通过；Phase 2 录入校验、物料编码建议、单表查重、INSERT-only 事务写入与前端批量录入已实现并通过本地单测/前端 mock 联调（2026-12-21）。2026-12-21 修复实库 `COLUMN_DEFAULT` 阻塞项及审查确认的 P1 主要项，并通过实库只读探针/本地自动门禁复验；同日使用当前 Phase 2 流程对 10 条不同类型物料完成实库只读模拟与逐字段人工复核（见 `docs/plans/2026-12-21-cis-db-simulation-10-entries.md`，10/10 通过，无新增阻塞/主要代码缺陷）。2026-12-22 完成 Phase 3 立创/EasyEDA 自动补全（`docs/plans/2026-12-22-cis-db-phase3-autofill.md`）、Phase 4 规格书归档/本地封装复用首版（`docs/plans/2026-12-22-cis-db-phase4-datasheet-footprint.md`）以及 CIS-5 当前浏览/筛选结果导出 CSV/xlsx（后端全量筛选导出命令 + 前端导出菜单，复用 `bom-export.ts`）；真实数据库 INSERT 仍未执行，待单独受限写账号与用户明确授权后验收；同日完成 Phase 5 离线验收加固（审查问题修复、`cis_db` 87 passed / 2 ignored、locale/contract 测试与浏览器 mock 复验，见 `docs/plans/2026-12-22-cis-db-phase5-hardening.md`），真实 NAS/LCSC/桌面端与写库验收待授权
- 后续任务计划：`docs/plans/2026-12-22-cis-db-next-steps.md`
- 需求基线：`docs/plans/2026-12-19-five-features-requirements.md` 第 1 章（CIS-1 ~ CIS-8、1.5 标准依据、1.6 字段填写规则）
- 数据安全前提：**本次实现仍未写入 cadencelib**（不建写账号/测试数据）；写入相关代码只完成本地单测/mock 联调，真实 INSERT 验证须等单独的仅 `SELECT + INSERT` 权限账号并由用户明确许可。不修改数据库结构。

## 1. 结论

- **技术路线**：沿用现有 Tauri v2 + React 19 + TypeScript + shadcn/ui 垂直切片；Rust 后端**直连 MariaDB**，不经过 Go 桥、不依赖 Capture/Allegro 运行（`requiresBridge: none`）。
- **核心技术选型**：
  - Rust MySQL 驱动：`mysql = "28.0.4"`（纯 Rust、同步客户端，`default-features = false`，features `minimal-rust` + `derive` + `buffer-pool`；SSL 后续按需启用 `rustls-tls-ring`）。
  - GBK 严格校验：`encoding_rs = "0.8"`（`validate_gbk_text` 在应用层拦截不可编码字符）。
  - 密码保护：沿用 `custom_skill.rs` 的 Windows DPAPI 模式（`CryptProtectData` / `CryptUnprotectData`），不写 `settings.json`、不回传前端、不写日志。
  - 配置文件：`portable::app_data_dir(app)/cis_db/profiles.json`；密码文件按 profile 单独保存为 `cis_db/secrets/<profileId>.dpapi`。
- **开发顺序**：Phase 0 技术探针 → Phase 1 连接/配置/分类/只读浏览 → Phase 2 录入校验与 INSERT → Phase 3 立创自动补全 → Phase 4 规格书下载归档与已有封装索引 → Phase 5 验收加固。

## 2. 现有可复用设施

| 能力 | 复用位置 | 说明 |
|---|---|---|
| 工具注册与懒加载路由 | `Frontend/src/features/boomflow/tools/definitions.ts` → `views/*` | 新增 `capture-cis-db` 工具定义，`category: "capture"`、`requiresBridge: "none"` |
| 前端 API 封装 | `Frontend/src/features/boomflow/api/transport.ts`（`bindApiMethod`） | 新增 `cis-db-api.ts`，Tauri command 名称一一对应 |
| Rust 命令组织 | `Frontend/src-tauri/src/lib.rs` + `commands/` / 独立 domain 模块 | 新增 `mod cis_db;`，`generate_handler!` 注册；`util::run_blocking_command` 包裹同步 DB 调用 |
| 错误结构 | `error.rs` 的 `CommandError { code, message, detail }`、`CommandResult<T>` | CIS 错误统一 `CIS_DB_*` 错误码，写入错误直接呈现用户 |
| 数据目录 | `portable::app_data_dir(app)` | profiles 与 DPAPI 密钥统一存放，兼容便携模式 |
| DPAPI | `cis_db/dpapi.rs`（沿用 `custom_skill.rs` 的 `win_dpapi` 模式） | 独立模块实现同一 FFI，保持相同安全语义 |
| 立创数据获取 | `lcsc/client.rs`、`parser_std.rs`、`fixer.rs`、`generator.rs` | Phase 3/4 复用搜索、候选匹配、`download_datasheet_pdf_to_path`、封装/符号生成结果 |
| 封装别名 | `Frontend/src/features/boomflow/data/package-templates.ts` | 1.6.6 封装复用的规范化别名参考（后续迁移/复用同一逻辑） |
| UI 规范 | `AGENTS.md` + `Frontend/scripts/check-ui-standards.cjs` | 仅用官方 shadcn 原语；改前端必须过 `check:ui`、`tsc --noEmit`、`npm run build` |

## 3. 后端设计

### 3.1 模块布局（`Frontend/src-tauri/src/cis_db/`）

| 文件 | 职责 |
|---|---|
| `mod.rs` | 模块声明、Tauri 命令入口（`parse_payload` / `run_blocking_command`）、忽略式实库只读探针测试 |
| `models.rs` | DTO：`CisProfile`、`CisProfileInfo`、`CisConnectionInfo`、`CisClassificationRow`、`CisColumnMeta`、`CisTableQueryResponse`、`CisExportTablePayload`/`CisExportTableResponse` 及 Phase 2 解析/建议/查重/预览/提交结构，`serde(rename_all = "camelCase")` |
| `profiles.rs` | `profiles.json` CRUD（原子写 + 备份回滚）、profile 校验、DPAPI 密码存取、非敏感摘要列表 |
| `dpapi.rs` | Windows DPAPI `protect` / `unprotect`（`CryptProtectData` / `CryptUnprotectData`） |
| `db.rs` | 连接创建（8s 连接超时、30s 读写超时）、`SET NAMES utf8mb4`、MySQL 错误码映射、`test_connection`（版本/用户/权限检测） |
| `encoding.rs` | 字符集名规范化、按 collation 识别字符集、`validate_gbk_text` 严格 GBK 预校验、MySQL 值转文本/整数 |
| `schema.rs` | `information_schema` 内省（表、列、类型、长度、可空、解码后的默认值、枚举选项、字符集）；24 张分类表白名单；`物料编码分类` 与 `tmpprts` 排除 |
| `classification.rs` | 读取 `物料编码分类`（连接 utf8mb4 透明转换当前 utf8mb4 及未来 GBK 表），按真实表名匹配 `actual_table`；`load_classification_by_id` 用于录入上下文定位分类行 |
| `browse.rs` | 安全分页浏览与全量导出：动态列、排序列/方向白名单、全列 `CAST AS CHAR LIKE` 参数搜索、反引号引用、页大小上限 100；`export_table` 复用相同搜索/排序/GBK 预校验，最多 50000 条，超限返回 `CIS_DB_EXPORT_TOO_LARGE` 不静默截断 |
| `material_code.rs` | Phase 2：物料编码建议（`DD.DD.DD.NNNN`、前缀最大流水 + 1、同批行序递增/跳过手工码与跳过行、9999 边界） |
| `fields.rs` | Phase 2：字段规则：`Part_Type` 枚举/非空约束、`安装方式` 历史写法规范化、24 表 `Schematic_Part` 默认前缀与格式校验、GBK/长度/枚举/数值校验、`规格书` 255 字符提示 |
| `entry.rs` | Phase 2：录入上下文加载、行级校验与默认值填充、单表查重、预览、INSERT-only SQL 构造、单事务批量写入（硬上限 10）、回滚与错误呈现 |
| `model_input.rs` | Phase 2：型号输入分隔/去空白/去重/上限识别，区分 `mpn`、`lcsc_code`、`spec_description`（规格描述不写入原厂料号） |
| `autofill.rs` | Phase 3/4（已实现）：立创搜索/精确匹配/候选、字段预填与来源/依据标注、规格书路径建议、本地封装匹配接入、提交时规格书 URL 解析、本地搜索缓存 |
| `autofill_catalog.rs` | Phase 3（已实现）：版本化参数映射目录（`2026-12-22.1`，覆盖 24 表） |
| `datasheet.rs` | Phase 4（已实现）：规格书路径构造与片段净化、列校验/长度计划、`%PDF` 校验、临时区下载归档、目标有效 PDF 复用不覆盖、失败留空提示、临时区清理、NAS 路径拼接 |
| `footprint_index.rs` | Phase 4（已实现）：本地封装库索引适配、名称规范化与别名组（镜像 `package-templates.ts`）、精确/别名/引脚数匹配、同名冲突区分名称、多候选人工确认、封装库目录加载 |
| `settings.rs` | Phase 4（已实现）：应用侧 `storage-settings.json` 读写（NAS 根目录 + DRA/PSM 目录 + 是否递归）与路径校验 |

### 3.2 数据库访问不变量

1. **表/列白名单**：可写表只允许来自 `information_schema` 的 24 张分类表；`物料编码分类` 只读；`tmpprts` 不展示、不查询、不写入。表名与列名只用内省得到的真实名称并用反引号引用，不接受前端任意标识符拼接。
2. **SQL 仅两类**：读取 `SELECT`（含 `COUNT`）、写入 `INSERT`；事务控制仅 `START TRANSACTION` / `COMMIT` / `ROLLBACK`；Rust 代码中不出现面向业务表的 `UPDATE` / `DELETE` / DDL 语句或命令；`INSERT` 列清单不包含 `ID` 与生成列。
3. **参数化**：所有值使用参数绑定，不拼接字面量；`ORDER BY` 列名、`LIKE` 列名来自内省白名单。
4. **严格 GBK（Phase 1 已按实际驱动约束落地）**：
   - `mysql` crate 的 SQL 接口只接受 UTF-8 文本；若使用 `SET NAMES gbk`，含中文表名/列名（如 `二极管`.`原厂料号`）的 UTF-8 SQL 会被服务器按 GBK 误解析。因此连接固定 `SET NAMES utf8mb4`，SQL 与参数以 UTF-8 发送，由 MariaDB 按目标列字符集无损转换写入 `gbk_chinese_ci` 列，读取时转回 UTF-8。
   - 对 24 张 GBK 分类表，写入与中文搜索前统一调用 `encoding::validate_gbk_text`（`encoding_rs::GBK`）严格校验；不可编码字符（如 emoji、生僻 Unicode）直接返回 `CIS_DB_GBK_ENCODE_FAILED` 与中文行级错误，不依赖服务器转码兜底。
   - `物料编码分类` 当前 utf8mb4 只读；表字符集通过 `information_schema` + `charset_from_collation` 动态检测，后续所有表统一为 GBK 时连接与读取逻辑无需改动。
   - 需求文档中“写入连接使用 charset=gbk”的早期表述已按上述驱动约束同步为“`SET NAMES utf8mb4` 传输 + 应用层严格 GBK 预校验 + 落库 GBK 列”，数据库存储字符集要求不变。
5. **事务与上限**：批量写入单事务、全有或全无；Rust 命令层与前端双重校验单次 ≤ 10 条；失败回滚并直接展示可读错误（含 1062 等）。
6. **只读默认**：profile 默认 `readOnly = true`；只读状态与只读数据库账号双重拦截写命令；写命令必须 profile 显式关闭只读。
7. **密码安全**：DPAPI 仅本机当前用户可解；列表/详情接口只返回 `hasPassword` 布尔值；日志与错误中不输出密码。
8. **连接健壮性**：连接、读写设置超时；网络/权限失败返回明确错误码；不因单次查询失败崩溃或自动重试写操作。

### 3.3 Tauri 命令面（Phase 1–4 及 CIS-5 导出已注册）

Phase 1（只读，已注册于 `lib.rs`）：
- `cis_db_list_profiles()` → `CisProfileInfo[]`（profile 字段 + `hasPassword`，不返回密码）
- `cis_db_save_profile(payload: { profile, password? })` → 保存/更新配置与 DPAPI 密码（新建省略 id 由后端生成 UUID；编辑时 `password` 省略表示保留原密码，空字符串表示清除）
- `cis_db_delete_profile(payload: { id })` → 删除配置与加密密码
- `cis_db_test_connection(payload: { profileId, password? })` → 服务器版本、当前用户、数据库、库字符集、`SHOW GRANTS` 与 INSERT/UPDATE/DELETE 权限布尔值
- `cis_db_get_classification_tree(payload: { profileId })` → `{ rows, tables }`（分类行含大类/小类/物料名称/表名/实际表名/编码前缀/NAS目录/备注；tables 为允许访问的分类表列表与字符集）
- `cis_db_list_table_columns(payload: { profileId, table })` → `{ table, charset, columns }`
- `cis_db_query_table(payload: { profileId, table, page?, pageSize?, search?, sortBy?, sortDir? })` → `{ table, charset, columns, rows, total, page, pageSize }`
- `cis_db_export_table(payload: { profileId, table, search?, sortBy?, sortDir? })` → `{ table, charset, columns, rows, total }`（CIS-5：只读 `SELECT`，按当前搜索与排序返回全部筛选结果，不分页；最多 50000 条，超限返回 `CIS_DB_EXPORT_TOO_LARGE` 提示缩小搜索条件，不静默截断；GBK 表搜索先做 `validate_gbk_text` 预校验）

Phase 2（已注册于 `lib.rs`；仍受只读开关与账号权限约束）：
- `cis_db_parse_model_input({ text })` → 去重/上限识别结果 `{ tokens, tokenCount, uniqueCount, duplicateCount, limit, exceedsLimit }`
- `cis_db_suggest_material_codes({ profileId, table, classificationId, count })` → 编码前缀、Part_Type/库路径前缀建议、分类提示与逐行物料编码建议（超 9999 返回 null 并提示人工填写）
- `cis_db_check_duplicates({ profileId, table, rows })` → 单表查重（原厂料号、原厂料号+厂家、物料编码、Schematic_Part 与批内重复）
- `cis_db_preview_entries({ profileId, table, classificationId, rows })` → 行级字段规范化/默认值预填/校验错误/警告/查重/建议跳过与 `canCommit`
- `cis_db_commit_entries({ profileId, table, classificationId, rows })` → 只读 profile 直接拒绝；再次校验后单事务 INSERT（≤10），任意行失败整批回滚；返回逐行 ID 与写入/跳过数量

Phase 3（已注册于 `lib.rs`；只读 SELECT + 本地 LCSC 查询/缓存，不写库）：
- `cis_db_autofill_batch(payload: { profileId, table, classificationId, queries, footprintConfig? })` → 逐行输入类型、状态（`matched`/`needs_selection`/`no_match`/`error`）、候选列表、自动选中候选、预填字段与来源依据、规格书路径建议、`footprintMatch` 本地封装复用状态与警告；映射目录版本 `2026-12-22.1`。

Phase 4（已注册于 `lib.rs`；规格书仅在 `cis_db_commit_entries` 时下载归档，预览/自动补全不联网取 PDF；不写库时仍无任何 DB 写入路径）：
- `cis_db_preview_entries` 返回每行 `datasheetPlan`（纯规划：`ready`/`manual_kept`/`missing_nas_dir`/`missing_identity`/`path_too_long`/`invalid_path`，不下载、不写 NAS、不修改字段）。
- `cis_db_commit_entries` 校验通过后在事务前逐行处理规格书：`manual_kept` 原样保留；`ready` 先检查目标有效 PDF 直接复用、否则按 `立创料号` 解析下载链接 → 临时区下载 → `%PDF` 校验 → NAS 归档（固定 `<原厂料号>.pdf`）；无渠道/下载失败/归档失败/NAS 不可用/路径问题均将 `规格书` 留空（可空 NULL、非空空串）并返回 `datasheetResults` 提示「人工补充规格书」，不阻断 INSERT；任务结束清理临时区。
- `cis_db_get_storage_settings()` / `cis_db_save_storage_settings(payload: CisStorageSettings)` → 读写应用侧 NAS 根目录（默认 `\\192.168.10.100\仪器研发部\研发资料类`）与 DRA/PSM 封装库目录，不写数据库。
- 本地封装复用：`cis_db_autofill_batch` 读取已保存设置 > 前端 `footprintConfig`（来自 Footprint Hub 本地配置）> 后端 Cadence 环境自动探测；只读扫描 `.dra/.psm` 名称并复用 Footprint Hub 缓存中的 `pin_count`，不启动 Allegro、不写封装库。

统一约定：payload 以 `serde_json::Value` 接收（沿用现有命令风格），返回结构 `camelCase`；错误码前缀 `CIS_DB_`。

## 4. 前端设计

- 工具定义：`id: "capture-cis-db"`、标题「CIS 元件库」、`category: "capture"`、`requiresBridge: "none"`、`layout: { flexFill: true, fullWidth: true }`，懒加载 `views/cis-db/cis-db-view.tsx`。
- 已落地目录：
  - `views/cis-db/cis-db-view.tsx`（顶层状态：连接配置工具栏、连接测试结果、桌面双栏 / `< md` 原生 Tabs、错误/空态）
  - `views/cis-db/profile-dialog.tsx`（连接配置新建/编辑/删除确认、字段校验、密码输入）
  - `views/cis-db/classification-panel.tsx`（分类列表：搜索筛选、物料名称/编码前缀/分类表/NAS 目录，缺表行禁用）
  - `views/cis-db/browse-panel.tsx`（数据表选择、全列搜索、动态列只读表格、服务端排序、分页与页大小、导出菜单（CSV/xlsx，导出当前搜索/排序下全部筛选结果）、新增录入入口）
  - `views/cis-db/cis-db-export.ts`（导出矩阵构造、安全文件名 `cis_<表名>_<时间戳>.<ext>`、CSV/xlsx 文件数据生成；复用 `lib/bom-export.ts` 的 `buildCsvContent` / `buildXlsxBytes`；Tauri 使用 `save` + `write_text_file`/`write_binary_file`，浏览器使用 Blob 下载）
  - `views/cis-db/entry-dialog.tsx`（批量粘贴型号、输入类型识别/条数统计/超 10 拒绝、逐行编辑表与全部字段编辑区、立创/EasyEDA 自动补全状态与候选单选、来源/依据徽标、规格书路径建议（不下载）、本地封装复用状态/候选/人工采用、预览规格书归档计划、提交后规格书归档结果、物料编码与 Schematic_Part 自动建议、单表查重默认跳过/覆盖、预览校验与事务写入、成功结果、只读拦截；自动补全请求携带 Footprint Hub 本地封装配置）
  - `views/cis-db/storage-settings-dialog.tsx`（NAS 根目录、DRA/PSM 封装库目录、是否包含子目录的应用侧存储设置对话框）
  - `views/cis-db/entry-fields.tsx`（动态字段控件：枚举与安装方式 Select、库默认值/必填占位高亮、Field 错误与提示展示）
- API 封装：`api/cis-db-api.ts` 通过 `bindApiMethod` 映射 16 个 Tauri 命令并接入 `boomflow-api.ts`；`core-api.ts` 新增 `writeBinaryFile`（Tauri `write_binary_file`）。
- UI 规范：仅使用现有 `components/ui` 官方 shadcn 原语（`Card`/`Item`/`Tabs`/`Dialog`/`Field`/`Alert`/`Badge`/`ScrollArea` 等）；不使用 `overflow-hidden` 包 Card；窄侧栏 `< md` 切成 `<Tabs>`；根节点不重复加外边距；零 hover 布局抖动；全部文本走 i18n（`cis-db.json` zh/en + `constants.json` 工具条目）。
- 界面明确显示当前连接 profile、只读徽标、数据库字符集、测试连接结果与账号 INSERT/UPDATE/DELETE 权限；所有错误直接展示后端可读信息。

## 5. 开发计划

| 阶段 | 内容 | 完成标准 |
|---|---|---|
| **Phase 0 技术探针（已通过）** | 引入 `mysql` / `encoding_rs` 依赖；验证连接 MariaDB 10.11、`SET NAMES utf8mb4` + 应用层严格 GBK 预校验、`information_schema` 查询、超时；不执行任何写库 | `cargo check` 通过；只读探针得到预期字符/元数据；记录 crate API 用法 |
| **Phase 1 只读基础（已实现并通过实库只读探针）** | `cis_db` 模块：profile 存取 + DPAPI、连接测试、分类树、列内省、安全分页浏览；7 个 Tauri 命令注册；纯逻辑单测；前端工具入口 `capture-cis-db` + 连接配置 + 只读浏览视图 + 中英文文案 | Rust 单测 10 项通过 + 实库只读探针通过（`probe_live_read_only_database`）；只读账号可连、可浏览 24 表与分类树；前端通过 `check:ui`/`tsc`/`build` |
| **Phase 2 录入与写入（已实现，真实写库待授权验收）** | 单条/批量粘贴（≤10）、输入类型识别、物料编码建议、字段校验、重复检查（仅单表）、INSERT-only 事务、写错误直显；只读开关与命令层拒绝 | Rust 单测 45 项通过 + 2 项忽略式实库只读测试（含 SQL 构造/编码/字段规则/默认值解码/模板默认覆盖/查重占位过滤/空可空值转 NULL/只读拒绝）；前端 `check:ui`/`tsc`/`build` 通过；Web 预览 mock 联调通过（只读禁用、10 条上限、默认跳过/覆盖、TVS/ESD 枚举、预览/写入、375px 窄屏）；实库只读探针通过；10 条不同类型物料实库只读模拟（`simulate_ten_new_components_live`）通过；真实 INSERT 测试仅在提供受限写账号并获用户许可后执行 |
| **Phase 3 自动补全（已实现，无写库）** | 立创搜索/精确匹配/候选选择、公共字段预填、来源/依据标注、`安装方式`、`Schematic_Part` 前缀与同表查重、规格书路径建议（不下载） | Rust 单测 56 passed（新增 11 项自动补全 + 2 项 LCSC 解析测试）；前端 `check:ui`/`tsc`/`build` 与 10 条粘贴 mock 联调通过（无 commit 调用）；详见 `2026-12-22-cis-db-phase3-autofill.md` |
| **Phase 4 规格书与封装复用（已实现首版，真实 NAS/LCSC 探针待授权）** | 保存时下载至本地临时区→校验→归档 NAS（固定 `原厂料号.pdf`、相对路径字段、超长提示人工简化）；已有封装索引与复用匹配（1.6.6）；应用侧存储设置 | Rust 单测 72 passed（新增 16 项 Phase 4 测试）；离线归档/复用/冲突/超长单测与 mock 联调通过；真实 NAS/LCSC 网络小样本与桌面端验证待用户授权后补测；详见 `2026-12-22-cis-db-phase4-datasheet-footprint.md` |
| **CIS-5 当前筛选导出（已实现，只读）** | 后端全量筛选导出命令（当前搜索/排序、GBK 预校验、50000 条上限显式报错）；前端导出菜单 CSV/xlsx，复用 `bom-export.ts`，支持 Tauri 保存与浏览器下载；整表导入仍不在一期范围 | Rust 单测 76 passed（新增 browse 4 项）；前端 `test:cis-export` 4 passed、门禁通过；浏览器 mock 联调验证 CSV/xlsx 内容、筛选/排序参数、超限错误与 400px 窄屏；真实库导出与桌面端保存对话框待补测 |
| **Phase 5 验收加固（离线已完成，真实环境待授权）** | 全量验收 CIS-1~CIS-8、只读对抗审查问题修复、错误提示/空态/窄屏/6 主题检查、locale/contract 自动化测试、文档更新；覆盖 24 表白名单、grant 作用域、bundle 元数据/封装链/缓存时间、规格书原子归档与占位料号拦截、封装多候选配对、安装方式模板默认值、列注释、并发临时目录隔离、逐行进度事件、前端竞态/清空保护/关闭守卫/i18n | 所有门禁通过（`cis_db` 87 passed / 2 ignored、`lcsc::client` 4 passed、`check:ui` 0 violations、`tsc`、`build`、`test:cis-export` 4、`test:cis-locale` 328 keys、`test:cis-contract` 16 commands、`test:footprint-check` 10）；浏览器 mock 复验通过；真实 INSERT/NAS/LCSC/桌面端与残余风险见 `2026-12-22-cis-db-phase5-hardening.md` |

## 6. 测试与门禁

- Rust：`cargo test --manifest-path Frontend/src-tauri/Cargo.toml`；2026-12-22 Phase 5 加固后运行 `cargo test --lib cis_db` 结果：**87 passed / 0 failed / 2 ignored**（其中 Phase 3 `autofill`/`autofill_catalog` 11 项、Phase 4 16 项、CIS-5 导出 4 项；Phase 5 加固新增/扩展 11 项：24 表白名单、bundle 精确元数据/生成器封装链、`FP_` 兜底、缓存原始时间戳、非法料号拦截、原子归档暂存、安装方式模板默认值清理、规格书占位料号跳过、跨目录同名封装配对、grant 作用域过滤及扩展引脚数解析断言；忽略项为实库只读探针与 10 条不同类型物料实库只读模拟）；`cargo test --lib lcsc::client::tests` 4 passed（含 Phase 3 新增 2 项搜索/设备详情解析测试）；`cargo check --bins` 通过（仅 3 条既有其他模块 warning）。既有逻辑覆盖物料编码、输入类型识别、字段规则、MariaDB `COLUMN_DEFAULT` 字面量解码、必填占位、表模板默认值与自动建议覆盖、显式 NULL/空字符串、空可空标量转 NULL、查重占位/模板默认过滤、同表组合重复降为可覆盖警告、显式清空 `Schematic_Part` 不被自动回填、只读拒绝、INSERT SQL 构造与批内查重路径。
- 只读集成探针：使用环境变量提供只读账号密码，不把密码写入仓库/测试代码；2026-12-21 实库运行 `cargo test --lib cis_db::live_probe_tests::probe_live_read_only_database -- --ignored --nocapture` 通过（1 passed），验证：
  - 只读账号连接 MariaDB 10.11.20 `cadencelib`，`SHOW GRANTS` 仅含 SELECT；
  - `information_schema` 返回 24 张分类表（`gbk_chinese_ci`），`物料编码分类` 中 `稳压二极管` 映射到实际表 `二极管`；
  - 全列搜索 `MMSZ4702` 命中记录且 `规格书` 以 `MMSZ4702.pdf` 结尾；
  - `COLUMN_DEFAULT` 规范化结果：`ic.物料编码/Schematic_Part` 为无默认/null，`ic.Part_Type/厂家/原厂料号` 解码为 `必填`，`ic.安装方式` 解码为 `表贴 / 插件 / 人工`，`ic.立创料号` 为 `NC`，`ic.描述/库存` 字面量为 `NULL`，`ic.规格书` 解码为单反斜杠 `\硬件\器件资料库\14-IC类`；`电压保护`/`电阻` 的 `原厂料号` 为 `NC`、`安装方式` 为 `SMD`、`Schematic_Part` 分别为 `TVS\TVS_1` 与 `res\res`、`物料编码` 模板默认分别为 `01.07.00.0000`/`01.02.00.0000`；
  - 实库当前 `电压保护.Part_Type` 为 `varchar(255) DEFAULT NULL`（24 表当前 0 个 enum 列），与需求文档早期记录的 `enum('TVS','ESD')` 不一致；代码继续按 `information_schema` 动态解析，若后续表结构改为 enum 仍自动提供枚举选项。
- 前端：每次改动后执行并通过（2026-12-22 Phase 5 加固最终门禁）：
  - `npm run check:ui`（108 files + index.css，0 violations）
  - `npx tsc --noEmit`（通过）
  - `npm run build`（通过）
  - `npm run test:footprint-check`（10 passed，含 `footprint-check.json` zh/en locale key 与占位符一致性）
  - `npm run test:cis-export`（4 passed，覆盖导出矩阵、文件名净化、CSV BOM/转义与 xlsx ZIP 结构）
  - `npm run test:cis-locale`（`cis-db.json` 328 个键集合、非空值与占位符中英文一致）
  - `npm run test:cis-contract`（16 个前端 CIS API 命令与 `lib.rs` 注册、`cis_db/mod.rs` 命令函数、自动补全进度事件名一致）
- 前端 Phase 2 mock 联调：Web 预览挂载内存 mock 后端，验证只读连接禁用录入入口与提示、可写连接打开批量录入、11 条去重输入超限提示且不生成/不写入、MPN/立创料号/规格描述识别与字段映射（规格描述不写入原厂料号）、单表重复默认跳过并可展开查看已有记录/覆盖、TVS/ESD 枚举下拉与模板默认 `Part_Type`、物料编码按有效行连续递增、`安装方式` 规范化、`Schematic_Part` 自动预填并随料号/Part_Type 变更刷新、预览错误汇总与字段级错误、成功写入结果与 375px 窄屏无横向溢出。未连接真实数据库、未执行真实 INSERT。
- 前端 Phase 3 mock 联调（2026-12-22）：临时浏览器 harness 挂载真实录入对话框与内存 mock 后端，10 条粘贴（LCSC 码 / MPN / 规格描述）走通解析→自动补全→候选人工选择/切换→查重→预览；结果 5 自动匹配、3 待选择、1 无匹配、1 查询失败；重复行自动跳过清空物料编码；人工选择 3 个候选并切换行 5 候选；跳过 2 行后预览通过（待写入 7 / 跳过 3），预览补齐物料编码并标注来源；规格书仅展示路径建议、`规格书` 字段为空；`install` 不确定行留空并警告；`cisDbCommitEntries` 调用计数 0。详见 `2026-12-22-cis-db-phase3-autofill.md`。
- 前端 Phase 4 mock 联调（2026-12-22）：临时 Vite 浏览器 harness 挂载真实 `CisEntryDialog`、`CisDbView` 与 `CisStorageSettingsDialog`，测试后已删除：
  - 自动补全请求携带 Footprint Hub localStorage 中的 `footprintConfig`；4 条 mock 行分别验证精确同名复用（本地来源徽标与路径）、多别名候选人工确认并点击「采用此本地封装」后 `PCB_Footprint` 更新为 `SOD123` 且来源变为本地封装库、同名不同引脚冲突改名为 `SOT-23_3P` 禁止覆盖且无采用按钮、未配置封装库提示「无法校验已有封装」；冲突/确认/未配置警告正常显示。
  - 预览展示每行 `datasheetPlan`（`ready` / `path_too_long` / `missing_nas_dir` / `manual_kept`），规格书字段未被自动写入；提交后展示 4 条 `datasheetResults`（`archived`、`download_failed` + 人工补充规格书、`no_channel` + 人工补充规格书、`manual_kept`）；提交 payload 中行 2 的 `PCB_Footprint` 为已采用的 `SOD123`。
  - 工具栏「存储设置」打开设置对话框，加载默认 NAS 根目录与 DRA 目录；保存发送规范化设置并显示成功；空 NAS 根目录触发字段校验且不调用保存；无运行时控制台错误。详见 `2026-12-22-cis-db-phase4-datasheet-footprint.md`。
- 前端 CIS-5 导出 mock 联调（2026-12-22）：临时 Vite 浏览器 harness 挂载真实 `CisDbView`（只读 profile、`二极管` mock 表，测试后已删除）：
  - 选表后导出菜单显示 `CSV 表格（全部 3 条）` / `Excel 工作簿（全部 3 条）`；导出 CSV 得到文件名 `cis_二极管_<时间戳>.csv`，原始字节以 UTF-8 BOM `EF BB BF` 开头、CRLF 分隔，包含 3 行数据及逗号/引号/换行转义；成功提示显示导出条数与文件名。
  - 搜索 `onsemi` 并对 `原厂料号` 升序排序后导出 xlsx，请求 payload 携带 `search: "onsemi"`、`sortBy: "原厂料号"`、`sortDir: "asc"`；生成 ZIP 工作簿（`PK` 头）包含表头与 2 行筛选结果、不包含被过滤的 `BZT52C5V1`。
  - 模拟后端返回 `CIS_DB_EXPORT_TOO_LARGE` 时显示可读错误提示且不生成/下载文件；400px 窄屏下导出按钮换行可见、无横向溢出、控制台无错误。Tauri 保存对话框与真实大表导出未在本次 mock 覆盖。
- 前端 Phase 5 加固 mock 复验（2026-12-22）：临时 harness 挂载真实 `CisDbView`/`CisEntryDialog`（测试后已删除、服务已停止）验证 6 主题×明暗×400/1280px 共 24 组合无横向溢出、Card ring/shadow 可见、空态/错误态/只读/存储设置/导出菜单与对话框适配；最终改动后重点复验分类备注展示与搜索、表头列注释、自动补全逐行进度事件（0/3→1/3→2/3→3/3）、候选选中 `ring-1`、清空 `封装名` 后切换候选保持空白、安装方式模板默认清空与人工确认提示、英文来源标签无中文 `source.label` 泄漏。详见 `2026-12-22-cis-db-phase5-hardening.md`。
- 真实写库测试：本次未执行且当前阶段禁止；待单独的 `SELECT + INSERT` 账号与用户明确授权后，再验证写入、1062、回滚、GBK 错误提示与中文落库。

## 7. 风险与待实测点

1. 字符集方案已确定：连接固定 `SET NAMES utf8mb4` 发送 UTF-8 SQL，24 张 GBK 表在写入/搜索前由 `encoding::validate_gbk_text` 严格预校验；实库只读探针已通过（连接、24 表、分类映射、`MMSZ4702` 中文查询与 `规格书`、默认值解码；实库当前无 enum 列，枚举逻辑按动态元数据处理）；真实写入时再验证中文落库与 1366/1406 错误映射。
2. 立创 `datasheet_url` 直链 PDF 可得率与 `LCSC_DATASHEET_NOT_PDF` 处理：Phase 4 已实现 URL 解析、临时区下载、`%PDF` 校验与失败映射（`no_channel`/`download_failed`）；真实网络小样本尚未批量执行，需在授权后抽样验证。
3. NAS `\\192.168.10.100\...` 可达性、权限、超时与长路径：Phase 4 已实现只读检查目标 PDF 复用/冲突与归档目录创建，归档写 NAS 仅在用户提交时发生；本次未向真实共享 NAS 写入，真实 NAS 探测/写入待用户授权。
4. LCSC 搜索候选质量、厂家名差异、分类专有参数属性映射覆盖率：Phase 3 已落地首版映射目录 `2026-12-22.1`（24 表覆盖）与 10 条 mock 联调，后续按真实网络抽样扩充别名/变换。
5. 已有封装索引的几何信息提取方式：Phase 4 首版只读扫描 `.dra/.psm` 名称并复用 Footprint Hub 缓存中的 `pin_count`（未缓存几何时别名候选转人工确认）；不启动 Allegro、不解析几何尺寸指纹，后续如需更强几何确认可复用 Footprint Hub 索引流程。
6. `物料编码分类` 字符集后续由 utf8mb4 统一为 GBK：已通过 `information_schema` 动态检测，无需修改连接逻辑。
7. 全量导出上限与性能：`cis_db_export_table` 单次最多 50000 条，超过上限显式返回 `CIS_DB_EXPORT_TOO_LARGE`；真实分类表的最大数据量、排序/全列搜索耗时以及桌面端 CSV/xlsx 保存对话框尚未在真实库/桌面端实测，待授权后在只读连接上补测；`write_binary_file` 以 JSON number 数组传 xlsx 字节，大导出 IPC 性能待实测。
8. CSV 公式注入：CIS 导出 CSV 按数据库原值输出（RFC4180 转义），未对 `=`/`+`/`-`/`@` 开头单元格做前缀中和，避免改动 `-40℃` 等合法测量值；来源不可信时 Excel 可能将前缀识别为公式，建议优先使用 xlsx（`inlineStr` 文本单元格）或受控查看器。如需严格中和需统一调整 `bom-export.ts` 与导出测试。
9. 浏览表格滚动条：`<Table>` 原语 `.cn-table-container` 自带 `overflow-x-auto`，外层已使用 `ScrollArea orientation="both"`；Windows 下可能出现细横向滚动条，未修改共享原语以遵守 UI 规范。
10. 真实 NAS/LCSC/桌面端验证：Phase 4 归档/URL 解析与 Phase 5 逐行进度事件仅通过离线单测与浏览器 mock 验证，真实 NAS 写入、LCSC 网络小样本、Tauri 桌面端保存/事件 IPC 待用户授权后补测（不改变只读副本与源库结构）。

## 8. 已落地范围（Phase 0–5 及 CIS-5 导出）

- Phase 0 依赖与编译验证完成；Rust `cis_db` 只读骨架完成：profiles + DPAPI、连接/权限测试、分类树、列内省、分页查询、7 个命令注册。
- Phase 1 前端 `capture-cis-db` 工具入口、API、类型、中英文 i18n、连接配置对话框、分类面板、动态列只读数据表（搜索/排序/分页）与 `< md` Tabs 完成；实库只读探针通过（仅 SELECT / `information_schema`）。
- Phase 2 后端新增 `material_code.rs`、`fields.rs`、`model_input.rs`、`entry.rs`，新增 5 个 Tauri 命令并注册；实现严格 GBK 预校验、字段默认值/占位值规则、`Part_Type` 枚举、`安装方式` 规范化、`Schematic_Part` 前缀与格式/同表重复校验、物料编码 13 位建议与手工校验、单表查重（MPN/厂家对/物料编码/Schematic_Part/批内）、只读 profile 拒绝、INSERT-only 参数化 SQL 与单事务回滚；`cis_db` 相关单测全部通过（合计 45 passed / 1 ignored）。
- Phase 2 前端新增录入对话框与动态字段控件，支持单条/批量粘贴（≤10、硬拦截）、识别结果类型徽标、可编辑多行表 + 全字段编辑区、默认值预填与 `必填` 占位高亮、建议物料编码/Schematic_Part、自动单表查重与默认跳过/覆盖、预览错误汇总、只读禁用、写入确认与结果展示；中英文文案同步。
- 2026-12-21 审查阻塞项修复：`schema.rs` 解码 MariaDB 10.2.7+ `COLUMN_DEFAULT`（SQL NULL 与文本 `NULL` 均归一为无默认/null，保留字面量 `'NULL'`，单引号字面量反转义 `\\`/`''`/`\'`/`\n` 等）；`fields.rs` 必填占位集合补充 `NC`/`新选器件`；`entry.rs` 自动建议覆盖表模板默认物料编码与 `Schematic_Part` 默认值、`Part_Type` 占位回填分类默认；前端生成录入行时清空物料编码与 `Schematic_Part` 等待自动建议；新增解码/占位/模板默认单测与实库只读探针断言。
- 2026-12-21 审查 P1 主要项修复：
  - 重新解析/清空粘贴/空输入/超限/解析失败时统一失效旧行、旧预览、旧查重与提交错误，并禁止在无有效解析结果或超限状态下预览/提交。
  - 查重自动跳过后，修正 `原厂料号`/`厂家`/`物料编码`/`Schematic_Part` 会自动取消自动跳过（手动跳过保持用户覆盖）；编辑非查重键字段不再清空查重结果/覆盖入口；批内重复与占位值不参与重复键计算。
  - 可空数值/枚举/`安装方式` 支持显式留空（NULL）：前端清空发送 `null`，后端将残余空可空标量归一为 NULL，文本空字符串语义保留；`安装方式`/可空枚举下拉新增留空选项。
  - 同表已存在相同 `原厂料号+厂家` 组合由阻塞错误降为警告并默认跳过，用户可取消跳过再尝试写入（数据库唯一键 1062 仍作为最终兜底并可直接展示）；同表 MPN 重复保持警告，物料编码/Schematic_Part 重复保持阻塞错误；组合重复不再重复计入 MPN 匹配。
  - 输入类型识别支持大写单位与简写阻容值（`10K`/`4K7`/`100NF`/`10UF`/`3V3` 等），并优先将 `C0603`/`C0402` 等封装码识别为规格描述而非立创料号。
  - 前端显式清空 `Schematic_Part` 时通过 `clearedFields` 标记通知后端，禁止自动预填覆盖用户清空意图。
- 2026-12-21 10 条不同类型物料实库只读模拟复验：使用当前 `parse_model_input → suggest_material_codes → check_duplicates → preview_entries` 流程，对照当前实库元数据与既有记录验证 10 张分类表各 1 条新器件；10/10 通过（0 错误、可提交、重复命中 0、GBK 错误 0、INSERT 列形状合法），自动取号、`Part_Type` 分类默认、`Schematic_Part` 前缀、`安装方式` 归一（`SMD`→`SMT`）、规格书相对路径规则、`五金` 无 NAS 提示均符合预期；人工复核修正模拟数据 `SMAJ5.0A Ir=800uA`，并更正旧报告中电阻/电容取号、行数统计、`五金.立创料号` 默认值与 `电压保护.Part_Type` 实库列类型等过时描述；未发现新的阻塞/主要代码缺陷，未执行真实 INSERT。
- 本次未执行任何真实数据库写入、未创建写账号、未修改数据库结构；`模板/` 未触碰；真实 INSERT 验收等待后续受限写账号（仅 `SELECT + INSERT`）与用户明确授权。P1 前端改动已通过 `npm run check:ui`、`npx tsc --noEmit`、`npm run build`；本轮未重新运行 Web 预览 mock/桌面端交互验证，浏览器层表现尚未复验。
- 2026-12-22 Phase 3 自动补全落地：新增 `autofill.rs`、`autofill_catalog.rs` 与 Tauri 命令 `cis_db_autofill_batch`；`lcsc/client.rs` 搜索保留原始属性/描述/目录/规格书；字段映射覆盖 24 表并仅对真实列生效，所有自动字段带来源/依据（S2/T/I/S4）与技术参数「待规格书确认」；规格书仅生成路径建议不下载、不写字段；`安装方式` 不确定留空并警告；输入唯一精确匹配才自动选择，多候选/规格描述人工选择；前端接入状态汇总、候选 RadioGroup、来源徽标、规格书建议与候选切换保护手工字段；Rust 单测（`cis_db` 56 passed / 2 ignored、`lcsc::client` 4 passed）、前端门禁与 10 条 mock 联调全部通过，`commit` 调用 0。
- 2026-12-22 CIS-5 当前浏览/筛选结果导出落地：`browse.rs` 抽取排序/方向/搜索条件公共逻辑并新增全量 `export_table`（复用 GBK 预校验与 LIKE 转义，上限 50000 条，超限显式报错），`models.rs`/`mod.rs`/`lib.rs` 新增 `cis_db_export_table` 命令；前端新增 `cis-db-export.ts`（复用 `bom-export.ts`、安全文件名、CSV/xlsx 生成、Tauri `save` + `write_text_file`/`write_binary_file` 与浏览器 Blob 下载）、`core-api.ts` 新增 `writeBinaryFile`、`browse-panel.tsx` 新增导出 DropdownMenu、`cis-db-view.tsx` 接入全量导出请求与成功/错误提示，中英文文案同步；Rust 单测（`cis_db` 76 passed / 2 ignored）、`cargo check --bins`、前端 `check:ui`/`tsc`/`build`、`test:cis-export` 4 passed、`test:footprint-check` 10 passed 及浏览器 mock 联调全部通过；不引入任何写库路径。
- 2026-12-22 Phase 4 规格书归档与本地封装复用首版落地：新增 `datasheet.rs`、`footprint_index.rs`、`settings.rs`、应用侧存储设置对话框与 Tauri 命令 `cis_db_get_storage_settings`/`cis_db_save_storage_settings`；`footprint_hub.rs` 新增只读 CIS 封装库检测/扫描接口（复用缓存 `pin_count`，不启动 Allegro、不改封装库）；`autofill.rs` 接入本地封装匹配（精确同名复用、别名+引脚一致复用、多候选/未缓存几何人工确认、同名不同引脚冲突改用区分名称并禁止覆盖、未配置封装库提示），`footprintConfig` 来源支持 Footprint Hub 本地配置；`entry.rs` 预览返回每行 `datasheetPlan`，提交校验通过后逐行处理 `规格书`（人工路径保留、目标有效 PDF 复用不下载不覆盖、其余下载至临时区校验 `%PDF` 后归档 NAS、失败/无渠道/路径超长等留空并返回 `datasheetResults` 提示人工补充且不阻断保存，任务结束清理临时区）；前端录入对话框接入封装复用面板与人工采用、预览规格书计划、提交归档结果与存储设置对话框；Rust 单测（`cis_db` 72 passed / 2 ignored、`lcsc::client` 4 passed）、`cargo check --bins`、前端 `check:ui`/`tsc`/`build`、10 项 locale 一致性与 Phase 4 浏览器 mock 联调全部通过；真实 NAS/LCSC 网络探针与真实桌面端/写库验证待授权，未向真实共享 NAS 或数据库写入。
- 2026-12-22 Phase 5 离线验收加固落地：修复只读对抗审查确认项——`schema.rs` 24 张分类表白名单与 `COLUMN_COMMENT` 内省；`db.rs` 按 `SHOW GRANTS` 库/表作用域统计权限；`autofill.rs`/`lcsc/client.rs` bundle 精确料号校验、生成器封装链与 `FP_` 兜底、LcscCode 搜索/bundle 容错、缓存与 bundle 原始查询时点、逐行进度事件；`datasheet.rs` 非法/占位料号前置拦截与同目录暂存 + 校验 + rename 原子归档；`entry.rs` 安装方式模板默认值清空提示、规格书占位料号不调用归档器、提交临时目录 UUID 隔离；`footprint_index.rs` 引脚数解析对齐与 `footprint_hub.rs` 跨目录同名封装多候选配对；前端 `entry-dialog` 清空字段保护泛化、逐行进度订阅、来源标签本地化、候选 `ring-1`，`entry-fields` 模板默认值清理/提示/列注释，`classification-panel` 备注展示搜索，`browse-panel` 列注释，`cis-db-view` 测试连接防竞态，配置/存储设置对话框保存删除期间关闭守卫；新增 `test:cis-locale` 与 `test:cis-contract`。最终门禁：`cis_db` 87 passed / 2 ignored、`lcsc::client` 4 passed、`cargo check --bins`、`check:ui`、`tsc`、`build`、`test:cis-export` 4、`test:cis-locale` 328 keys、`test:cis-contract` 16 commands、`test:footprint-check` 10；浏览器 mock 复验通过；详见 `2026-12-22-cis-db-phase5-hardening.md`。未执行真实数据库写入、真实 NAS 访问或真实 LCSC 下载。
