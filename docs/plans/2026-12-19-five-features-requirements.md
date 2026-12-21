# BoomFlow 五项新功能需求定稿

- 日期：2026-12-19
- 状态：已定稿（需求确认完成，进入实现前真机探针与开发；2026-12-21 补充 CIS 写入约束：仅新增、单次最多 10 条记录；补充 1.5 标准依据与来源分级、1.6 字段填写规则（含规格书最终路径规则与严格 GBK）与 1.6.6 已有封装复用）
- 基线：BoomFlow v0.3.16（上游 `4e5cc09`）+ `docs/reviews/` 提交（`ee914cc`），开发分支 `dev`
- 目标环境：Cadence Allegro PCB Editor SPB **17.4 + High Speed option**（允许在真实 Allegro 上验证）；Windows 桌面端
- 数据库环境：本机 MariaDB 10.11.20，已有 CIS 元件库 `cadencelib`

本文件是以下五项新功能的唯一需求基线：

1. CIS 元件库数据库录入（写入已有 MariaDB 数据库）
2. XCross 叠层模板配置（含阻抗参数表）
3. Constraint Manager 结构化模板配置
4. 图号字符丝印
5. Text Block 表一键导入

---

## 0. 全局约定与约束

- **G-1 架构沿用现有垂直切片**：`Frontend/src/features/boomflow/tools/definitions.ts` → 懒加载 React 视图 → `api/*.ts`（`bindApiMethod`）→ Rust `#[tauri::command]`（`lib.rs` `generate_handler!` 注册）→ `bridge.rs` → Go 桥 → `Cadence/allegro/tools/*.il`。不修改 Go 桥；CIS 功能不经过桥接（Rust 直连 MariaDB），不改 Capture Tcl/SKILL。
- **G-2 SKILL 约定**：工具文件放 `Cadence/allegro/tools/<tool>.il`，入口函数统一 `boomflow_<Tool>_<Action>`；文件与字符串常量纯 ASCII；返回单行 JSON（`{"ok":true,...}` / `{"ok":false,"error":"..."}`）；大参数/大结果经 `util::ascii_temp_dir()` 下临时文件交换；所有新增 SKILL 调用加 `getd` 保护。
- **G-3 前端约定**：遵守 `AGENTS.md` 的纯 shadcn/ui 6 主题规范；补全 zh/en `constants.json` 与独立 i18n 命名空间（`i18n/index.ts` 注册）；每个前端改动必须通过 `npm run check:ui`、`npx tsc --noEmit`、`npm run build`。
- **G-4 模板持久化**：XCross、Constraint Manager、Text Block 模板保存于 `portable::app_data_dir(app)/templates/<kind>/`（元数据索引 + 每模板 JSON，`schemaVersion`，原子写：临时文件 + rename，保留 `.bak`，解析失败显式报错）。内置模板可随仓库数据文件分发；支持 JSON 导入/导出用于团队分享。UI 偏好才用 localStorage。
- **G-5 安全**：
  - 写数据库的 SQL 全部参数化；表名/列名只来自 `information_schema` 内省白名单并用反引号引用；不提供 DDL/ALTER/DROP/清表；CIS 写入仅允许 INSERT（不提供 UPDATE/DELETE），单次写操作最多 10 条记录（详见 1.2 CIS-3/CIS-7/CIS-8）。
  - CIS 连接密码沿用 `custom_skill.rs` 的 Windows DPAPI 加密单独保存，不写 `settings.json`，不回传前端、不写日志。
  - 写操作改 Allegro 设计前，按既有惯例备份 `.brd` 到 `<designDir>/.boomflow_backup/<name>_<purpose>_<timestamp>.brd`（XCross/CM 提供应用前备份；无法获取设计路径时阻断写入并提示）。
  - 删除/覆盖类操作需二次确认，结果逐项报告。
- **G-6 版本范围**：仅要求兼容 Allegro 17.4 + High Speed，不实现 16.6/17.2/25.x 的差异逻辑；仍用 `getd` 防函数不存在。
- **G-7 真机验证**：实现每个 Allegro 功能前（或同步进行）在真实 Allegro 17.4 上跑最小探针确认 API 行为；文档中标注“需实测”的接口点必须先验证再固化实现。
- **G-8 版本库与交付**：新增文件/命令/类型按现有约定注册；Rust 新增逻辑配单测；前端改动过门禁；Go 侧无改动。

---

## 1. 需求一：CIS 元件库数据库录入（MariaDB，写入已有 `cadencelib` 库）

### 1.1 目标与现状

- 新工具：Capture 分类下的 **「CIS 元件库」**（id `capture-cis-db`，`requiresBridge: none`，不依赖 Capture 运行）。
- BoomFlow 直接连接并访问已有 MariaDB 数据库 `cadencelib`（读取 + 仅新增写入）；**不新建库、不新建表、不改表结构，不修改/不删除已有记录**。
- 实际库结构（只读账号 `boomflow_ro` 已核实）：
  - 服务器 MariaDB 10.11.20；实际库名 `cadencelib`（注意不是 `cadencelib_slave`）；默认字符集 gbk（`物料编码分类` 为 utf8mb4）；`sql_mode` 含 `ANSI_QUOTES, STRICT_TRANS_TABLES`。
  - 共 26 张表、661 列：
    - 24 张器件分类表：`ic`、三极管、二极管、五金、光电器件、光耦、发光器件、变压器、场效应管、开关、显示屏、机电、模块、滤波器、电压保护、电声、电容、电感、电流保护、电阻、线材、连接器、配件、频率控制。
    - `物料编码分类`（109 行，已实查）：`id` 自增主键、`编码前缀` varchar(11)（非唯一索引）、`大类名称`、`小类名称`、`物料名称`、`数据库表名`、`NAS目录`（可空）、`备注`；`数据库表名` 映射到实际表（`IC` → `ic`，其余同名）；`(数据库表名, 物料名称)` 无重复，可唯一定位分类行；大类分布：电子物料 96 行（23 表）、结构物料 8 行（五金）、特殊 3 行（五金）、半成品物料 2 行（配件）；全部 109 行 `编码前缀` 均符合 `DD.DD.DD`。
    - `tmpprts`（4 列）：临时/测试数据，**不展示、不写入**。
  - 24 张分类表共同结构：`ID` int(11) 自增主键（不写入，由数据库生成）；`物料编码` 唯一键；`(原厂料号, 厂家)` 联合唯一键；通用字段约 20 个（`Part_Type`、`Value`、`厂家`、`原厂料号`、`封装名`、`安装方式`、`PCB_Footprint`、`Schematic_Part`、`立创料号`、`规格书`、`描述`、`供应商`、`单价`、`库存`、`3D`、`Pspice_Model`、`替代1`、`替代2`、`使用场景`、`工作温度` 等）；各分类有专有参数列（如连接器 PIN数/间距/排数、电阻 精度/温漂/耐压/功率）。绝大多数为 `varchar(255/250)`，全库唯一的 `enum` 列是 `电压保护.Part_Type`（`enum('TVS','ESD')`）。（2026-12-21 实库复测修正：`电压保护.Part_Type` 当前实际为 `varchar(255)`，24 张表当前均无 `enum` 列；实现按 `information_schema` 动态读取，后续如改为 enum 自动生效。）
  - `物料编码` 为 13 位：`编码前缀(A.B.C) + "." + 4 位流水`，如 `01.14.01.0001`。
  - 历史数据中默认值含占位字符串（`'必填'`、`'NULL'`、`'NC'`、`'SMD'`、`'新选器件'`、`'F/X/V'`、`'-℃~+℃'` 等）；`物料编码分类` 存在共用前缀（`01.08.01` 4 行、`01.13.01` 3 行、`01.14.08` 2 行，备注注明“共用前缀/归并同目录”）、制度特殊编码（`00.00.00` 探针；`99.00.00` 测试点、焊盘，属「特殊」大类，无 NAS 归档）、`NAS目录` 为空 14 行（结构物料/半成品/特殊及线材 FPC/FFC线）与改号历史备注（IVD模块→`01.16.09`、分流电阻→`01.02.06`、FPC/FFC线→`01.23.05`，旧号历史行保留）；新功能不得依赖这些表“干净”。
  - 物料编码实查：24 张分类表共 1921 行，其中 1919 行 `物料编码` 符合 13 位格式；电阻表有 2 行历史异常码 `01.020.1.0820`、`01.020.1.0821`（不参与前缀取号，手工校验仍按 13 位格式）。
  - `Part_Type` 实查：23 张表为 varchar(250/255)，初始实查中 `电压保护.Part_Type` 为 enum('TVS','ESD')；2026-12-21 复测实库 `电压保护.Part_Type` 为 `varchar(255)`，全库 0 个 enum 列，新录入按实际元数据动态校验；各表历史 `Part_Type` 取值与 `物料名称` 一致（`电压保护` 的 `TVS`/`ESD` 均合法）；唯一例外是 `发光器件` 实际数据中有 `白光LED`（1 行），`物料编码分类` 未登记该分类行。

### 1.2 功能需求

- **CIS-1 连接配置**
  - 连接配置存 `app_data_dir/cis_db/profiles.json`：name、host、port、user、database、charset（目标表字符集，默认 `gbk`；24 张器件分类表严格为 GBK；传输连接固定 `SET NAMES utf8mb4` + 应用层 GBK 预校验）、只读开关（默认开）、是否启用 SSL（可选，Phase 1 暂未启用 TLS）。密码用 DPAPI 单独加密保存。
  - 提供连接配置增删改、测试连接、显示服务器版本、当前用户与权限（只读/可写）。
  - 开发/读取验证可用只读账号（如本机 `boomflow_ro`）；真正录入需在应用配置中填入对目标库有 `SELECT + INSERT` 权限的账号（建议受限账号，不用 root；不授予也不需要 `UPDATE/DELETE` 权限）。
- **CIS-2 分类导航与表浏览**
  - 从 `物料编码分类` 读取分类树（大类名称 4 类：电子物料/结构物料/特殊/半成品物料）→ 小类名称/数据库表名 → 物料名称 → 编码前缀/NAS目录；`数据库表名` 与真实表名按大小写不敏感匹配（`IC`→`ic`）；`(数据库表名, 物料名称)` 无重复可唯一定位；同时提供实际表列表兜底。
  - 24 张分类表可读、仅可新增（INSERT）；`物料编码分类` 只读展示（用于带出前缀/目录/Part_Type）；`tmpprts` 不展示。
  - 字段、字段顺序、类型、可空、默认值、注释、枚举选项全部从 `information_schema.columns` 动态读取，不硬编码任何分类表的列。
  - 表格支持服务端分页、按列/全文搜索筛选、排序（按 `ID` 等）。
