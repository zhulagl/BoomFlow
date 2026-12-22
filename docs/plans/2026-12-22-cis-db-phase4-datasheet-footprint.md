# CIS 元件库 Phase 4 规格书归档与本地封装复用实现报告

- 日期：2026-12-22
- 范围：Phase 4「规格书下载/归档（1.6.4）」与「已有本地封装复用（1.6.6）」首版；应用侧存储设置；无真实数据库写入、无真实共享 NAS 写入、无真实 LCSC 下载小样本
- 需求基线：`docs/plans/2026-12-19-five-features-requirements.md` 1.6.4–1.6.6
- 设计基线：`docs/plans/2026-12-21-cis-db-design.md`

## 1. 实现范围

### 1.1 后端

- `Frontend/src-tauri/src/cis_db/settings.rs`（新）
  - 应用侧 `storage-settings.json`（位于 `cis_db` 应用数据目录），字段：`nas_root`（默认 `\\192.168.10.100\仪器研发部\研发资料类`）、`dra_dirs`、`psm_dirs`、`include_subdirs`。
  - `load_settings` 缺失/解析失败时回退默认；`save_settings` 校验 NAS 根目录非空、长度/非法字符、目录去重与数量上限（每类 ≤64，路径 ≤1024 字符），原子写临时文件后替换；不读取/保存数据库密码，不写数据库。
- `Frontend/src-tauri/src/cis_db/datasheet.rs`（新）
  - 路径构造：`build_relative_path(nas_dir, manufacturer, mpn)` 输出 `\硬件\器件资料库\<NAS目录>\<厂家>\<型号>\<型号>.pdf`；仅路径片段将 Windows 非法字符 `< > : " / \ | ? *` 替换为 `_`，数据库字段原文不变；型号文件夹与 PDF 文件名统一取规范化后的原厂料号。
  - 归档路径：`build_archive_path(nas_root, relative)` 将 NAS 根目录与相对路径拼接；测试覆盖 `\\192.168.10.100\仪器研发部\研发资料类\硬件\器件资料库\...` 目标路径。
  - 预览计划：`plan_for_fields` 纯函数（不联网、不写 NAS），状态包括 `ready`、`manual_kept`、`missing_nas_dir`、`missing_identity`、`path_too_long`、`invalid_path`；人工已填写的非占位路径保留为 `manual_kept`；超过列长度上限（默认 255）返回 `path_too_long`，不截断；再去复用 `fields::validate_column_value` 校验 GBK/长度。
  - 归档执行：`archive_relative_with` 可注入测试回调：目标已有有效 `%PDF` → `reused`（不下载、不覆盖）；目标存在无效文件 → `archive_failed`（不覆盖）；缺立创料号/下载链接 → `no_channel`；下载到临时文件后校验 `%PDF`（失败 → `download_failed`，`LCSC_NO_DATASHEET` 映射 `no_channel`）；创建 NAS 父目录并复制到目标后再次校验 `%PDF`（成功 `archived`，失败清理目标并 `archive_failed`）；NAS 根目录不可用 → `nas_unavailable`。
  - `RealDatasheetArchiver`：实现 `DatasheetArchiver` trait；提交时先检查目标复用/冲突与 NAS 根可达，再按立创料号调用 `autofill::resolve_datasheet_url` 解析链接，下载到 `cis_db/tmp/datasheet/row-<index>/<原厂料号>.pdf`，校验后归档；`cleanup()` 删除临时区。
  - 空白字段值：可空列写 SQL `NULL`，非空列写空字符串，覆盖表模板默认值，确保失败时字段留空并提示人工补充。
