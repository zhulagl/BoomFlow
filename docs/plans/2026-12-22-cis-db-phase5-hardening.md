# CIS 元件库 Phase 5 离线验收加固报告

- 日期：2026-12-22
- 范围：CIS-1 ~ CIS-8 离线验收加固、只读对抗审查问题修复、自动化测试与浏览器 mock 复验、文档收口
- 基线：`docs/plans/2026-12-21-cis-db-design.md`、`docs/plans/2026-12-22-cis-db-next-steps.md`
- 权限边界：本次**未连接数据库、未执行任何 INSERT/UPDATE/DELETE、未访问共享 NAS、未调用真实 LCSC 网络、未创建写账号或测试数据**；只读副本与源库结构均未修改。

## 1. 加固范围与修复项

### 1.1 后端

- `schema.rs`：分类表访问白名单固定为 24 张器件分类表（`CATEGORY_TABLES`），`list_category_tables` 只返回白名单内表；`resolve_category_table` 错误详情使用白名单长度与只读/禁止表常量；新增 24 表去重与排除元数据表单测。`list_columns` 新增读取 `information_schema.COLUMNS.COLUMN_COMMENT`（空串归一为 `None`），`CisColumnMeta` 新增 `comment`。
- `db.rs`：权限解析改为按 `SHOW GRANTS` 的 `ON` 目标作用域匹配（`*.*` 全局、`db`.*、`db`.`table`，支持反引号转义与大小写不敏感数据库名），`test_connection` 只统计全局或当前 `DATABASE()` 作用域的权限，避免将其他库的 `INSERT` 误判为当前库可写；保留无 `ON` 的 role grant 忽略行为；新增作用域权限单测。
- `lcsc/client.rs` / `autofill.rs`：
  - `fetch_component_raw` 的 `search_meta` 仅接受与请求料号精确一致的结果；`detail_from_component_bundle` 再次校验 `search_meta.lcsc_code`，不匹配时整块丢弃并强制写入请求料号。
  - bundle 回退的封装链与 BoomFlow 生成器对齐：`/packageDetail/title` → `c_para.package` → `search_meta.package_name`，无包名时 `PCB_Footprint` 原始兜底 `PKG_<LCSC>`，规范化兜底 `FP_<LCSC>`；`封装名` 优先 `Supplier Footprint`，规格书回退顺序对齐生成器（`packageDetail` link → `c_para.link`）。
  - 立创料号查询同时尝试搜索与 component bundle，任一失败不阻断另一方；bundle 成功时替换精确搜索项并补充 package/规格书等信息；`resolve_datasheet_url` 先校验 `C+数字` 料号格式。
  - 搜索缓存保留原始 `fetched_at_unix` 并用于 T 类字段证据 `unix:<时间>`；bundle 回退使用 `bundle.json` mtime 作为查询时点；移除 `autofill_batch` 统一覆盖为当前时间的做法。
  - 自动补全批次支持可选 `runId`，每完成一行通过 Tauri 事件 `cis-db-autofill-progress` 推送 `{ runId, completed, total, row, done }`，前端逐行刷新状态与进度（最终响应仍完整返回全部行）。
- `datasheet.rs`：新增 `is_valid_lcsc_code`（仅接受 `C`/`c` + 1–12 位数字，拒绝空值及 `NC`/`必填`/`新选器件` 等占位）；`RealDatasheetArchiver`、`archive_relative_with` 与 `entry.rs` 在调用下载/查询前拦截非法料号，避免占位值触发真实网络查询；NAS 归档由直接 `fs::copy(temp, target)` 改为同目录隐藏暂存文件复制 → `%PDF-` 校验 → `fs::rename` 原子落位，失败清理暂存文件，不覆盖已有有效/无效目标。
- `entry.rs`：`安装方式` 对表模板占位默认值（列默认值或 `表贴 / 插件 / 人工`）不再阻断，清空并提示人工确认（`CIS_DB_INSTALL_METHOD_DEFAULT_CLEARED` 警告）；`SMD`/`直插` 等历史同义词仍规范化，`手工焊接` 等显式非法值仍报错；`规格书` 处理前过滤 `立创料号` 占位并校验格式，非法时不调用归档器、返回 `no_channel` 并留空；`cis_db_commit_entries` 临时目录改为 `tmp/datasheet/<uuid>`，避免并发提交相互清理。
- `footprint_index.rs` / `footprint_hub.rs`：`parse_pin_count_text` 对 `1x4P`/`2X5` 等排×针写法取针数（与映射目录 `PinCount` 变换一致）；CIS 封装库扫描按同名 stem 保留多目录候选，先按父目录配对 `.dra`/`.psm`、剩余再按跨目录同 stem 配对，使多个同名本地封装可进入人工确认而非被折叠；新增配对单测。
- `models.rs` / `types.ts`：`CisColumnMeta.comment`、`CisAutofillBatchPayload.runId`、`CisAutofillProgressEvent` 同步。