- **CIS-3 单条新增（仅允许新增，不可编辑/删除）**
  - 新增：按当前分类表的列生成表单；`ID` 由数据库自增生成，不写入（表单不出现/只读展示）；其他列按库默认值预填（原样保留 `'必填'`、`'NULL'`、`'NC'` 等历史占位；其中默认值为 `'必填'` 的列在界面高亮提示需填写/替换）；不把占位符当业务校验规则。字段填写规则详见 1.6。
  - 字段校验：类型/长度（varchar 最大长度）、NOT NULL 且无默认值时必填、`enum` 列用下拉框、`物料编码` 唯一、`(原厂料号, 厂家)` 唯一；重复时捕获数据库 1062 错误并给出可读提示。
  - **仅允许 INSERT**：界面不提供编辑（UPDATE）、删除（DELETE）入口；Rust 后端只暴露查询与新增命令，不提供任何 UPDATE/DELETE 语句或命令（代码层硬性拒绝）。所有写操作参数化 SQL、单行事务、记录受影响行数。
  - 区分 NULL 与空字符串：未填写且列为可空时可选择写入 NULL；有默认值且未改动时交给数据库默认值。
- **CIS-4 物料编码建议**
  - 选择分类（`数据库表名` + `物料名称`）后，带出 `编码前缀`、`NAS目录`，并默认 `Part_Type = 物料名称`（可改）；若目标表 `Part_Type` 为 `enum`（如 `电压保护.Part_Type`），仅当 `物料名称` 命中枚举选项时才作为默认，否则保留库默认值/空并以下拉选择为准，不填入非法值。
  - 格式：`物料编码` 固定 13 位字符，形如 `编码前缀(A.B.C) + "." + 4 位流水`（`^\d{2}\.\d{2}\.\d{2}\.\d{4}$`，如 `01.14.01.0001`）；`编码前缀` 取自所选分类行的 `物料编码分类.编码前缀`。
  - 自动建议 `物料编码 = 编码前缀 + "." + 4 位流水(0001..9999)`：流水号取当前表中符合“该前缀 + `.` + 4 位数字”格式的既有 `物料编码` 的最大流水 + 1（无则 `0001`）；同批新增多行时按表格行序逐行递增，跳过/未实际写入的行不占用流水号；整批回滚不消耗已建议流水（下次按库内最大值重新建议）；若流水将超过 `9999`，该行不给出自动建议并提示手工填写。
  - 允许手工修改 `物料编码`，保存前校验 13 位格式（同上）与唯一性；并发/重复由数据库唯一键兜底，捕获 1062 并给出可读提示。选择到共用前缀（`01.08.01`/`01.13.01`/`01.14.08`）、制度特殊编码（`00.00.00` 探针、`99.00.00` 测试点/焊盘）或 `NAS目录` 为空的分类（14 行）时，带出并展示该行 `备注`、给出提示但不阻断（人工确认后仍可保存）；前缀不符合 `A.B.C` 格式时同样警告不阻断。
- **CIS-5 型号列表批量粘贴录入**
  - 用户先选定器件分类，然后在“批量粘贴器件型号”框中粘贴型号列表；支持按换行、Tab、英文/中文逗号、分号分隔，自动去空白、去重，并显示识别条数。
  - **单次写入上限 10 条**：识别去重后超过 10 条时，明确提示“单次最多写入 10 条”，要求删减到 10 条以内或分批录入；不允许自动截断后静默写入。
  - 输入类型识别（见 1.5.3）：粘贴内容先判别类型——立创料号（`C`+数字）走 CIS-6 立创料号定位路径；可判定的原厂料号（MPN）默认填入 `原厂料号` 列；规格描述（如 `10kΩ 1% 0603`）不直接视为原厂料号，须先检索候选并经用户确认后回填。
  - 解析为目标表的可编辑多行表格：`原厂料号` 按上一识别结果填入；其他列预填库默认值；`物料编码` 按 CIS-4 逐行建议；`Part_Type` 默认分类的物料名称（`enum` 列按 CIS-4 的枚举规则校验）。
  - 每行自动做本地 `cadencelib` 查重：仅针对所选单表，已存在相同 `原厂料号`（或 `(原厂料号, 厂家)`）时标记“已存在”（显示已有 `ID/物料编码/厂家`，默认跳过；可展开查看或改为手工新增）。**同型号只要求在单表内约束，不做跨表查重/阻断。**
  - v1 不提供整表 CSV/Excel 文件导入；支持把当前浏览/筛选结果导出为 CSV/xlsx（复用 `bom-export.ts` 思路）。
- **CIS-6 型号参数自动补全（立创/EasyEDA）**
  - 复用现有 `Frontend/src-tauri/src/lcsc/client.rs`：
    - 关键字/型号搜索：`search_pro_lceda(query, limit)`，无结果时回退 `search_pro_lceda_devices(query, limit)`（覆盖已下架/商城无货型号）。
    - 若粘贴的是立创料号（`C`+数字），用现有 `extract_lcsc_codes_if_batch` / LCSC 编号路径直接定位。
    - 需要更多字段时按现有 `fetch_component_raw` / `fetch_component` 获取 `device_info.attributes` 等。
  - 匹配规则：优先 `Manufacturer Part`/`model` 与输入型号忽略大小写精确相等的候选；唯一精确匹配自动填入；多个候选或 0 匹配时状态为“待选择/无结果”，由用户人工选择候选或手工填写，不阻断录入。
  - 自动填充字段范围（可编辑，带来源标记“本地库/立创/手工”与依据等级/证据，见 1.5）：

    | 数据库列 | 自动来源 |
    |---|---|
    | `原厂料号` | 用户输入型号 / 候选的 Manufacturer Part |
    | `厂家` | Manufacturer / brandName |
    | `立创料号` | LCSC 编号（如 `Cxxxx`） |
    | `封装名` | Supplier Footprint / standard |
    | `描述` | name + `device_info.description` |
    | `Value` | 从器件名/描述/attributes 尽力提取；不确定则留空 |
    | `单价` | 搜索结果价格（有则填，标注“查询时点”） |
    | `库存` | 搜索结果库存（有则填，标注“查询时点”） |
    | `安装方式` | 贴片封装 → `SMT`，插件封装 → `插件`（判定不了留空人工确认，规则见 1.6.3） |
    | `规格书` | **建议填**：保存提交时才从立创下载到本地临时区，再归档到 NAS 的 `<NAS目录>\<厂家>\<型号文件夹>\<原厂料号>.pdf`；PDF 固定命名为 `原厂料号.pdf`；字段存相对路径 `\硬件\器件资料库\<NAS目录>\<厂家>\<型号文件夹>\<原厂料号>.pdf`；无渠道/失败时留空并提示人工补充（规则见 1.6.4） |
    | `PCB_Footprint` | **建议填**：优先复用本地封装库已有封装名（见 1.6.6）；未命中时取 BoomFlow 立创库生成器的封装名 `footprint_name`；**不做历史风格改写**（规则见 1.6.5） |
    | `Schematic_Part` | **建议填**：格式必须为 `<库路径前缀>\<symbol名称>`（如 `IC\nRF54L15`）；`symbol名称` 可用原厂料号或历史带前缀写法，合理且不重复即可（规则见 1.6.5） |
    | 分类专有参数（精度/耐压/功率/工作电压等） | 仅当属性与列含义明确对应时填充；不可靠时留空人工补 |

  - 查询需设置超时、有限并发与缓存（按型号缓存查询结果，失败不阻断）；界面显示逐行查询状态与进度。
  - 不自动填充 `3D`、`Pspice_Model`、`替代1/2`（留默认值/人工）；`规格书`、`PCB_Footprint`、`Schematic_Part` 为建议填，完整字段规则见 1.6。
- **CIS-7 批量保存**
  - 保存前逐行校验必填/长度/唯一键/编码格式；错误行高亮并给出原因。
  - **硬性上限 10 条**：单次批量保存最多 10 条记录（单条新增为 1 条）；前端表格限制最多 10 行，Rust 命令层同样校验并拒绝超过 10 条的写入请求（不依赖界面校验）。
  - 默认整批事务（只含 INSERT）：全部行校验通过才一起提交，任何一行失败则整批回滚并报告（不写一半）；用户修正后重试。
  - **写入错误直接提示用户**：任何数据库写入错误（唯一键 1062、严格模式、字符集/长度等）直接展示可读的行级错误与原因，不自动重试、不静默跳过。
  - 成功后刷新列表并报告新增行数/跳过的已存在行数。
- **CIS-8 只读与安全**
  - 只读开关打开时禁用所有新增/保存按钮（服务端同样拒绝写命令）。
  - **字符集严格 GBK**：24 张器件分类表均为 `gbk_chinese_ci`，落库字符集严格为 GBK。受 Rust `mysql` 驱动只接受 UTF-8 SQL 文本的限制（`SET NAMES gbk` 会使含中文表名/列名的 UTF-8 SQL 被服务器按 GBK 误解析），连接统一使用 `SET NAMES utf8mb4` 传输 SQL；**保存与搜索前在应用层使用 `encoding_rs::GBK` 对文本逐字段严格校验**，非 GBK 字符、超长值等直接给出中文行级错误提示，不依赖服务器转码兜底；MariaDB 将已校验的 UTF-8 值无损写入 GBK 列。`物料编码分类` 当前为 utf8mb4，仅只读查询；表字符集通过 `information_schema` 动态检测，**后续若所有表统一为 GBK，应用无需修改连接逻辑即可继续工作**。
  - **仅新增**：写操作只允许 INSERT，不实现、不暴露 UPDATE/DELETE；不执行任何 DDL；表/列名来自内省；`物料编码分类`、`tmpprts` 在代码层禁止写。
  - **写入量上限**：单次写操作最多 10 条记录，由前端（最多 10 行）与 Rust 命令层双重拦截，超限直接拒绝并提示；不提供无上限的批量导入接口。

### 1.3 不在一期范围

- Capture CIS 的 ODBC DSN / `.dbc` 配置助手（Phase 2）。
- 从 CIS 库放置器件到 Capture、写回 Capture 属性（Phase 2/3）。
- 整表 CSV/Excel 文件导入、`.xlsx` 解析；AI/PDF 解析补全参数。
- 编辑/删除已有记录（UPDATE/DELETE）：本工具定位为只追加录入，任何阶段均不提供。
- 编辑 `物料编码分类` 或 `tmpprts`；新增/修改表结构；多用户并发冲突控制/审计。

### 1.4 验收标准