- `Frontend/src-tauri/src/cis_db/footprint_index.rs`（新）
  - `normalize_key` 去空白/`-`/`_` 并转小写；`ALIAS_GROUPS` 镜像 `Frontend/src/features/boomflow/data/package-templates.ts` 的 `TEMPLATE_ALIASES`（含 0201/0603metric、0402/1005metric、0603/1608metric、SOD-123/SOD123、SOT-23/SOT23、SOP-8/SOIC8 等）。
  - `match_footprint` 纯匹配：
    1. 未配置本地封装库 → `not_configured`，保留 BoomFlow 生成建议并提示「未配置本地封装库，无法校验已有封装」；
    2. 精确同名唯一 → `reused_exact`；同名多个或别名多候选 → `needs_confirmation` 列出候选；
    3. 规范化别名命中且缓存引脚数与渠道引脚数一致 → `reused_alias`；仅别名且无缓存几何/引脚无法确认 → `needs_confirmation`；
    4. 同名或别名候选已知引脚数与渠道矛盾 → `name_conflict`，禁止覆盖/复用并生成区分新名称（如 `SOT-23_3P`、`_Cxxxx`、`_NEW`，避开库中已有名称）；
    5. 无命中 → `no_match`，保留 BoomFlow 建议名。
  - `load_local_footprint_library` 目录优先级：已保存应用设置 > 前端请求 `footprintConfig`（录入对话框读取 Footprint Hub localStorage `boomflow.footprintHub.config.v1`）> `footprint_hub::detect_library_config_for_cis` 自动探测 Cadence 环境；目录不存在/不可访问时警告并按未配置处理。
- `Frontend/src-tauri/src/footprint_hub.rs`（新增只读接口）
  - `CisFootprintLibraryEntry`、`detect_library_config_for_cis`、`scan_library_for_cis`：只读扫描 `.dra/.psm` 名称（支持是否递归），复用 Footprint Hub 缓存中与文件大小/修改时间一致的 `pin_count`；不启动 Allegro、不写数据库、不创建或修改封装库文件。
- `Frontend/src-tauri/src/cis_db/autofill.rs`
  - `build_candidate_with_library` 接入本地封装匹配：`reused_exact`/`reused_alias` 时 `PCB_Footprint` 使用本地封装名、来源 `origin="local"`/`basis="I"`/证据写 `.dra`/`.psm` 路径；冲突时使用区分名称并加 `CIS_AUTOFILL_FOOTPRINT_NAME_CONFLICT` 警告；需人工确认加 `CIS_AUTOFILL_FOOTPRINT_NEEDS_CONFIRMATION` 警告；未配置封装库加 `CIS_AUTOFILL_FOOTPRINT_LIBRARY_UNCONFIGURED` 警告；候选附 `footprintMatch`。
  - `autofill_batch` 读取存储设置与请求 `footprint_config` 后加载一次封装库并复用于本批所有行。
  - 新增 `resolve_datasheet_url`（供提交归档使用）：复用搜索缓存/搜索与 component 回退，按立创料号取精确候选的 `datasheet_url`；`suggest_datasheet` 复用 `datasheet::build_relative_path`，文案更新为「提交时下载归档，预览不下载」。
- `Frontend/src-tauri/src/cis_db/entry.rs`
  - `preview_entries`：对非跳过的行附加 `datasheetPlan`；不下载、不写字段、不把计划问题计入校验错误，不影响 `canCommit`。
  - `commit_entries(profile, password, payload, archiver)`：保留只读 profile 最先拒绝、批次上限、校验与查重、单事务 INSERT/回滚；校验通过后、事务前调用 `process_datasheet_rows`：
    - `manual_kept` 保留人工路径、不调用归档器；
    - `ready` 调用 `archiver.archive`，成功写入相对路径，失败写入空白值（可空 NULL/非空空串）；
    - 其他计划状态（缺 NAS 目录、缺厂家/料号、路径超长、校验失败）直接写入空白值并返回对应状态；
    - 每行结果进入 `CisEntriesCommitResponse.datasheetResults`；`archiver.cleanup()` 在处理循环结束后执行；规格书问题不阻断数据库 INSERT。
  - 输入字段规范化 trim 列表加入 `规格书`。
- `Frontend/src-tauri/src/cis_db/models.rs`
  - 新增 `CisDatasheetPlan`、`CisDatasheetArchiveResult`、`CisFootprintConfigPayload`、`CisFootprintCandidate`、`CisFootprintMatch`、`CisStorageSettings`、`CisStorageSettingsInfo`；`CisEntryRowResult.datasheetPlan`、`CisEntriesCommitResponse.datasheetResults`、`CisAutofillBatchPayload.footprintConfig`、`CisAutofillCandidate.footprintMatch`。