### 1.2 前端

- `entry-dialog.tsx`：
  - `clearedFields` 泛化：任意字段手动清空即记录列名，重新填写后移除；切换/重选自动补全候选时不会回填已清空字段；采用本地封装候选时移除 `PCB_Footprint` 的清除标记。
  - 订阅 `onCisDbAutofillProgress`，按 `runId` 过滤事件并逐行应用结果；顶部显示 `正在查询立创 completed/total...` 进度，行状态随事件逐条刷新；最终批次响应继续兜底完整结果。
  - 来源徽标与来源详情不再直接展示后端中文 `source.label`，改用 `formatSourceLabel`/`evidence` 本地化输出；候选 `Item` 选中高亮补全 `ring-1 ring-primary`。
- `entry-fields.tsx`：`安装方式` 模板默认占位 `表贴 / 插件 / 人工` 在初始值中清空；空值时提示「未确定时留空，请人工确认 SMT 或插件」；字段说明展示 `column.comment`。
- `browse-panel.tsx`：列头 `title` 追加列注释。
- `classification-panel.tsx`：分类列表展示并支持搜索 `remark`（备注）。
- `cis-db-view.tsx`：测试连接加入请求序号 `testRequestRef`，切换/删除配置、卸载后丢弃迟到响应，避免旧结果污染新配置状态；`selectProfile` 同时重置 `testing`。
- `profile-dialog.tsx` / `storage-settings-dialog.tsx`：保存/删除进行中拦截 Escape/遮罩/关闭按钮关闭对话框，取消与保存按钮在删除中禁用。
- `api/cis-db-api.ts` / `types.ts`：新增 `onCisDbAutofillProgress` 订阅绑定与进度事件 DTO；`cis-db-api.ts` 与 16 个已注册 Tauri 命令一一对应。
- `i18n/locales/{zh,en}/cis-db.json`：新增进度、备注、安装方式空值提示与列注释相关文案，修正历史写法选项描述；328 个键及占位符中英文完全一致。

### 1.3 测试与质量门禁

- 新增/扩展 Rust 单测 11 项（相对 CIS-5 导出后的 76 项）：24 表白名单、bundle 元数据/封装链、`FP_` 兜底、缓存时间戳、非法料号拦截、原子归档暂存、安装方式模板默认值清理、规格书占位料号跳过、跨目录同名封装配对、权限作用域过滤；扩展引脚数解析断言。
- 新增前端脚本测试：
  - `npm run test:cis-locale`：`cis-db.json` 中英文 328 键集合、非空值与 `{{placeholder}}` 一致性。
  - `npm run test:cis-contract`：`cis-db-api.ts` 16 个命令与 `lib.rs` 注册命令、`cis_db/mod.rs` 命令函数、自动补全进度事件名一致性。
  - `npm run test:cis-export`（4 passed）与 `npm run test:footprint-check`（10 passed）继续通过；`test:cis-export` 测试辅助列元数据补充 `comment: null`。

## 2. 验证结果（2026-12-22）

### 2.1 自动化门禁

- `cargo test --lib cis_db`：**87 passed / 0 failed / 2 ignored**（2 项忽略为需凭据环境变量的实库只读探针与 10 条实库只读模拟，本次未运行）。
- `cargo test --lib lcsc::client::tests`：**4 passed**。
- `cargo check --bins`：通过；仅 3 条既有其他模块 warning（`FC_MAX_EXPOSED_PIN_ENTRIES`、`FC_MAX_EXPOSED_PIN_CHARS`、`dispose_scope`），CIS 模块无新增 warning。
- `npm run check:ui`：Passed（108 files + index.css，0 violations）。
- `npx tsc --noEmit`：通过。
- `npm run build`：通过（仅既有 chunk size / Vite 插件耗时提示）。
- 前端测试：`test:cis-export` 4 passed、`test:cis-locale`（328 keys）通过、`test:cis-contract`（16 commands）通过、`test:footprint-check` 10 passed。