- 用只读账号可浏览 24 张分类表数据、搜索筛选、查看 `物料编码分类`；`tmpprts` 不可见/不可写。
- 单条新增一条电阻（含自动物料编码建议）成功；重复 `物料编码`/`原厂料号+厂家` 被拦截并给出明确错误。
- 界面与 Rust 后端均不提供编辑/删除入口或命令，UPDATE/DELETE 请求被拒绝；所有写入仅产生 INSERT。
- 粘贴 10 个型号到某一分类：能识别 10 行（去重后）、本地已存在项被标记（仅所选单表内查重）、立创唯一精确匹配项自动填入公共字段（含单价/库存；保存提交时才下载规格书到本地临时区并归档到 NAS：`\\192.168.10.100\仪器研发部\研发资料类\硬件\器件资料库\<NAS目录>\<厂家>\<型号文件夹>\<原厂料号>.pdf`，`规格书` 字段存相对路径 `\硬件\器件资料库\<NAS目录>\<厂家>\<型号文件夹>\<原厂料号>.pdf`，PDF 固定命名为 `原厂料号.pdf`，无渠道/失败则留空并提示人工补充；`PCB_Footprint` 优先复用本地库已有封装名、否则用 BoomFlow 生成的封装名且不做历史风格改写；`Schematic_Part` 为 `<库路径前缀>\<symbol名称>`，同表内不重复）、无结果/多候选项可由人工选择或手工填写，全部通过后事务写入；粘贴超过 10 个型号时明确提示超限且不写入任何行。
- Rust 命令层直接收到超过 10 条的写入请求时拒绝（独立于前端校验）；任意一行校验失败时整批回滚；只读模式下所有写入口被禁用。
- 自动填充结果在界面显示来源与依据等级（如“立创 · S2 预填 / 待规格书确认”）；依据与证据元数据仅保存在应用侧，落库只写既有列；规格描述输入不会被直接写入 `原厂料号`。

### 1.5 标准依据与来源分级（第一性原理）

> 原则与封装检查「标准依据矩阵」（`2026-12-20-footprint-check-requirements.md` 第 1.1 节）一致：一条记录中的每一列都有唯一的标准依据类型，不得混用。**「来源」（值从哪里来）不等于「标准依据」（凭什么判定它正确）。**

#### 1.5.1 记录的五类断言

一条 CIS 记录不是单一事实，而是五类性质不同的断言：

| 断言类型 | 含义 | 典型字段 | 真假由谁决定 |
|---|---|---|---|
| 身份 | 这是哪个真实器件 | `原厂料号`、`厂家`、`立创料号` | 原厂对料号的定义（立创料号由立创定义） |
| 技术参数 | 它有什么性能 | `Value`、`工作温度`、`安装方式`、分类专有参数（精度/耐压/功率/PIN数/间距…） | 原厂规格书（含测试条件与版本） |
| 内部管理 | 公司如何编码/归类它 | `物料编码`、`Part_Type`、`NAS目录`、`使用场景`、`封装名` 的内部命名部分 | 内部规范（`物料编码分类`、内部 EDA 库规范） |
| 设计资产 | 它对应哪个库文件/工程决策 | `PCB_Footprint`、`Schematic_Part`、`3D`、`Pspice_Model`、`替代1/2` | 内部 EDA 库现状与工程审核 |
| 交易快照 | 渠道此刻的报价与库存 | `单价`、`库存`、`供应商` | 渠道（立创）在查询时点的真实状态，无规范性标准 |

#### 1.5.2 来源与依据等级

| 级别 | 名称 | 内容 | 在 CIS 中的用途 |
|---|---|---|---|
| **S1** | 原厂一手依据 | 原厂规格书（电气特性表、绝对最大额定值、工作条件、封装机械图、Ordering Information）、原厂官网产品页、勘误表、PCN/PDN 公告 | 型号与技术参数的权威依据；须连同测试条件、单位、规格书版本/页码引用 |
| **S2** | 渠道二级来源 | 立创/EasyEDA 搜索与 `attributes`、`Supplier Footprint` 等渠道摘要 | 检索发现、预填与交叉验证；不构成最终依据；精确匹配只证明候选 MPN 对上，不证明每个属性正确 |
| **S3** | 历史库数据 | `cadencelib` 已有记录 | 查重与复用线索；不作验证依据；`'必填'`/`'NULL'`/`'NC'`/`'新选器件'` 等占位值不是数据 |
| **S4** | 人工手填 | 用户直接输入的值 | 无依据时“来源=手工”，不是标准依据；附规格书版本/页码等证据后方可追溯 |
| **I** | 内部规范 | `物料编码分类` 的编码前缀/流水/分类/物料名称/NAS目录；内部 EDA 库命名与封装规范 | 内部管理字段与封装名写法的依据；`物料编码分类` 的共用前缀、制度特殊编码、NAS 为空等已实查，按 CIS-4 展示备注并提示（非脏数据） |
| **T** | 交易时点快照 | 立创查询时点的单价、库存 | 仅记录“渠道 + 查询时点”，不参与正确性判定 |

落地要求：

- 每个自动/手工填入的值同时保留：**来源**（本地库/立创/手工）、**依据等级**（S1/S2/S3/S4/I/T/未验证）与**证据**（候选 ID、匹配字段、查询时间；有规格书时为版本/页码）。
- 依据与证据元数据仅保存在应用侧会话、导出 JSON/报告或界面提示中，**不新增数据库列、不修改 `cadencelib` 表结构**；落库值仍只写既有列。
- 本地库已有值与外部来源冲突时只提示差异，不自动写入、不覆盖（与仅 INSERT 约束一致）。

#### 1.5.3 型号（身份）的标准依据

- **身份 =（厂家, 原厂料号）**：MPN 只在同一厂家内唯一，与 `(原厂料号, 厂家)` 唯一键一致；缺厂家不能完成身份确认。
- `原厂料号` 的权威依据是原厂规格书 Ordering Information / 官方型号命名；`厂家` 以原厂官方名称为准，立创 `brandName` 为 S2 写法，可能中英文或归属不同。
- `立创料号`（`C`+数字）仅在立创商城命名空间内是一手依据（渠道 SKU），不能替代 MPN，也可能因包装/起订量/渠道对应不同 SKU。
- `物料编码`、`Part_Type` 是内部管理标识，依据是 `物料编码分类`，外部无法验证。
- **输入类型识别**：批量粘贴/输入的“型号”必须先判别类型——原厂料号（MPN）走 MPN 检索；立创料号（`C`+数字）走立创料号定位；规格描述（如 `10kΩ 1% 0603`）是规格而不是标识符，不得直接写入 `原厂料号`，须先检索候选并经用户确认。原厂料号匹配为忽略大小写的精确相等（仅作为发现手段）；原厂后缀（包装、卷带、环保/车规等级）差异需人工确认，多候选不得自动猜测。

#### 1.5.4 参数的标准依据