- `Frontend/src-tauri/src/cis_db/mod.rs`、`lib.rs`
  - 注册 `cis_db_get_storage_settings`、`cis_db_save_storage_settings`；`cis_db_commit_entries` 读取应用存储设置并构造 `RealDatasheetArchiver`（临时区 `cis_db/tmp/datasheet`）；`cis_db_autofill_batch` 保持原命令签名并接收可选 `footprintConfig`。

### 1.2 前端

- `Frontend/src/features/boomflow/types.ts`、`api/cis-db-api.ts`：同步 Phase 4 DTO 与 `cisDbGetStorageSettings`/`cisDbSaveStorageSettings` 绑定。
- `Frontend/src/features/boomflow/views/cis-db/entry-dialog.tsx`
  - 自动补全请求附带从 Footprint Hub localStorage 读取的 `footprintConfig`（无目录时省略）。
  - 候选详情新增「本地封装复用校验」面板：状态徽标（精确复用/别名一致/需要人工确认/同名冲突已改名/未配置/未命中）、渠道引脚数、消息、BoomFlow 生成建议名、候选列表（封装名、精确/别名、引脚数一致、缓存引脚数、`.dra`/`.psm` 路径与已采用徽标）。
  - `needs_confirmation` 时每个候选提供「采用此本地封装」按钮（冲突/精确复用候选不提供采用按钮），采用后更新 `PCB_Footprint` 字段值为本地封装名、来源记录改为 `local`/`I`/证据路径，并标记预览需重新校验；字段来源徽标支持「本地封装库」。
  - 预览后详情显示「提交时规格书归档计划（预览不下载）」：状态徽标、长度/上限、消息、建议路径，以及需人工补充时的红色提示。
  - 提交成功 Alert 内新增「规格书归档结果」列表：逐行显示已下载归档/已复用/保留人工路径/无渠道/下载失败/归档失败/NAS 不可用/缺目录等状态徽标、消息、相对路径与错误详情；失败状态额外显示「人工补充规格书」徽标。
  - 修复 `datasheetTitle` 文案为「提交时下载归档，预览不下载」。
- `Frontend/src/features/boomflow/views/cis-db/storage-settings-dialog.tsx`（新）
  - 原生 shadcn `Dialog`/`Field`/`Input`/`Textarea`/`Switch`/`Alert`/`ScrollArea` 对话框：NAS 根目录（含默认值提示）、DRA 封装库目录（每行一个）、PSM 封装库目录（每行一个）、包含子目录开关；加载/保存调用后端命令，空 NAS 根目录字段校验；仅保存应用侧本地设置，不写数据库。
- `Frontend/src/features/boomflow/views/cis-db/cis-db-view.tsx`：工具栏新增「存储设置」按钮并挂载设置对话框。
- `Frontend/src/i18n/locales/{zh,en}/cis-db.json`：新增存储设置、本地封装复用、规格书计划/归档结果等文案；zh/en key 与占位符一致；`sourceLocal` 与 `localReuseLabel` 成对新增。
- UI 全部使用 `components/ui` 原生 shadcn 原语，无 `.cn-*` 覆写、无硬编码控件高度、无原生横向滚动条；通过 `check:ui`。

## 2. 验证结果

### 2.1 Rust 单测与检查

- `cargo test --lib cis_db`：**72 passed / 0 failed / 2 ignored**（Phase 4 完成时计数；Phase 5 加固后合计 87 passed / 2 ignored，2 项忽略为既有实库只读测试，需要环境变量凭据，本次未运行）。
  - Phase 4 新增 16 项：`datasheet.rs` 5 项（路径/净化拼接、计划 ready/manual/缺 NAS/超长、有效 PDF 复用不下载、下载临时区校验归档、无渠道/下载失败/无效目标冲突）、`footprint_index.rs` 6 项（精确复用、别名引脚确认/需确认、同名引脚冲突区分名、多候选/未配置、归一化与括号、引脚数解析）、`settings.rs` 2 项（默认 NAS 根与目录归一化、空根拒绝）、`entry.rs` 2 项（提交规格书处理：归档/人工保留/失败置空与清理；非空列失败写空串）、`autofill.rs` 1 项（候选本地封装精确/别名/需确认/冲突/未配置与警告/来源）。