### 2.2 浏览器离线 mock 验收

- 早期 Phase 5 临时 Vite harness 挂载真实 `CisDbView`（测试后已删除）：覆盖 `vega`/`nova`/`lyra`/`maia`/`mira`/`luma` 6 主题 × 浅色/深色 × `400px`/`1280px` 共 24 组合，未发现横向溢出，Card ring/shadow 完整可见；验证空 profile、分类加载/错误、查询空态/错误、只读禁用、导出菜单与 CSV 导出 payload、存储设置与录入对话框在 400px 下适配。
- 最终针对最新 UI 改动再次使用临时 harness（测试后已删除、开发服务器已停止）验证：
  - 分类面板展示 `备注：共用前缀：测试备注`，按备注搜索可过滤到对应分类；数据浏览表头 `备注` 列 `title` 含列注释 `测试列注释`。
  - 自动补全批次携带 `runId`；进度依次显示 `正在查询立创 0/3...` → `1/3` → `2/3` → `3/3`，同时行状态逐行从「查询立创...」变为「立创已匹配 / 待选择候选 / 无匹配 · 手工填写」，最终汇总为已匹配 1、待选择 1、无匹配 1。
  - 多候选行选中项带 `ring-1 ring-primary`；选择候选 A 后将 `封装名` 清空，再切换候选 B，`描述`/`厂家` 随候选更新而 `封装名` 保持空白（覆盖已清空字段保护）。
  - 未自动补全行的 `安装方式` 模板默认值已清空，显示「留空（人工确认）」及提示「未确定时留空，请人工确认 SMT 或插件。」；字段说明显示列注释。
  - 切换英文后来源区显示 `LCSC · S2 prefill` / `Internal rule · I internal rule` 与 `Evidence:`，不再出现后端原始中文 `立创 · S2 预填` / `物料编码规则`。
  - 浏览器控制台无运行时错误。

## 3. 未验证/残余风险（需授权或后续评估）

1. **真实数据库写入验收**：未提供仅 `SELECT + INSERT` 受限账号，未执行真实 INSERT、1062、事务回滚与真实 GBK 落库验证；只读副本及源库未修改。仍按 `2026-12-22-cis-db-next-steps.md` 任务 0 等待用户授权。
2. **真实 NAS**：未访问/写入 `\\192.168.10.100\仪器研发部\研发资料类`；真实可达性、权限、长路径、并发归档与清理待授权验证。
3. **真实 LCSC 网络**：未执行真实搜索/规格书 PDF 下载小样本；缓存时间戳、bundle 精确过滤、占位料号拦截已由单测覆盖，真实接口字段漂移与 PDF 直链可得率待抽样。
4. **桌面端 Tauri 联调**：真实 Tauri `save` 保存对话框、`write_text_file`/`write_binary_file` 大文件写入、Tauri 事件监听（真实 IPC 下的逐行进度）未在桌面端运行；浏览器 mock 已验证协议与 UI 逻辑。
5. **CSV 公式注入**：CIS-5 导出按数据库原值生成 CSV（RFC4180 转义），未对以 `=`/`+`/`-`/`@` 开头的单元格做前缀中和，避免改动 `-40℃` 等合法测量值；打开来源不可信 CSV 时 Excel 可能将前缀识别为公式。xlsx 使用 `inlineStr` 文本单元格，不受此影响。建议优先使用 xlsx 或在受控查看器中打开 CSV；如后续要求严格中和，需同步扩展 `bom-export.ts` 与导出规则。
6. **表格横向滚动**：`browse-panel` 使用 shadcn 原生 `<Table>`（其 `.cn-table-container` 自带 `overflow-x-auto`）并外包 `ScrollArea orientation="both"`；在 Windows 下可能出现细横向滚动条。未修改共享 `Table` 原语或 `.cn-*` 样式以遵守 UI 规范，如需消除应统一调整设计系统表格原语。
7. **`write_binary_file` 大文件性能**：Tauri 命令以 JSON number 数组传递 xlsx 字节，50000 行导出时序列化/IPC 体积较大；真实上限/性能待桌面端实测，超限错误已由后端显式返回。
8. **完整 UI 自动化**：当前为离线单测 + 临时浏览器 mock harness，没有提交长期 UI E2E 用例；测试连接竞态与对话框关闭守卫由代码审查与实现保障，未做浏览器交互自动化。