- 参数 = **数值 + 测试条件 + 单位 + 规格书版本**；缺条件/单位的参数没有可判真伪的意义。
- 权威依据为原厂规格书对应章节（Electrical/Operating Characteristics、Absolute Maximum Ratings、Mechanical Data、Ordering Information）；渠道 `attributes`（S2）仅用于预填。
- 分类专有参数须通过版本化的「列 ↔ 规格书参数」映射目录（列名、规格书参数名、测试条件、单位、换算）填充；无明确映射或条件不一致时留空人工补，不臆造。
- 关键参数（耐压、功率、精度/温漂、工作温度、封装尺寸/引脚定义）在规格书关联前标注「待规格书确认」；正式签核/设计依据须回查 S1。
- `规格书` 字段：原厂 PDF 是一手依据；按 1.6.4 在保存提交时从立创下载到本地临时区，再归档到 NAS：NAS 根目录为 `\\192.168.10.100\仪器研发部\研发资料类\`，实际文件为 `<根>\硬件\器件资料库\<NAS目录>\<厂家>\<型号文件夹>\<原厂料号>.pdf`，`规格书` 字段存去掉 NAS 根目录后的相对路径 `\硬件\器件资料库\<NAS目录>\<厂家>\<型号文件夹>\<原厂料号>.pdf`；文件名固定 `原厂料号.pdf`（不保留立创下载文件名）；无下载渠道/失败时提示人工补充；后续按 `2026-12-20-footprint-check-requirements.md` 第 10 节记录版本/哈希/页码作为证据锚点。

#### 1.5.5 字段—标准依据矩阵

| 字段 | 断言类型 | 权威标准依据 | 方案来源 | 依据等级/处理 |
|---|---|---|---|---|
| `原厂料号` | 身份 | 原厂规格书 Ordering Information / 原厂命名规则 | 用户输入 / 候选 Manufacturer Part | S1；须与 `厂家` 共现确认 |
| `厂家` | 身份 | 原厂官方名称 / 规格书 | 立创 Manufacturer / brandName | S2 预填；以原厂名称为准，与候选 MPN 一同确认 |
| `立创料号` | 身份（渠道 SKU） | 立创商城 | 立创接口 / 用户输入 | 立创命名空间的一手依据；不替代 MPN |
| `物料编码` | 内部管理 | `物料编码分类` 编码规范（前缀 + 4 位流水） | 本表按前缀最大流水建议 | I；仅建议、可手改 |
| `Part_Type` | 内部管理 | `物料编码分类` 物料名称 | 分类默认 | I；可改 |
| `NAS目录` / `使用场景` / `供应商` | 内部管理 | `物料编码分类` / 内部约定 | 分类带出 / 手填 | I |
| `封装名` | 技术 + 内部命名 | 规格书封装信息 + 内部 EDA 库封装命名规范 | 立创 Supplier Footprint | S2 建议 + I；以本地库命名为准 |
| `描述` | 派生描述 | 规格书标题/特性（S1）或渠道描述（S2） | 立创 name + description | S2 预填，展示用途 |
| `Value` | 技术参数 | 规格书 / MPN 命名规则 | 从器件名/描述/attributes 尽力提取 | S2 预填；不确定留空 |
| 分类专有参数（精度/耐压/功率/PIN数/间距等） | 技术参数 | 规格书对应参数表（含测试条件） | 立创 attributes（经 1.5.4 映射目录） | S2 预填；关键参数标「待规格书确认」 |
| `工作温度` | 技术参数 | 规格书工作条件 / 封装形式 | 立创 attributes | S2 预填 |
| `安装方式` | 技术参数 + 内部约定 | 封装形式（贴片/插件） | 立创封装类型 + 1.6.3 取值约定 | 贴片→`SMT`、插件→`插件`；不确定留空人工确认 |
| `规格书` | 一手依据 | 原厂 PDF（版本/哈希/页码） | 保存时立创下载 → 本地临时区 → 归档 NAS；固定命名 `原厂料号.pdf`，字段存相对路径 `\硬件\器件资料库\<NAS目录>\<厂家>\<型号文件夹>\<原厂料号>.pdf` | 建议填；PDF 本身 S1，路径为归档定位，见 1.6.4 |
| `单价` / `库存` | 交易快照 | 渠道查询时点 | 立创搜索结果 | T；标注查询时点，非规范性依据 |
| `PCB_Footprint` / `Schematic_Part` | 设计资产 | 内部 EDA 库 / BoomFlow 库生成结果 | `PCB_Footprint`：优先本地已有封装名，否则 `footprint_name`；`Schematic_Part`：`<库路径前缀>\<symbol名称>` | 建议填；可改，见 1.6.5、1.6.6 |
| `3D` / `Pspice_Model` / `替代1/2` | 设计资产 | 内部 EDA 库规范 / 工程审核 | 不自动填 | 留默认值或人工 |
| `'必填'` / `'NULL'` / `'NC'` 等占位 | 非断言 | 无 | 历史默认值 | 不作验证依据，仅原样保留并提示 |

#### 1.5.6 与 CIS-1 ~ CIS-8 的落地约束

1. **自动填充定位为 S2 预填**：立创/EasyEDA 自动填写的字段在界面显示来源与依据等级；无 S1 依据的参数统一标「未验证 / 待规格书确认」，不得冒充实证。
2. **身份解析先于填充**（1.5.3）：CIS-5 粘贴输入先分类，规格描述不直接写入 `原厂料号`；CIS-6 匹配须与厂家共现确认，多候选由人工选择。
3. **参数映射目录化**（1.5.4）：分类专有参数映射需可版本化维护与审阅；未映射、条件不一致或单位无法确认时留空。
4. **内部规范自洽**：`物料编码分类` 的共用前缀、制度特殊编码（`00.00.00`/`99.00.00`）与空 NAS 目录按 CIS-4 展示备注并提示，不当作脏数据阻断；内部封装名以本地 EDA 库为准，不采信渠道写法的自动替换。
5. **证据闭环**：规格书关联前，数据库中的参数只代表 S2 渠道摘要；后续按 footprint-check 第 10 节补型号 → 规格书关联，使 S1 证据可追溯。
6. **不改库结构、不覆盖历史**：依据/证据元数据保留在应用侧；历史库仅作查重与线索，冲突只提示。

### 1.6 字段填写规则（2026-12-21 确认）

> 所有列动态取自 `information_schema.columns`；下表覆盖 24 张分类表的 18 个共同列 + 高频列（`使用场景`/`替代1`/`替代2`/`工作温度`），新分类按列名匹配同一规则。写入只做 INSERT，**`ID` 不写入**。

#### 1.6.1 通用规则

| 类别 | 列 | 规则 |
|---|---|---|
| 数据库生成 | `ID` | `int` 自增主键，由数据库自动生成；表单不出现/只读，INSERT 列清单不包含 `ID`，不手工赋值 |
| 必填（身份） | `原厂料号`、`厂家` | 由输入/立创候选确定；`(原厂料号, 厂家)` 唯一，重复由唯一键拦截并给出可读提示 |
| 必填（内部管理） | `物料编码`、`Part_Type` | `物料编码` 按 CIS-4 自动建议（可手改，13 位格式校验）；`Part_Type` 默认 `物料编码分类.物料名称`（可改），枚举表按枚举校验（见 1.6.2） |
| 建议填（可留空/可手改） | `立创料号`、`封装名`、`描述`、`Value`、`规格书`、`PCB_Footprint`、`Schematic_Part`、`安装方式`、`工作温度`、分类专有参数、`单价`、`库存`、`供应商`、`使用场景` | 有把握则自动预填并标注来源/依据；无依据或不确定时留空，不阻断保存 |
| 不自动填 | `3D`、`Pspice_Model`、`替代1`、`替代2` | 保留库默认值或人工填写 |
| 库默认值 | 其余列 | 新建时按库默认值预填（原样保留 `'必填'`/`'NULL'`/`'NC'` 等历史占位）；默认值为 `'必填'` 的列高亮提示需填写/替换；`NOT NULL` 且无默认值的列保存前必须给出非空值 |

#### 1.6.2 `Part_Type` 与枚举差异（实查确认）

- 24 张分类表均有 `Part_Type`：23 张为 `varchar(250/255)`，**`电压保护.Part_Type` 在初始实查中为 `enum('TVS','ESD')`**（可空，默认 NULL；现有数据 ESD 28 行、TVS 15 行）。初始结论为 `电压保护` 插入时只能取 `TVS` / `ESD`；**2026-12-21 实库复测修正**：`电压保护.Part_Type` 当前实际为 `varchar(255)`、全库 0 个 enum 列，新录入按 `information_schema` 实际元数据动态处理（若为 enum 则只允许枚举选项，否则按普通字符串校验）。
- `物料编码分类` 中 `电压保护` 的两行：`01.07.01 TVS`、`01.07.02 ESD`，二者均为合法取值；因此默认值 `Part_Type = 物料名称` 对 `电压保护` 同样成立，界面在有 enum 元数据时使用枚举下拉框，否则按普通字段输入。
- 其余 23 张表中：`ic.Part_Type` 为 `NOT NULL DEFAULT '必填'`，`配件.Part_Type` 为 `NOT NULL` 且无默认值——这两个表保存前必须显式给出 `Part_Type`（默认填 `物料名称`），不得把 `'必填'` 占位直接落库。
- 若未来枚举表的 `物料名称` 未命中枚举选项，不自动填入非法值，保留默认/空并由下拉框人工选择。

#### 1.6.3 `安装方式`

- 统一取值：**贴片封装 → `SMT`；插件封装 → `插件`**。
- 判定来源：优先采用 BoomFlow 从立创/EasyEDA 获取的封装类型/封装名（SOT-23、QFN、DFN、0402/0603、SOIC 等贴片封装 → `SMT`；DIP、TO-220、排针、通孔等 → `插件`）；判断不了时留空并提示人工确认，不猜测。
- 历史库存在混合写法（`SMD`、`直插`、`DIP`、`手工焊接` 等）；新录入统一使用 `SMT` / `插件`，不改历史数据。

#### 1.6.4 `规格书`（建议填，自动下载归档）

> **最终确认（2026-12-21）**：
> - **NAS 根目录**：`\\192.168.10.100\仪器研发部\研发资料类\`
> - **NAS 实际存档路径**：`NAS 根目录` + `\硬件\器件资料库\<NAS目录>\<厂家>\<型号文件夹>\<原厂料号>.pdf`
> - **型号文件夹**：位于 `厂家` 之后，名称取 `原厂料号`；PDF 存放在该型号文件夹内。
> - **`规格书` 字段值**：不含 NAS 根目录的相对路径，即 `\硬件\器件资料库\<NAS目录>\<厂家>\<型号文件夹>\<原厂料号>.pdf`。
> - PDF 文件名固定为 `原厂料号.pdf`，不保留立创下载的原文件名。
> - **保存提交时才下载**：先下载到本地临时区，校验后再归档到 NAS；自动补全/预览阶段不下载。
> - 目标目录内不做多 PDF 选择：只认文件名等于 `原厂料号.pdf` 的文件，其他 PDF 不参与、不删除。
> - `规格书` 列 24 张表均为 `varchar(255)`；字段值（相对路径）超过 255 字符时提示人工简化，不自动截断。

- 定位：**建议填**，非必填，不阻断保存，可人工编辑/补填。
- 来源：复用现有立创规格书通道——`Frontend/src-tauri/src/lcsc/client.rs` 的 `download_datasheet_pdf_to_path(dest_path, lcsc_code, datasheet_url)`（`datasheet_url` 来自立创/EasyEDA 元件数据；失败/非 PDF 返回 `LCSC_NO_DATASHEET`、`LCSC_DATASHEET_NOT_PDF` 等）；目标文件已是有效 PDF 时直接复用，不覆盖。
- 路径构造与示例：
  - 字段值：`\硬件\器件资料库\` + `物料编码分类.NAS目录` + `\` + `厂家` + `\` + `原厂料号`（型号文件夹）+ `\` + `原厂料号` + `.pdf`
  - NAS 实际路径：`\\192.168.10.100\仪器研发部\研发资料类` + 字段值（拼接时不重复斜杠）
  - 示例 1（`IC` / `CPU&MCU`，`NAS目录 = 14-IC类\1-CPU&MCU`，厂家 `Nordic`，原厂料号 `nRF54L15`）：
    - NAS 实际存档：`\\192.168.10.100\仪器研发部\研发资料类\硬件\器件资料库\14-IC类\1-CPU&MCU\Nordic\nRF54L15\nRF54L15.pdf`
    - `规格书` 字段：`\硬件\器件资料库\14-IC类\1-CPU&MCU\Nordic\nRF54L15\nRF54L15.pdf`
  - 示例 2（`二极管` / `稳压二极管`，`NAS目录 = 11-二极管\2-稳压二极管`，厂家 `CJ(江苏长电/长晶)`，原厂料号 `MMSZ4702`）：
    - NAS 实际存档：`\\192.168.10.100\仪器研发部\研发资料类\硬件\器件资料库\11-二极管\2-稳压二极管\CJ(江苏长电_长晶)\MMSZ4702\MMSZ4702.pdf`
    - `规格书` 字段：`\硬件\器件资料库\11-二极管\2-稳压二极管\CJ(江苏长电_长晶)\MMSZ4702\MMSZ4702.pdf`
  - `厂家` / `原厂料号` 中的 Windows 文件名非法字符（`< > : " / \ | ? *`）用 `_` 替换（型号文件夹名与 PDF 文件名使用同一规范化结果）；`NAS目录` 保持原文。**仅路径片段做替换，数据库 `厂家` 字段本身仍保存原文**（如上例 `厂家` 仍为 `CJ(江苏长电/长晶)`，文件夹为 `CJ(江苏长电_长晶)`）。
- 归档流程（保存提交时执行）：
  1. 保存前校验通过后，对需要规格书的行按上述规则构造字段值（相对路径）；若字段值超过 `规格书` 列最大长度（255），不下载、不截断，提示用户「人工简化规格书路径」。
  2. 先调用 `download_datasheet_pdf_to_path` 下载到本地临时区（如 `app_cache_dir/cis_db/tmp/datasheet/`），文件名固定为 `原厂料号.pdf`，并确认内容为 `%PDF`；任务结束后清理临时区。
  3. 归档到 NAS：目标型号文件夹不存在时创建；目标位置已有有效 `原厂料号.pdf` 时直接复用，不重复下载、不覆盖；目录内其他 PDF 不参与选择。
  4. 归档成功后把 `规格书` 字段值（相对路径）赋给该行；无下载渠道/下载失败/归档失败时留空，并在行内提示「人工补充规格书」，不阻断保存。
  5. 全部行的规格书处理完成后执行 INSERT 事务；数据库写入错误直接提示用户（详见 CIS-7/CIS-8）。
