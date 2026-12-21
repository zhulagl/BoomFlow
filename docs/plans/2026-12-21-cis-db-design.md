# CIS 元件库数据库录入（capture-cis-db）技术方案与开发计划

- 日期：2026-12-21
- 状态：技术框架与开发方案已确定；Phase 0/1 只读基础已落地，本地门禁、实库只读探针与 10 条不同类型物料模拟新建测试均已通过（2026-12-21），下一步可进入 Phase 2
- 需求基线：`docs/plans/2026-12-19-five-features-requirements.md` 第 1 章（CIS-1 ~ CIS-8、1.5 标准依据、1.6 字段填写规则）
- 数据安全前提：**当前阶段不写入 cadencelib**（不建写账号/测试数据）；写入相关代码先完成实现与本地单测/模拟，真实 INSERT 验证须等单独的仅 `SELECT + INSERT` 权限账号并由用户明确许可。不修改数据库结构。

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
| `models.rs` | DTO：`CisProfile`、`CisProfileInfo`、`CisConnectionInfo`、`CisClassificationRow`、`CisColumnMeta`、`CisTableQueryResponse` 等，`serde(rename_all = "camelCase")` |
| `profiles.rs` | `profiles.json` CRUD（原子写 + 备份回滚）、profile 校验、DPAPI 密码存取、非敏感摘要列表 |
| `dpapi.rs` | Windows DPAPI `protect` / `unprotect`（`CryptProtectData` / `CryptUnprotectData`） |
| `db.rs` | 连接创建（8s 连接超时、30s 读写超时）、`SET NAMES utf8mb4`、MySQL 错误码映射、`test_connection`（版本/用户/权限检测） |
| `encoding.rs` | 字符集名规范化、按 collation 识别字符集、`validate_gbk_text` 严格 GBK 预校验、MySQL 值转文本/整数 |
| `schema.rs` | `information_schema` 内省（表、列、类型、长度、可空、默认值、枚举选项、字符集）；24 张分类表白名单；`物料编码分类` 与 `tmpprts` 排除 |
| `classification.rs` | 读取 `物料编码分类`（连接 utf8mb4 透明转换当前 utf8mb4 及未来 GBK 表），按真实表名匹配 `actual_table` |
| `browse.rs` | 安全分页浏览：动态列、排序列/方向白名单、全列 `CAST AS CHAR LIKE` 参数搜索、反引号引用、页大小上限 100 |
| `material_code.rs` | 后续 Phase 2：物料编码建议（前缀 + 4 位流水、同批行序递增、9999 边界） |
| `fields.rs` | 后续 Phase 2：字段规则：`Part_Type` 枚举/非空约束、`安装方式` 映射、`Schematic_Part` 库路径前缀表与校验、编码/长度校验 |
| `entry.rs` | 后续 Phase 2：录入校验、INSERT-only SQL 构造、单事务批量写入（硬上限 10）、回滚与错误呈现 |
| `autofill.rs` | 后续 Phase 3：立创搜索/精确匹配/候选、字段预填与来源/依据标注 |
| `datasheet.rs` | 后续 Phase 4：规格书路径构造、保存时本地临时区下载、校验、NAS 归档、长度检查 |
| `footprint_index.rs` | 后续 Phase 4：本地封装库索引与复用匹配（1.6.6） |

### 3.2 数据库访问不变量

1. **表/列白名单**：可写表只允许来自 `information_schema` 的 24 张分类表；`物料编码分类` 只读；`tmpprts` 不展示、不查询、不写入。表名与列名只用内省得到的真实名称并用反引号引用，不接受前端任意标识符拼接。
2. **SQL 仅两类**：读取 `SELECT`（含 `COUNT`）、写入 `INSERT`；Rust 代码中不出现面向业务表的 `UPDATE` / `DELETE` / DDL 语句或命令；`INSERT` 列清单不包含 `ID`。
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

### 3.3 Tauri 命令面（Phase 1 已注册）