- `cargo test --lib lcsc::client::tests`：**4 passed**（既有 Phase 3 搜索/设备详情解析测试）。
- `cargo check --bins`：通过（仅既有 warnings）。

### 2.2 前端门禁

- `npm run check:ui`：Passed（108 files + index.css，0 violations）
- `npx tsc --noEmit`：通过
- `npm run build`：通过（仅既有 chunk size/plugin timing warning）
- `npm run test:footprint-check`：10 passed（含 `footprint-check.json` zh/en locale key 与插值占位符一致性；`cis-db.json` 的 locale parity 在 Phase 5 新增 `npm run test:cis-locale`，328 keys）

### 2.3 前端 Phase 4 mock 联调

使用临时 Vite 浏览器 harness（测试后已删除，无残留文件）挂载真实 `CisEntryDialog`、`CisDbView` 与 `CisStorageSettingsDialog`，在 `window.boomflowApi` 内存 mock 上验证：

- 自动补全请求携带 Footprint Hub localStorage 中 `footprintConfig`（`draDirs`/`psmDirs`/`includeSubdirs`）。
- 4 行 mock 数据：
  - 精确同名复用：显示「已复用 · 精确同名」、渠道引脚数 2、本地来源徽标与 `0603.dra | 0603.psm` 路径，无采用按钮。
  - 多别名候选需确认：显示 2 个候选（`SOD123`、`SOD123_ALT`），点击「采用此本地封装」后「已采用」徽标切换，`PCB_Footprint` 输入值由 `SOD-123` 更新为 `SOD123`，来源变为「本地封装库 · I 复用」。
  - 同名引脚冲突：显示「同名冲突 · 已改名」、`SOT-23_3P` 与禁止覆盖提示，无采用按钮。
  - 未配置本地封装库：显示「未配置本地封装库」与「无法校验已有封装」提示。
- 预览返回 4 行 `datasheetPlan`（`ready`、`path_too_long`、`missing_nas_dir`、`manual_kept`），详情正确显示状态/长度/消息/人工补充提示；未自动写入 `规格书` 字段。
- 提交 payload 中行 2 的 `PCB_Footprint` 为已采用的 `SOD123`；提交成功 Alert 展示 4 条归档结果（`archived`、`download_failed`+人工补充规格书、`no_channel`+人工补充规格书、`manual_kept`）及相对路径/错误详情。
- CIS 视图工具栏「存储设置」打开对话框并加载默认 NAS 根目录与已保存 DRA 目录；保存调用 `cisDbSaveStorageSettings` 并传入规范化设置；空 NAS 根目录触发字段错误且不调用保存。
- 浏览器控制台无运行时错误。

## 3. 未做/边界与待授权项

1. 本次未连接真实数据库、未执行真实 INSERT；`cis_db` 现有只读探针/10 条实库只读模拟（ignored）未运行。
2. 本次未向共享 NAS `\\192.168.10.100\仪器研发部\研发资料类` 写入任何文件；真实 NAS 可达性、权限与归档写入需用户授权后在受控测试路径或明确目标下验证。
3. 本次未执行真实 LCSC 网络批量下载小样本；`resolve_datasheet_url` 复用搜索缓存/回退逻辑已由单测/代码路径覆盖，真实 `datasheet_url` PDF 可得率与 `LCSC_DATASHEET_NOT_PDF` 比例待抽样。
4. 封装索引首版使用 `.dra/.psm` 名称 + Footprint Hub 缓存 `pin_count` 作为几何确认依据，未做更深层几何尺寸指纹比对；不启动 Allegro、不创建或修改 `.dra/.psm` 文件。未配置本地封装库时按 1.6.6 提示「无法校验已有封装」并仅给 BoomFlow 建议名。
5. 跨分类 CSV/xlsx 导出未纳入本首版；需求如确认保留可在后续补充。
6. 临时 mock harness 文件、launch 配置与本地 Vite 服务已清理/停止；仅使用临时目录与内存 mock，未写入真实数据库或共享 NAS。