- `NAS目录` 为空（14 行：结构物料/半成品/特殊及 FPC/FFC线等）时无法按规则构造路径：不自动归档，留空并提示人工填写，不阻断保存。
- 历史实查与差异：`ic` 表 271 行中 269 行含 `器件资料库`、222 行以 `.pdf` 结尾；历史存在只填目录/厂家、无型号文件夹（如 `MMSZ4702` 旧值 `\硬件\器件资料库\11-二极管\2-稳压二极管\MMSZ4702.pdf`）、系列共用 PDF、外链等写法；**新写入统一按上述规则（含 `厂家\型号文件夹\原厂料号.pdf`），历史值不修改。**
- 现有代码依据：`lcsc/generator.rs` 已有 `download_datasheet` 选项与 `datasheet_dir` 下载逻辑（`{lcsc_code}_{symbol_name}.pdf`）；CIS 复用同一客户端，改为「保存时下载到本地临时区 + 固定 `原厂料号.pdf` 命名 + 归档 NAS，字段写相对路径」。

#### 1.6.5 `PCB_Footprint` / `Schematic_Part`（建议填）

- 定位：**建议填**，自动预填，可人工修改，不阻断保存。
- `PCB_Footprint`：
  - 来源优先级：① 本地已配置 PCB 封装库中匹配到的已有封装名（复用/去重规则见 1.6.6）→ ② 未命中时取 BoomFlow 立创库生成器的 `footprint_name`；获取不到则留空提示人工填写。
  - 代码依据：`LcscComponentIr.footprint_name` ← 立创封装名 `package_raw`（`/packageDetail/title` → `c_para.package` → `meta.package_name` → 兜底 `PKG_<立创料号>`）；经 `sanitize_cadence_identifier` 规范化：仅保留 ASCII 字母/数字/`-`/`_`，其余转 `_` 并去首尾 `_`/`-`，默认上限 64 字符（`name_compat_31` 时 31 字符），超长截断加 6 位 hash。
  - **不做历史风格改写**：保留匹配到的本地库封装名或 BoomFlow 生成名（如 `SOD-123` 不强制改成 `SOD123`），人工可改。