Phase 1（只读，已注册于 `lib.rs`）：
- `cis_db_list_profiles()` → `CisProfileInfo[]`（profile 字段 + `hasPassword`，不返回密码）
- `cis_db_save_profile(payload: { profile, password? })` → 保存/更新配置与 DPAPI 密码（新建省略 id 由后端生成 UUID；编辑时 `password` 省略表示保留原密码，空字符串表示清除）
- `cis_db_delete_profile(payload: { id })` → 删除配置与加密密码
- `cis_db_test_connection(payload: { profileId, password? })` → 服务器版本、当前用户、数据库、库字符集、`SHOW GRANTS` 与 INSERT/UPDATE/DELETE 权限布尔值
- `cis_db_get_classification_tree(payload: { profileId })` → `{ rows, tables }`（分类行含大类/小类/物料名称/表名/实际表名/编码前缀/NAS目录/备注；tables 为允许访问的分类表列表与字符集）
- `cis_db_list_table_columns(payload: { profileId, table })` → `{ table, charset, columns }`
- `cis_db_query_table(payload: { profileId, table, page?, pageSize?, search?, sortBy?, sortDir? })` → `{ table, charset, columns, rows, total, page, pageSize }`

Phase 2+（写入相关命令在实现时注册，仍受只读开关与权限约束）：
- `cis_db_check_duplicates`、`cis_db_suggest_material_codes`
- `cis_db_autofill_components`
- `cis_db_preview_entries`、`cis_db_commit_entries`（仅 INSERT，≤10 条，单事务）
- 规格书/封装索引相关命令见 Phase 4。

统一约定：payload 以 `serde_json::Value` 接收（沿用现有命令风格），返回结构 `camelCase`；错误码前缀 `CIS_DB_`。

## 4. 前端设计

- 工具定义：`id: "capture-cis-db"`、标题「CIS 元件库」、`category: "capture"`、`requiresBridge: "none"`、`layout: { flexFill: true, fullWidth: true }`，懒加载 `views/cis-db/cis-db-view.tsx`。
- 已落地目录：
  - `views/cis-db/cis-db-view.tsx`（顶层状态：连接配置工具栏、连接测试结果、桌面双栏 / `< md` 原生 Tabs、错误/空态）
  - `views/cis-db/profile-dialog.tsx`（连接配置新建/编辑/删除确认、字段校验、密码输入）
  - `views/cis-db/classification-panel.tsx`（分类列表：搜索筛选、物料名称/编码前缀/分类表/NAS 目录，缺表行禁用）
  - `views/cis-db/browse-panel.tsx`（数据表选择、全列搜索、动态列只读表格、服务端排序、分页与页大小）
  - 后续 Phase 2+：`entry-dialog` / `batch-dialog` / `field-editor` / `import-preview` 等
- API 封装：`api/cis-db-api.ts` 通过 `bindApiMethod` 映射 7 个 Tauri 命令并接入 `boomflow-api.ts`。
- UI 规范：仅使用现有 `components/ui` 官方 shadcn 原语（`Card`/`Item`/`Tabs`/`Dialog`/`Field`/`Alert`/`Badge`/`ScrollArea` 等）；不使用 `overflow-hidden` 包 Card；窄侧栏 `< md` 切成 `<Tabs>`；根节点不重复加外边距；零 hover 布局抖动；全部文本走 i18n（`cis-db.json` zh/en + `constants.json` 工具条目）。
- 界面明确显示当前连接 profile、只读徽标、数据库字符集、测试连接结果与账号 INSERT/UPDATE/DELETE 权限；所有错误直接展示后端可读信息。

## 5. 开发计划

| 阶段 | 内容 | 完成标准 |
|---|---|---|
| **Phase 0 技术探针（已通过）** | 引入 `mysql` / `encoding_rs` 依赖；验证连接 MariaDB 10.11、`SET NAMES utf8mb4` + 应用层严格 GBK 预校验、`information_schema` 查询、超时；不执行任何写库 | `cargo check` 通过；只读探针得到预期字符/元数据；记录 crate API 用法 |
| **Phase 1 只读基础（已实现并通过实库只读探针）** | `cis_db` 模块：profile 存取 + DPAPI、连接测试、分类树、列内省、安全分页浏览；7 个 Tauri 命令注册；纯逻辑单测；前端工具入口 `capture-cis-db` + 连接配置 + 只读浏览视图 + 中英文文案 | Rust 单测 10 项通过 + 实库只读探针通过（`probe_live_read_only_database`）；只读账号可连、可浏览 24 表与分类树；前端通过 `check:ui`/`tsc`/`build` |
| **Phase 2 录入与写入** | 单条/批量粘贴（≤10）、输入类型识别、物料编码建议、字段校验、重复检查（仅单表）、INSERT-only 事务、写错误直显；只读开关与命令层拒绝 | 单元测试覆盖 SQL 构造与校验；真实 INSERT 测试仅在提供受限写账号并获用户许可后执行 |
| **Phase 3 自动补全** | 立创搜索/精确匹配/候选选择、公共字段预填、来源/依据标注、`安装方式`、`Schematic_Part` 前缀与同表查重 | 10 条粘贴联调（无写入）与字段规则符合 1.6 |
| **Phase 4 规格书与封装复用** | 保存时下载至本地临时区→校验→归档 NAS（固定 `原厂料号.pdf`、相对路径字段、超长提示人工简化）；已有封装索引与复用匹配（1.6.6）；跨分类导出 CSV/xlsx | 规则单测；真实 NAS/LCSC 探针通过；封装复用按 1.6.6 命中不新建 |
| **Phase 5 验收加固** | 全量验收 CIS-1~CIS-8、错误提示/空态/窄屏/6 主题检查、文档更新 | 所有门禁通过；验收清单逐项签核 |