- `Schematic_Part`：
  - 字段值格式固定：`<库路径前缀>\<symbol名称>`，**必须带库路径前缀**，例如 `IC\nRF54L15`、`DIODE\MMSZ4702`、`DIODE\ZENER`。
  - `symbol名称` 可用原厂料号（BoomFlow `symbol_name` 默认取 MPN），也可用历史带前缀写法中的 symbol 名称（如 `LDO_1`、`ZENER`）；不要求严格，合理且在所选表内不重复即可。
  - 自动预填：`<默认库路径前缀>\<原厂料号>`；获取不到/不适用时留空提示人工填写。
  - 保存前校验：值至少包含一个 `\`，前缀与 symbol 名称非空；校验所选表内 `Schematic_Part` 是否已存在相同值，重复则提示修改（应用侧校验，不改历史数据）。
  - 默认库路径前缀（按现有 24 张表历史值统计的建议值；不强制、可编辑/配置）：

    | 数据库表 | 默认前缀 | 历史实查/说明 |
    |---|---|---|
    | `ic` | `IC` | 270/271；个别 `MISC` |
    | `三极管` | `BJT` | 全部 |
    | `二极管` | `DIODE` | 全部，如 `DIODE\ZENER` |
    | `五金` | `Other` | 混用 Other/MISC/TEST/CONN，可按已有前缀人工改 |
    | `光电器件` | `OPTO` | 全部 |
    | `光耦` | `SW` | 历史全部 `SW\` |
    | `发光器件` | `LED` | 全部 |
    | `变压器` | `TRA` | 全部 |
    | `场效应管` | `MOS` | 全部 |
    | `开关` | `SW` | 39/40，另 `MISC` |
    | `显示屏` | `LCD` | 主流，另有 `conn`/`CONN` |
    | `机电` | `MECH` | 4/6，另 `MISC` |
    | `模块` | `Module` | 25/29，另 `MISC` |
    | `滤波器` | `FILTER` | 全部 |
    | `电压保护` | `TVS` / `ESD` | 按 `物料名称`/`Part_Type`（TVS 或 ESD）；旧数据存在 ESD 行用 TVS 的情况，新填写按 `ESD` |
    | `电声` | `piezo_buzzer` | 5/6，另 `MISC` |
    | `电容` | `CAP` | 全部 |
    | `电感` | `IND` | 全部 |
    | `电流保护` | `FUSE` | 全部 |
    | `电阻` | `res` | 全部 |
    | `线材` | `MISC` | 历史 MISC 20 / CONN 2，可改 |
    | `连接器` | `CONN` | 218/232，另 `CONN1` 等 |
    | `配件` | `MISC` | 27/31，另 `TEST` |
    | `频率控制` | `XTAL` | 历史 29 行均无前缀（如 `XTAL_4`）；按“必须带库路径前缀”补合理前缀 `XTAL`，可改 |
  - 说明：历史库前缀并非完全统一（电压保护混用、频率控制原本无前缀等）；新录入按上表自动补前缀即可，不要求清理旧值，也不强制 symbol 名称统一风格。

#### 1.6.6 已有封装复用（防止重复新建）

- 问题：BoomFlow 立创库生成器当前按 `footprint_name`（如 `SOD-123`）生成 `.dra`/`.psm`，`duplicate_policy=skip` 只检查同名文件（`lcsc/allegro_builder.rs:98`）；内部库历史封装名可能不同（如 `SOD123`、`SOT23_5`），导致库里已有封装仍被重复新建。
- 处理规则：
  1. **本地封装索引**：扫描 BoomFlow 配置的 PCB 封装库目录中的 `.dra`/`.psm`，记录封装名、规范化别名（忽略大小写与 `-`/`_`/空白；复用/扩展现有 `package-templates.ts` 别名，如 `SOD-123` ↔ `SOD123`）及几何指纹（引脚数、焊盘数、间距、焊盘/本体尺寸等）；索引缓存于应用侧，不写数据库。
  2. **先匹配复用，后新建**：新器件/新录入器件先到索引匹配：精确同名，或规范化别名匹配且引脚数/几何校验一致 → **复用已有封装名，不新建 `.dra`/`.psm`**；仅无匹配时才由 BoomFlow 立创库生成器新建封装。
  3. **不确定不硬猜**：匹配到多个候选、仅别名匹配但几何无法确认、同名不同几何时，列出候选由用户确认；同名不同几何禁止覆盖，需使用可区分的新名称并提示用户。
  4. **同批去重**：同批新增多个器件共用同一封装时只生成/复用一份。
  5. **与 CIS 的关系**：CIS 录入工具本身不创建 `.dra`/`.psm`，只负责 `PCB_Footprint` 字段引用解析后的封装名；用户从 CIS 跳转/调用 BoomFlow 新建封装时也走同一复用规则。未配置本地封装库时提示「无法校验已有封装」，只给 BoomFlow 生成建议值。
  6. **分期**：v1 至少实现精确同名 + 规范化别名匹配 + 用户确认；几何指纹比对可作为增强项，避免误复用不同几何的封装。

---

## 2. 需求二：XCross 叠层模板配置

### 2.1 目标

- 新工具：Allegro「设置」分组 **「XCross 叠层配置」**（id `xcross`，`requiresBridge: allegro`）。
- 在 BoomFlow 中保存常用叠层模板（含阻抗参数表），一键应用到当前打开的 Allegro 17.4 设计。

### 2.2 模板数据模型

- 单位：**默认 mil**，界面可切换 **mm/mil** 显示/输入；模板以 mil 为基准存储，写入时按当前设计单位与精度（`axlMKS2UU` / `axlDBGetDesignUnits`）换算。
- 叠层模板 `XCrossTemplate`：
  - `id, name, description, source(builtin|custom|captured), sourceDesign, copperLayerCount, totalThicknessMil, displayUnit(default "mil"), createdAt, updatedAt, schemaVersion`
  - `layers[]`（自上而下）：`position, name, layerType(CONDUCTOR/PLANE/DIELECTRIC/SURFACE/…), layerFunction, material, thicknessMil, tolPlusMil, tolMinusMil, dk, df, conductivity, widthMil, etchFactor, negativeArtwork, shield, layerId, siIgnore, diffCouplingType, diffSpacingMil` 等可在 17.4 读写的字段（铜厚继续用 mil 录入/显示）。
  - **阻抗参数表** `impedanceTable[]`：
    - `id, enabled, type(single_ended | coplanar | differential)`
    - `signalLayer`（层名，来自模板叠层）
    - `referenceLayer`（参考层；支持“隔层参考”，如 TOP 参考第 3 层）
    - `traceWidthMil`（W）、`spacingMil`（差分=差分间距；共面=同层地间距；单端可选）
    - `targetOhm`（Ω）、`tolerancePercent`（%，公差一律按百分比）
    - `couplingType`（差分 EDGE）、`diffPairMode`（可选）
    - `groundNet` / `networkPatterns`（可选，通配符匹配需要绑定的网络/网络类，供 CM 联动）
    - `primary`（布尔，见 2.5）、`notes`
  - 应用 preflight 规则：仅单叠层（多叠层/刚柔板不支持）；模板层数与当前板铜层数一致；导体/介质层类型序列匹配；`referenceLayer` 必须存在且为 PLANE 层。

### 2.3 模板管理

- 模板库列表：新建/复制/重命名/编辑/删除；支持 JSON 导入/导出。
- 表格编辑器：叠层按行增删、上下移动、复制、材料下拉（当前板/标准材料列表）、实时总厚度、行级校验；阻抗表按行增删、复制、校验。
- **从当前板捕获为模板**：读取 `axlXSectionGet(nil 'all)` 生成叠层行，并保留当前板的阻抗 what-if 字段（width/diffSpacing/diffCouplingType/shield）形成初始阻抗行（用户可编辑）。
- 提供“只读查看/对比当前板与模板”能力（不依赖写入）。

### 2.4 应用流程

1. **预检**：设计已打开、可获取并已保存 `.brd` 路径、非只读、叠层未锁定、单叠层、层数/层类型匹配、材料存在性（未知材料警告）、阻抗表引用层存在；显示版本/能力信息。
2. **差异预览**：当前叠层 vs 模板逐层字段差异 + 总厚度变化；阻抗表逐行标注将写入/仅存储项。
3. **二次确认**；应用前自动备份 `.brd` 到 `<designDir>/.boomflow_backup/<name>_pre_xcross_<timestamp>.brd`。
4. **写入叠层**：MVP 仅支持**同铜层数就地修改**，不改层数、不改铜层名（TOP/BOTTOM/内层名保持现有设计名）；对每层用 `axlXSectionModify` + `axlXSectionSet`；先写 `material` 再显式覆盖 `thickness/tol/dk/df/conductivity/etchFactor/width/negativeArtwork/shield/layerId/…`，避免材料联动覆盖。
5. **写入结果回读**：重新 `axlXSectionGet` 逐字段比对；返回每层 updated/failed/skipped、总厚度前后、`drcOutOfDate`/`designModified`、备份路径与错误信息。
6. 提示 DRC 过期；可选“应用后刷新 DRC”（默认关闭，用户可勾选，视耗时提示）。

### 2.5 阻抗参数表落地（已确认方案 B）

| 行类型 | 落地方式 | 说明 |
|---|---|---|
| 单端（非共面） | **Physical width + ECSet 单端阻抗规则**：`IMPEDANCE_RULE`，格式 `ALL:ALL:<targetOhm>:<tolerancePercent>%`；赋给 `ELECTRICAL_CONSTRAINT_SET` 并绑定到网络/网络类 | 若行内 `networkPatterns` 为空，则只创建/更新 ECSet 并在报告中提示未绑定网络，供 CM 模板引用或用户手工绑定；`axlCNSEcsetValueCheck` 校验后写入 |
| 差分 | XSection 侧写 `diffSpacing`、`diffCouplingType`（EDGE）等 what-if 字段（每层最多一条 primary）；目标阻抗与公差存模板/报告；CM 侧可由模板/CM 功能用差分对 + 几何约束（`DIFFP_PRIMARY_GAP`、`MIN_LINE_WIDTH` 等）落地 | 17.4 无独立差分阻抗 ECSet 目标规则；不伪造该规则 |
| 共面（CPWG） | 见下方专门约束 | 不写 `IMPEDANCE_RULE` |

**共面阻抗（CPWG）约定**：
- 结构：单端接地共面波导；信号线位于表层（TOP），信号线两侧为同层**动态铜皮**接地，地网络为独立 **GND**（非信号同网）；参考层通常为**隔层参考**（如信号在第 1 层、参考在 L3，不是相邻层）；**不做差分共面**。
- **W / S 定义**：W = 中心信号线的线宽；S = 信号线边缘到同层两侧 GND 铜皮的间距（edge-to-edge，两侧相同）。
- 写入两部分约束：
  1. **Physical 线宽**：在信号层为 CPW NetClass（由 `networkPatterns` 通配符匹配的网络组成）设置 Physical CSet `width_min = width_max = W`。
  2. **Spacing 间距**：在信号层设置 Spacing CSet `line_shape = S`（信号线到同层 GND shape 的最小间距），通过 Class-Class 关联 CPW NetClass ↔ GND NetClass；动态铜皮按该间距在信号线两侧让出间隙（应用后刷新动态铜皮/DRC）。
- 参考层：模板记录参考层（如 L3），应用时校验其为存在的 PLANE 层并保持 `shield`；Cross Section 无“信号层→参考层”的显式字段，隔层参考的真实求解效果需在 17.4 测试板验证（Workflow Manager 的 coplanar 分析）。
- 共面行的目标阻抗与公差只存模板和报告，**默认不写 `IMPEDANCE_RULE`**（它是单线模型，不含同层共面地，写了会干扰布线宽度与阻抗 DRC）。
- 结果报告中必须注明：共面约束="线宽 Physical + 最小间距 Spacing"；间距规则只保证最小间隙；隔层参考未作为原生规则写入；建议用内置 Transmission Line Calculator（CPW/FGCPW）或 Workflow Manager（`Detect and model the coplanar traces`，High-Speed 可用）复核。

**primary 规则**：Cross Section 每层只有一组 `width/diffSpacing/diffCouplingType/shield` what-if 字段；同一层存在多条阻抗行时，标记 `primary=true` 的行写入这些字段（每层最多一条 primary；未标记时可自动取第一行并提示，允许不写）。其余行照常存档，并按上表通过 CM 或报告落地。

### 2.6 不在 MVP 范围 / Phase 2

- 增删层、修改铜层数、铜层重命名；多叠层/刚柔板；`.tcfx`/techfile 整包导入。
- 按目标阻抗自动反算 W/S 的 CPW 求解器（可选增强；内置 calculator 复核）。
- 自动刷新/修复动态铜皮、自动运行 DRC 报告。
- XSection 修改的可靠原生事务回滚（MVP 依赖应用前 `.brd` 备份 + 回读校验）。

### 2.7 验收标准

- 模板新建/编辑/导入导出可用；从当前板捕获出叠层与阻抗行；单位 mil 默认，可切 mm/mil。
- 在真实 Allegro 17.4 打开测试板：应用模板后叠层字段回读与模板一致、总厚度正确、`.brd` 备份存在、逐层报告准确；层数不一致/只读/未保存/材料未知等情况被预检拦截或明确警告。
- 共面行在 TOP 层生成 Physical 线宽与 `line_shape` 最小间距规则，CPW 网络按通配符匹配并绑定，报告列出 W/S、参考层与限制说明。
- 单端行生成/更新 ECSet `IMPEDANCE_RULE`（如 `ALL:ALL:50:10%`）并在绑定网络后回读成功。

---

## 3. 需求三：Constraint Manager 结构化模板配置

### 3.1 目标

- 新工具：Allegro「设置」分组 **「约束管理器模板」**（id `constraint-manager`，`requiresBridge: allegro`）。
- 以**结构化模板**（BoomFlow 内编辑的 JSON 结构，不以 `.dcfx` 文件为主）管理常用 CM 约束，一键应用到当前 Allegro 17.4 + High Speed 设计。
- 模板存 Rust `app_data_dir/templates/cm/`（原子写 + 备份 + schemaVersion + JSON 导入导出）。

### 3.2 模板结构（v1）

- **NetClass**：`name`、`domains`（physical / spacing / electrical）、成员规则、绑定的 CSet 名称。
  - **成员规则只支持通配符**：`*` 任意多字符、`?` 单字符；不含通配符的名称即精确匹配；纯网络名也可视为单条精确规则。不使用正则。
  - 可写多条规则；应用前实时解析当前设计网络，在“显示列表/预览”中展示每条规则匹配到的全部网络名、命中数量、未匹配警告、与现有 NetClass 的冲突。
- **Physical CSet**：`name`、按层的约束值表（如 `width_min`、`width_max`、neck 类）、可选 via 列表；约束符号以运行时 `axlCNSGetPhysical(nil nil nil)` 枚举为准。
- **Spacing CSet**：`name`、按层的约束值表（`line_line`、`line_shape`、`shape_shape`、`line_via`、`shape_via`、`via_via` 等，以运行时 `axlCNSGetSpacing(nil nil nil)` 枚举为准）。
- **Class-Class 间距**：`class1`、`class2`、`physicalCset?`、`spacingCset?`、`sameNetCset?`、`region?`（v1 仅 spacing 域 class-class；同一 Class-Class 仅一条）。
- **差分对**：自动规则（`prefix`、`posSuffix`、`negSuffix`、可选 `physicalCset/spacingCset`）与显式配对（`name`、`posNet`、`negNet`）；由 `axlDiffPairAuto` / `axlDiffPair` 创建。
- **Electrical CSet**：含 `IMPEDANCE_RULE`（单端阻抗目标与公差，值如 `ALL:ALL:<Ω>:<tol>%`）等 High-Speed 可用约束；可被 NetClass / net 引用（`ELECTRICAL_CONSTRAINT_SET`）。
- 可选 `Same-Net Spacing` 字段（Phase 1.5 可选）；设计级 DRC 模式/数值、Match Group/Pin Pair、Region、CMXL/`.dcfx` 整库导入导出放 Phase 2/3。

### 3.3 模板管理

- 新建/复制/重命名/编辑/删除；JSON 导入/导出。
- 表格/表单编辑器分 Tab：NetClass / Physical CSet / Spacing CSet / Class-Class / 差分对 / Electrical CSet；实时校验与网络规则预览。
- **从当前设计捕获为模板**：读取当前板的 Physical/Spacing/ECSet 数值、NetClass 域/成员/CSet 引用、ClassTable 条目、差分对，转换为模板；对不在受管范围内的对象（overrides、Region、Match Group、Pin Pair、自定义属性等）输出“未捕获”警告而非静默丢失。

### 3.4 应用流程与同名覆盖

1. **能力探测/预检**：设计已打开、非只读、单位/精度；`axlCNSEcsetValueGet(nil)`、`axlCNSEcsetModeGet(nil)` 等探测 High-Speed 能力；检查 CSet/域锁定、命名合法性（大写规范化、合法字符）、层存在性、网络匹配数（0 匹配给出警告并默认跳过该规则）、现有对象冲突和 override。
2. **差异预览**：将创建/更新/复用/删除/移入/移出的 CSet、NetClass、ClassTable、差分对及匹配网络列表全部列出，用户确认。
3. **应用前**：
   - 可选自动备份 `.brd`；
   - 捕获受管子集快照（CSet 值、NetClass 域/成员/属性、ClassTable、net 的 `ELECTRICAL_CONSTRAINT_SET` 与相关属性/override 状态），保存为“上次应用快照”供恢复。
4. **同名覆盖规则（已确认：同名覆盖；原地更新，不删除重建）**：
   - 同名 CSet（Physical/Spacing/Electrical）：`axlCNSSetPhysical/SetSpacing`、`axlCNSEcsetValueSet` 原地更新；不存在则 `axlCNSCreate`/`axlCNSEcsetCreate` 创建。模板是完整定义：模板列出的约束写入；ECSet 未列出的旧约束清空（`nil`/空串）。Physical/Spacing 因 API 无逐字段删除，未列字段尽量复位/清除，做不到的在报告中列出（以真机测试为准）。
   - 同名 NetClass：复用已有类（`axlNetClassCreate` 重名返回 nil）；成员全量同步——读取现有直接成员，对模板匹配到但属于同域其他 NetClass 的网络执行移出旧类再加入本类（报告 moved），不再匹配模板的旧成员移出（报告 removed）；模板涉及域与现有类域冲突则报告并跳过（17.4 无改域 API）。
   - 同名 Class-Class：`axlCnsClassTableCreate` upsert 覆盖；不自动删除模板以外旧条目（除非后续显式 replace 选项）。
   - 模板未涉及的 CSet/NetClass/网络一律不动；`DEFAULT` CSet 不改名、不删除，v1 不修改 DEFAULT 值。
   - 名称统一按 17.4 规则转大写并校验合法字符；所有 CSet 值写入前 `axlCNSEcsetValueCheck`/对应校验。
5. **应用顺序**：`axlCNSMapClear()` → 物理/间距/电气 CSet → NetClass 与成员 → net/NetClass 的 CSet 属性（`axlDBAddProp`/`axlDBDeleteProp`）→ Class-Class → 差分对 → `axlCNSMapUpdate()`；修改后默认不自动 `axlDRCUpdate`，提示 DRC out-of-date，报表中可勾选应用后刷新。
6. **报告**：逐项 applied / skipped / failed / conflict（含原因）；未匹配规则的网络数；override 冲突提示；DRC 状态。
7. **回滚**：“恢复上次应用快照”按快照做逆操作（最佳努力）：还原 CSet 值、NetClass 成员/属性、ClassTable、net 属性、删除本次新建且无引用的对象；明确提示不能恢复 overrides、Region、Match Group、Pin Pair 等未纳入受管范围的对象，也不是 Allegro 原生 Undo。

### 3.5 不在 MVP / Phase 2

- 正则网络匹配、字符集/数字范围语法（v1 仅通配符 `*` `?` 与精确名）。
- Same-Net Spacing 完整编辑（可选）、按层差异化的完整 UI、Electrical CSet 全量（Propagation Delay、Relative Propagation Delay、Max Via Count 等，按 17.4 文档与授权逐步开放）。
- 设计级 DRC 模式/数值预设、Match Group/Pin Pair、Region/Region-Class/Region-Class-Class、`.dcfx`/`.tcfx`/CMXL 导入导出、与 Design QA 自动联动。
- 删除/清空模板外的现有 CSet/NetClass（v1 默认保留）。

### 3.6 验收标准

- 模板可新建/编辑/导入导出/从当前板捕获；通配符匹配预览列出全部命中网络、数量和冲突。
- 在真实 Allegro 17.4 + High Speed 测试板上：应用包含 NetClass/Physical/Spacing/Class-Class/差分对/单端阻抗 ECSet 的模板，校验通过并回读一致；同名对象原地更新、成员迁移正确；再次应用幂等。
- 锁定对象、域冲突、0 匹配规则、已有 override 等情况能正确警告/跳过并出现在报告中；快照恢复能还原受管对象。

---

## 4. 需求四：图号字符丝印

### 4.1 目标

- 新工具：Allegro「布线与丝印」分组 **「图号丝印」**（id `drawing-number`，`requiresBridge: allegro`）；不改动现有 `silk`（矢量丝印导入）工具。
- 检测当前 PCB 文件名，提取图号，一键用**原生 Text + Text Block** 放置到顶层丝印。

### 4.2 图号提取规则（已确认）

- 来源：当前打开的 PCB 设计文件名（`axlGetDrawingName()`，回退 `axlDBGetDesign()->name` / `axlCurrentDesign()`）；去路径去扩展名。
- 截取规则：从开头截取到**最后一个 `V` + 两位数字**（`V\d{2}`，如 `V01`、`V02`）结尾为止；该 `Vxx` 前应为开头或 `-`/`_` 分隔；无匹配时回退为完整去扩展名文件名；结果始终在界面可编辑/可手动修改。
- 示例：`IM500-MAIN-PCB-V01-001b-20234.brd` → 图号 `IM500-MAIN-PCB-V01`。
- 文件名/图号只含英文与符号（无中文）；仍须对 SKILL 字面量做安全转义（反斜杠、引号等）。

### 4.3 放置与交互

- **层**：仅顶层丝印 `BOARD GEOMETRY / SILKSCREEN_TOP`；不放置底层、不镜像。
- **文字类型**：Allegro 原生 Text（`make_axlTextOrientation(?textBlock "<n>" ...)` + `axlDBCreateText`）；不使用矢量丝印。
- **Text Block**：界面下拉列出当前板内 `paramTextBlock:1..N`（块号、name、height/width/photoWidth），用户选择；可提示/跳转到「Text Block 表」导入（需求五）。不要求固定块号。
- **内容**：无前缀模板；直接放置图号文字（可编辑）。
- **参数**：旋转角（默认 0°）、对齐方式（可选，默认左对齐）、位置方式（Allegro 内点选 pick 或输入 X/Y mm；默认 pick）。
- **重复执行**：每次点击“添加丝印”都新增一份文字（不检测、不跳过、不覆盖旧图号）。
- **撤销上一次添加**：每次放置以 generic group + 自定义属性（如 `BOOMFLOW_DWGNO`）标记；提供“撤销上次”仅删除最近一次由本工具添加的文字，不影响之前添加或用户手工文字。
- **状态与校验**：未打开板、未保存/未命名板（无文件名）时提示先保存或允许手工输入图号；桥接不可用时禁用；操作前校验目标层与 Text Block 存在。
- **提示**：Design QA 的丝印笔宽检查使用 text block 的 `photoWidth`（默认最小 4 mil）；所选块线宽过小会在 QA 中报 fail，界面给出提示但不阻断放置。
- **执行**：SKILL 侧使用事务包裹创建；返回新文字信息（图层/坐标/块号）；写操作遵循 G-5（应用类备份非必需，但要有撤销机制）。

### 4.4 不在 MVP 范围

- 中文/任意字体/矢量轮廓文字（如需可后续用 `silk` 矢量管线）。
- 底层丝印、镜像、多个固定位置、自动放到板框角落/中心。
- 前缀模板（如 `PN: {图号}`）、多行模板、批量多个 `.brd`、读取标题栏字段。
- 覆盖/更新已有图号文字。

### 4.5 验收标准

- 打开示例文件名对应设计（或手工修改图号）时，界面正确解析图号并可编辑。
- 选择任意 Text Block 与位置后一键添加，在 `BOARD GEOMETRY/SILKSCREEN_TOP` 生成原生文字；重复点击生成多条；撤销上一次只删除最后一条。
- 未保存板、无法解析 Vxx、目标层/块不存在时给出明确提示；符号字符不导致 SKILL 字符串错误。

---

## 5. 需求五：Text Block 表一键导入

### 5.1 目标

- 新工具：Allegro「设置」分组 **「Text Block 表」**（id `text-block`，`requiresBridge: allegro`）；并在「图号丝印」中提供入口/缺块提示。
- 在 BoomFlow 中编辑/保存标准 Text Block 表，一键导入当前 Allegro 设计的 Text Blocks（Design Parameters → Text 的块定义）。

### 5.2 数据模型

- `TextBlockTable { schemaVersion, name, baseUnit: "mil", rows: [{ id: 1..64, name?: string(<=14), width, height, lineSpace, charSpace, photoWidth }] }`
- 单位默认 **mil**，界面可切换 **mm/mil** 显示/输入；模板内部按 mil 存储，写入时按当前设计用户单位与精度换算（`axlMKSConvert`/既有换算 helper）。
- 合法值：`height > 0`、`width > 0`、`lineSpace/charSpace/photoWidth >= 0`；`photoWidth=0` 合法；块号 1..64 唯一；名称为空允许（清除名称）或 ≤14 字符；数值有限。
- 块数上限 64（默认 16，实际以 `axlDBGetTextBlockCount()`/`axlDBControl` 的 `maxTextBlock` 为准）。

### 5.3 模板编辑与数据来源

- 工具页表格：按块号编辑 6 列（块号、名称、Width、Height、Line Space、Char Space、Photo Width）；支持增删行、复制行、单位切换、实时校验。
- 粘贴 Excel/TSV；导入/导出 JSON、CSV；保存命名模板/切换模板（Rust `app_data_dir/templates/text_block/`）。
- **从当前板读取**：`axlGetParam("paramTextBlock:<n>")` 的 width/height/lineSpace/charSpace/photoWidth + `axlDBTextBlockGetName/FindName`（名称属性待真机确认）。
- 预设初始值可参考 Allegro 默认 16 块或用户导入表；不强制内置内容。

### 5.4 一键导入流程

1. 读取当前板 Text Block 表现状（块数、各块 5 个数值 + 名称）。
2. 校验模板表；生成差异预览：旧值 → 新值、将追加的新块、名称变化、导入后块数、未列出块数量。
3. 二次确认（提示会改变板上引用这些块的所有文字外观，并影响 Design QA 丝印笔宽检查）。
4. 导入前保存当前表快照到内存/后端（用于撤销）。
5. 写入：
   - 对模板列出的每个块号，原地覆盖 5 个数值并 `axlDBTextBlockSetName` 设置名称；
   - 模板块号超过当前块数时，用 `axlDBTextBlockCreate(0 ?width … ?height … ?lineSpace … ?charSpace … ?photoWidth …)` 顺序追加至目标块数（≤64）；中间缺少模板行的块号视为校验错误，要求用户补全对应行后再导入；
   - **不删除任何已有块**；模板未列出的现有块保持原样；
   - **永不自动调用 `axlDBTextBlockCompact`**（会重编号全部文字，仅作独立危险操作/手工指引）。
6. 返回逐块结果（updated/created/failed）与块数变化。
7. **撤销本次导入**：还原快照中已有块的旧数值/名称；本次新建的块无法通过 API 单独删除，报告中列出并提示可手工处理（不自动 Compact）。
8. 重复执行“一键导入”= 再次覆盖为同一张表（幂等，不重复追加已有块）。

### 5.5 不在 MVP 范围

- 删除文本块、块数缩减、自动 Compact。
- 通过 `.prm`/`axlImportXmlDBRecords` 整表导入（作为备选，不在一期）。
- 导入后自动刷新已打开的 Text Setup 对话框/状态栏（以 SKILL/刷新提示为准）。
- 字体、斜体、线型等其他字段（工具页只处理 6 列）。

### 5.6 验收标准

- 真机探针确认 `axlSetParam` 写入、`axlDBTextBlockCreate` 追加（含中间块缺失策略）、`axlDBTextBlockSetName` 名称生效、回读字段一致、mil/mm 换算精度正确。
- 导入一张包含已有块与新块（如块号 1..20）的表：已有块原地更新、新增块追加成功，块名/数值回读一致；未列出块不变；全过程无 Compact。
- 导入前差异预览与导入后逐块报告准确；“撤销本次导入”可还原已有块旧值；重复导入幂等。

---

## 6. 需求间关系

- **Text Block 表（5）→ 图号丝印（4）**：图号丝印选用的 Text Block 可先通过 Text Block 表一键导入；块不存在时提示。修改 Text Block 表会影响所有引用该块的文字及 Design QA 的丝印笔宽检查。
- **XCross（2）→ Constraint Manager（3）**：XCross 的阻抗表可按方案 B 写入 ECSet `IMPEDANCE_RULE`（单端）并为共面行写 Physical/Spacing 约束；更系统的 NetClass/Class-Class/差分对/ECSet 管理由 CM 模板承担。两者共享模板库存储约定与“应用前备份/快照 + 逐项报告”模式。
- **CIS（1）** 相对独立，不依赖 Allegro/Capture 运行；仅数据库连接。

---

## 7. 实现前真机探针清单（Allegro 17.4 + High Speed）

1. **Text Block**：`axlDBGetTextBlockCount()`、`axlDBControl` 的 `maxTextBlock`/`activeTextBlock`、`axlGetParam("paramTextBlock:<n>")` 字段与属性名、`axlSetParam` 回写、`axlDBTextBlockCreate(0 …)` 返回值/追加位置、`axlDBTextBlockSetName/GetName/FindName`、`axlDBCreateText` 的 `?textBlock` 对命名块的取值方式。
2. **XSection**：`axlXSectionGet/Modify/Set` 在 17.4 的字段读写（width、diffSpacing、diffCouplingType 是否接受 EDGE/其他、shield、material 联动顺序）、单位与精度、DRC out-of-date 行为；隔层参考下 Workflow Manager coplanar 分析结果。
3. **Constraint Manager**：`axlCNSCreate`/`axlCNSEcsetCreate`/`axlCNSEcsetValueSet`/`axlCNSEcsetValueCheck`/`axlCNSSetPhysical`/`axlCNSSetSpacing`/`axlNetClassCreate/Add/Remove`/`axlCnsClassTableCreate`/`axlDiffPair*` 在 17.4 + High Speed 可用性与重复名/覆盖语义；`axlCNSEcsetValueGet(nil)` 支持项与 `IMPEDANCE_RULE` 格式（`%` 公差）；锁定与 DRC 更新耗时。
4. **图号丝印**：`axlGetDrawingName()` 对已保存/未保存/另存为场景的返回值；`axlDBCreateText` + `make_axlTextOrientation` 在指定 Text Block/层/justify/旋转下的效果；文字对象能否写自定义属性与加入 generic group；撤销删除行为；含特殊符号文件名的 SKILL 转义。
5. **CIS**：只读账号连接、元数据查询、严格 GBK 写入校验（24 表 `gbk_chinese_ci`，非 GBK 字符拦截、`物料编码分类` utf8mb4 只读并按表实际字符集适配）、严格模式错误码、写入错误直接提示。写库测试需使用单独的仅 INSERT 权限账号（不授予 UPDATE/DELETE；未提供前只做读取与本地单元测试/SQL 校验）。

---

## 8. 建议实施顺序

1. **Text Block 表（5）** → 2. **图号丝印（4）** → 3. **XCross（2）** → 4. **Constraint Manager（3）** → 5. **CIS（1）**。
   - 1→2 共享 Text Block 与探针，风险最低、可最快形成闭环；
   - 3→4 共享 ECSet/CM 能力与模板基础设施；
   - 5 独立子系统，可按需要提前并行开发（只读连接已就绪）。

---

## 9. 确认记录（2026-12-19）

| 主题 | 已确认决定 |
|---|---|
| 目标版本 | 仅 Allegro 17.4 + High Speed；可在真实 Allegro 运行验证 |
| CIS 目标库 | 写入已有 MariaDB 库，实际库名 `cadencelib`；不改表结构；`tmpprts` 不碰 |
| CIS 连接 | 用户提供/应用内配置数据库账号；已为本机建立只读账号用于读取与验证 |
| CIS 批量录入 | 用户直接批量粘贴**器件型号**列表到页面（非整表 CSV/Excel 粘贴） |
| CIS 参数获取 | 本地库查重复用 + 立创/EasyEDA 现有接口自动补全（唯一精确匹配自动填，多个候选/无结果人工选择或手填） |
| CIS 自动填充范围 | 原厂料号、厂家、立创料号、封装名、描述、Value（尽力）、单价、库存、安装方式（`SMT`/`插件`）；分类专有参数仅明确对应时填；`规格书` 建议填（保存提交时下载到本地临时区→归档 NAS，PDF 固定命名 `原厂料号.pdf`，失败提示人工补充）；`PCB_Footprint` 建议填（优先复用本地已有封装名，否则 BoomFlow 生成名、不做历史风格改写）；`Schematic_Part` 建议填（`<库路径前缀>\<symbol名称>`）；不自动填 3D/Pspice_Model/替代1/2（详见 1.6） |
| CIS 字段填写规则（2026-12-21 补充，2026-12-21 追加） | `ID` 自增不写入；`电压保护.Part_Type` 是 24 表中唯一 enum('TVS','ESD')，其余为 varchar（`ic` NOT NULL 默认 `'必填'`、`配件` NOT NULL 无默认）；`安装方式` 贴片填 `SMT`、插件填 `插件`；`规格书` PDF 固定 `原厂料号.pdf`（不保留立创下载名），保存提交时才下载：本地临时区→归档 NAS，字段存相对路径 `\硬件\器件资料库\<NAS目录>\<厂家>\<型号文件夹>\<原厂料号>.pdf`（NAS 根 `\\192.168.10.100\仪器研发部\研发资料类\`），超过 `varchar(255)` 提示人工简化；同型号仅单表内约束；数据库严格 GBK（当前 24 表 `gbk_chinese_ci`，连接 `SET NAMES utf8mb4` 传输 UTF-8 SQL，应用层严格校验 GBK 可编码后落库到 GBK 列；`物料编码分类` utf8mb4 只读，后续若全部表统一 GBK 则按实际字符集动态适配），写入错误直接提示用户；详见 1.6 |
| 规格书路径规则（2026-12-21 最终确认） | NAS 根目录 `\\192.168.10.100\仪器研发部\研发资料类\`；实际存档 = 根 + `\硬件\器件资料库\<NAS目录>\<厂家>\<型号文件夹>\<原厂料号>.pdf`（型号文件夹名取 `原厂料号`）；`规格书` 字段存去掉根目录的相对路径 `\硬件\器件资料库\<NAS目录>\<厂家>\<型号文件夹>\<原厂料号>.pdf`；PDF 固定命名 `原厂料号.pdf`；保存提交时下载→本地临时区→归档；历史无厂家/型号文件夹的旧值不修改（详见 1.6.4） |
| 字符集后续规划（2026-12-21 说明） | 当前 24 张器件分类表严格 GBK（连接以 `SET NAMES utf8mb4` 传输 UTF-8 SQL，应用层 `encoding_rs::GBK` 逐字段严格校验后由 MariaDB 无损写入 GBK 列）；`物料编码分类` 当前 utf8mb4 只读；用户后续可能将所有数据表统一为 GBK，应用按 `information_schema` 实际字符集动态检测，不写死字符集（详见 CIS-1/CIS-8） |
| CIS `Schematic_Part` 前缀（2026-12-21） | 字段必须为 `<库路径前缀>\<symbol名称>`（如 `IC\nRF54L15`）；symbol 名称可用原厂料号或历史风格，合理且在所选表内不重复即可；默认前缀按历史统计（`IC`/`BJT`/`DIODE`/`res`/`CAP`/`TVS`·`ESD` 等，详见 1.6.5），可人工修改 |
| 已有封装复用（2026-12-21） | 新器件封装命中本地封装库已有封装时复用已有封装名，不重复新建 `.dra/.psm`；匹配顺序：精确同名→规范化别名（忽略大小写/`-`/`_`/空白，复用 `package-templates.ts` 别名）→几何/引脚校验；不确定列候选人工确认；同名不同几何不覆盖；CIS 本身不建封装，只引用解析后的封装名（详见 1.6.6） |
| CIS 物料编码 | 分类前缀 + 4 位流水（0001–9999）自动建议（可手改、校验唯一） |
| CIS 写入约束（2026-12-21 补充） | 仅允许新增（INSERT），不提供编辑/删除（UPDATE/DELETE）；录入账号仅需 `SELECT + INSERT` 权限；单次写操作最多 10 条记录（前端与 Rust 命令层双重校验） |
| CIS 标准依据（2026-12-21 补充） | 型号 = 厂家 + 原厂料号（原厂规格书 Ordering Information 为证）；参数 = 原厂规格书对应章节（含测试条件与版本）；内部编码与 EDA 资产 = 内部规范；价格库存 = 渠道时点快照；立创/EasyEDA 为 S2 辅助来源，历史库与占位符不作依据（详见 1.5） |
| CIS 物料编码分类实查（2026-12-21） | 109 行/4 大类；109 个前缀全为 DD.DD.DD；共用前缀 01.08.01、01.13.01、01.14.08；制度特殊码 00.00.00（探针）/99.00.00（测试点、焊盘）；NAS 为空 14 行；Part_Type 与物料名称一致（仅发光器件缺“白光LED”分类行）；全库 1921 行中 2 行电阻历史异常码 |
| XCross 单位 | 默认 mil，可切换 mm/mil；铜厚继续用 mil；公差用 % |
| XCross 阻抗表 | 启用；单端阻抗规则落地采用方案 B；同层多行选 `primary` 写入 XSection what-if，其余存档按 B/CM 落地 |
| XCross 共面 | 单端 CPWG；同层动态铜皮接地，独立 GND；隔层参考（如表层信号参考第 3 层）；不做差分共面；W=信号线宽、S=到同层地铜间距；落地=Physical 线宽 + Spacing 最小间距（line_shape/Class-Class），不写 IMPEDANCE_RULE，目标阻抗存模板/报告 |
| CM 模板 | 结构化模板管理；一键用 AXL API 写入；同名覆盖（原地更新） |
| CM 网络规则 | 仅通配符（`*`、`?` 与精确名称），不用正则 |
| 图号丝印 | 去扩展名后截取到最后一个 `V`+两位数字（示例 → `IM500-MAIN-PCB-V01`）；原生 Text Block；仅 `BOARD GEOMETRY/SILKSCREEN_TOP`；仅顶层；无前缀模板；每次执行新增一份；英文与符号 |
| Text Block 表 | 一键导入/覆盖已有块/追加新块/不自动 Compact/可撤销已有块修改；默认 mil 可切 mm |
| 其他未特别说明的细节 | 按需求分析中的推荐默认执行 |