## 6. 测试与门禁

- Rust：`cargo test --manifest-path Frontend/src-tauri/Cargo.toml`；新增逻辑配单测（编码、白名单、SQL 构造、物料编码、路径构造、字段规则）。
- 只读集成探针：使用环境变量提供只读账号密码，不把密码写入仓库/测试代码；2026-12-21 实库运行 `cargo test --lib cis_db::live_probe_tests::probe_live_read_only_database -- --ignored --nocapture` 通过（1 passed），验证：
  - 只读账号连接 MariaDB 10.11.20 `cadencelib`，`SHOW GRANTS` 仅含 SELECT；
  - `information_schema` 返回 24 张分类表（`gbk_chinese_ci`），`物料编码分类` 中 `稳压二极管` 映射到实际表 `二极管`；
  - 全列搜索 `MMSZ4702` 命中记录且 `规格书` 以 `MMSZ4702.pdf` 结尾；
  - `电压保护.Part_Type` 枚举值为 `['TVS', 'ESD']`。
- 前端：每次改动后执行：
  - `npm run check:ui`
  - `npx tsc --noEmit`
  - `npm run build`
- 真实写库测试：当前阶段禁止；待单独的 `SELECT + INSERT` 账号与用户明确授权后，再验证写入、1062、回滚、GBK 错误提示。

## 7. 风险与待实测点

1. 字符集方案已确定：连接固定 `SET NAMES utf8mb4` 发送 UTF-8 SQL，24 张 GBK 表在写入/搜索前由 `encoding::validate_gbk_text` 严格预校验；实库只读探针已通过（连接、24 表、分类映射、`MMSZ4702` 中文查询与 `规格书`、枚举校验）；真实写入时再验证中文落库与 1366/1406 错误映射。
2. 立创 `datasheet_url` 直链 PDF 可得率与 `LCSC_DATASHEET_NOT_PDF` 处理（Phase 4 前抽样）。
3. NAS `\\192.168.10.100\...` 可达性、权限、超时与长路径（Phase 4 前只读/用户授权下验证）。
4. LCSC 搜索候选质量、厂家名差异、分类专有参数属性映射覆盖率（Phase 3 抽样统计）。
5. 已有封装索引的几何信息提取方式（`.dra/.psm` 解析或借助 Allegro；v1 先精确同名 + 别名 + 人工确认）。
6. `物料编码分类` 字符集后续由 utf8mb4 统一为 GBK：已通过 `information_schema` 动态检测，无需修改连接逻辑。

## 8. 本次开工范围（已落地）

- Phase 0 依赖与编译验证完成；Rust `cis_db` 只读骨架完成：profiles + DPAPI、连接/权限测试、分类树、列内省、分页查询、7 个命令注册、10 项纯逻辑单测 + 1 项忽略式实库只读探针。
- 前端 `capture-cis-db` 工具入口、API、类型、中英文 i18n、连接配置对话框、分类面板、动态列只读数据表（搜索/排序/分页）与 `< md` Tabs 完成。
- 实库只读探针已通过（仅 SELECT / `information_schema`，未写入任何数据）；不在本次执行任何数据库写入，不创建写账号，不改数据库结构；真实 INSERT 测试等待后续受限写账号（仅 `SELECT + INSERT`）与用户明确授权。
