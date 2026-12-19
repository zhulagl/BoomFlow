# BoomFlow 代码审查发现记录（待复核）

- **记录日期**：2026-12-19
- **审查基线**：`main` @ `a47b455`（BoomFlow v0.3.15）
- **上游仓库**：<https://github.com/boooomkoko/BoomFlow>
- **当前状态**：**仅记录发现，未修复任何代码**。等待逐条确认问题真实性后，再决定是否修复。
- **机器可读全量数据**：[`2026-12-19-code-review-findings.json`](./2026-12-19-code-review-findings.json)

> 本文由一次多智能体静态审查生成：26 个子系统审查员并行深读 + 1 个“新增功能”扩展链路追踪 + 28 批独立对抗核实（55 个 agent）。
> 「证据 / 影响 / 建议」保留审查员英文原文以免转述失真（Critical 与 High 附中文摘要）；章节、状态与说明为中文。
> **所有结论均为静态分析推断，未在 Cadence Allegro / OrCAD Capture 实机复现。**
> 行号基于提交 `a47b455`；代码变动后可在文件内搜索「证据」里的代码片段重新定位。
> 每条问题的「位置」同时给出仓库内相对路径链接与固定到 `a47b455` 的 GitHub permalink。

---

## 1. 数量统计与核实状态

| 分组 | 最终严重度 | 数量 | 复核状态 |
| --- | --- | ---: | --- |
| ① Critical | Critical | 2 | **手工复核**：审查者直接读源码确认（工作流核实阶段漏掉，见第 2 节说明） |
| ② High | High | 34 | **已对抗核实**（独立核实员重读代码：CONFIRMED / PARTIAL） |
| ③ Medium（已核实） | Medium | 80 | **已对抗核实** |
| ④ Low（已核实） | Low | 18 | **已对抗核实**（核实员将原 medium 下调为 low） |
| ⑤ Medium（送审未回结论） | Medium | 8 | 已送核实但核实员未返回该条结论 → 视为**未核实** |
| ⑥ Medium（达上限未送审） | Medium | 40 | **仅审查员报告**，未送独立核实 |
| ⑦ Low（未送审） | Low | 70 | **仅审查员报告**，未送独立核实 |
| **合计** | | **252** | 原始 257 条，去重后 252 条；核实阶段 0 条被推翻 |

按最终严重度合计：**Critical 2 · High 34 · Medium 128 · Low 88**。

### 复核状态怎么读

- **手工复核**：审查者本人直接打开源码核对了缺陷所在行与相关调用。本次亲自复核过的编号：F17、F57、F77、F78、F79、F86、F105、F123、F134、F153、F163、F183、F213、F243、F250。
- **已对抗核实 · CONFIRMED**：独立核实员重读代码后认可「缺陷真实 + 失败场景成立」。
- **已对抗核实 · PARTIAL**：缺陷真实存在，但原描述夸大了范围/影响，或只有部分成立；以「核实备注」为准。
- **仅审查员报告 / 未核实**：只有单一审查员提出、没有第二方验证，**请优先怀疑**。
- 核实阶段 **0 条被推翻**——这本身可能意味着核实员判定偏宽，因此“已核实”不等同于“已复现”。

### 建议的复核方式

1. 顺序建议：① Critical → ② High → ③ Medium（已核实）→ ⑤⑥ Medium（未核实）→ ④⑦ Low。
2. 打开每条「位置」的 permalink 对照源码与「证据」；证据引用的 Cadence 文档（如本机 `C:/Cadence/SPB_17.4/...`）需在装有 Cadence 的机器上复查。
3. 涉及 Allegro / Capture / Windows 实际行为的结论，请在**测试板 + 备份**上实机验证。
4. 每条下面预留了复核勾选（`☐`），可复制到表格或直接勾选。

### 建议修复优先级（仅为审查后的建议；请先确认真实性再决定）

| 优先级 | 编号 | 说明 |
| --- | --- | --- |
| P0 · 数据安全 | F123、F213、F193、F174 | 可能导致用户设计/库文件被删除、覆盖或误改（Critical + 高危中的破坏类） |
| P0 · 安全地基 | F57、F85、F106、F133、F203、F114、F77、F153、F243 | SKILL 字面量转义（注入风险）、桥接 HMAC、发布工作流注入 |
| P1 · 桥接语义 | F78、F163、F86、F79、F215 | 错误状态被当成功、白名单拒绝合法表达式、Capture 回复层级、活动设计未切换、Tcl JSON 反转义 |
| P1 · 明显逻辑 bug | F17、F10、F46、F56、F135、F134、F223、F216、F28、F48、F66 | 会写坏 `.dra` 高度、UI 永远读到 0、结果被清空、写错文件/目录等 |
| P2 · 工程护栏 | F250、F249 | CI 不跑 `cargo test` / lint；OTA telemetry 无鉴权限流 |

### 重要局限

- 全部为**静态审查**：未编译 Tauri/Rust、未安装 `node_modules`、未在 Cadence 中运行；本机只执行过 `go test ./...`（Go 桥，通过）。
- 40 条 medium 因单次工作流 140 条送审上限被截断；8 条已送审但核实员未返回结论；70 条 low 仅单一审查员报告。这些在后文均明确标注为「未核实」。
- 部分证据依赖本机安装的 Cadence 文档 / 运行时（如 Allegro SKILL 参考文档），无 Cadence 环境时只能以代码与公开文档为准。
- 严重度是审查员/核实员的判断，并非定论；`PARTIAL` 条目请务必阅读「核实备注」。

---

## 2. Critical（已手工复核）

> 说明：工作流核实阶段的聚合脚本对严重度排序键存在 falsy 判断缺陷（`critical` 的秩为 0），导致这 2 条被误分入低危桶而未送核实；审查者随后直接读取源码逐行确认。


### F123 · Critical · bug

**中文摘要**：Gerber 导出会删光 Allegro 工作目录（getWorkingDir）里的所有 *.art / *.drl / *.rou

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Gerber export deletes/moves every *.art, *.drl and *.rou in Allegro's working directory
- 位置：[`Cadence/allegro/tools/quick_export.il:2112`](../../Cadence/allegro/tools/quick_export.il#L2112) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Cadence/allegro/tools/quick_export.il#L2112)
- 分类：bug ｜ 区域：rust-quick-export
- 核实状态：手工复核确认（工作流核实阶段漏掉，审查者直接读源码确认） ｜ 审查者已亲自复核

**证据**

`boomflow_QTE_Step_ExportGerber` (invoked from quick_export.rs:1460-1474 whenever `steps.gerber` is enabled) executes `boomflow_QTE_DeleteOutputs(workDir list("\\.art$"))` (2112), `boomflow_QTE_DeleteOutputs(workDir list("\\.[Dd][Rr][Ll]$"))` (2138) and `boomflow_QTE_DeleteOutputs(workDir list("\\.[Rr][Oo][Uu]$"))` (2156), then `boomflow_QTE_MoveOutputs(workDir artNorm list("\\.[Dd][Rr][Ll]$"))` (2141), the `.rou` equivalent (2159), and the same moves from `designDir` (2142-2144, 2160-2162). `workDir` is `getWorkingDir()` (166); DeleteOutputs removes every matching file regardless of board name, and MoveOutputs renames leftovers into this board's `_CAM` dir.

**影响**

Exporting board A permanently deletes every `*.art`, `*.drl` and `*.rou` file in Allegro's working directory (typically the project/design folder) and pulls any remaining `.drl`/`.rou` from workDir/designDir into `A_CAM`. With two boards in one folder (or a hand-made panel `.drl`, or another tool's `.art`), board B's drill/route/artwork files are destroyed or silently renamed into board A's Gerber ZIP by `apply_fab_gerber_renaming` + `create_gerber_zip_from_cam`. No backup is taken of these files.

**建议**

Never clean or relocate the shared working/design directory with extension-wide patterns. Make nctape/ncroute/artwork write to per-run paths (nctape/ncroute already take explicit `-o`/`-n` targets), move only the exact film-named files for this run, or run the batch against a per-run TempDb temp directory. Add a regression test with a neighboring `other.drl`/`other.art` that must survive.

**审查者复核说明**

审查者直接读取 `Cadence/allegro/tools/quick_export.il:164-170`（boomflow_QTE_WorkDir = getWorkingDir()）、`:533-568`（MoveOutputs 先 deleteFile(dst) 再 renameFile；DeleteOutputs 按正则删除目录内全部匹配文件）、`:2070-2172`（Step_ExportGerber 在 workDir 上执行 .art/.drl/.rou 的扩展名级删除与搬移，2132 号 MoveOutputs(designDir ...) 无条件执行）并在编辑器中对照了 2088-2177 行全文，确认缺陷成立。

---


### F213 · Critical · bug

**中文摘要**：立创放置时 SaveLib 把内存里的旧库写回磁盘，会回滚其他已更新的封装

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Auto-SaveLib rewrites the user's .olb from a stale open library, reverting other packages
- 位置：[`Cadence/capture/tools/library_place.tcl:148`](../../Cadence/capture/tools/library_place.tcl#L148) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Cadence/capture/tools/library_place.tcl#L148)
- 分类：bug ｜ 区域：tcl-bridge
- 核实状态：手工复核确认（工作流核实阶段漏掉，审查者直接读源码确认） ｜ 审查者已亲自复核

**证据**

`syncOlbPackageIntoOpenLib` copies only the target package and packages missing from `$existingLib` (lines 90-131); other already-present packages are never refreshed from the disk snapshot. Lines 147-150 then run `if {$copiedTarget &amp;&amp; !$wasModified} { catch {$sessionObj SaveLib $existingLib}; catch {$existingLib ClearModified} }`, writing the whole older in-memory library back to the original `.olb`. Both calls are wrapped in `catch`, and `ClearModified` runs even if `SaveLib` failed.

**影响**

Scenario: an open library holds package A v1; an external LCSC export updates A to v2 and appends B; placing B copies only B into the open lib and `SaveLib` rewrites disk, silently losing A v2. If `IsModified` fails and the catch leaves `wasModified=0`, even unsaved manual edits are overwritten; if `SaveLib` fails, the dirty flag is still cleared so Capture will not prompt.

**建议**

Never `SaveLib` an open user library in place. Build a complete updated copy in a temp file, verify it, and atomically replace with backup/conflict detection (or do not persist and let Capture prompt). If saving is kept, refresh every package from the snapshot before saving, treat unknown `IsModified` as modified, and only `ClearModified` after verified save success.

**审查者复核说明**

审查者直接读取 `Cadence/capture/tools/library_place.tcl:60-152` 全文，确认 syncOlbPackageIntoOpenLib 只复制目标包与缺失包，随后在 `$wasModified == 0` 时 `catch {$sessionObj SaveLib $existingLib}` 把打开的库整体写回原 .olb，且 SaveLib 失败后仍执行 ClearModified。

---


## 3. High（34 条，已对抗核实）


按主题分组；每条含独立核实结果（CONFIRMED / PARTIAL）与核实员备注。


### 主题 A. SKILL 字面量转义 / 注入（根因：to_skill_literal 只转义引号，不转义反斜杠）


#### F57 · High · security

**中文摘要**：to_skill_literal 不转义反斜杠、对象 key 原样输出 -&gt; SKILL 字符串逃逸与注入

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：`to_skill_literal` does not escape backslashes and `to_skill_value_literal` emits raw object keys, allowing SKILL string break-out and injection
- 位置：[`Frontend/src-tauri/src/bridge.rs:1075`](../../Frontend/src-tauri/src/bridge.rs#L1075) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src-tauri/src/bridge.rs#L1075)
- 分类：security ｜ 区域：rust-core-bridge
- 核实状态：已对抗核实 · CONFIRMED ｜ 审查者已亲自复核

**证据**

`to_skill_literal` (bridge.rs:1075-1080) only replaces CR/LF with spaces and escapes a double-quote to backslash-quote; it never doubles a backslash. SKILL interprets backslash as an escape (see `unescape_skill_string_literal`, custom_skill.rs:2039-2058; the codebase's own `escape_skill_string_for_file`, custom_skill.rs:2692-2707, escapes backslashes first). A value ending in a backslash therefore escapes the closing quote, and a value containing backslash+quote terminates the literal early. Object parameters are also serialized as `?{key} value` with the key inserted unvalidated (bridge.rs:1155).

**影响**

User- or file-derived strings reach these helpers: custom-skill passwords (`to_skill_literal(&amp;effective_password)`, custom_skill.rs:3759 — a backslash in a password is silently mangled and a trailing backslash breaks the call), `form_id`/`cur_field` (custom_skill.rs:3885, 3895), symbol/pad names (footprint_hub.rs:5635) and DRA text edits (footprint_hub.rs:5089-5090). Because callers wrap expressions in `progn(...)` or start with `boomflow_` (bridge.rs:1328, 1355; custom_skill.rs:2946-2948), a crafted backslash+quote payload that closes the call and appends another form still passes the SKILL whitelist prefix check and is evaluated, turning a literal bug into SKILL code execution.

**建议**

Escape backslash first (backslash -&gt; double backslash), then quote, and translate CR/LF/TAB to explicit escapes; share one helper with custom_skill.rs's `escape_skill_string_for_file`; validate object keys against `^[A-Za-z_][A-Za-z0-9_]*$` or encode objects as an escaped JSON string as `value_to_skill_expr` does; add tests for backslash, backslash+quote and trailing backslash.

**核实备注**

Confirmed. `to_skill_literal` (bridge.rs:1075-1080) strips CR/LF and escapes `"` only, leaving input backslashes untouched before they reach `evalstring` (boomflow_bridge.il:732): a trailing `\` escapes the closing quote and an input `\"` becomes `\\"` (escaped backslash then real quote), ending the literal early. Real callers pass user/file-derived data (custom_skill.rs:3759 password, 3885/3895 form_id/cur_field; footprint_hub.rs:5089-5090 DRA text, 5635 symbol name), and the expressions are `progn(...)`-wrapped or start with `boomflow_`, so the whitelist (boomflow_bridge.il:681-688) does not prevent an appended form from being evaluated. The project already has a correct escaper (`escape_skill_string_for_file`, custom_skill.rs:2692-2707) that doubles backslashes first; the unvalidated object key at bridge.rs:1155 is also as described (latent).

---


#### F85 · High · security

**中文摘要**：库路径命令传入的 Windows 路径在 SKILL 字面量中未转义反斜杠（损坏/可注入）

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：SKILL string literals do not escape backslashes: Windows paths corrupt SKILL and enable injection
- 位置：[`Frontend/src-tauri/src/commands/allegro_layout_cmds.rs:554`](../../Frontend/src-tauri/src/commands/allegro_layout_cmds.rs#L554) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src-tauri/src/commands/allegro_layout_cmds.rs#L554)
- 分类：security ｜ 区域：rust-commands
- 核实状态：已对抗核实 · CONFIRMED

**证据**

`lib_path_set_var` builds `paths_encoded` with `.replace(['|', '\r', '\n'], "")` (line 554) and `lib_path_add_to_vars` does the same for `dirPath` (lines 587-588); neither converts `\` to `/` or escapes it. These go through `bridge::execute_allegro_command`, whose `to_skill_literal` (bridge.rs:1075-1080) only does `value.replace(['\r','\n'], " ").replace('"', "\\\"")` and never escapes backslashes. A path like `C:\temp\lib` becomes a SKILL string containing a tab (`\t`), `C:\new` a newline, and a trailing backslash escapes the closing quote (`"...\"`), ending the literal early. The same helper formats `packageId` in `execute_package_action` (allegro_cmds.rs:59-68): a payload such as `x\")) (someCall 1);` closes the literal and the wrapper parens, executes arbitrary SKILL, and `;` comments out the trailing quote/parens before `evalstring` (boomflow_bridge.il:732).

**影响**

Moving or deleting existing library paths (or pasting Windows paths) silently mangles or rejects env vars, breaking pad/psm/step lookup. A crafted string breaks out of the SKILL literal and evaluates arbitrary SKILL in the user's Allegro process (axl* APIs can modify the open board); the bridge whitelist only checks the expression prefix (`^boomflow_`/`^progn(`), not its contents.

**建议**

Escape backslashes before quotes (`value.replace('\\', "\\\\").replace('"', "\\\"")`) or serialize SKILL string literals via JSON escaping; normalize path-like args to forward slashes with `to_skill_path_literal`; add unit tests for trailing `\`, `\t`, `\n`, and `"` inputs.

**核实备注**

Confirmed. `lib_path_set_var` (allegro_layout_cmds.rs:554) and `lib_path_add_to_vars` (587-588) only strip `|`, CR and LF and then pass raw strings as `Value::String` through `execute_allegro_command` -&gt; `to_skill_value_literal` -&gt; `to_skill_literal` (bridge.rs:1134, 1075-1080), which never escapes `\` (unlike `to_skill_path_literal`, which normalizes to `/`). This matters in practice because lib_path.il normalizes stored/added paths with `axlOSSlash` (line 74), which on Windows yields backslash paths that the UI then resends verbatim on move/remove/clean (lib-path-view.tsx:176-203), so `C:\temp...` loses the separator / gains a tab and a trailing `\` breaks the literal. The same helper formats `packageId` in `execute_package_action` (allegro_cmds.rs:59-68); input containing `\"` closes the string early inside the whitelisted `progn(...)` expression at boomflow_bridge.il:732, permitting SKILL injection.

---


#### F106 · High · security

**中文摘要**：自定义 SKILL 的密码/命令/字段名直接插值进 SKILL 表达式，含 \ 或 \" 时无法启动且可注入

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：SKILL string quoting ignores backslashes: broken launches and SKILL injection
- 位置：[`Frontend/src-tauri/src/custom_skill.rs:3759`](../../Frontend/src-tauri/src/custom_skill.rs#L3759) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src-tauri/src/custom_skill.rs#L3759)
- 分类：security ｜ 区域：rust-silk-custom
- 核实状态：已对抗核实 · CONFIRMED

**证据**

`boomflow_vf_launch` is built with `bridge::to_skill_literal(&amp;effective_password)` (3759) and likewise for requested_cmd/requested_entry/fallback_entry (3760-3762), `cur_field` (3885) and `form_id` (3895). `bridge::to_skill_literal` (bridge.rs:1075-1080) is `format!("\"{}\"", value.replace(['\r','\n'], " ").replace('"', "\\\""))` and never escapes `\`, unlike `escape_skill_string_for_file` (custom_skill.rs:2692-2707) which escapes `\\` first.

**影响**

A password containing `\"` (or ending in `\`) emits `\\"`, so the SKILL literal terminates early: a trailing backslash yields a syntax error and any encrypted .il whose password ends in `\` can never launch, while a crafted `\"` lets the remainder escape the string and be evaluated by Allegro's `evalstring` (boomflow_bridge.il:732), i.e., arbitrary SKILL execution from the password field, from `entry_function` (unvalidated from custom_skill_update_meta, 3494), or from a field name defined in an untrusted .form.

**建议**

Use one escaper that maps `\`-&gt;`\\` first, then `"`-&gt;`\"`, and strips/rejects control characters (reuse escape_skill_string_for_file) for every string interpolated into boomflow_vf_* calls; validate command/entry_function against the SKILL identifier grammar before interpolation.

**核实备注**

Confirmed: bridge::to_skill_literal (bridge.rs:1075-1080) escapes '"' but not '\', yet custom_skill_launch interpolates effective_password, requested_cmd, requested_entry and fallback_entry (custom_skill.rs:3759-3762) and custom_skill_dispatch_event interpolates cur_field/form_id (3885, 3895) into an expression passed to Allegro evalstring (boomflow_bridge.il:732); a password ending in '\' or containing '\"' breaks out of the SKILL string literal, causing launch failure and enabling injected forms. The repo's own escape_skill_string_for_file (custom_skill.rs:2692-2707) already does backslash-first escaping, and custom_skill_update_meta accepts arbitrary entry_function text (3494).

---


#### F133 · High · security

**中文摘要**：footprint_hub 的 DRA 文本/引脚/高度字符串拼进生成的 .il，反斜杠结尾导致加载失败或注入

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Unescaped backslashes in `to_skill_literal` let text break out of generated SKILL string literals
- 位置：[`Frontend/src-tauri/src/footprint_hub.rs:5089`](../../Frontend/src-tauri/src/footprint_hub.rs#L5089) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src-tauri/src/footprint_hub.rs#L5089)
- 分类：security ｜ 区域：rust-footprint-hub
- 核实状态：已对抗核实 · CONFIRMED

**证据**

Text fields from payloads and `.dra` exports are interpolated into generated SKILL via `bridge::to_skill_literal`: `let orig_lit = bridge::to_skill_literal(&amp;te.orig_text); let new_lit = bridge::to_skill_literal(&amp;te.text);` (footprint_hub.rs:5089-5092; also 5358-5360 pin numbers/padstack, 4805 `replace_pad_to`, 4818/4831 `ref_des_text_block`, 5162 height strings). The helper is `format!("\"{}\"", value.replace(['\r', '\n'], " ").replace('"', "\\\""))` (bridge.rs:1075-1080): it escapes `"` but never `\`. A value ending in a backslash leaves the closing quote escaped (e.g. `C:\` -&gt; `"C:\"`), and an odd backslash before a quote yields an unescaped delimiter in the output: input `\"` becomes `\\"`. Example: `x\") (exit)` emits `"x\\") (exit)"`, so `) (exit)` is parsed as SKILL forms instead of string data.

**影响**

Any legitimate footprint text/value containing a Windows path or trailing backslash makes the whole generated `.il` fail to load, so `edit_dra`/`batch_normalize` fails and reports a generic Allegro error. Worse, a crafted text object in an untrusted `.dra`/`.ssm` library that the user later edits, normalizes, or replaces pad names on escapes the string and injects forms into the headless/GUI Allegro process (e.g. `(exit)` kills the job; zero-arg/crafted SKILL calls run with the user's privileges).

**建议**

In `bridge::to_skill_literal` escape backslash first (`replace('\\', "\\\\")`) before `"`, strip/replace all control characters, and add unit tests with trailing `\`, `\"`, and `\") (exit)`. Stronger fix: never interpolate free text into SKILL source; write user text to a temp file and read it inside SKILL, or hex/escape-encode it.

**核实备注**

Confirmed: bridge::to_skill_literal (bridge.rs:1075-1080) never escapes backslashes, while render_text_edit_skill_snippet (footprint_hub.rs:5087-5092) and the pad/pin/height snippets (4804-4805, 4824, 5162, 5358-5360) embed free-form text and .dra-derived strings into a generated .il file loaded by Allegro. A text ending in '\' (e.g. 'C:\') escapes the closing quote and breaks the script, and 'x\") (exit)' becomes '"x\\") (exit)"', injecting SKILL forms; the frontend text field is unrestricted (edit-batch-panel.tsx:415-443) and the project's own unescape helper (custom_skill.rs:2039-2058) confirms SKILL treats '\\' and '\"' as escapes.

---


#### F203 · High · security

**中文摘要**：iBOM 的 revision/公司/标题/网络名/位号经 to_skill_literal：SPB 16.6 非 ASCII 失败 + 引号可被破坏

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：SKILL literals built from user/board strings are not backslash- or non-ASCII-safe (SPB 16.6 failure + injection risk)
- 位置：[`Frontend/src-tauri/src/ibom.rs:593`](../../Frontend/src-tauri/src/ibom.rs#L593) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src-tauri/src/ibom.rs#L593)
- 分类：security ｜ 区域：skill-ibom
- 核实状态：已对抗核实 · CONFIRMED

**证据**

ibom.rs:593-594 and 798-800 build `rev_lit = bridge::to_skill_literal(&amp;payload.options.revision)` / `company_lit` / `title_lit`, and ibom.rs:933/952 embed net names and refdes lists via `bridge::to_skill_literal`. `to_skill_literal` (Frontend/src-tauri/src/bridge.rs:1075-1080) only replaces CR/LF with space and `"` with `\"`; it never doubles `\` and passes bytes &gt;= 0x80 unchanged. These literals are spliced into SKILL expressions parsed by Allegro (`boomflow_ibom_export` at ibom_export.il:1518, `boomflow_ibom_locate_refdes`/`boomflow_ibom_highlight_net` at 1615/1672), and docs/releases/v0.3.15.md:34 records that SPB 16.6's SKILL lexer rejects &gt;= 0x80 bytes inside double-quoted strings with `string terminated by illegal char \346`.

**影响**

On Allegro SPB 16.6, a Chinese revision/company typed in the iBOM dialog (ibom-config-dialog.tsx:259-285) or a Chinese .brd filename stem in file mode (`title_lit`, ibom.rs:800/810) makes the generated SKILL unparseable, failing the whole export. A revision/company ending in `\` leaves the string literal unterminated (syntax error); and board-derived net/refdes containing `\"` can terminate the literal early in the `progn(...)` expression, allowing injected SKILL expressions in the Allegro process when a user clicks Locate/highlight on an untrusted board.

**建议**

Fix `to_skill_literal` to escape backslashes first (`\` to `\\`) before quotes, and handle non-ASCII (reject, or encode/strip) so generated SKILL/IL stays pure ASCII for 16.6; alternatively pass revision/company/title and locate arguments through a temp data file instead of source literals. Add Rust tests asserting pure-ASCII, balanced output for Chinese, quote and backslash inputs.

**核实备注**

Confirmed: `to_skill_literal` (bridge.rs:1075-1080) only replaces CR/LF with space and escapes `"`, leaving backslashes and &gt;=0x80 bytes untouched; ibom.rs splices revision/company/title/net/refdes through it (593-594, 798-800, 933, 952) into SKILL expressions evaluated by Allegro via `evalstring` (boomflow_bridge.il:732) or `load` of `run_ibom.il`. v0.3.15 release notes document that SPB 16.6 rejects &gt;=0x80 bytes inside SKILL strings, so Chinese metadata/file stems break export, and trailing `\` or `\"` input corrupts quote pairing (quote-pair flip enables injection on untrusted board data). Confirmed.

---


#### F114 · High · security

**中文摘要**：立创 Allegro builder 的引脚号只删引号不转义反斜杠/换行，注入生成的 build_all.il

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Unescaped pin numbers are interpolated into generated Allegro SKILL source
- 位置：[`Frontend/src-tauri/src/lcsc/allegro_builder.rs:1231`](../../Frontend/src-tauri/src/lcsc/allegro_builder.rs#L1231) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src-tauri/src/lcsc/allegro_builder.rs#L1231)
- 分类：security ｜ 区域：rust-lcsc
- 核实状态：已对抗核实 · CONFIRMED

**证据**

allegro_builder.rs:1231-1235: `let escaped_num = pad.number.replace('"', ""); ... "pinText = make_axlPinText(?number \"{escaped_num}\" ?offset 0:0 ?text pinTextOrient)"`. Pin numbers originate from EasyEDA JSON (parser_std.rs:880-894 section-4 pin number / spice pin number; footprint p[8] at parser_std.rs:1498) and are only trimmed/space-replaced by fixer.rs:691-697 and 698-706. Backslashes, CR/LF, and other control characters survive. `build_all.il` is executed by Allegro (`runner.scr` does `skill load(...)` then `skill bf_lcsc_build_pkg_0()`). The Tcl fallback path does escape these values (`escape_tcl_quoted`, olb_builder.rs:1329), making the SKILL path inconsistent.

**影响**

Only double quotes are stripped, so a pin number ending in `\` escapes the emitted closing quote and flips SKILL string-quote pairing across generated lines; a pin number containing a newline splits the generated statement. Subsequent attacker-controlled pin-number text can then land outside string literals and be evaluated as SKILL code in the Allegro process (at minimum the generated SKILL fails to parse and aborts the batch; with crafted pad numbers arbitrary SKILL expressions can execute with the user's privileges).

**建议**

Escape every dynamic value embedded in SKILL string literals with one shared helper (at least `\` -&gt; `\\`, `"` -&gt; `\"`, CR/LF/control chars -&gt; space or `\n`/`\r`, as `escape_tcl_quoted` already does for Tcl), and/or strictly validate/sanitize pin numbers and names in the IR (e.g. reject control chars and quotes) before any emitter runs. Apply the helper to pin numbers now and use it for all future SKILL string interpolations.

**核实备注**

Confirmed: `emit_package_skill` only strips `"` from `pad.number` (allegro_builder.rs:1231) before interpolating it into `make_axlPinText(?number "...")` (1234); pin numbers come raw from EasyEDA JSON (parser_std.rs:890-894, 1498) and fixer only trims/replaces spaces (fixer.rs:690-706), while the Tcl path properly uses `escape_tcl_quoted` (olb_builder.rs:1329-1346). A pin number ending in `\` escapes the closing quote, so following pin-number tokens land outside string literals (newlines also split statements), breaking `build_all.il` and evaluating attacker-controlled tokens; the `"` strip limits direct string construction, so arbitrary RCE is plausible rather than proven, but the escaping defect is real.

---


### 主题 B. 桥接认证 / 协议 / 错误语义


#### F77 · High · security

**中文摘要**：桥接 HMAC 使用硬编码公开密钥，且客户端从不校验服务端

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Bridge HMAC uses a hardcoded public key and the client never authenticates the server
- 位置：[`Frontend/src-tauri/src/bridge.rs:31`](../../Frontend/src-tauri/src/bridge.rs#L31) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src-tauri/src/bridge.rs#L31)
- 分类：security ｜ 区域：rust-core-bridge
- 核实状态：已对抗核实 · CONFIRMED ｜ 审查者已亲自复核

**证据**

`const BRIDGE_HMAC_KEY: &amp;str = "boomflow-bridge-hmac-v1-9f3a7c2e8d1b"` (bridge.rs:31) is byte-identical to `bridgeHMACKey` in Native/cadence_bridge_server/main.go:34 and `hmacKey` in Cadence/capture/capture_bridge.tcl:367. The MAC covers only the server-chosen challenge, not the request payload (bridge.rs:226-236, 318-325), and the client never checks a server MAC: `probe_bridge` trusts a plaintext `result.bridge` string (bridge.rs:674-694) and `allegro_expression_on_port` accepts any peer returning the matching id (bridge.rs:1238-1255).

**影响**

Any local process can connect to 127.0.0.1:8331-8345, read the challenge, compute the HMAC with the public key, and send `progn(...)` or `boomflow_x(...) (boomflow_...)` commands; the SKILL whitelist only checks prefixes `^boomflow_`, `^progn(`, `^load(` (Cadence/allegro/boomflow_bridge.il:681-689) and then calls `evalstring` (boomflow_bridge.il:732), so this is arbitrary SKILL/shell execution in the user's Allegro session. In the other direction, a rogue local listener on 8330 or 8331-8345 can impersonate the bridge, receive full SKILL expressions (including custom-skill passwords written at custom_skill.rs:3759) and forge success responses.

**建议**

Replace the shared constant with a per-install random secret protected by OS ACLs (or authenticate the peer via a Windows named pipe / SID check), MAC the full request (challenge + payload), require a server MAC over the response, and stop putting secrets such as custom-skill passwords inside SKILL expressions.

**核实备注**

Verified the shared constant is byte-identical in bridge.rs:31, Native/cadence_bridge_server/main.go:34 and capture_bridge.tcl:367; the MAC covers only the challenge (bridge.rs:226-236, main.go:102-114), legacy Tcl mode skips HMAC entirely when sha2 is missing (capture_bridge.tcl:1043-1044), servers bind 127.0.0.1 (main.go:490,914), and the SKILL whitelist accepts `progn(`/`boomflow_`/`load(` before `evalstring` (boomflow_bridge.il:681-732), giving arbitrary SKILL/shell execution to any local process. The client never authenticates the server (probe checks plaintext `result.bridge` at bridge.rs:674-694; `allegro_expression_on_port` checks only id at 1238-1255), so a rogue listener can impersonate the bridge and capture the custom-skill password embedded in the expression at custom_skill.rs:3754-3768.

---


#### F153 · High · security

**中文摘要**：Go 桥同一硬编码密钥 + 白名单允许 load( -&gt; 本机任意进程可在用户 Allegro 中执行 SKILL

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Hardcoded shared HMAC key makes bridge authentication bypassable; any local process can drive SKILL load() RCE
- 位置：[`Native/cadence_bridge_server/main.go:34`](../../Native/cadence_bridge_server/main.go#L34) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Native/cadence_bridge_server/main.go#L34)
- 分类：security ｜ 区域：go-bridge (Native/cadence_bridge_server)
- 核实状态：已对抗核实 · CONFIRMED ｜ 审查者已亲自复核

**证据**

`bridgeHMACKey = "boomflow-bridge-hmac-v1-9f3a7c2e8d1b"` is compiled into the binary (main.go:34) and duplicated in the Rust client (Frontend/src-tauri/src/bridge.rs:31) and legacy scripts (Cadence/allegro/tcp_bridge_server.js:18). `verifyHMAC` only checks HMAC-SHA256(challenge) with that public constant (main.go:102-114), applied once per connection (611-622, 1067-1077). The SKILL whitelist explicitly permits commands beginning with `load(` (Cadence/allegro/boomflow_bridge.il:686), so an authenticated caller can execute arbitrary SKILL files.

**影响**

Any local process or other Windows user can connect to 127.0.0.1:8331-8345, read the challenge, compute the well-known HMAC, and submit `{"id":"x","command":"load(\"C:/evil.il\")","hmac":"..."}` to execute attacker-chosen code inside the user's Allegro session (cross-user on shared machines, since loopback is machine-wide). Capture port 8330 exposes design-mutating commands (placeFromLibrary, reannotate, applyOffpage, reload) the same way. The per-connection random challenge prevents replay on a new connection, but gives no real authentication because the secret is public.

**建议**

Generate a random secret per bridge launch and deliver it only through a user-restricted channel (named pipe with DACL, user-only file, or OS-authenticated IPC such as a named pipe where the server reads the client PID/SID). Also remove raw `load(` from the TCP-facing SKILL whitelist, or require a signed allowlist of script paths.

**核实备注**

The HMAC secret is a hardcoded constant in the Go server (main.go:34), Rust client (bridge.rs:31), and plaintext installed scripts (tcp_bridge_server.js:18, capture_bridge.tcl:367, which even skips verification if sha2 is unavailable), so the per-connection challenge check (main.go:102-114,611-622,1067-1077) is trivially bypassed by any local process (and other local users, since loopback has no per-user ACL). The server forwards the client's command verbatim (main.go:714) and SKILL evals it after a whitelist that explicitly allows `load(` and `progn(` (boomflow_bridge.il:681-688,732), so arbitrary SKILL code can be executed in the user's Allegro session; Capture's 8330 port exposes commands such as placeFromLibrary/reannotate/applyOffpage/reload the same way (capture_bridge.tcl:858-977,1067-1077).

---


#### F163 · High · bug

**中文摘要**：SKILL 命令白名单拒绝裸 let( / when( 表达式，破坏 3 个现有调用点

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Command whitelist rejects valid let(/when( expressions, breaking form cleanup, footprint refresh and GUI-layout probe
- 位置：[`Cadence/allegro/boomflow_bridge.il:684`](../../Cadence/allegro/boomflow_bridge.il#L684) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Cadence/allegro/boomflow_bridge.il#L684)
- 分类：bug ｜ 区域：skill-bridge-core
- 核实状态：已对抗核实 · CONFIRMED ｜ 审查者已亲自复核

**证据**

boomflow_bridge_is_command_allowed (681-689) accepts only expressions matching ^boomflow_, ^progn( or ^load(; process_once (713-731) returns ERROR:COMMAND_NOT_ALLOWED otherwise. Rust sends expressions verbatim when no tool_file/load_main wrapper is added (bridge.rs:1274-1305, 1342-1368), and three current callers begin with let(/when(: custom_skill.rs:2992-2993 sends "when(getd('boomflow_vf_cleanup_session) boomflow_vf_cleanup_session())" via raw allegro_expression; footprint_hub.rs:5636-5639 sends "let((r) r = errset(axlRefreshSymbol(\"PACKAGE\" ...)))" via execute_allegro_expression(..., None, None, false, 20_000); footprint_hub.rs:3279-3281 sends "let((dt ok) ...)" via allegro_expression_on_port.

**影响**

boomflow_vf_cleanup_session is never executed in Allegro (virtual forms/callbacks stay open, axlCancelEnterFun is not called, although Rust clears its own session flag). footprint_hub_refresh_in_board always fails with COMMAND_NOT_ALLOWED. probe_gui_layout_port always fails, so Footprint Hub never reuses an open GUI layout session and instead starts a 30 s headless worker (footprint_hub.rs:4000-4012).

**建议**

Wrap every raw expression in progn(...) (or explicitly allow let(/when()); add a test asserting every Rust-built expression starts with an allowed form. On the SKILL side, replace this prefix heuristic with an explicit registry/allowlist and reject anything else.

**核实备注**

boomflow_bridge_is_command_allowed (boomflow_bridge.il:681-689) only allows `^boomflow_`, `^progn(`, `^load(`, and process_once rejects anything else; the three cited callers indeed send raw `when(`/`let(` expressions without the progn wrapper (custom_skill.rs:2992-2993, footprint_hub.rs:5637-5639, footprint_hub.rs:3279-3281), while bridge.rs:1324-1337/1350-1365 only add `progn(` when tool_file/load_main is set. Consequently custom-skill cleanup never runs, refresh-in-board never executes, and probe_gui_layout_port always fails and falls through to the warm headless worker at footprint_hub.rs:4000-4040. All three are live, non-hypothetical breakages.

---


#### F78 · High · bug

**中文摘要**：非 OK 的 SKILL 状态（ERROR:EVAL_FAILED 等）被硬编码 ok:true 当成成功

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Non-OK SKILL status is reported as success because `ok: true` is hardcoded
- 位置：[`Frontend/src-tauri/src/bridge.rs:1267`](../../Frontend/src-tauri/src/bridge.rs#L1267) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src-tauri/src/bridge.rs#L1267)
- 分类：bug ｜ 区域：rust-core-bridge
- 核实状态：已对抗核实 · CONFIRMED ｜ 审查者已亲自复核

**证据**

`allegro_expression_on_port` only fails on `response.get("error")` and otherwise returns `BridgeCommandResult { ok: true, status: status_text, result: ... }` (bridge.rs:1245-1271). But SKILL-side failures (`ERROR:EVAL_FAILED` at boomflow_bridge.il:732-735, `ERROR:COMMAND_NOT_ALLOWED` at 717, `ERROR:QUEUE_FULL` at 623) are written as `RESPONSE:&lt;id&gt;:ERROR:&lt;reason&gt;`; Go splits that into `{"status":"ERROR","result":"&lt;reason&gt;"}` with no `error` field (Native/cadence_bridge_server/main.go:777-803).

**影响**

SKILL evaluation errors and rejections come back as `Ok` with `ok: true`. Callers using `validate_allegro_result` (commands/allegro_cmds.rs:13-41; used by `auto_via`, `quick_grids`, `quick_export`, `add_dyn_shape`) accept result strings such as `EVAL_FAILED`/`COMMAND_NOT_ALLOWED`, so `runToolAction` (hooks/use-tool-action.ts:8-22) shows a success toast while the board was not modified or files were not exported; `execute_package_action` and `export_symbols` discard the result entirely. It also hides the fact that footprint_hub's `let(...)` expressions (footprint_hub.rs:3281, 5639) are rejected by the `boomflow_`/`progn(`/`load(` whitelist.

**建议**

Treat any status other than `OK` (case-insensitive) or any `ERROR:` status as `Err(CommandError)` including status and result, or set `ok: false` and make every helper check it; make `validate_allegro_result`/`parse_skill_json_*` reject non-OK status first; add a fake-TCP-bridge test returning `status: "ERROR"`.

**核实备注**

Confirmed. `allegro_expression_on_port` (bridge.rs:1245-1271) only treats a JSON `error` field as failure (Go sets that only for TIMEOUT) and always returns `ok: true` (line 1267) regardless of `status`. boomflow_bridge.il emits `ERROR:COMMAND_NOT_ALLOWED` (717), `ERROR:EVAL_FAILED` (734) and `ERROR:QUEUE_FULL` (623); Go's SplitN(line, ":", 4) (Native/cadence_bridge_server/main.go:777-803) turns these into `{"status":"ERROR","result":"&lt;reason&gt;"}` with no `error` key. `validate_allegro_result` (allegro_cmds.rs:13-42) only rejects nil-like or `*_FAILED:`-prefixed results, so auto_via/quick_grids/quick_export/add_dyn_shape return Ok with status ERROR and use-tool-action.ts:13-16 reports success; execute_package_action and export_symbols discard the result. `footprint_hub.rs:3279-3281` also evaluates a bare `let(...)` that the whitelist rejects, and this layer reports it as Ok.

---


#### F79 · High · bug

**中文摘要**：set_capture_active_design 只保存选择，从不真正切换到 Capture 的活动设计

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：`set_capture_active_design` never switches Capture's active design; only BOM honors the footer picker
- 位置：[`Frontend/src-tauri/src/bridge.rs:928`](../../Frontend/src-tauri/src/bridge.rs#L928) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src-tauri/src/bridge.rs#L928)
- 分类：bug ｜ 区域：rust-core-bridge
- 核实状态：已对抗核实 · CONFIRMED ｜ 审查者已亲自复核

**证据**

`set_capture_active_design` validates the path against `getOpenDesigns` and only calls `store_selected_capture_design(Some(p.clone()))` (bridge.rs:903-936, line 928); it never sends the `setActiveDesign` command implemented in Cadence/capture/capture_bridge.tcl:985-988 and Cadence/capture/tools/design_session.tcl:16-111. Only `get_capture_bom_data` uses `capture_command_with_selected_design` (commands/capture_cmds.rs:25); every other capture command calls `capture_command` (bridge.rs:985), and the Tcl tools use `getActiveDesignObject` (Cadence/capture/tools/reannotate.tcl:160, property_manager.tcl:408). `resolve_selected_capture_design` also returns the active design without storing it in `CAPTURE_SELECTED_DESIGN` (bridge.rs:562-565), so `apply_selected_capture_design_to_params` (bridge.rs:518-540) skips injection in that state.

**影响**

With two .dsn designs open, choosing design A in the footer (app-footer.tsx:295-304) makes status/`selectedDesign` report A, but annotate/reannotate/off-page/property-manager commands still run against whichever design Capture currently has active (B). Reannotation and annotation edits can be applied to the wrong schematic, and different commands in the same session can target different designs.

**建议**

After validating the path, send `capture_command(app, "setActiveDesign", json!({"path": p}), ...)` to activate it in Capture (the command and Tcl handler already exist) and fail if `activated` is false; alternatively inject `designPath` into all capture commands and have each Tcl tool resolve that design object, and make `resolve_selected_capture_design` persist the chosen design consistently with `apply_selected_capture_design_to_params`.

**核实备注**

Confirmed. `set_capture_active_design` (bridge.rs:903-936) validates the path against `getOpenDesigns` but only calls `store_selected_capture_design(Some(p))` at line 928; the `setActiveDesign` Tcl handler (Cadence/capture/capture_bridge.tcl:985-988, design_session.tcl:16-111) is never invoked from Rust. Only `get_capture_bom_data` uses `capture_command_with_selected_design` (capture_cmds.rs:25); every other capture command calls `capture_command` (bridge.rs:985) and all Tcl tools except bom.tcl resolve the design via `getActiveDesignObject` (reannotate.tcl:160, property_manager.tcl:408/754/989/1071/1216, offpage_audit.tcl:291/532/750). Even the BOM load inside capture-reannotate-view.tsx:318 sends `useActiveDesign: true`, which bom.tcl:545-546 uses to discard `designPath`, so the footer picker has no effect there either; `resolve_selected_capture_design` also returns the active design without persisting it (bridge.rs:562-565).

---


#### F215 · High · bug

**中文摘要**：Tcl JSON 辅助不支持 \uXXXX 解码，Go router 又 HTML 转义 &lt; &gt; &amp; -&gt; 参数值静默损坏

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Tcl JSON helpers miss \uXXXX decoding; Go router escapes &lt;&gt;&amp; and corrupts parameter values
- 位置：[`Cadence/capture/capture_bridge.tcl:551`](../../Cadence/capture/capture_bridge.tcl#L551) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Cadence/capture/capture_bridge.tcl#L551)
- 分类：bug ｜ 区域：tcl-bridge
- 核实状态：已对抗核实 · CONFIRMED

**证据**

`jsonGetRawString` (551-556) maps only double-backslash, quote, slash, n, r, and t escapes; `jsonGetString` (544-549) does no unescaping at all; neither decodes JSON `\uXXXX`. The preferred Go router re-marshals params with `json.Marshal` in `Native/cadence_bridge_server/main.go:1104-1112`, which HTML-escapes `&lt;`, `&gt;`, `&amp;`, U+2028/U+2029 as `\u003c`, `\u003e`, `\u0026`, etc.

**影响**

In production Go-router mode, setting a property to `&lt;10k` or `R&amp;D` through `updatePartProperties`/`batchApplyPropertyEdits` (both read with `jsonGetRawString`) stores literal `\u003c10k`/`R\u0026D` in the board. Paths or part numbers containing `&amp;`/`&lt;`/`&gt;` passed to `placeFromLibrary` fail file lookup; `jsonGetString` also leaves escaped backslashes in paths such as `designPath`/`path`. This is silent data corruption.

**建议**

Implement one complete JSON string decoder (including `\b`, `\f`, `\uXXXX` and surrogate pairs) and use it for all params string getters; add tests covering `&lt;`, `&gt;`, `&amp;`, quotes, backslashes, escapes, and non-ASCII values through the real router encoding.

**核实备注**

Ran Go json.Marshal on json.RawMessage (main.go:1104-1112) and confirmed `&lt;`, `&gt;`, `&amp;`, U+2028/U+2029 are re-encoded as \u003c/\u003e/\u0026/\u2028 (non-ASCII UTF-8 is not escaped), and ran Tcl to confirm jsonGetRawString's map (553) and jsonGetString (544-549) leave those \uXXXX sequences literal (e.g. propValue "&lt;10k &amp; R&gt;D" arrives as \u003c10k \u0026 R\u003eD). updatePartProperties, batchApplyPropertyEdits, placeFromLibrary, designPath and other params all read through these helpers, so values/paths containing those characters are silently corrupted in the preferred Go-router path; library_place.tcl:171 only patches doubled backslashes.

---


### 主题 C. 破坏 / 误改用户设计或静默错误的 bug（Allegro + Capture）


#### F183 · High · bug

**中文摘要**：设计目录中的旧 .art 文件会覆盖刚渲染的光绘/装配/钢网产物

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Stale .art files in the design directory overwrite freshly rendered Gerber/assembly/SMT artwork
- 位置：[`Cadence/allegro/tools/quick_export.il:2132`](../../Cadence/allegro/tools/quick_export.il#L2132) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Cadence/allegro/tools/quick_export.il#L2132)
- 分类：bug ｜ 区域：skill-quick-export
- 核实状态：已对抗核实 · CONFIRMED ｜ 审查者已亲自复核

**证据**

Step_ExportGerber moves fresh artwork from artNorm to workDir (2131) and then unconditionally calls boomflow_QTE_MoveOutputs(designDir artNorm movePatterns) (2132), unlike .drl (2142-2143) and .rou (2160-2161) which guard the designDir fallback with !boomflow_QTE_DirHasPattern(artNorm ...). MoveOutputs (533-550) deletes the destination file if present and renames the source over it, so an existing &lt;FILM&gt;.art in the .brd folder replaces the freshly rendered file in artNorm. The same unconditional call is repeated at 2238 (ExportAsm) and 2512 (ExportSmt). Separately, DeleteOutputs(workDir ... .art pattern) (2112) and ClearLogFile (570-585) wipe matching files under getWorkingDir() (164), which is often the design folder itself.

**影响**

When Allegro's working directory differs from the .brd directory (common, e.g. launched from a shortcut) and the board folder holds older .art files from prior runs or other tools, exported Gerber/ADT/ADB/paste files silently contain stale artwork while the step reports ok:true; when the working directory equals the design folder, unrelated .art files and the whole LogFile folder in the user's directory are deleted.

**建议**

Only fall back to designDir when artNorm lacks the requested outputs (same DirHasPattern guard used for .drl/.rou) and never overwrite an existing destination in MoveOutputs; restrict DeleteOutputs/ClearLogFile to a BoomFlow-owned temp directory instead of WorkDir(), and log renameFile failures.

**核实备注**

`boomflow_QTE_MoveOutputs(designDir artNorm movePatterns)` at 2132 (and 2238/2512 for ASM/SMT) is unconditional, unlike the .drl/.rou fallbacks at 2142/2160 that require `!boomflow_QTE_DirHasPattern(artNorm ...)`. Because MoveOutputs deletes dst then renames src (543-544), any pre-existing `&lt;FILM&gt;.art` in the board folder replaces freshly rendered artwork whenever designDir differs from the output dir (default is `&lt;designDir&gt;/Output/&lt;pcb&gt;_CAM`), while the step still reports ok. Separately, DeleteOutputs(workDir '\.art$') at 2112 and ClearLogFile at 570-585 delete files under getWorkingDir() (often the design/launch folder).

---


#### F184 · High · bug

**中文摘要**："Non-Plated" 未被匹配，所有 NPTH 孔都被误归类为 plated

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Non-plated holes are always classified as plated because "Non-Plated" is not matched
- 位置：[`Cadence/allegro/tools/quick_export.il:1572`](../../Cadence/allegro/tools/quick_export.il#L1572) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Cadence/allegro/tools/quick_export.il#L1572)
- 分类：bug ｜ 区域：skill-quick-export
- 核实状态：已对抗核实 · CONFIRMED

**证据**

InspectHoleObj builds plStr = upperCase(sprintf(nil "%s" or(car(errset(ps-&gt;plating nil)) ""))) and clears plated only for "NON_PLATED", "NONPLATED" or "UNPLATED" (1571-1574). SPB 17.4 axlDbidDoc.txt documents padstack plating as 'One of "Plated" or "Non-Plated"' (upper-cases to "NON-PLATED"), and axlDBGetDrillPlating returns "PLATED"/"NON PLATED"; none of the three literals matches "NON-PLATED".

**影响**

AnalyzeDrills (931) counts every hole as plated: nonPlatedCount/holeGroups[].plated in the context JSON and the fab-drawing PTH/NPTH notes and title block are wrong for every board with NPTH mounting holes.

**建议**

Match with rexMatchp("NON[-_ ]?PLATED|UNPLATED" plStr) or call axlDBGetDrillPlating(ps-&gt;name) and normalise separators; add a regression check using a known Non-Plated padstack.

**核实备注**

Verified against the installed SPB 17.4 doc (C:/Cadence/SPB_17.4/share/pcb/examples/skill/DOC/FUNCS/axlDbidDoc.txt:684), which defines padstack `plating` as "Plated" or "Non-Plated"; upperCase() at quick_export.il:1571 therefore yields "NON-PLATED", matching none of the three literals at 1572 (axlDBGetDrillPlating's documented "NON PLATED" also misses). Consequently every NPTH mounting-hole padstack is counted/serialized as plated in AnalyzeDrills/context JSON and the PTH/NPTH fab notes (quick_export.rs:2956, 2991).

---


#### F193 · High · bug

**中文摘要**：dangling 修复按坐标邻近删除且不复查连通性/锁定状态，过期结果可删掉已接好的铜

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Dangling-fix path can delete FIXED or no-longer-dangling vias/clines: fixed guard reads non-existent `isFixed` attribute and resolution never re-validates
- 位置：[`Cadence/allegro/tools/design_qa.il:1603`](../../Cadence/allegro/tools/design_qa.il#L1603) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Cadence/allegro/tools/design_qa.il#L1603)
- 分类：bug ｜ 区域：skill-design-qa (28-rule QA engine: Cadence/allegro/tools/design_qa.il + Rust orchestrator design_qa.rs + React Design QA view)
- 核实状态：已对抗核实 · PARTIAL（真实但原描述部分夸大/仅部分成立，以核实备注为准）

**证据**

`boomflow_qa_func_dangling_cline` and `boomflow_qa_func_dangling_via` compute `fixable = !car(errset(cline-&gt;isFixed nil))` (design_qa.il:1535) and `fixable = !car(errset(p-&gt;isFixed nil))` (design_qa.il:1603), and the cline resolver repeats `!car(errset(ch-&gt;isFixed nil))` (3531). Allegro's object attribute tables (SPB 17.4 SKILL DB reference) contain no `isFixed` attribute — fixed state is exposed via `axlDBIsFixed(dbid)` / the FIXED property (also inherited from parent/child, e.g. a fixed NET); `-&gt;isFixed` therefore returns nil, so every via/cline is marked fixable. At fix time `boomflow_QA_FixDangling` (3561-3614) calls `boomflow_qa_resolve_dangling_spec` (3514-3559), which for vias delegates to `boomflow_qa_resolve_live_via` (2849-2877): a pure ±2 mil XY-proximity search that never checks net, isFixed, or connectivity; for clines it only compares net name + first-segment layer + midpoint within 1 mil and never re-checks `axlDBGetConnect` or FILLET. `axlDeleteObject(obj)` is then called unconditionally (3590) inside a transaction that ignores the Commit result and has no rollback. On the frontend, results are cleared only on `design.changed` (design name change, design-qa-view.tsx:176-196), not on board edits, and the batch bar lets the user select all `fixable` rows and click "Fix" with no confirmation dialog (qa-issue-table.tsx:667-701).

**影响**

A via/cline the designer explicitly locked (FIXED on the object or its net) is still reported fixable and is deleted by "select all fixable → fix". Equally, after running the check the user can manually connect a dangling via/cline and then click the stale Fix button; the now-valid object is resolved by coordinate and deleted, with no Confirmation and no reliable rollback — direct loss of routed copper on the user's board.

**建议**

Replace `-&gt;isFixed` with `axlDBIsFixed(obj)` (which also covers parent/child FIXED and fixed test points) at detection (1535, 1603) and immediately before deletion, and store the net name/padstack with the via dangling spec. In `boomflow_QA_FixDangling`, re-verify inside the transaction that each resolved object is still dangling (`length(axlDBGetConnect(obj t)) &lt; 2`, via layer-count rule, no FILLET) and unfixed; skip otherwise and report the skip. Wrap deletes in `axlDBCloak` + `axlDBTransactionMark` and call `axlDBTransactionRollback` if the commit fails, clearing the "deleted" count. Invalidate cached QA results when the board is edited (or require a fresh scan before enabling fix).

**核实备注**

`-&gt;isFixed` is not an Allegro attribute (the bundled 16.3 AXL reference documents `axlDBIsFixed` and FIXED inheritance, no isFixed), so the fixable guard at 1535/1603/3531 always passes; however, `boomflow_QA_FixDangling` does check `axlDeleteObject`'s return (3590-3596) and the doc shows FIXED objects are refused deletion without `axlDBIgnoreFixed(t)`, so locked items would be reported fixable then counted skipped rather than deleted. The genuinely destructive path is confirmed: `boomflow_qa_resolve_live_via` (2849-2877) is pure ±2 mil XY proximity (no net/connectivity/isFixed check) and the cline resolver (3514-3559) matches only net+layer+midpoint within 1 mil with no re-check of axlDBGetConnect/FILLET; results are only cleared on design.changed (design-name change only, boomflow_bridge.il:787-800) and the select-all-fix bar fires with no confirmation (qa-issue-table.tsx:667-700), so a stale Fix click deletes now-valid copper; the commit result is also ignored with no rollback (3601-3603).

---


#### F174 · High · bug

**中文摘要**：焊盘四角挖空的静态铜皮替换非原子，无视 axlDeleteObject 返回值 -&gt; 丢铜/叠加

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：pad_corner_void notch replacement deletes the original static shape non-atomically and ignores the `axlDeleteObject` result
- 位置：[`Cadence/allegro/tools/pad_corner_void.il:1050`](../../Cadence/allegro/tools/pad_corner_void.il#L1050) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Cadence/allegro/tools/pad_corner_void.il#L1050)
- 分类：bug ｜ 区域：skill-tools
- 核实状态：已对抗核实 · CONFIRMED

**证据**

`boomflow_pcv_notch_static_shape` (lines 1034-1055) creates each replacement polygon separately and keeps only the successes (`when(db ... createdShapes = cons(db createdShapes))`), then does `if(createdShapes then errset(axlDeleteObject(statShp) nil) return(length(pendingEntries))` (1050-1052): the delete return value is discarded and there is no `axlDBIgnoreFixed(t)`. `boomflow_pcv_copy_shape_props` (1044; property list 974-978) copies `FIXED` onto every new shape. Cadence's `axlDBIgnoreFixed` doc (`doc/algroskill/14dsnctl.html`) shows `axlDeleteObject(p)` does not delete a FIXED object; `axlDBIgnoreFixed(t)` is required, and it returns nil when nothing was deleted. Caller `boomflow_pcv_process_pins` then adds `addedThisShape` to `stats-&gt;cornersVoided` (1231-1234) and reports success.

**影响**

On a FIXED static copper shape the old shape cannot be deleted, yet replacement shapes are created and the corner is counted as voided: overlapping duplicate copper and no effective void. If one of several `axlDBCreateShape` calls fails while another succeeds, the original shape is deleted anyway, permanently losing the copper regions whose replacement failed. The return value (`length(pendingEntries)`) reports all queued corners instead of what was actually applied.

**建议**

Make the replacement atomic: create all pieces, only delete `statShp` when all creations succeeded (temporarily `axlDBIgnoreFixed(t)` or test `axlDBIsFixed` and verify the delete return); on any failure leave `statShp` intact and signal failure so the caller's transaction rolls back the partial shapes; return the actual applied count.

**核实备注**

boomflow_pcv_notch_static_shape keeps partial successes in `createdShapes` and then calls `errset(axlDeleteObject(statShp) nil)` discarding the result (1050-1052), with no `axlDBIgnoreFixed(t)` anywhere in the tool while `boomflow_pcv_copy_shape_props` copies FIXED (974-978); the 16.3 AXL doc example shows axlDeleteObject cannot delete a FIXED object without axlDBIgnoreFixed(t). A FIXED static shape therefore ends up with both the original and the replacement shapes, while a partial axlDBCreateShape failure still deletes the original and loses copper, yet the caller counts all corners as voided (1231-1234) and the enclosing transaction commits because no error is raised (1737-1738, 1601-1610).

---


#### F135 · High · bug

**中文摘要**：保存特殊图形焊盘（DONUT/FLASH/圆角/倒角/OTHER）被静默改写为实心矩形

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Saving special-figure pads (DONUT, FLASH, ROUNDED/CHAMFERED_RECTANGLE, OTHER) silently rewrites them as solid rectangles
- 位置：[`Frontend/src-tauri/src/footprint_hub.rs:6071`](../../Frontend/src-tauri/src/footprint_hub.rs#L6071) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src-tauri/src/footprint_hub.rs#L6071)
- 分类：bug ｜ 区域：rust-footprint-hub
- 核实状态：已对抗核实 · CONFIRMED

**证据**

`render_read_pad_skill` captures contours/flash (e.g. 6224-6235 for SHAPE/DONUT/ROUNDED_RECTANGLE/CHAMFERED_RECTANGLE/OTHER; 6221 for FLASH), and the parser stores them in `PadLayerDim` (6976-6989), but `normalize_pad_figure` (5760-5769) maps DONUT/FLASH/OTHER to `"OTHER"` and ROUNDED/CHAMFERED_RECTANGLE to `"RECTANGLE"`. `emit_pad_layer_skill` (6071-6108) only emits `?figure &lt;shapeName&gt;` for `SHAPE` and only uses `flash_name` for `THERMAL`; every other figure goes through `skill_figure_symbol`, whose default is `'RECTANGLE` (5772-5792). The warning list at 6968-6975 covers DONUT/ROUNDED/CHAMFERED (claiming conversion to 'standard geometry') but omits FLASH entirely, and the contours are discarded.

**影响**

Saving (including plain overwrite) an existing padstack whose regular/anti-pad/thermal pad is a DONUT (annular), FLASH (padstack flash symbol), ROUNDED_RECTANGLE, CHAMFERED_RECTANGLE, or generic OTHER geometry writes a filled `RECTANGLE` of the bounding box (or 0.01 mm if figureSize is absent) into the user's `.pad` library. The saved pad no longer matches the original annular/flash shape, silently changing solder-mask, paste, thermal/anti-pad openings for every footprint using that pad name.

**建议**

Preserve FLASH for all pad types (`?figure 'FLASH ?flash &lt;flash_name&gt; ?figureSize ...`), and when contours are present for DONUT/ROUNDED/CHAMFERED/OTHER/SHAPE-without-name, generate a derived `.ssm` via `prepare_derived_ssm_tasks`/`render_contour_to_rpath_skill` and emit `?figure &lt;ssm&gt;`. If a lossy conversion is unavoidable, refuse the save unless the user explicitly confirms. Add roundtrip tests for each figure.

**核实备注**

Confirmed: `render_read_pad_skill` captures flash/contours (footprint_hub.rs:6221-6249) and the parser stores them in `PadLayerDim` (6976-6989), but `normalize_pad_figure` collapses ROUNDED/CHAMFERED_RECTANGLE to RECTANGLE and DONUT/FLASH/OTHER to OTHER (5759-5770), while `emit_pad_layer_skill` only preserves `'FLASH` for THERMAL and `?figure &lt;shapeName&gt;` for SHAPE, falling through to `skill_figure_symbol`'s `'RECTANGLE` default (6082-6107). Frontend `normalizeEditableFigure` also maps OTHER to RECTANGLE on load (pad-editor-dialog.tsx:258-271), warnings omit FLASH/OTHER (6968-6975) and do not block overwrite, which defaults to rebuilding the original .pad via `axlDBCreatePadStack`, so the saved pad silently loses its annular/flash/rounded geometry.

---


#### F134 · High · bug

**中文摘要**：非 ASCII 焊盘名按 UTF-8 字节切片 panic（release 配置下整个进程中止）

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Non-ASCII pad name byte-slices a UTF-8 string, panics while holding `allegro_lock`, and permanently poisons the hub
- 位置：[`Frontend/src-tauri/src/footprint_hub.rs:7332`](../../Frontend/src-tauri/src/footprint_hub.rs#L7332) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src-tauri/src/footprint_hub.rs#L7332)
- 分类：bug ｜ 区域：rust-footprint-hub
- 核实状态：已对抗核实 · CONFIRMED ｜ 审查者已亲自复核

**证据**

`footprint_hub_save_pad` acquires `let _guard = allegro_lock.lock().map_err(|_| CommandError::new("LOCK_POISONED", ...))?;` (7319-7321) and then computes `if raw_target_name.len() &gt; 4 &amp;&amp; raw_target_name[raw_target_name.len() - 4..].eq_ignore_ascii_case(".pad") { raw_target_name[..raw_target_name.len() - 4].trim()... }` (7332-7335). `raw_target_name` is either `new_name` or `orig_name`; a name such as `焊盘` (6 bytes -&gt; index 2 is inside a char) or `测试焊盘` (12 bytes -&gt; index 8 is inside `焊`) makes the slice panic because `len()-4` is not a char boundary. Overwrite mode uses `orig_name`, so even opening/saving an existing Chinese-named pad triggers it.

**影响**

The panic unwinds out of the `spawn_blocking` closure while `_guard` is live, poisoning the process-global `std::sync::Mutex` behind `allegro_lock`. The current save fails with a generic `TASK_JOIN_ERROR`, and every later hub command that maps a poisoned lock to `LOCK_POISONED` (index_batch 4137, compile_psm 4511, batch_normalize 4699, edit_dra 5272, read_pad 7187, save_pad 7321, get_detail 4442) is permanently rejected until the app restarts.

**建议**

Never byte-slice arbitrary UTF-8: test the suffix on a lowercased copy or use `strip_suffix`/`Path::file_stem` (ASCII suffix comparison can then safely slice `len-4`). Also avoid lock poisoning: use `lock().unwrap_or_else(|e| e.into_inner())` (as `shutdown_worker_sync` already does) or a poison-tolerant helper, and add a unit test with Chinese pad names.

**核实备注**

Confirmed: `footprint_hub_save_pad` takes `allegro_lock` (7319-7321) then byte-slices `raw_target_name[len-4..]`/`[..len-4]` (7332-7335); non-ASCII names like '焊盘' (6 bytes, index 2) or '测试焊盘' (12 bytes, index 8) panic, and both frontend (pad-editor-dialog.tsx:1271) and backend validation allow such names. Correction: release builds set `panic = "abort"` (Cargo.toml:63), so shipped builds abort the whole process instead of poisoning the mutex; in unwind/dev builds the guard drops while unwinding, the Mutex stays poisoned, and every `LOCK_POISONED` site (4137, 4442, 4511, 4699, 5272, 7187, 7321) fails until restart.

---


#### F223 · High · bug

**中文摘要**：DBO 属性写入只看 Tcl catch 不检查 DboState，失败也报成功并清掉前端 dirty 标记

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Property writes report success without checking DboState or verifying the value (trySetPropertyValue)
- 位置：[`Cadence/capture/tools/dbo_common.tcl:1218`](../../Cadence/capture/tools/dbo_common.tcl#L1218) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Cadence/capture/tools/dbo_common.tcl#L1218)
- 分类：bug ｜ 区域：tcl-property-bom
- 核实状态：已对抗核实 · CONFIRMED

**证据**

`invokeMethod` only returns the Tcl catch code (`set rc [catch {uplevel #0 $cmd} value]; return [list $rc $value]`, lines 117-127). In `trySetPropertyValue` every attempted signature is treated as success on any non-throwing call:

    lassign [::BoomFlowCapture::invokeMethod $partObj $method $args] rc retVal
    if {$rc == 0} {
        return 1
    }

The returned `$retVal` and the passed `$status` are never inspected, even though `dboStateFailed` exists (1488-1500) and `tryDeleteProperty` uses it and re-reads the value to verify (1531-1536). The property-manager apply paths rely on the boolean (`property_manager.tcl:1016`, `1316`), then only call `DboTclHelper_sEvalPage` (1032-1034, 1332-1334); unlike `tryDeleteProperty` (1534-1535) they never call `MarkModified`.

**影响**

A Capture rejection (a read-only/inherited property outside the 9-name denylist, an invalid property name from '+ new column', an incompatible value) normally comes back as a failed DboState without throwing a Tcl error. It is then counted in `updatedCount`/`appliedCount`, returned in `updatedIds`/`appliedEdits`, and the frontend patches the grid and clears the dirty cells (capture-property-manager-view.tsx:919-995), so the user believes the edit was saved while Capture kept the old value. Because `MarkModified` is also skipped, the document may not be flagged dirty (risk of closing without a save prompt). Reannotate and NC annotation share this helper.

**建议**

Check `dboStateFailed $retVal` (and the failed state of a fresh/cleared DboState per attempt) before returning 1; verify by re-reading through `tryGetPropertyValue` as `tryDeleteProperty` does; call `MarkModified` on the part/page after a confirmed write; return 0 otherwise so `failures[]` is populated.

**核实备注**

`invokeMethod` (117-127) only reports the Tcl catch status; `trySetPropertyValue` returns 1 on the first rc==0 (1218) without inspecting the returned DboState/retVal or re-reading the value, while sibling writers check `dboStateFailed` (tryDeleteProperty:1531; nc_annotation.tcl:41,58,79), and Cadence's own Capture Tcl example confirms SetEffectivePropStringValue returns a status object without throwing. property_manager.tcl:1016/1311 therefore counts rejected writes as updated/applied (only calling DboTclHelper_sEvalPage; no MarkModified in the module, whereas nc_annotation.tcl:242 calls it after the same helper), and capture-property-manager-view.tsx:919-995 patches the grid and clears dirty cells from appliedEdits so failed edits appear saved.

---


#### F216 · High · bug

**中文摘要**：已打开的 .olb 包在磁盘更新后首次放置时跳过同步，并错误记为已同步

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：First on-disk update to an already-open package is skipped and falsely cached as synced
- 位置：[`Cadence/capture/tools/library_place.tcl:246`](../../Cadence/capture/tools/library_place.tcl#L246) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Cadence/capture/tools/library_place.tcl#L246)
- 分类：bug ｜ 区域：tcl-bridge
- 核实状态：已对抗核实 · CONFIRMED

**证据**

`needSync` checks mtime only when `syncedOlbPkgMtime($syncKey)` already exists (line 236). After an initial `PlaceNew` opens the `.olb`, the key is unset because it is written only inside this existing-lib branch; on the next placement `existingPkg` is non-null, `needSync` stays 0, and lines 246-248 store the new `$diskMtime` without calling `syncOlbPackageIntoOpenLib`.

**影响**

Sequence: place part A (opens lib), external export updates A on disk, place A again. The stale in-memory symbol/footprint is reused and stamped as current; the first library update after initial open is never applied, so a symbol with changed pins/footprint goes onto the schematic and subsequent placements keep reusing it until another mtime change.

**建议**

Treat a missing cache key with an existing package as `needSync=1` (or record the baseline mtime immediately after `PlaceNew`/`GetLib` loads the library); only write `syncedOlbPkgMtime` after a successful sync. Add a test using two disk generations of the same package.

**核实备注**

Verified: `syncedOlbPkgMtime($syncKey)` is written only at lines 244/247, and an initial PlaceNew opens the library without setting it; on the next placement `needSync` stays 0 because line 236 requires an existing key, and lines 246-248 record the new disk mtime without calling `syncOlbPackageIntoOpenLib`, so the first on-disk export after opening is silently ignored and stamped as current. Later placements compare against that bogus baseline and keep reusing the stale package until mtime changes again.

---


#### F233 · High · bug

**中文摘要**：多单元器件通过 objectKey 重标注只改一个 section 并写入裸基号

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Multi-unit reannotation via the objectKey path touches one section and writes a bare base refdes
- 位置：[`Cadence/capture/tools/reannotate.tcl:104`](../../Cadence/capture/tools/reannotate.tcl#L104) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Cadence/capture/tools/reannotate.tcl#L104)
- 分类：bug ｜ 区域：tcl-offpage-reannotate
- 核实状态：已对抗核实 · CONFIRMED

**证据**

reannotate.tcl:104-145: `dict for {objectKey changeInfo} $changeObjectMap {` applies exactly one DboPartInst per item and writes the bare base designator (`set setOk [::BoomFlowCapture::trySetPropertyValue $partObj $propName $newRef]`). Frontend buildApplyItems (Frontend/src/features/boomflow/lib/capture-reannotate.ts:718-729) dedups unit-suffixed rows (U3A/U3B) by schematicPage + baseRefdes, keeping only the first row's objectKey and sending `refdes: row.baseRefdes, newRefdes: row.newRefdes` (base, no unit letter). In sequential mode cross-page units emit one item per page, both with the same new base, so the base check at reannotate.tcl:116-127 (`[string equal -nocase $currentBase $expectedBase]`) sees `U10B` vs expected `U3` on the second page if the first write renamed the package.

**影响**

Multi-unit parts are renumbered inconsistently: if Capture's Part Reference write propagates package-wide, cross-page siblings fail the mismatch gate after the rename (spurious failures, and in by-page mode the sibling keeps page 1's number); if it does not propagate, same-page siblings are never visited and the second unit keeps its old designator, producing mixed base refdes on one physical part. Either outcome corrupts BOM grouping and board annotation.

**建议**

Decide and enforce one semantic: either have buildApplyItems emit one item per unit with full `${newBase}${unitSuffix}` and write that exact designator, or make the objectAware path, for any item whose current refdes has a unit suffix, find all DboPartInsts on the target page with the same stripped base and rename them together, then read back every unit and fail if any stripped base differs.

**核实备注**

Confirmed data-flow defect: `buildApplyItems` (capture-reannotate.ts:713-733) dedups unit-suffixed rows by page+base, keeping one objectKey per page+base while sending the bare base as `newRefdes` (rows at lines 635/632, items at 724-729); the objectAware loop (reannotate.tcl:104-145) therefore writes `Part Reference` on only one DboPartInst, so same-page sibling units are never renamed if Capture's write is per-instance, while if it propagates package-wide the next cross-page item fails the base gate at lines 116-127 (expected U3 vs U10B). Exact Capture setter semantics are external, but no code path ensures all units of the package end with a consistent base.

---


#### F37 · High · bug

**中文摘要**：前端把多单元位号去重成一个 item/裸基号，丢失单元后缀且漏改其他单元

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Multi-unit refdes apply collapses sections to one objectKey and a base refdes, renaming only one unit and dropping unit suffixes
- 位置：[`Frontend/src/features/boomflow/lib/capture-reannotate.ts:718`](../../Frontend/src/features/boomflow/lib/capture-reannotate.ts#L718) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src/features/boomflow/lib/capture-reannotate.ts#L718)
- 分类：bug ｜ 区域：fe-capture-views
- 核实状态：已对抗核实 · CONFIRMED

**证据**

`buildApplyItems` deduplicates unit-suffixed rows with `unit:${row.schematicPage}\u0000${row.baseRefdes}` and stores a single item `{refdes: row.baseRefdes, newRefdes: row.newRefdes, schematicPage, objectKey: row.objectKey}` (lines 713-732). `newRefdes` is the base while the preview uses `displayNewRefdes` with the suffix (`const displayNewRefdes = entry.unitSuffix ? `${newBase}${entry.unitSuffix}` : newBase`, lines 632-636; comment at lines 39-40). The cursor BOM gives every placed section a distinct `objectKey` (Cadence/capture/tools/bom.tcl:421), so `reannotateRefdes` takes the object-aware branch (reannotate.tcl:65-67, 100-104) and writes `$newRef` (e.g. "U101") to "Part Reference" on only that one object (lines 140-145); sibling sections are never sent.

**影响**

For U1A/U1B (dual op-amps, gates, resistor networks) the preview promises U101A and U101B, but only the first row's object is renamed, its Part Reference is written as the unsuffixed base U101, and U1B is untouched. In by-page mode units on different pages even become separate groups with different target bases. The applied schematic ends with mismatched/corrupt multi-section designators, and `applyCount` is lower than the previewed change count.

**建议**

Emit one apply item per distinct unit row, each with its own objectKey and full `displayNewRefdes` (U101A), or make Tcl expand a base rename across all sections of the package; add fixture tests for two units on the same page and on different pages.

**核实备注**

Confirmed: buildApplyItems dedups unit-suffixed rows with key `unit:&lt;page&gt;\0&lt;baseRefdes&gt;` (capture-reannotate.ts:718-730), so U1A/U1B on one page collapse to a single item with old refdes "U1" (base), new refdes "U101" (base, not displayNewRefdes), and only the first row's objectKey. The Tcl object-aware branch (reannotate.tcl:100-157) then writes the unsuffixed "U101" to that one Part Reference and never touches sibling sections; row display promises U101A/U101B (capture-reannotate.ts:632, view line 1015). Cross-page units in by-page mode also split into separate groups with different target bases.

---


#### F105 · High · security

**中文摘要**：custom_skill_delete 未校验 skill_id 直接 remove_dir_all -&gt; 可删除任意目录

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Arbitrary directory deletion via unvalidated skill_id in custom_skill_delete
- 位置：[`Frontend/src-tauri/src/custom_skill.rs:3463`](../../Frontend/src-tauri/src/custom_skill.rs#L3463) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src-tauri/src/custom_skill.rs#L3463)
- 分类：security ｜ 区域：rust-silk-custom
- 核实状态：已对抗核实 · CONFIRMED ｜ 审查者已亲自复核

**证据**

custom_skill_delete: `registry.skills.retain(|item| item.id != payload.skill_id); ... let skill_dir = custom_skills_root(&amp;app)?.join(&amp;payload.skill_id); if skill_dir.exists() { let _ = fs::remove_dir_all(&amp;skill_dir); }` (3457-3466). skill_id is used as a path component with no UUID/registry-existence validation; Rust `Path::join` also discards the base when the argument is absolute.

**影响**

Any IPC payload with skillId "../.." or "C:/Users/..." (e.g., from a compromised/XSS'd webview, or a malformed empty id) triggers recursive deletion of an arbitrary user directory; an empty string resolves to the custom_skills root and wipes registry.json plus every imported skill.

**建议**

Only delete when the id was actually present in and removed from the registry, validate it as a UUID (`Uuid::parse_str`) and reject separators/absolute paths, and verify the canonicalized skill_dir's parent equals custom_skills_root before calling remove_dir_all.

**核实备注**

Confirmed: custom_skill_delete (custom_skill.rs:3453-3468) joins the IPC-supplied payload.skill_id directly onto custom_skills_root and calls remove_dir_all unconditionally (even when the id was not in the registry) with no UUID/separator/absolute-path validation; Rust Path::join replaces the base for absolute paths, ../.. traverses out, and an empty id resolves to the whole custom_skills folder (wiping registry.json and every imported skill). The command is registered at lib.rs:220 and reachable from the app webview with no guard.

---


### 主题 D. 前端逻辑 bug


#### F86 · High · bug

**中文摘要**：capture_reannotate 返回信封包装，UI 读取的计数永远为 0

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：capture_reannotate returns BridgeCommandResult wrapper, so UI reads undefined counts
- 位置：[`Frontend/src-tauri/src/commands/capture_cmds.rs:118`](../../Frontend/src-tauri/src/commands/capture_cmds.rs#L118) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src-tauri/src/commands/capture_cmds.rs#L118)
- 分类：bug ｜ 区域：rust-commands
- 核实状态：已对抗核实 · CONFIRMED ｜ 审查者已亲自复核

**证据**

`capture_reannotate` is declared `) -&gt; CommandResult&lt;BridgeCommandResult&gt;` (line 118) and returns `bridge::capture_command(&amp;app, "reannotate", json!({ "items": items }), 300_000)` (line 132), so the IPC payload is `{ok, via, status, result:{successCount, failedCount, failures, message}}`. Every sibling capture command unwraps `result.result` and returns `CommandResult&lt;Value&gt;` (e.g. lines 23, 37, 138). The Tcl proc returns counts at top level of the inner object (`Cadence/capture/tools/reannotate.tcl:343-349`), and the view reads them at top level (`Frontend/src/features/boomflow/views/capture-reannotate-view.tsx:413-416`).

**影响**

After every Apply operation, `successCount` and `failedCount` are always 0 and `failures` is empty: no success toast is shown, failure details are hidden, and a partially failed reannotation (which already mutated the Capture schematic) looks like nothing happened.

**建议**

Return `CommandResult&lt;Value&gt;` and unwrap `result.result` with the same empty fallback as sibling commands; drop `extends BridgeCommandResult` from `ReannotateResult`; add a contract test asserting top-level `successCount`.

**核实备注**

Confirmed. `capture_reannotate` (capture_cmds.rs:115-135) is declared `CommandResult&lt;BridgeCommandResult&gt;` and returns `bridge::capture_command(...)` directly, so the IPC payload is `{ok, via, status, result:{successCount, failedCount, failures, message}}`, while every sibling command unwraps `result.result` into `CommandResult&lt;Value&gt;`. `ReannotateResult` (types.ts:556-560) wrongly extends `BridgeCommandResult` with top-level counts and capture-reannotate-view.tsx:413-416 reads `result?.successCount ?? 0`, so counts are always 0: success/failure toasts and failure details never render, and the `if (successCount &gt; 0) handleLoad(...)` refresh at line 442 never runs.

---


#### F10 · High · bug

**中文摘要**：captureReannotate 在前端顶层读信封字段，计数恒 0 且 Apply 后不刷新

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：captureReannotate reads envelope fields at top level; counts are always 0 and Apply never reloads
- 位置：[`Frontend/src/features/boomflow/views/capture-reannotate-view.tsx:414`](../../Frontend/src/features/boomflow/views/capture-reannotate-view.tsx#L414) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src/features/boomflow/views/capture-reannotate-view.tsx#L414)
- 分类：bug ｜ 区域：fe-api
- 核实状态：已对抗核实 · CONFIRMED

**证据**

`captureReannotate` is bound as `bindApiMethod&lt;[ReannotatePayload], ReannotateResult&gt;` (`Frontend/src/features/boomflow/api/capture-api.ts:68-71`) where `ReannotateResult extends BridgeCommandResult` adds `successCount?`, `failedCount?`, `failures?` at the top level (`Frontend/src/features/boomflow/types.ts:556-560`). Rust `capture_reannotate` returns `CommandResult&lt;BridgeCommandResult&gt;` (`Frontend/src-tauri/src/commands/capture_cmds.rs:115-135`), and `bridge::capture_command` builds `BridgeCommandResult { ok, via: "capture-bridge", status, result: response.get("result").cloned() }` (`Frontend/src-tauri/src/bridge.rs:1045-1054`). Capture TCL wraps the payload in `{id,status,result}` (`Cadence/capture/capture_bridge.tcl:520-522`) with `{successCount, failedCount, failures, message}` inside `result` (`Cadence/capture/tools/reannotate.tcl:335-348`). The view reads `result?.successCount`, `result?.failedCount`, `result?.failures` at lines 414-416 from the envelope, not `result.result`.

**影响**

For every Apply batch, `successCount`/`failedCount` are always 0 and `failures` is always empty. No success toast is shown (line 430), Capture-side partial failures are silently swallowed, and `if (successCount &gt; 0) await handleLoad({ preserveState: true })` (lines 442-443) never runs, so the BOM list stays stale even though Capture actually reannotated the design.

**建议**

Make the two sides agree: either return the flat inner object from `capture_reannotate` (unwrap `result.result`, like `get_capture_bom_data`/`annotate_capture_parts`), or change `ReannotateResult` to `BridgeCommandResult &amp; { result?: { successCount: number; failedCount: number; failures: { refdes: string; error: string }[]; message: string } }` and read through `const inner = result?.result` with defensive defaults. Add a contract test for `capture_bridge.tcl`'s `reannotate` response shape.

**核实备注**

Rust capture_reannotate (capture_cmds.rs:115-135) returns the BridgeCommandResult envelope whose `result` field holds the TCL payload {successCount, failedCount, failures, message} (reannotate.tcl:343-348, wrapped by capture_bridge.tcl:520-522 at 920-922); unlike sibling commands such as get_capture_bom_data (capture_cmds.rs:31) and annotate_capture_parts (66), it never unwraps result.result. The view reads result?.successCount/failedCount/failures at capture-reannotate-view.tsx:414-416 from the top level, so they are always 0/0/[] and handleLoad at 442-443 never runs, silently breaking Apply feedback and refresh.

---


#### F46 · High · bug

**中文摘要**：同时修复两类 dangling 时把其它 26 条规则结果清空（部分重扫被当全量）

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Fixing both dangling types wipes all other rule results (partial rerun treated as full scan)
- 位置：[`Frontend/src/features/boomflow/views/design-qa/design-qa-view.tsx:241`](../../Frontend/src/features/boomflow/views/design-qa/design-qa-view.tsx#L241) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src/features/boomflow/views/design-qa/design-qa-view.tsx#L241)
- 分类：bug ｜ 区域：fe-quick-export-qa
- 核实状态：已对抗核实 · CONFIRMED

**证据**

`runScan` treats any call with more than one rule as a full replacement: `if (ruleIds.length &gt; 1) { setResultsByRule({}); }` (241-243), `const merged = ruleIds.length &gt; 1 ? {} : { ...prev };` (252), and `if (ruleIds.length &gt; 1 || !prev) return report;` (259). `handleFixDangling` passes up to two rules whenever selected IDs contain both dangling prefixes (`await runScan(rerun.length &gt; 0 ? rerun : [...] )`, 445-454). "Select all fixable" in the All-issues view commonly yields both. The same pre-await clear also wipes prior results when a full rescan throws (241-243, catch 289-291).

**影响**

After a 28-rule scan, fixing selected dangling clines+vias drops the other 26 rule results from the tree and KPI summary and replaces `lastReport` with the 2-rule report. A failed/aborted full re-scan erases previously good results permanently until re-run.

**建议**

Separate full-scan from partial rerun semantics: only clear when an explicit full-scan flag is passed (or when the run actually is the complete catalog); always merge partial reports into `prev`; snapshot results before clearing and restore them if the scan call fails before producing a report.

**核实备注**

runScan equates ruleIds.length &gt; 1 with a full scan (design-qa-view.tsx:241-243, 252, 259), but handleFixDangling passes both dangling rules whenever the selection spans both prefixes (445-454). In the All-issues view (selectedRuleId === null, allItems 519-527; qa-issue-table.tsx:387-392, 433-436, 504-512) 'select all fixable' collects design_dangling_cline:* and design_dangling_via:* items (ids built at design_qa.il:893, both fixable at 1535/1603), so fixing them wipes the other 26 rule results, replaces lastReport with a 2-rule report, and silently truncates exports; the pre-await setResultsByRule({}) at 241-243 also permanently drops prior results if designQaRun throws (catch 289-291 does not restore).

---


#### F56 · High · bug

**中文摘要**：ENV 快捷键写操作保存时重新解析目标 env 文件，raw save 可能写错文件/行号

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：ENV shortcut mutations re-resolve the target env file, so raw save can overwrite a different/stale env file
- 位置：[`Frontend/src/features/boomflow/views/env-shortcut-view.tsx:513`](../../Frontend/src/features/boomflow/views/env-shortcut-view.tsx#L513) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src/features/boomflow/views/env-shortcut-view.tsx#L513)
- 分类：bug ｜ 区域：fe-custom-silk-env-settings
- 核实状态：已对抗核实 · CONFIRMED

**证据**

`const activeFilePathParam = customFilePath ?? undefined;` (line 234) is the only `filePath` sent by every mutation (save 341, toggle 377, delete 408, raw save 513, template 537). `handleOpenRawDialog` snapshots `rawMeta`/`rawDraft` once (496-500) and never refreshes them when the auto-load effect reloads the snapshot on port/bridge change (202-205), yet the dialog shows `rawMeta.envFile` (1643-1645). Backend `env_shortcut_save_raw` re-resolves the target at save time: `resolve_target_env(&amp;app, payload.file_path.as_deref(), &amp;live_before)?` then `write_env_bytes_safely(&amp;app, &amp;env_path, &amp;bytes, true)` (`env_shortcut.rs:2626-2638`), and `resolve_target_env` prefers live Allegro env, else first existing candidate (`env_shortcut.rs:1356-1418`).

**影响**

If Allegro closes, reconnects, or the selected bridge session/port switches between loading (or opening the raw editor) and saving, the resolved env file changes. Raw Save then writes the entire draft captured from file A over file B; entry-level toggle/delete/save send a `lineNumber` from snapshot A against file B, so an unrelated shortcut line can be toggled, edited, or deleted. Only the first-run `.orig.bak` and an in-memory undo stack mitigate (both tied to the newly resolved path).

**建议**

Pin the file identity: send `filePath: customFilePath ?? snapshot?.envFile` (and `rawMeta.envFile` for raw save) on every mutation, and have the Rust commands accept an `expectedPath` and fail if `resolve_target_env` differs. Also reset/close the raw editor (or warn) when `snapshot.envFile` changes, and add an mtime/hash guard to `env_shortcut_save_raw` so the draft cannot overwrite a newer file.

**核实备注**

Every mutation sends filePath = customFilePath ?? undefined (env-shortcut-view.tsx:234, 341, 377, 408, 513, 537), and Rust re-resolves the target at call time preferring live Allegro env else the first existing candidate (env_shortcut.rs:1390-1409), so save_raw writes the captured draft over whatever file is resolved then (2625-2638). handleOpenRawDialog snapshots rawMeta/rawDraft once (496-500) and they are never refreshed when the auto-load effect (202-205) reloads a different snapshot, while the dialog keeps showing rawMeta.envFile; entry ops only verify an entry exists at lineNumber (2044-2054, 2150-2160, 1922-1933), so an unrelated same-numbered line in the newly resolved file can be toggled/edited/deleted. The .orig.bak and per-path undo only mitigate.

---


#### F17 · High · bug

**中文摘要**：parseHeightToMm 用 "mil" 匹配到 "millimeters" -&gt; 高度缩小 39 倍并可能写回 .dra

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：parseHeightToMm matches "mil" inside "millimeters", mis-scaling bare heights by 39x
- 位置：[`Frontend/src/features/boomflow/views/footprint-hub/geometry.ts:954`](../../Frontend/src/features/boomflow/views/footprint-hub/geometry.ts#L954) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src/features/boomflow/views/footprint-hub/geometry.ts#L954)
- 分类：bug ｜ 区域：fe-footprint-hub
- 核实状态：已对抗核实 · CONFIRMED ｜ 审查者已亲自复核

**证据**

Lines 953-955: `const hint = (designUnitsHint || "").toLowerCase(); if (hint.includes("mil")) return num * 0.0254; if (hint.includes("millimeter") || hint.includes("mm")) return num;`. The backend emits units as `"millimeters (3)"` (src-tauri/src/footprint_hub.rs:2768 `sprintf(nil "%s (%L)" ...)`; asserted in tests at footprint_hub.rs:8073 and 8217), and `"millimeters (3)".includes("mil")` is true, so the millimeter branch on line 955 is unreachable for the normal design-unit string. With `placeBoundHeightMax = "2.4"` (bare number without suffix) and units `"millimeters (3)"`, `parseHeightToMm` returns 0.06096 mm instead of 2.4 mm.

**影响**

Inspector shows `0.06 mm` instead of `2.40 mm` (footprint-hub-view.tsx:2094; edit-batch-panel.tsx:1075). EditBatchPanel prefills MAX with `0.06` from parseHeightToMm (edit-batch-panel.tsx:190-196), and one click on "暂存高度修改" then "写入保存 .dra" writes `PACKAGE_HEIGHT_MAX = "0.06 MM"` into the user's .dra, overwriting the real component height metadata (only mitigated when the backup toggle is on). Affects any mm-design footprint whose native property is a bare number.

**建议**

Test millimeter/mm before mil, or use token-aware matching (e.g. `/millimeter|(^|[^a-z])mm($|[^a-z])/` before `/(^|[^a-z])mils?($|[^a-z])/`), and add unit tests for `parseHeightToMm("2.4", "millimeters (3)", "mm")`, "2.4 MM", "50 mil", and "50" under "mils (2)".

**核实备注**

geometry.ts:953-955 checks hint.includes('mil') before the millimeter test, and the backend emits units via sprintf("%s (%L)", ...) which produces 'millimeters (3)' (footprint_hub.rs:2768; fixtures at 8073 and 8217), so 'millimeters (3)'.includes('mil') is true and the mm branch at 955 is unreachable; parseHeightToMm('2.4','millimeters (3)','mm') returns 0.06096 instead of 2.4. Raw height strings pass through unchanged (footprint_hub.rs:2250-2255, 2290; geometry.ts:605) and the scaled value feeds both the inspector display and the EditBatchPanel prefill that formatHeightForAllegro writes to PACKAGE_HEIGHT_MAX (edit-batch-panel.tsx:47-63, 190-196, 471, 499; footprint-hub-view.tsx:2094), triggered whenever the .dra property is a bare number.

---


#### F66 · High · bug

**中文摘要**：立创 append 模式仍发送旧 new 模式的 outputDir，产物被写到旧目录

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Append-mode LCSC generation sends a stale new-mode outputDir, redirecting generated files
- 位置：[`Frontend/src/features/boomflow/views/library-creator/lcsc-prefs.ts:174`](../../Frontend/src/features/boomflow/views/library-creator/lcsc-prefs.ts#L174) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src/features/boomflow/views/library-creator/lcsc-prefs.ts#L174)
- 分类：bug ｜ 区域：fe-other-tools
- 核实状态：已对抗核实 · CONFIRMED

**证据**

`buildLcscGeneratePayload` always emits `outputDir: prefs.outputDir.trim()` (lcsc-prefs.ts:174) even when `prefs.mode === "append"`; the append form has no outputDir control (lcsc-generate-dialog.tsx:423-483), and `resolveDatasheetDir` also prefers the stale `outputDir` over append paths in append mode (lcsc-prefs.ts:105-115). Rust `resolve_output_paths` picks `payload.output_dir` as `base_dir` first in append mode (Frontend/src-tauri/src/lcsc/generator.rs:564-579); that value becomes `output_root` (manifest.json, summary txt, EDIF fallback, `result.outputRoot`: generator.rs:53-56, 283, 475-476, 525), the datasheet folder (:601), the fallback PCB/3D/devices paths (:586-600), and, via `target_olb` + `resolve_per_component_olb_dir`, the output directory for per-component `.olb` files (:220, 702-715). SearchFlow quick-place append also keeps the stored outputDir (search-flow.tsx:412-417).

**影响**

A user who once generated in 'new' mode keeps `outputDir` in localStorage. After switching to append (or using append quick-place), manifest/summary/EDIF fallback/datasheets and any unset append paths (including per-component `.olb` output when only appendPcbDir is filled) are written into the old new-mode folder, and `result.outputRoot`/打开脚本目录 points there, with no UI indication of the stale value.

**建议**

Send `outputDir` only when mode is 'new' (or add an explicit append base field), make `resolveDatasheetDir` prefer `appendPcbDir`/`parentDirOf(appendOlbFile)` in append mode, and stop treating `payload.output_dir` as append base in `resolve_output_paths` (derive base_dir from `append_paths`). Add a mode-switch prefs regression test.

**核实备注**

buildLcscGeneratePayload unconditionally sends outputDir (lcsc-prefs.ts:174); switching the mode tab only patches mode (lcsc-generate-dialog.tsx:369), so an outputDir saved from a prior new-mode session stays in prefs while the append form (lcsc-generate-dialog.tsx:424-483) hides it. In append mode Rust resolve_output_paths takes payload.output_dir as base_dir/output_root when non-empty (generator.rs:564-601), so manifest.json/生成结果.txt/Datasheet/default 3D/devices/pcb paths, EDIF fallbacks, result.outputRoot and per-component .olb dir (generator.rs:220,702-715) go to the stale folder; resolveDatasheetDir also prefers it (lcsc-prefs.ts:107-110) and search-flow append keeps it (search-flow.tsx:413-417).

---


#### F28 · High · bug

**中文摘要**：PCB Diff 在对齐偏移非零时把所有 svgpath zone/drawing 误报为变更

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Layer diff reports all svgpath zones/drawings as changed whenever alignment offset is non-zero
- 位置：[`Frontend/src/features/boomflow/views/pcb-diff/pcb-diff-engine.ts:188`](../../Frontend/src/features/boomflow/views/pcb-diff/pcb-diff-engine.ts#L188) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src/features/boomflow/views/pcb-diff/pcb-diff-engine.ts#L188)
- 分类：bug ｜ 区域：fe-ibom-diff
- 核实状态：已对抗核实 · CONFIRMED

**证据**

shiftedSvgSignature returns two incompatible key formats: `if (Math.abs(ox) &lt; 1e-4 &amp;&amp; Math.abs(oy) &lt; 1e-4) return `${svg.length}:${hashString32(svg)}`` (line 189) but for non-zero offsets `return `${nums.length}:${h &gt;&gt;&gt; 0}`` (line 204). Call sites always key board A with offset (0,0) and board B with (ox,oy): makeCopperDiff lines 387-388 `zonesA.map((z) =&gt; zoneKey(z, 0, 0))` vs `zonesB.map((z) =&gt; zoneKey(z, ox, oy))`; makeDrawingDiff lines 417-418 `listA.map((d) =&gt; drawingKey(d, 0, 0))` vs `listB.map((d) =&gt; drawingKey(d, ox, oy))`. A and B keys can therefore never match for any zone/drawing carrying `svgpath`, even when the geometry is an exact translation. Reproduced with a node simulation of the function: identical path `M 10 20 L 30 20 L 30 40 Z` → A key `25:3833837145`, B key (offset 5,7) `6:4151972389`. The sampled path is also categorically wrong: it treats tokens i and i+1 as an (x,y) pair and adds ox/oy to them, but the SKILL-produced paths contain arc commands `A rx ry rot large sweep x y` (ibom_export.il:118-155) so radii/flags get shifted and token pairing flips; plus only every `step`-th pair is sampled (line 194).

**影响**

Choose "中心对齐" (bbox-center) or "左上角" (bbox-tl) for boards with different origins/bboxes, or click the ΔX/ΔY micro-adjust buttons once (pcb-diff-view.tsx:1492-1542 sets manualOffset, computePcbDiff line 357 adds it into ox/oy): every zone (top/bottom/inner planes) and every svgpath drawing (vector silk/fab text, filled shapes, soldermask openings) is reported as removed from A and added to B. Layer badges flip to "有变化", added/removed counts equal the full element count, `counts.layersChanged` (line 890) is inflated, and the exported HTML diff report shows the same false layer summary, contradicting the pixel XOR overlay which renders correctly. Tracks, pads and structured segments/arcs are unaffected, which makes the inconsistency especially confusing.

**建议**

Give A and B the same canonical representation: parse the SVG path into commands with proper arity (M/L/C/S/Q/T/A/Z and relative variants), translate only absolute x/y endpoints by the offset (never relative commands, arc radii, rotation, or flags), and hash the resulting command stream identically for both boards. Simpler and more robust: pre-shift board B's geometry (or both boards' geometry) into a common coordinate frame before keying, or compare using bbox+vertex checksums with a distance tolerance instead of sampled tokens. Add a regression test asserting a translated-identical board produces zero layer changes for every alignment mode and for manualOffset != [0,0].

**核实备注**

shiftedSvgSignature returns `${svg.length}:hash(svg)` for zero offset (line 189) but `${nums.length}:hash(nums)` for non-zero offset (line 204), while board A is always keyed at (0,0) and board B at (ox,oy) (lines 387-388, 417-418); any non-zero offset from bbox-center/bbox-tl alignment or the manual nudge (pcb-diff-view.tsx:1453-1542) or manualOffset makes every svgpath zone and drawing mismatch. The fallback token sampler is also wrong for arcs (it shifts radii/flags as x/y pairs; ibom_export.il:118-155 emits A commands), so the layer summary is falsely inflated while the offset-correct overlay renders fine.

---


#### F48 · High · bug

**中文摘要**：手动 outline class 选择在重挂载/重启后被推荐值覆盖

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Manual outline class override is silently reverted after view remount or restart
- 位置：[`Frontend/src/features/boomflow/views/quick-export/quick-export-presets.ts:293`](../../Frontend/src/features/boomflow/views/quick-export/quick-export-presets.ts#L293) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src/features/boomflow/views/quick-export/quick-export-presets.ts#L293)
- 分类：bug ｜ 区域：fe-quick-export-qa
- 核实状态：已对抗核实 · CONFIRMED

**证据**

`loadQuickExportConfig` forces `outlineTouchedByUser: false` (293) even though the flag is persisted. `refreshContext` then overwrites the user's choice whenever `!prev.outlineTouchedByUser &amp;&amp; ctx.outlineDetection.recommended &amp;&amp; prev.outlineClass !== recommended` (quick-export-workbench.tsx:191-205); the backend recommends `DESIGN_OUTLINE` whenever design-outline shapes exist (quick_export.il:1219). The Outline Class select is inside the collapsed Engineering section (`engineeringOpen` default false, export-config-panel.tsx:143, 939-1048).

**影响**

A user who deliberately selects OUTLINE (e.g. because DESIGN_OUTLINE is a construction/keepout outline), switches tools and returns or restarts the app, silently gets DESIGN_OUTLINE back once `quick_export_get_context` resolves; the next export uses the wrong outline class for outline films/extents.

**建议**

Do not discard the persisted `outlineTouchedByUser` flag in `loadQuickExportConfig`; only auto-select when the user has never chosen, and reset the flag solely on board change as intended.

**核实备注**

loadQuickExportConfig forces outlineTouchedByUser=false (presets.ts:293) while outlineClass is restored, so a persisted manual OUTLINE choice loses its touched flag after any remount; the workbench remounts when switching tools (app-content.tsx:54,238-241) and refreshContext then overwrites outlineClass with ctx.outlineDetection.recommended when !outlineTouchedByUser (quick-export-workbench.tsx:197-203), and the backend recommends DESIGN_OUTLINE whenever design-outline shapes exist (quick_export.il:1219). The select that sets outlineTouchedByUser=true is inside the collapsed Engineering section (export-config-panel.tsx:143,940,996-1004), so the revert is silent.

---


#### F164 · High · robustness

**中文摘要**：自定义 SKILL 的路径/同步负载绕过 v0.3.15 的非 ASCII 防护

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Custom-skill paths and form sync payloads bypass the v0.3.15 non-ASCII/encoding safeguards
- 位置：[`Frontend/src-tauri/src/custom_skill.rs:785`](../../Frontend/src-tauri/src/custom_skill.rs#L785) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src-tauri/src/custom_skill.rs#L785)
- 分类：robustness ｜ 区域：skill-bridge-core
- 核实状态：已对抗核实 · CONFIRMED

**证据**

custom_skills_root (785-796) and runtime_io_dir (798-808) derive from portable::app_data_dir, i.e. %APPDATA% on installed builds, with no ASCII fallback (util::ascii_temp_dir is used by footprint_hub/ibom/silk/quick_export/env_shortcut but not custom_skill.rs; docs/releases/v0.3.15.md lists the modules fixed for non-ASCII paths and custom_skill.rs is absent). Those paths are embedded in SKILL string literals in boomflow_vf_launch and dispatch expressions (3754-3766, 3893-3902) and passed to load/isFile (skill_host.il:1685-1811). write_sync_skill_file (2737-2775) writes UTF-8 bytes directly while write_skill_for_allegro (768-783) deliberately re-encodes non-ASCII text with CP_ACP, and boomflow_vf_dispatch discards the load(syncFilePath) result (skill_host.il:1983-1985).

**影响**

On Chinese/non-ASCII Windows usernames (e.g. C:\Users\王...\AppData\Roaming\...), every custom skill's stored/rewritten .il and _runtime snapshot/sync paths contain non-ASCII bytes; Cadence file access fails or SPB 16.6's lexer aborts with illegal char \346 (documented in v0.3.15), so custom skills cannot launch. Non-ASCII field values written into sync_*.il cannot be parsed on 16.6/CP_ACP, and the swallowed load error makes callbacks run with stale field values while reporting success.

**建议**

Place custom skill storage and _runtime under an ASCII-only fallback (util::ascii_temp_dir()/%PUBLIC%) or otherwise guarantee ASCII SKILL literals, use one consistent CP_ACP/ASCII-safe encoder for written .il files (or pass values in the bridge expression instead of files), and make boomflow_vf_dispatch detect and report load failures; add an ASCII-path/ASCII-literal regression test.

**核实备注**

Confirmed: custom_skills_root/runtime_io_dir (custom_skill.rs:785-808) sit under portable::app_data_dir with no ASCII fallback, and custom_skill.rs is absent from the v0.3.15 non-ASCII fixes while the bridge itself falls back to %PUBLIC%\boomflow_temp (boomflow_bridge.il:355-373). boomflow_vf_launch/dispatch interpolate those paths (raw UTF-8 bytes on a Chinese username) into SKILL literals evaluated by evalstring (boomflow_bridge.il:732), which SPB 16.6 rejects with illegal char \346; meanwhile write_sync_skill_file (custom_skill.rs:2768) writes raw UTF-8 while write_skill_for_allegro (768-783) deliberately re-encodes to CP_ACP. boomflow_vf_dispatch also discards the load(syncFilePath) result (skill_host.il:1983-1985), so callbacks run on stale field values and still report success.

---


### 主题 E. 构建 / 发布 / 后端


#### F243 · High · security

**中文摘要**：release.yml 把 workflow_dispatch 输入直接插值进 PowerShell -&gt; 可窃取更新签名私钥

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Unsanitized workflow_dispatch inputs interpolated into PowerShell enable signing-key theft
- 位置：[`.github/workflows/release.yml:109`](../../.github/workflows/release.yml#L109) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/.github/workflows/release.yml#L109)
- 分类：security ｜ 区域：build-ci-backend
- 核实状态：已对抗核实 · CONFIRMED ｜ 审查者已亲自复核

**证据**

The latest.json step builds PowerShell from GitHub expressions: `$notes = "${{ inputs.release_notes }}".Trim()` (line 109) and `"--notes", "BoomFlow ${{ steps.meta.outputs.tag }}"` (lines 122 and 180); the earlier Resolve metadata step writes `$tag = "${{ inputs.tag }}".Trim()` into a double-quoted string (lines 74-75). A value containing `"` or `$(...)` is evaluated by pwsh. By contrast `sync-ota.yml:47,107` passes `TAG_INPUT`/`TARGET_CHANNEL` through `env:` safely.

**影响**

A collaborator able to run workflow_dispatch (write permission) can execute arbitrary PowerShell in the Resolve metadata step that runs before 'Build Windows installer...'. Injected code can patch `Frontend/scripts/build-desktop-opensource.cjs` or `Frontend/src` so the next step, which receives `TAURI_SIGNING_PRIVATE_KEY` and its password in env, executes attacker code and exfiltrates the minisign private key (compromising signed updates for every client) or substitutes a malicious installer. The workflow also grants `contents: write` to every step (lines 18-19).

**建议**

Map `inputs.tag`, `inputs.release_notes`, `github.repository` and step outputs into `env:` and reference `$env:...` inside PowerShell (never direct `${{ }}` interpolation), validate tag format `^v\d+\.\d+\.\d+`, scope `permissions: contents: write` to the publish/sync jobs only, and prefer SHA-pinned actions.

**核实备注**

release.yml:74-75 and :109 interpolate `inputs.tag` / `inputs.release_notes` directly inside double-quoted PowerShell strings, so `$(...)` or a `"` breakout executes during the Resolve metadata step (which runs before the signing build step); the injected tag/notes then also flow through step outputs at :122/:180, and workflow-level `contents: write` applies to every step. sync-ota.yml:47 shows the safe `env:` pattern. It still requires workflow_dispatch write access, but is a genuine CI script injection that can reach TAURI_SIGNING_PRIVATE_KEY in the next step.

---


#### F249 · High · robustness

**中文摘要**：后端启动遥测无鉴权/无速率限制，无限增长并在全局锁上串行化全部 OTA 操作

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Unauthenticated startup telemetry grows without bound and serializes all OTA operations on the global mutex
- 位置：[`Backend/internal/ota/service.go:940`](../../Backend/internal/ota/service.go#L940) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Backend/internal/ota/service.go#L940)
- 分类：robustness ｜ 区域：build-ci-backend
- 核实状态：已对抗核实 · CONFIRMED
- 备注：审查员原报严重度 `medium`，核实员下调为 `high`。

**证据**

`POST /api/public/telemetry/startup` is public and unauthenticated (`router.go:83`). `RecordStartup` inserts a new `TelemetryClientRecord` for every unseen installationId (lines 910-916; the map is never evicted or capped) and while holding the same `s.mu` used by UploadChunk/PublishRelease/TauriUpdaterRelease/LatestRelease, calls `persistTelemetryLocked()` (line 940), which marshals the entire map with `json.MarshalIndent` and atomically rewrites `meta/telemetry.json` on every request (lines 1198-1210, `writeJSONAtomic:1811-1828`).

**影响**

An unauthenticated loop of unique 8-character installationIds grows memory without limit, produces O(N^2) disk writes (10k records means 5-10 MB JSON rewritten per request, tens of GB cumulative), and blocks the shared mutex so updater checks, admin publishing, and chunk uploads stall. Even normal telemetry traffic scales poorly.

**建议**

Give telemetry its own lock and append-only/batched JSONL storage flushed periodically, rate-limit and cap the public endpoint (per-IP limits, max records, body size), and never hold the upload/release mutex while persisting telemetry.

**核实备注**

Verified: POST /api/public/telemetry/startup is in the unauthenticated public route group (router.go:83, only CORS middleware, no rate limit). RecordStartup (service.go:907-943) inserts every unseen installationId hash into the unbounded telemetryByID map (only insert at 915, load at 1162, never evicted/capped) and on every single request holds the shared s.mu (same mutex as InitUpload/UploadChunk/PublishRelease/LatestRelease/TauriUpdaterRelease) while persistTelemetryLocked clones, sorts, json.MarshalIndent-serializes the whole map and atomically rewrites telemetry.json (1198-1210, 1811-1828). Severity raised to high: a trivial unauthenticated loop of unique 8-char IDs causes O(N^2) disk writes, unbounded memory growth, and stalls all OTA operations on the shared mutex; exposure may be partially mitigated if an external reverse proxy rate-limits the public host.

---


## 4. Medium（已对抗核实，80 条）


按文件路径排序；18 条原报 medium 的条目被核实员下调为 low，见第 5 节。


### F250 · Medium · test-gap

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：CI never runs the Rust test suite or ESLint, and release-only packaging scripts go untested
- 位置：[`.github/workflows/ci.yml:79`](../../.github/workflows/ci.yml#L79) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/.github/workflows/ci.yml#L79)
- 分类：test-gap ｜ 区域：build-ci-backend
- 核实状态：已对抗核实 · CONFIRMED ｜ 审查者已亲自复核

**证据**

The PR job runs `npm run build` (tsc + vite), stages Cadence/bridge, and `npm run check:desktop` = `cargo check --manifest-path src-tauri/Cargo.toml` (`Frontend/package.json:18`), with no `--all-targets`, so `#[cfg(test)]` code is never compiled. The repo has 144 `#[test]`/`#[tokio::test]` functions across 28 Rust files (including resource_update.rs, portable.rs, install.rs, lcsc/*), none executed by ci.yml or release.yml; `npm run lint` (`package.json:27`, eslint.config.js) is never invoked and there is no frontend test runner. On main, `ci.yml:64` uses `build:desktop -- --no-bundle`, skipping portable ZIP, latest.json, and publish-script execution (`build-desktop-opensource.cjs:88-93`). Both workflows also install Go 1.23 while `Backend/go.mod:3` requires `go 1.25.0` (Dockerfile uses 1.25), depending on automatic toolchain download.

**影响**

Regressions in Rust unit-tested logic (updater cache/fallback, portable detection, install cleanup, LCSC generators), React hook/lint rules, and the portable/ZIP/latest.json/publish scripts cannot fail a PR; test code can even stop compiling unnoticed. Packaging breakage is discovered only when a tag is pushed, and the Go version mismatch can break CI when toolchain download is unavailable.

**建议**

Add `npm run lint` and `cargo test --manifest-path src-tauri/Cargo.toml` (optionally `cargo clippy --all-targets`) to check-windows and release; bump `setup-go` to 1.25; add an unsigned PR/main smoke run of `build:desktop` (or `node --test` coverage) for the Node packaging/publish scripts.

**核实备注**

Verified: ci.yml and release.yml run only Go tests; `npm run check:desktop` (cic.yml:79) is a bare `cargo check` with no --all-targets, so none of the 195 #[test] functions (144 in src-tauri/src across 28 files, plus 51 in crates/silk-core) are compiled or run, and `npm run lint` is never invoked. On main, `build:desktop -- --no-bundle` sets skipPortable via parsePortableBuildOptions (build-portable-bundle.cjs:195), so build-desktop-opensource.cjs:88-93 skips the portable ZIP; latest.json/publish scripts run only on tags. Minor caveats: setup-go 1.23 vs go.mod `go 1.25.0` works via automatic GOTOOLCHAIN download (a fragility rather than guaranteed break), and the cited test/file counts slightly undercount the full workspace.

---


### F245 · Medium · bug

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Release workflow never checks that the tag matches the compiled desktop version
- 位置：[`.github/workflows/release.yml:71`](../../.github/workflows/release.yml#L71) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/.github/workflows/release.yml#L71)
- 分类：bug ｜ 区域：build-ci-backend
- 核实状态：已对抗核实 · CONFIRMED

**证据**

Resolve metadata reads `$version` from `Frontend/src-tauri/tauri.conf.json` and takes `$tag` from `github.ref_name` or free-form `inputs.tag` (lines 70-80) without cross-checking. The build only uses tauri.conf.json (line 103), while `latest.json` and the OTA sync pass `$tag` and `$version` independently (lines 115-122, 171-172). `assertDesktopVersionsAligned()` exists in `Frontend/scripts/desktop-version.cjs:77-93` but is only called by `publish-tauri-ota.cjs:441` (after the GitHub release is already published) and `build-desktop-signed.cjs:113`.

**影响**

Pushing `v0.3.16` without bumping versions builds and signs 0.3.15 artifacts, writes latest.json with version 0.3.15 pointing at the v0.3.16 release URL, and syncs version 0.3.15 over the existing OTA channel; clients on 0.3.15 see 'up to date' so the release is silently undelivered. If only one of package.json/Cargo.toml/tauri.conf.json is bumped, artifacts are mislabeled or the OTA sync fails only after the GitHub release becomes public.

**建议**

Add a preflight `node` step using `desktop-version.cjs` to call `assertDesktopVersionsAligned(process.cwd())` and fail unless the resolved tag equals `v${version}`; derive the default dispatch tag from the version and reject mismatched push tags before building.

**核实备注**

Verified: release.yml:70-80 reads `version` from tauri.conf.json but takes `tag` from github.ref_name or free-form inputs.tag with no equality check. `build:desktop` runs build-desktop-opensource.cjs, which never calls assertDesktopVersionsAligned (only build-desktop-signed.cjs:113 and publish-tauri-ota.cjs:441 do, the latter after the GitHub release step at line 126 and it only checks the four files against each other, not the tag or --version arg). generate-github-latest-json.cjs:56,65,96-98 takes --version and --tag independently, so v0.3.16 tagged over 0.3.15 sources produces a latest.json with version 0.3.15 pointing at the v0.3.16 URL and republishes 0.3.15 to OTA.

---


### F248 · Medium · robustness

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：HTTP read/write deadlines are shorter than default chunk upload time
- 位置：[`Backend/cmd/ota-server/main.go:36`](../../Backend/cmd/ota-server/main.go#L36) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Backend/cmd/ota-server/main.go#L36)
- 分类：robustness ｜ 区域：build-ci-backend
- 核实状态：已对抗核实 · CONFIRMED

**证据**

`http.Server` sets `ReadTimeout: 30 * time.Second` and `WriteTimeout: 60 * time.Second` (lines 36-38), which bound reading the entire body and writing the response. `config.go:15` and `docker-compose.yml:17` default the chunk size to 4 MiB, and the admin UI uploads chunks of `init.chunkSize` in one fetch with no retry or shrink (`admin.js:2151-2190`). The CLI defaults are 4 MiB / 45s (`publish-tauri-ota.cjs:476-484`), and `release.yml:172-173` explicitly passes `--chunkSize 262144 --timeoutMs 90000` to work around server limits.

**影响**

On uplinks slower than roughly 140 KB/s, a 4 MiB chunk hits the 30s read deadline mid-body; the handler returns 400/EOF (non-retryable in the CLI; the browser UI has no retry) and, because resume is unimplemented, the user must restart from zero. Large installer uploads through the admin console are unreliable on slow/VPN connections.

**建议**

Use `http.ResponseController` to extend read/write deadlines while upload body bytes are arriving, or lower the default `OTA_CHUNK_SIZE` to 256 KiB-1 MiB and make the admin UI halve chunk size and retry on timeout like `publish-tauri-ota.cjs` does.

**核实备注**

Verified: main.go:36-38 sets ReadTimeout 30s while default chunk size is 4 MiB (config.go:15, docker-compose.yml:17); handleUploadChunk reads the whole body via io.ReadAll (router.go:156-157), so uplinks below ~140 KB/s hit the deadline mid-chunk. Admin UI sends init.chunkSize in one un-retried fetch (admin.js:2151-2189) and restarts at 0 because F247 makes resume impossible. One overstatement: publish-tauri-ota.cjs:225-241 does catch transport errors and halves the chunk down to 256 KiB across 5 attempts, so CLI timeouts are retried (HTTP 400s are not); also WriteTimeout 60s similarly truncates large artifact downloads in servePublicArtifact, which the finding understates.

---


### F247 · Medium · robustness

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Server never resumes uploads: InitUpload always returns offset 0 and leaks staging files
- 位置：[`Backend/internal/ota/service.go:147`](../../Backend/internal/ota/service.go#L147) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Backend/internal/ota/service.go#L147)
- 分类：robustness ｜ 区域：build-ci-backend
- 核实状态：已对抗核实 · CONFIRMED

**证据**

`InitUpload` always allocates a brand-new upload ID and returns `Offset: 0` (lines 147-183); there is no lookup of an existing incomplete upload for channel/platform/arch/version/filename/sha256 and no expiry or GC for `.part` files or `uploads.json` entries. The browser admin nevertheless assumes resume (`let offset = Number(init.offset) &gt; 0 ...` and log `命中服务端缓存，从 ... 处续传`, `admin.js:2152-2160`), and `publish-tauri-ota.cjs:181-190` reads `init.offset` for the same purpose.

**影响**

After a chunk timeout, cancelled upload, or page refresh, retrying starts from byte 0, re-uploads the whole file, and leaves the previous `staging/&lt;id&gt;.part` plus metadata forever. Repeated retries (especially on slow links, see timeout finding) accumulate multi-hundred-MB orphans until disk exhaustion, and the documented resume behavior never happens.

**建议**

Make InitUpload idempotent: match incomplete uploads on target+filename+size+sha256 and return their uploadId/offset; add TTL-based cleanup of stale uploads and `.part` files on startup and periodically. If resume is intentionally unsupported, remove the offset/resume logic from the UI and scripts and add upload cancellation/GC.

**核实备注**

Verified: InitUpload (service.go:107-184) always creates a brand-new uploadID, writes an empty .part file, and returns Offset: 0; no lookup for an existing incomplete upload exists, and nothing expires stale uploads (loadState:1128-1136 reloads all records as-is; only deleteCompletedUploadsLocked at line 452 removes completed uploads on publish). Both admin.js:2152-2160/2296 and publish-tauri-ota.cjs:181-190 read init.offset expecting resume, so the advertised resume path is dead and abandoned .part files + uploads.json entries accumulate indefinitely.

---


### F165 · Medium · bug

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：axlDMFileParts result is mis-indexed: car(last(parts)) yields the extension, not the design name
- 位置：[`Cadence/allegro/boomflow_bridge.il:424`](../../Cadence/allegro/boomflow_bridge.il#L424) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Cadence/allegro/boomflow_bridge.il#L424)
- 分类：bug ｜ 区域：skill-bridge-core
- 核实状态：已对抗核实 · CONFIRMED

**证据**

Cadence 17.4 docs: axlDMFileParts returns (directory file fileWext ext), e.g. ("/usr1/xxx/" "stuff" "stuff.txt" "txt"). boomflow_bridge_current_design_name calls parts = axlDMFileParts(...) and then candidate = car(last(parts)) in both the working-dir fallback (419-430, line 424) and the slash-stripping branch (431-440, line 435). last(parts) is the one-element tail (ext), so a path like "D:/proj/board.brd" becomes "brd", "D:/proj/board.dra" becomes "dra", and an extensionless directory yields "" or its dot-suffix (e.g. "v2"); line 432 also only tests "/" and not "\\".

**影响**

Whenever the name contains '/' (e.g. full-path values from axlCurrentDesign/axlDBGetDesign depending on version) or the fallback branches run, --design-name (1121-1125), NOTIFY:designName (796), Go ping designName and design.changed payloads receive "brd"/"dra"/"v2" or "unnamed.brd". candidate_allegro_layout_ports (bridge.rs:1194-1203) filters/ranks sessions by .brd/.dra suffixes, so layout-vs-symbol port selection and UI session labels are wrong.

**建议**

Use caddr(parts) for filename+extension (or cadr(parts) for basename), normalize with axlOSSlash before checking for '/', and fall back to the last segment from parseString when the name has no extension.

**核实备注**

Local SPB 17.4 docs (doc/algroskill/21filacc.html:987-1040) confirm axlDMFileParts returns (dir base fileWext ext), e.g. ("/usr1/xxx/" "stuff" "stuff.txt" "txt"), and SKILL last() returns the last list cell (sklangref/list.html:867), so car(last(parts)) at lines 424 and 435 yields the extension ('brd'/'dra'/''), not the basename; line 432 also only tests '/'. The bug is unambiguous, though it only fires when the name contains '/' or both axlCurrentDesign/axlDBGetDesign probes fail, at which point it corrupts --design-name/NOTIFY:designName and the .brd/.dra port ranking in bridge.rs:1194-1203.

---


### F172 · Medium · robustness

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：All bridge commands execute inside a one-shot axlUIWTimerAdd callback, contrary to Cadence timer constraints and with a documented permanent-lockup failure mode
- 位置：[`Cadence/allegro/boomflow_bridge.il:677`](../../Cadence/allegro/boomflow_bridge.il#L677) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Cadence/allegro/boomflow_bridge.il#L677)
- 分类：robustness ｜ 区域：skill-bridge-core
- 核实状态：已对抗核实 · CONFIRMED

**证据**

boomflow_bridge_on_stdout only parses/enqueues REQUEST lines; execution happens when the 10 ms one-shot timer calls boomflow_bridge_process_drain_cb -&gt; boomflow_bridge_process_pending -&gt; evalstring(cmdExpr) (boomflow_bridge.il:668-680, 690-755, 756-786). Cadence docs for axlUIWTimerAdd require callbacks to be short, forbid opening/saving designs and opening/closing forms or windows, and warn dbids may be stale. Tool commands run long batch/UI jobs there (e.g. axlRunBatchDBProgram in quick_export/design_qa), and the code's own comment at 494-501 records that force-closing such a progress dialog can cause a non-local jump past the errset reset, leaving BridgeProcessing = t and permanently wedging the queue until the bridge transport exits/restarts (resets at 949, 1021, 1075, 1108).

**影响**

Every current and future SKILL command executes in an execution context Cadence documents as unsafe for long/UI operations; aborting a batch dialog can leave all subsequent requests queued forever with no SKILL-side timeout or recovery, requiring the bridge process to be killed.

**建议**

Keep the timer callback to a minimal hand-off and run work in Allegro's normal command context (e.g. axlShellPost with result write-back), or add a per-request watchdog that clears BridgeProcessing/current state if a command did not return; avoid running axlRunBatchDBProgram/form-opening work directly inside the timer callback.

**核实备注**

Verified: REQUEST lines are only enqueued in boomflow_bridge_on_stdout and executed via the 10 ms one-shot axlUIWTimerAdd callback -&gt; boomflow_bridge_process_pending -&gt; evalstring (boomflow_bridge.il:668-680, 690-786), which includes long synchronous batch jobs such as axlRunBatchDBProgram in quick_export.il:496,517 and design_qa.il:1201. Cadence's axlUIWTimerAdd docs (doc/algroskill/10usrint.html:5136-5143) require short callbacks and forbid opening/saving designs or opening/closing forms, and the code's own comment at boomflow_bridge.il:496-501 documents the non-local jump that bypasses the errset reset and leaves BridgeProcessing=t until a transport reset (949/1021/1075/1108), with no in-flight watchdog. Current callers pass ?silent/?noProgress, which mitigates the dialog trigger but not the callback-context contract violation.

---


### F170 · Medium · robustness

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：EVAL_FAILED discards the SKILL error text and Rust bridge helpers do not treat non-OK status as failure
- 位置：[`Cadence/allegro/boomflow_bridge.il:734`](../../Cadence/allegro/boomflow_bridge.il#L734) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Cadence/allegro/boomflow_bridge.il#L734)
- 分类：robustness ｜ 区域：skill-bridge-core
- 核实状态：已对抗核实 · CONFIRMED

**证据**

boomflow_bridge_process_once runs ret = errset(evalstring(cmdExpr) t) and on failure sets only status = "ERROR:EVAL_FAILED" (732-735), discarding errset.errset; success applies sprintf(nil "OK:%L" car(ret)) (737) without newline sanitization. Go parses RESPONSE:&lt;id&gt;:&lt;status&gt;:&lt;result&gt; with SplitN(line, ":", 4) (Native/cadence_bridge_server/main.go:773-784), and Rust allegro_expression_on_port returns Ok(BridgeCommandResult { status, result }) for any status (bridge.rs:1257-1271). validate_allegro_result (commands/allegro_cmds.rs:16-42) and parse_skill_json_result (util.rs:127-151) never inspect status, so EVAL_FAILED appears as e.g. "Unexpected Allegro response: EVAL_FAILED"; execute_package_action (allegro_cmds.rs:44-69) ignores the response and returns Ok(()), while Cadence/allegro/tools/package_manager.il:1-22 are nil-returning placeholders.

**影响**

SKILL failures lose the error message/trace, making new tools hard to debug; some commands (package install/uninstall/update) report success even when SKILL fails or does nothing; a result string containing a raw newline would split the single-line RESPONSE protocol frame and confuse the Go reader.

**建议**

Include sanitized single-line errset.errset in ERROR responses and sanitize OK results; make Rust map status != "OK" to CommandError centrally in allegro_expression_on_port (or in every helper) and have callers check status; make package commands fail explicitly until package_manager.il is implemented.

**核实备注**

Verified: on evalstring failure boomflow_bridge.il:732-735 sends only ERROR:EVAL_FAILED and drops errset.errset; Go splits this into status='ERROR', result='EVAL_FAILED' (main.go:777-784) and allegro_expression_on_port returns Ok(BridgeCommandResult{ok:true,...}) for any status (bridge.rs:1257-1271). validate_allegro_result (allegro_cmds.rs:13-42) and parse_skill_json_result (util.rs:127-151) never check status, so the real error text is lost, while execute_package_action (allegro_cmds.rs:44-69) discards the response even though package_manager.il:1-22 are nil-returning placeholders; the raw-newline frame-splitting sub-claim is plausible but unverified (%L newline escaping not tested).

---


### F166 · Medium · bug

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：parseString(line ":") collapses consecutive colons and corrupts REQUEST commands containing '::'
- 位置：[`Cadence/allegro/boomflow_bridge.il:850`](../../Cadence/allegro/boomflow_bridge.il#L850) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Cadence/allegro/boomflow_bridge.il#L850)
- 分类：bug ｜ 区域：skill-bridge-core
- 核实状态：已对抗核实 · CONFIRMED

**证据**

handle_stdout_line splits REQUEST lines with tokens = parseString(line ":") and rebuilds command = buildString(cddr(tokens) ":") (849-858). SKILL parseString docs state 'A sequence of break characters in S_string is treated as a single break character' and leading/trailing delimiters vanish unless the third arg t is passed, so any adjacent colons inside the command are collapsed to one. Current callers place arbitrary strings inside bridge expressions, e.g. boomflow_vf_dispatch(...) built from user form values in custom_skill.rs:3893-3902, so a value like "std::vector" or "fe80::1" reaches SKILL as "std:vector"/"fe80:1".

**影响**

Silent corruption of command arguments containing '::' (C++ qualified names, IPv6 addresses, formatting strings); future tools that pass such data over the bridge will receive altered values with no error.

**建议**

Split the fixed prefixes with nindex/substring (first colon, second colon, then take the remaining substring verbatim) instead of parseString, or carefully use the third argument t and preserve empty segments; add a fixture test with '::' in the command payload.

**核实备注**

SKILL docs (doc/sklangref/stringfunc.html:687,764-773) confirm parseString collapses runs of break characters and strips leading/trailing ones unless the third arg t is passed, so parseString(line ":") + buildString(cddr(tokens) ":") at boomflow_bridge.il:850-853 converts any '::' in the command to ':' (and would drop edge colons). Arbitrary user form strings are embedded verbatim via custom_skill.rs:3893-3902 (escape_skill_string_for_file leaves colons intact), so values like 'std::vector' or 'fe80::1' reach boomflow_vf_dispatch silently corrupted.

---


### F171 · Medium · security

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Static public HMAC key plus prefix-only, fail-open SKILL whitelist lets any local process run arbitrary SKILL in Allegro
- 位置：[`Cadence/allegro/tcp_bridge_server.js:18`](../../Cadence/allegro/tcp_bridge_server.js#L18) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Cadence/allegro/tcp_bridge_server.js#L18)
- 分类：security ｜ 区域：skill-bridge-core
- 核实状态：已对抗核实 · CONFIRMED

**证据**

BRIDGE_HMAC_KEY = "boomflow-bridge-hmac-v1-9f3a7c2e8d1b" (Cadence/allegro/tcp_bridge_server.js:18) is duplicated in Native/cadence_bridge_server/main.go:34 and Frontend/src-tauri/src/bridge.rs:31; the servers bind 127.0.0.1 ports 8331-8345 and authenticate with HMAC over a challenge using this repo-public key. On the SKILL side the only filter is boomflow_bridge_is_command_allowed (boomflow_bridge.il:681-689): anything starting with boomflow_, progn( or load( is run via evalstring, and lines 713-729 fail open (log and execute) if the whitelist check itself errors. An authenticated local client can therefore send e.g. progn(shell "cmd /c ...") (shell is already used at line 1175) or arbitrary boomflow_/load expressions in the user's Allegro session.

**影响**

Any local process/user that has the public repo can authenticate to the loopback bridge and execute arbitrary SKILL with the interactive user's privileges: read/modify/export designs, run shell commands, or disrupt the session. The whitelist provides no containment because progn(/load( are unrestricted and errors fail open.

**建议**

Generate a random per-launch secret (e.g. in Rust, passed privately to the Go server and required on each request) instead of a static repo key; replace prefix checks with an exact command/function allowlist and reject whitelist errors instead of failing open; do not expose generic load(/progn( to arbitrary content.

**核实备注**

Verified: the HMAC key is the static constant 'boomflow-bridge-hmac-v1-9f3a7c2e8d1b' in tcp_bridge_server.js:18, main.go:34 and bridge.rs:31, the Allegro servers bind 127.0.0.1:8331-8345, and auth is only challenge-HMAC with that repo-public key (main.go:102-114,611-622), so any local process can authenticate. The only SKILL-side filter (boomflow_bridge.il:681-689) admits anything starting with boomflow_, progn( or load( (unescaped '(' is literal in SKILL regex, verified at sklangref/stringfunc.html:2852-2916) and whitelist errors fail open (713-731), so e.g. progn(shell "cmd /c ...") yields arbitrary SKILL/shell execution in the user's Allegro session.

---


### F194 · Medium · robustness

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：QA context/focus/clear entrypoints permanently overwrite the user's Allegro Find filter (and clear selection)
- 位置：[`Cadence/allegro/tools/design_qa.il:981`](../../Cadence/allegro/tools/design_qa.il#L981) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Cadence/allegro/tools/design_qa.il#L981)
- 分类：robustness ｜ 区域：skill-design-qa (28-rule QA engine: Cadence/allegro/tools/design_qa.il + Rust orchestrator design_qa.rs + React Design QA view)
- 核实状态：已对抗核实 · CONFIRMED

**证据**

`boomflow_qa_fp_lib_get_object_list` (design_qa.il:350-375) saves/restores visibility (`axlVisibleGet`/`axlVisibleSet`) but calls `axlSetFindFilter(?enabled cons("noall" lFilter1) ?onButtons cons("noall" lFilter))` at line 367 without saving/restoring the previous filter. `boomflow_QA_RunRule` wraps each rule with `axlGetFindFilter`/`axlSetFindFilter` save/restore (2736-2738, 2784-2786), but other entrypoints do not: `boomflow_QA_GetContext` calls `get_object_list('("vias") nil)` at line 981 (invoked on page load, refresh, design.changed, and at the start of every `run_rules`), leaving the Find filter as Vias-only; `boomflow_qa_delete_focus_marker` sets lines/shapes/text (3059); `boomflow_qa_resolve_live_via` sets vias-only (2858); `boomflow_qa_clear_highlights(clearAll=t)` sets pins/vias (2984). `axlClearSelSet()` is called throughout (e.g. 2856, 3056, 2965), destroying the user's selection. Other tools show the intended pattern (`diff_via_keepout.il:611-614,746-748`, `pad_corner_void.il:1559,1653-1654`). The file header (design_qa.il:19) claims Allegro visibility and selection set are preserved.

**影响**

Simply opening/refreshing the Design QA page or running a scan permanently changes the user's Allegro Find pane to Vias-only (or lines/shapes/text after focusing an item), and clicking any finding clears their selection. Subsequent manual selections in Allegro behave differently than before, and the user gets no indication why.

**建议**

Create one `boomflow_qa_save_ui_state` / `boomflow_qa_restore_ui_state` helper capturing `(axlVisibleGet)`, `axlGetFindFilter(nil)`, `axlGetFindFilter(t)` and (optionally) the selection set, and use it around `QA_GetContext`, `QA_FocusItem`, `QA_RestoreView`, `QA_ClearOverlay`, `QA_ToggleRefDesLinks` and the marker/overlay cleanup helpers, mirroring the pattern already used in `diff_via_keepout.il`. Restore the filter even when the saved enabled list is nil.

**核实备注**

`boomflow_QA_GetContext` calls `boomflow_qa_fp_lib_get_object_list('("vias") nil)` (design_qa.il:981), which unconditionally runs `axlClearSelSet()` and `axlSetFindFilter(?enabled '("noall" "vias" "INVISIBLE") ?onButtons '("noall" "vias"))` (366-367) with no save/restore; GetContext runs on view mount, refresh, design.changed, and at the start of `design_qa::run_rules` (design_qa.rs:686). `FocusItem`/`RestoreView`/`ClearOverlay`/`FixDangling` likewise reach `resolve_live_via` (2858), `clear_highlights` (2984), `delete_focus_marker` (3059) and `delete_overlay_lines` (3384) without restoring the filter or selection, whereas only `RunRule` saves/restores (2736-2738, 2784-2786). The save/restore pattern exists in other tools (diff_via_keepout.il:611-614, 746-748; pad_corner_void.il:1559-1562, 1653-1655; quick_export.il:770-771).

---


### F200 · Medium · bug

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：QA SKILL state is not scoped to the design: stale saved view and RefDes-link state leak across boards and Restore View can apply board A's view to board B
- 位置：[`Cadence/allegro/tools/design_qa.il:1007`](../../Cadence/allegro/tools/design_qa.il#L1007) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Cadence/allegro/tools/design_qa.il#L1007)
- 分类：bug ｜ 区域：skill-design-qa (28-rule QA engine: Cadence/allegro/tools/design_qa.il + Rust orchestrator design_qa.rs + React Design QA view)
- 核实状态：已对抗核实 · CONFIRMED

**证据**

`boomflow_QA_GetContext` reports `"hasSavedView": boomflow_qa_state-&gt;savedVis != nil` and `"refLinkSide": or(boomflow_qa_state-&gt;refLinkSide "OFF")` (design_qa.il:1007-1008) without checking whether `savedDesignName` equals the current `dsn-&gt;name`. `boomflow_qa_ensure_saved_view` only compares design names when it is about to overwrite the saved view (2811-2814); `boomflow_QA_RestoreView` (3318-3327) and `QA_ClearOverlay` (3489-3498) apply `savedVis`/`savedWinBox` unconditionally to whatever design is open. `danglingMap`, `issueSpecs`, `issueAnchors`, `issueLayers`, `lastHlSpecs`, `qaSessionClean` are never reset per design. On the Rust side, the only ScopeManager disposer for QA is registered in `ensure_overlay_scope_registered` (design_qa.rs:515-539) and `bridge_events.rs:303-306` handles `design.changed` only by invalidating the session cache and re-emitting; `dispose_prefix("allegro:")` runs only on disconnect/port switch (bridge_events.rs:322, bridge_cmds.rs:147) and shutdown — contradicting the plan's "design.changed 自动清理".

**影响**

Scenario: user focuses an issue on board A (auto-switch layer saves A's visibility/window), then opens board B in Allegro. The QA page reloads and shows Restore View enabled and RefDes Links still 'ON' from A; clicking Restore View applies board A's layer visibility and window box to board B. Old anchors/specs/dangling entries from A are also queried when focusing B (wrong highlight possible), and tables leak across designs.

**建议**

Stamp `savedVis/refLinkSide/lastHlSpecs` with the current design name (or a design-open generation counter) and have `GetContext`/`RestoreView`/`FocusItem` ignore or clear them when the name differs; clear `issueSpecs/issueAnchors/issueLayers/danglingMap` on design change. In Rust, call `app.state::&lt;SessionScopeManager&gt;().dispose_scope(OVERLAY_SCOPE_ID)` (and reset `overlay_registered`) when a `design.changed` event is observed.

**核实备注**

`boomflow_QA_GetContext` reports `hasSavedView`/`refLinkSide` from session DPL fields without checking `savedDesignName` against the open design (design_qa.il:1007-1008), and `QA_RestoreView` (3318-3327) / `QA_ClearOverlay` (3489-3498) apply `savedVis`/`savedWinBox` unconditionally; `ensure_saved_view` only compares the design name when overwriting (2811-2814). `issueSpecs`, `issueAnchors`, `issueLayers`, `danglingMap` and `qaSessionClean` are never reset on design change (`lastHlSpecs` only in `clear_highlights`), and Rust's `design.changed` handler only invalidates the session cache and re-emits (bridge_events.rs:303-306); `dispose_prefix("allegro:")` runs only on disconnect/port switch (bridge_events.rs:322, bridge_cmds.rs:147) and shutdown, so the plan's design.changed cleanup (docs plan:26,51) is missing. On board switch the view resets React state then calls GetContext (design-qa-view.tsx:179-187), so board A's saved visibility/window box and ref-link side are reported and restorable on board B.

---


### F198 · Medium · robustness

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：`package_comp_origin` silently reports PASS when plctxt export fails, uses fixed relative temp files in CWD and omits `?silent t`
- 位置：[`Cadence/allegro/tools/design_qa.il:1201`](../../Cadence/allegro/tools/design_qa.il#L1201) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Cadence/allegro/tools/design_qa.il#L1201)
- 分类：robustness ｜ 区域：skill-design-qa (28-rule QA engine: Cadence/allegro/tools/design_qa.il + Rust orchestrator design_qa.rs + React Design QA view)
- 核实状态：已对抗核实 · CONFIRMED

**证据**

`boomflow_qa_func_comp_origin` (design_qa.il:1199-1256) deletes and creates fixed relative files in Allegro's current working directory (`errset(deleteFile("temp_placement_o.txt") nil)`, then `axlRunBatchDBProgram("plctxt" "plctxt %s %s temp_placement_o.txt" ...)` at 1201-1202) and never inspects the return value. If either file is missing/unreadable, the whole `when(lOrigin &amp;&amp; lCenter ...)` block (1206-1253) is skipped and the procedure returns `list("package" "pass" 0 '() nil)` (1256) — a silent false pass for a fail-grade rule. Neither call passes `?silent t`, unlike quick_export.il:489-496 ("Always pass ?noLogview t ?silent t so Allegro never blocks"), and boomflow_bridge.il:494-501 documents that forcibly closing a batch progress dialog bypasses errset and can permanently leave `BridgeProcessing` set (wedging the bridge). Cadence's `plctxt.txt` requires `&lt;in_design&gt; [&lt;out_design&gt;] [&lt;place_text_file&gt;]` and says when a place_text_file name is given out_design must also be given, so the two-`%s` template makes plctxt rewrite the whole design DB snapshot as out_design.

**影响**

If the Allegro working directory is read-only, `temp_placement_*.txt` cannot be written, or plctxt fails/returns an error, the rule reports PASS with 0 issues instead of error — the user believes origin offsets were checked when they were not. Fixed filenames can clobber unrelated user files named `temp_placement_o.txt`/`temp_placement_c.txt` and are left behind on error; missing `?silent t` risks a modal batch dialog that can lock the SKILL bridge.

**建议**

Write to an absolute, unique temp directory (e.g. under `boomflow_bridge_get_tempdir()`, boomflow_bridge.il:355) with full quoted paths; check `axlRunBatchDBProgram`'s return (and `isFile`/non-empty content) and return `status:"error"` with an error message when either export fails; pass `?silent t ?noUnload nil ?reloadDB nil ?noLogview t ?noProgress t`; use a throwaway out_design path rather than the design snapshot and clean up in an unwind-protected way.

**核实备注**

Both `axlRunBatchDBProgram("plctxt" ...)` calls discard their return value (design_qa.il:1201-1202) and delete/create fixed relative CWD files (`temp_placement_o.txt`/`temp_placement_c.txt`, 1199-1200); if either file is absent or empty, `boomflow_qa_fp_lib_get_file_content` returns nil so the `when(lOrigin &amp;&amp; lCenter ...)` block (1206-1253) is skipped and line 1256 returns `pass` with 0 issues — a silent false PASS. Cadence's plctxt.txt confirms `&lt;in_design&gt; [&lt;out_design&gt;] [&lt;place_text_file&gt;]` requires out_design when a place file is given; per the axlRunBatchDBProgram docs `?noUnload` defaults to nil so `%s` is the temp `#T&lt;num&gt;.tmp` snapshot (not the user's .brd) and the second `%s` rewrites that temp snapshot as out_design (quick_export.il:514-517, 2521-2525 uses a throwaway path instead, checks the return, and passes ?silent t). `?noProgress t` is already passed so the progress-dialog bridge wedge is largely mitigated, but `?silent t` is still missing (messages/dialogs can appear) and a runtime error inside the `when` block unwinds past the 1254-1255 cleanup, leaving the temp files behind.

---


### F201 · Medium · bug

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Copper-rate rule sums anti-etch polygons as copper on negative planes and uses only the first ROUTE KEEPIN shape; UI thickness settings are dead parameters
- 位置：[`Cadence/allegro/tools/design_qa.il:2588`](../../Cadence/allegro/tools/design_qa.il#L2588) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Cadence/allegro/tools/design_qa.il#L2588)
- 分类：bug ｜ 区域：skill-design-qa (28-rule QA engine: Cadence/allegro/tools/design_qa.il + Rust orchestrator design_qa.rs + React Design QA view)
- 核实状态：已对抗核实 · CONFIRMED

**证据**

`boomflow_qa_fp_copper_rate_calc_area(layer)` (design_qa.il:2586-2611) selects `SHAPES`, `CLINES`, `PINS` on `ETCH/&lt;layer&gt;`/`PIN/&lt;layer&gt;` and sums `axlPolyFromDB(...)-&gt;area`, with no check of layer polarity, even though `boomflow_qa_func_copper_rate` iterates every layer returned by `boomflow_qa_ordered_etch_subclasses()` including negative planes (2641-2656). On a negative plane, geometry on the layer is anti-etch/void copper, not plane copper, so the computed figure is the void area (copper area should be board area minus voids). Board area uses only the first shape: `lRKI = axlDBGetShapes("ROUTE KEEPIN/ALL")`, `rkiPoly = car(errset(axlPolyFromDB(car(lRKI)) nil))` (2617-2628), ignoring multiple keepin regions. Detection thresholds 0.2/0.4 are hardcoded (2667, 2676). Meanwhile `pcbThickness` and `outerThickness` are exposed in the UI (qa-config-drawer.tsx:175-209) and serialized in `DesignQaThresholds::to_skill_cfg_string` (design_qa.rs:164-179, 224-225) but no SKILL rule ever reads those keys (only solderTop/BotArtwork, silkTop/BotArtwork, originOffsetMil, silkMinWidthMil, maxItems are read: design_qa.il:648-651, 1193, 2239, 2735).

**影响**

On common 4/6-layer boards with negative GND/PWR inner planes, the inner-layer balance metric compares void areas instead of copper areas, producing nonsensical ratios and false pass/fail results (and the UI shows those bogus rates). Users who change PCB thickness or outer copper thickness in the settings drawer get no effect, silently.

**建议**

In `copper_rate`, branch on `boomflow_qa_is_etch_negative(layer)`: for negative layers compute copper = (union of ROUTE KEEPIN/ALL shapes or board outline area) minus summed anti-etch polygon areas; union all keepin shapes for the denominator. Either wire `pcbThickness`/`outerThickness` into the rules that should use them or remove them from the DTO/UI so the contract is honest; move the 0.2/0.4 tolerances into cfg keys read via `boomflow_qa_cfg_float`.

**核实备注**

`boomflow_qa_fp_copper_rate_calc_area` (design_qa.il:2586-2611) sums SHAPES/CLINES/PINS polygons for every layer from `boomflow_qa_ordered_etch_subclasses()` (2641-2656) without consulting the existing `boomflow_qa_is_etch_negative` (281-286, used at 938), so on negative inner planes (common GND/PWR layers) it computes anti-etch/void area instead of copper (copper = keepin/board area minus voids, as docs plan:149 states). Board area uses only `car(lRKI)` (2617-2628) and tolerances 0.2/0.4 are hardcoded (2667, 2676); `pcbThickness`/`outerThickness` are serialized (design_qa.rs:224-225) and editable in qa-config-drawer.tsx:175-209 but no SKILL code reads them (only cfg keys at 648-651, 1193, 2239, 2735 are read).

---


### F199 · Medium · bug

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Focus markers and RefDes link overlay create persistent BOARD GEOMETRY subclasses and board objects, dirtying the design
- 位置：[`Cadence/allegro/tools/design_qa.il:3149`](../../Cadence/allegro/tools/design_qa.il#L3149) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Cadence/allegro/tools/design_qa.il#L3149)
- 分类：bug ｜ 区域：skill-design-qa (28-rule QA engine: Cadence/allegro/tools/design_qa.il + Rust orchestrator design_qa.rs + React Design QA view)
- 核实状态：已对抗核实 · CONFIRMED

**证据**

`boomflow_qa_draw_focus_marker` creates the non-conductor subclass `BOARD GEOMETRY/BF_QA_MARKER` via `axlLayerCreateNonConductor` (design_qa.il:3148-3150) and draws lines/paths directly with `axlDBCreateLine`/`axlDBCreatePath` (3091-3124, no transaction, no rollback). `boomflow_QA_ToggleRefDesLinks` creates `BOARD GEOMETRY/BF_QA_REFLINK` (3422-3426) and lines on it (3452). Cleanup (`boomflow_qa_delete_focus_marker` 3049-3076, `boomflow_qa_delete_overlay_lines` 3364-3402) only deletes objects on those layers; `axlLayerDelete` is never called anywhere in the file. The design plan (docs/plans/2026-12-17-design-qa-design.md §1.3.5 / §7) promises that focus/overlay operations do not dirty the .brd and that temporary objects are transaction/session-managed.

**影响**

Clicking one finding or enabling RefDes links creates persistent subclasses in the board database and ADDS geometry, so the design becomes modified and Allegro prompts to save on close; saving embeds empty `BF_QA_MARKER` and `BF_QA_REFLINK` subclasses in the customer's .brd. The "zero dirty state" contract of the module is not met.

**建议**

Either document that focus/overlay modify the drawing and track/undo them as a single undoable command (`axlCmdRegister` + `axlDBTransactionStart`/`axlDBCloak`), or avoid board-DB geometry entirely (use non-DB display primitives/`axlDynamics` if available). At minimum, make `QA_ClearOverlay`/`RestoreView` delete the QA subclasses when empty (`axlLayerDelete`) and recreate/clean them per session so saved boards do not accumulate them.

**核实备注**

`boomflow_qa_draw_focus_marker` creates a new subclass via `axlLayerCreateNonConductor("BOARD GEOMETRY/BF_QA_MARKER")` (design_qa.il:3149) and adds DB lines/paths with `axlDBCreateLine`/`axlDBCreatePath` (3091-3124), and `boomflow_QA_ToggleRefDesLinks` creates `BOARD GEOMETRY/BF_QA_REFLINK` (3424) and lines (3452), all without a transaction or `axlDBCloak`; cleanup only calls `axlDeleteObject` (3065, 3371, 3390) and `axlLayerDelete` is never called anywhere, so the subclasses persist in a saved .brd. Adding/removing DB objects marks the board modified with no rollback, contradicting the plan's 'zero dirty state' principle and M1 acceptance '仅执行检查/点击定位后 axlDBIsDirty() 保持不变' (docs plan:26, 290), even though other tools in this repo use `axlDBTransactionStart`/`axlDBCloak` for such drawing.

---


### F195 · Medium · bug

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Clicking non-geometric findings (design_unit, via_kind, copper_rate) zooms to board origin and can highlight an unrelated issue near (0,0)
- 位置：[`Cadence/allegro/tools/design_qa.il:3253`](../../Cadence/allegro/tools/design_qa.il#L3253) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Cadence/allegro/tools/design_qa.il#L3253)
- 分类：bug ｜ 区域：skill-design-qa (28-rule QA engine: Cadence/allegro/tools/design_qa.il + Rust orchestrator design_qa.rs + React Design QA view)
- 核实状态：已对抗核实 · CONFIRMED

**证据**

Non-geometric items are emitted with `x=0.0, y=0.0`, empty layer and no `issueSpecs` registration: `boomflow_qa_func_design_unit` (design_qa.il:1045-1049), `boomflow_qa_func_via_kind` (2018-2023), and `boomflow_qa_func_copper_rate` (2619-2624, 2669-2683). The whole issue row is clickable (`onClick={() =&gt; onFocus(item)}`, qa-issue-table.tsx:234) and `handleFocusItem` always calls `design_qa_focus_item` (design-qa-view.tsx:309-343). `boomflow_QA_FocusItem` (design_qa.il:3253-3255) builds `winBox = list(list(x-pad y-pad) list(x+pad y+pad))` around (0,0) when no bbox is supplied. Since `issueSpecs[idKey]` is nil (only `emit_fp_item` registers specs, 887-905), line 3264-3266 falls back to `boomflow_qa_find_specs_by_anchor(x y layerStr refdesStr)` (3184-3213), which scans every anchor and returns the spec of any other item anchored within 2 mil of (0,0) (layer/refdes are empty so no penalty).

**影响**

Clicking a Informational/failing row from `general_design_unit`, `process_via_kind` or `process_copper_rate` zooms Allegro to the board origin (0,0) ± 65 mil and clears the real highlight; if another finding is anchored within 2 mil of the origin, its geometry is highlighted/drawn instead, misleading the user about what is being focused.

**建议**

Mark non-geometric items explicitly (e.g. emit `hasLocation:false` / `bbox:null` and `focusable:false`, or omit `issueAnchors` registration for x=0,y=0 items), and have the UI skip `designQaFocusItem` (or the SKILL `QA_FocusItem` return a no-op error) when no bbox/layer/coordinate exists. Also guard `find_specs_by_anchor` so it is not used for items whose id was supplied but unknown, or exclude anchors whose spec was not registered.

**核实备注**

Verified: boomflow_qa_func_design_unit (design_qa.il:1045-1049), via_kind (:2018-2023) and copper_rate (:2619-2624, :2669-2683) emit x=0,y=0, empty layer/refdes and bbox=nil via boomflow_qa_make_item_json, which registers issueAnchors (:829) but never issueSpecs. The whole row (qa-issue-table.tsx:234,294) calls designQaFocusItem -&gt; boomflow_QA_FocusItem with the non-empty id, so issueSpecs[idKey] is nil (:3261-3266), find_specs_by_anchor(0 0 "" "") (:3184-3213) runs over all other spec'd anchors (matching any real FP anchor within 2 mil of origin), and winBox falls back to (0,0)+/-65 mil (:3253-3255) after clearing highlights (:3257-3259).

---


### F176 · Medium · bug

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：`axlUIPopupSet` returns t/nil, not the previous popup, so the custom RMB popup is never unset in diff_via_keepout and pad_corner_void
- 位置：[`Cadence/allegro/tools/diff_via_keepout.il:622`](../../Cadence/allegro/tools/diff_via_keepout.il#L622) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Cadence/allegro/tools/diff_via_keepout.il#L622)
- 分类：bug ｜ 区域：skill-tools
- 核实状态：已对抗核实 · CONFIRMED

**证据**

`prevPopup = axlUIPopupSet(myPopup)` (`Cadence/allegro/tools/diff_via_keepout.il:622`) treats the return value as the previous popup. Cadence 17.4 (`doc/algroskill/19cmdctl.html`) and the bundled 16.3 AXL PDF define `axlUIPopupSet(r_popup) =&gt; t/nil` ('If r_popup is nil, unsets the currently active pop-up'; t = set, nil = failed). Cleanup `when(prevPopup errset(axlUIPopupSet(prevPopup) nil))` (743-745) therefore calls `axlUIPopupSet(t)` (not a popup handle created by `axlUIPopupDefine`), which fails, leaving the custom Done/Oops/Cancel popup (defined at 615-621) active after the command exits. Same code in `Cadence/allegro/tools/pad_corner_void.il:1570` and `:1650-1652`. Cleanup also runs only on the normal tail path (no `unwindProtect`), so a SKILL error inside the modal loop leaks the popup and the Find Filter.

**影响**

After Done/Oops/Cancel (or an error) in either shipped pick tool, the canvas right-click menu stays replaced by the tool's Done/Oops/Cancel popup bound to stale callbacks of a finished command; errors inside the loop leave popup and Find Filter permanently altered for the Allegro session.

**建议**

Drop the saved handle and call `axlUIPopupSet(nil)` in cleanup; wrap the modal loop in `unwindProtect` so popup, `axlSetFindFilter` (prefix the restored lists with `"NOALL"` so the restore is not merely additive; see `doc/algroskill/05selfnd.html`) and `axlFinishEnterFun` are always restored.

**核实备注**

The bundled 16.3 AXL reference (docs/references/skill语言API_axl函数定义_16.3.pdf p.968) defines axlUIPopupSet(r_popup) =&gt; t/nil with nil unsetting the popup; only axlUICmdPopupSet returns a previous popup. So prevPopup = axlUIPopupSet(myPopup) stores t (diff_via_keepout.il:622, pad_corner_void.il:1570) and cleanup calls axlUIPopupSet(t) inside errset (diff_via_keepout.il:743-745, pad_corner_void.il:1650-1652), which fails instead of unsetting; none of the Done/Oops/Cancel callbacks unset it either. Cleanup has no unwindProtect and the FindFilter restore lacks a leading "NOALL" (docs p.231 says filters are incremental), so errors/exit leave popup and filters altered.

---


### F173 · Medium · bug

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Export Symbols always reports success: SKILL calls undocumented `axlDBExportSymbol`, returns `t` unconditionally, and Rust discards the bridge result
- 位置：[`Cadence/allegro/tools/export_symbol.il:83`](../../Cadence/allegro/tools/export_symbol.il#L83) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Cadence/allegro/tools/export_symbol.il#L83)
- 分类：bug ｜ 区域：skill-tools
- 核实状态：已对抗核实 · CONFIRMED
- 备注：审查员原报严重度 `high`，核实员下调为 `medium`。

**证据**

`boomflow_ExportSymbols` loops with `success = axlDBExportSymbol(symbolName strcat(outputDir "/" symbolName ".dra"))` (line 83), counts successes, then unconditionally returns `t` (line 89). `axlDBExportSymbol` appears nowhere in Cadence's SPB 17.4 AXL-SKILL index (`doc/algroskill`; the axl*Symbol* set is axlAltSymbol*/axlCompileSymbol/axlDBCreateSymbol*/axlDBGetSymbolBodyExtent/axlExtentSymbol/axlIsSymbolEditor/axlLoadSymbol/axlRefreshSymbol/axlSetSymbolType/axlSymbolAttach/axlSymbolDetach) nor in the bundled 16.3 AXL reference PDF, and the call is unguarded. The Rust handler discards the entire response: `let _ = bridge::execute_allegro_expression(&amp;app, &amp;expression, Some("export_symbol"), Some("boomflow_ExportSymbols"), false, 120_000)?; Ok(())` (`Frontend/src-tauri/src/commands/allegro_cmds.rs:346-359`). `allegro_expression_on_port` only converts a JSON `error` field into Err (`bridge.rs:1245-1271`), whereas the Go bridge maps `RESPONSE:&lt;id&gt;:ERROR:EVAL_FAILED` to `{status:"ERROR", result:"EVAL_FAILED"}` (`Native/cadence_bridge_server/main.go:777-803`) and the JS fallback does the same (`Cadence/allegro/tcp_bridge_server.js:253-271`). The UI then shows `toast.success(t("exportedSymbols", { count: selectedSymbols.size }))` whenever `result.ok` (`Frontend/src/features/boomflow/views/export-symbol-view.tsx:104-110`). The manual JSON parse (`export_symbol.il:49-57`) also breaks on symbol names containing `,` or `"`, and `boomflow_GetSymbolList` (line 34) emits unescaped JSON.

**影响**

Export Symbols can never surface a failure: if `axlDBExportSymbol` does not exist in Allegro (the likely case for 16.6-17.4) every export fails with a SKILL error yet the user sees an 'Exported N symbols' success toast and finds no .dra files; even if the API exists in some release, per-symbol failures are swallowed and undiagnosable.

**建议**

Guard with `when(getd('axlDBExportSymbol) ...)` or implement export via a documented command flow; return a JSON payload `{"ok":true,"exported":[...],"failed":[{"name":...,"error":...}]}` parsed with `parse_skill_json_ok`; check `result.status.eq_ignore_ascii_case("OK")` in `export_symbols`; drop the manual JSON splitter (pass a proper escaped list or `parseString`) and JSON-escape names in `boomflow_GetSymbolList`.

**核实备注**

export_symbol.il:83 calls `axlDBExportSymbol` unguarded (absent from the bundled 16.3 AXL reference) and returns `t` unconditionally at :89; Rust discards the bridge result (`let _ = ...?; Ok(())`, allegro_cmds.rs:351-359) and `allegro_expression_on_port` only maps a JSON `error` key to Err while Go/JS return `{status:"ERROR", result:"EVAL_FAILED"}` without it (main.go:799-803, tcp_bridge_server.js:268-272), so SKILL errors still yield Ok(()) and the UI shows an 'Exported N' success toast (export-symbol-view.tsx:109-110). The manual parser at :51/:55 is additionally broken for all inputs because SKILL `substring`'s third argument is a length, not an end index. Feature is silently non-functional, no data loss/security impact.

---


### F204 · Medium · bug

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Rect/oblong fallback pads are double-rotated (world AABB used as local size); pad-&gt;figure conversion only reads the first contour
- 位置：[`Cadence/allegro/tools/ibom_export.il:731`](../../Cadence/allegro/tools/ibom_export.il#L731) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Cadence/allegro/tools/ibom_export.il#L731)
- 分类：bug ｜ 区域：skill-ibom
- 核实状态：已对抗核实 · PARTIAL（真实但原描述部分夸大/仅部分成立，以核实备注为准）

**证据**

ibom_export.il:731-732 compute `xSize = abs(float(caadr(bb)) - float(caar(bb))) * scale` and `ySize` from `pad-&gt;bBox`, which is the world-space axis-aligned bbox of the already-rotated pad, yet the pad is emitted with `"size":[xSize,ySize],"angle":pin-&gt;rotation` (693, 775-779). Consumers rotate that size again by `-angle` (ibom-canvas.tsx:723, 171-173; ibom-html-exporter.ts:1337). Cadence/allegro/tools/pad_corner_void.il:479-491 explicitly documents that instance `pad-&gt;bBox` is world-space and must be swapped at 90/270 to obtain local extents. Separately, the `pad-&gt;figure` branch (755-756) calls `figureToSvgPath`, which only reads `axlPathGetPathSegs(car(figure))` (217), whereas footprint_hub.rs:2532-2560 wraps `pad-&gt;figure` as `if(listp(pad-&gt;figure) pad-&gt;figure list(pad-&gt;figure))` and serializes every contour.

**影响**

For pads taking the `(t shape = "rect")` fallback (figureName RECTANGLE/OBLONG with nil/non-convertible `pad-&gt;figure`, or a single-path `pad-&gt;figure` where `car(figure)` fails), pins rotated 90/270 degrees render with width/height swapped and pins at 45/135 degrees render with a bbox inflated by up to sqrt(2), affecting common vertical SMD footprints in both the viewer and exported HTML; multi-contour pad figures drop all but the first contour.

**建议**

Derive pad-local (unrotated) dimensions: swap bbox extents at 90/270 degrees as `boomflow_pcv_pin_obb` does, or rotate `axlPolyFromDB` vertices by `-pin-&gt;rotation`/use the padstack definition pad for arbitrary angles. Normalize `pad-&gt;figure` to a list of paths and emit all contours, and emit `shape:"oval"` for OBLONG_X/OBLONG_Y. Add a regression check with a 90-degree-rotated rectangular SMD footprint.

**核实备注**

Mechanics verified: xSize/ySize come from pad-&gt;bBox (ibom_export.il:731-732), pin-&gt;rotation is emitted (:775-779) and both viewers rotate the pad by -angle (ibom-canvas.tsx:723 and 171-173, ibom-html-exporter.ts:1337-1346), while pad_corner_void.il:479-491 documents that instance pad-&gt;bBox is the rotated world AABB (swapped at 90/270), so any pad reaching the rect fallback is double-rotated; figureToSvgPath also reads only car(figure) (:217) unlike footprint_hub.rs:2533-2562 which accepts a single handle or list and serializes all contours. However, when pad-&gt;figure is a well-formed list accepted by axlPathGetPathSegs, figureToSvgPath produces an exact rotated svgpath and the fallback is not taken (and 16.3 docs say pad-&gt;figure holds at most one r_path), so the claimed impact on common vertical SMD footprints only holds for the fallback cases the finding lists (nil/non-list/non-convertible figure, multi-contour figures), which are runtime-dependent.

---


### F206 · Medium · bug

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Through-hole pins are exported as two pad objects, duplicating pins in the net index and inspector
- 位置：[`Cadence/allegro/tools/ibom_export.il:893`](../../Cadence/allegro/tools/ibom_export.il#L893) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Cadence/allegro/tools/ibom_export.il#L893)
- 分类：bug ｜ 区域：skill-ibom
- 核实状态：已对抗核实 · CONFIRMED

**证据**

ibom_export.il:891-896: on `hasTop &amp;&amp; hasBot` the exporter calls `boomflow_ibom_writeSinglePad` twice with layers `["F"]` and `["B"]` for the same `pin` and net (the mechanical fallback at 907 instead emits a single `["F","B"]` pad). Frontend `compileIbomDocument` (ibom-model.ts:960-970) pushes one `info.pins` entry per pad object having a non-empty net, so every through-hole pin is recorded twice (F and B).

**影响**

Net inspector counts and lists are doubled for every net with through-hole parts: ibom-view.tsx:1772 renders `activeNetInfo.pins.length` as pin count and 1794-1811 renders one button per entry, so e.g. a 2-pin THT connector on a net yields 4 pins/duplicate `R1.1` chips, and the 60-item cap hides genuine pins. The same duplication flows into the standalone HTML exporter's net data.

**建议**

Emit a single pad with `layers:["F","B"]` for through-hole pins (pick the top pad geometry or encode per-side geometry in svgpath), or mark the paired pads as one pin and dedupe `(ref, pin)` when building `netMap.pins` in ibom-model.ts (and ibom-html-exporter.ts) so the pin list reflects unique pins.

**核实备注**

Confirmed: on hasTop &amp;&amp; hasBot (ibom_export.il:891-896) writeSinglePad is called twice with the same pin and net, so every normal THT pin (top+bottom etch pads) yields two pad objects, whereas the mechanical fallback (:907) emits one ["F","B"] pad. compileIbomDocument pushes an info.pins entry per net-bearing pad with no (ref,pin) dedupe (ibom-model.ts:960-970), and the UI renders info.pins.length and one chip per entry (ibom-view.tsx:846, 1772, 1794-1811; html exporter counts matching pads at ibom-html-exporter.ts:912), doubling THT pin counts and chips and consuming the 60-item cap.

---


### F205 · Medium · bug

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：excludeDNP option is inert: variantSet is always nil in both call paths
- 位置：[`Cadence/allegro/tools/ibom_export.il:1552`](../../Cadence/allegro/tools/ibom_export.il#L1552) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Cadence/allegro/tools/ibom_export.il#L1552)
- 分类：bug ｜ 区域：skill-ibom
- 核实状态：已对抗核实 · CONFIRMED

**证据**

`boomflow_ibom_export` passes `nil` for `variantSet` in both calls: `boomflow_ibom_writeDrawingsAndFootprints(port dsn boardExtents nil excludeDNP textsAsSvgPaths nil nil scale)` (ibom_export.il:1552) and `boomflow_ibom_writeComponents(port dsn nil nil)` (1558). Both consumers gate on it: `excludeSym = (variantSet &amp;&amp; excludeDNP &amp;&amp; !variantSet[sym-&gt;refdes])` (1044) and `isDnp = (variantSet &amp;&amp; !variantSet[refdes])` (1442). Rust (`IbomExportOptions.exclude_dnp`, ibom.rs:66, 600, 822) and quick-export (`quick-export-workbench.tsx:477`, `config.smtExcludeDnp`) do pass the option through.

**影响**

`excludeDNP` is a no-op: DNP parts are never excluded from drawings/footprints, never tagged `attr:"DNP"` and never get `extra_fields.DNP`; the generated iBOM keeps them and only flags components that happen to carry a literal DNP/DO_NOT_POPULATE/NO_STUFF/BOM_IGNORE user property via the frontend heuristic (ibom-model.ts:795-813), missing DNI/NM/NC conventions used elsewhere (quick_export.il:2280-2297).

**建议**

Implement DNP detection inside the exporter when `excludeDNP` is true: reuse the property/value heuristics of `boomflow_QTE_IsCompDnp` (quick_export.il:2280-2297), set `attr:"DNP"` + `extra_fields.DNP`, and honor it when collecting symbol drawings/footprints; otherwise remove the dead `excludeDNP`/`exclude_dnp` parameter so the option does not pretend to work.

**核实备注**

Confirmed in code: boomflow_ibom_export passes nil for variantSet at both call sites (ibom_export.il:1552 and 1558), and excludeSym (1044) / isDnp (1442) are gated on variantSet, so the excludeDNP/exclude_dnp flag threaded from ibom.rs:600,822 and quick-export-workbench.tsx:477 is a no-op; writeComponents doesn't even receive excludeDNP. All DNP tagging/exclusion in ibom_export.il is dead, and ibom.rs has no other DNP handling (only a cache-key byte at 238); the frontend heuristic additionally matches val starting with NC/DNP but misses DNI/NM/NC properties.

---


### F181 · Medium · robustness

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：lib_path mutators ignore the `boomflow_lp_apply_var` result and always return `ok:true`, hiding failed env-file persistence
- 位置：[`Cadence/allegro/tools/lib_path.il:273`](../../Cadence/allegro/tools/lib_path.il#L273) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Cadence/allegro/tools/lib_path.il#L273)
- 分类：robustness ｜ 区域：skill-tools
- 核实状态：已对抗核实 · CONFIRMED

**证据**

`boomflow_lp_apply_var` returns `and(okSession != nil okEnv != nil)` (`Cadence/allegro/tools/lib_path.il:194`) with `okEnv = car(errset(axlSetVariableFile(varName formatted) nil))` (185); Cadence docs (`doc/algroskill/09cmdshl.html`) state `axlSetVariableFile` returns nil 'if ... variable is marked read-only'. `boomflow_LibPath_SetVar` calls it bare (273), `boomflow_LibPath_AddToVars` at 313 and `boomflow_LibPath_RestoreBackup` at 329, then all return `boomflow_lp_snapshot_json()`, whose format string hard-codes `"ok":true` (225). Rust `parse_skill_json_ok` (`commands/allegro_layout_cmds.rs:573-579,639-645`) accepts that and the UI toasts success. Lines 254-257 also contain a dead `unless(boomflow_lp_state-&gt;backup boomflow_lp_save_backup())` immediately followed by an unconditional `boomflow_lp_save_backup()`, so every SetVar re-snapshots (unlike AddToVars, which saves once at 304).

**影响**

When persisting to the user env file fails (read-only variable or env write problem), SetVar/AddToVars/RestoreBackup report success and show session-only values; the change is silently lost on the next Allegro restart and the failed variable is never identified.

**建议**

Capture each `boomflow_lp_apply_var` result, track session vs persist failures per variable, and return `{"ok":false,"error":...}` or a `failed` list in the snapshot; remove the redundant `unless` and decide whether the backup is per-session or per-operation.

**核实备注**

Confirmed: boomflow_lp_apply_var checks okEnv from axlSetVariableFile (SPB 17.4 doc 09cmdshl.html:1461 says it returns nil on invalid type or read-only variable) and returns and(okSession != nil okEnv != nil) at lib_path.il:194, but SetVar:273, AddToVars:313 and RestoreBackup:329 discard the result and return boomflow_lp_snapshot_json(), whose literal format string hard-codes \"ok\":true (225); parse_skill_json_ok (util.rs:164) accepts it and lib-path-view.tsx toasts success. The redundant unless at 254-257 is also followed by an unconditional boomflow_lp_save_backup() that re-snapshots (and thus overwrites the backup) on every SetVar.

---


### F191 · Medium · bug

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Slot holes report the long axis as their drill diameter (max(w,h) instead of min(w,h))
- 位置：[`Cadence/allegro/tools/quick_export.il:1551`](../../Cadence/allegro/tools/quick_export.il#L1551) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Cadence/allegro/tools/quick_export.il#L1551)
- 分类：bug ｜ 区域：skill-quick-export
- 核实状态：已对抗核实 · CONFIRMED

**证据**

InspectHoleObj sets dia = max(w h) for OVAL/RECT/SLOT hole types (1548-1560). axlDbidDoc.txt documents drillDiameter as 'Drill hole diameter (0 if slot)', drillSizeWidth as 'width of slot' and drillSizeHeight as 'height of slot', so for an obround slot the cutting/route tool width is min(w, h), not the slot length. dia becomes the grouping key at 1031 (sprintf "%.2f|%s|%s" hDia ...) and is also used for via span min/max diameters (1067-1078).

**影响**

A 0.6 x 1.6 mm slot is reported as a 1.6 mm diameter hole in holeGroups, the context JSON and the fab-drawing drill summary 'DIA (mm)' column, producing wrong grouping/documentation; slots at the same width but different lengths are not grouped consistently with their tool diameter.

**建议**

Use min(w h) as the tool/hole diameter for slot types and carry widthMm/heightMm/holeType through the JSON so the UI and fab table can show the real slot dimensions.

**核实备注**

Confirmed: InspectHoleObj sets dia = max(w h) for OVAL/RECT/SLOT (quick_export.il:1551,1555,1559), whereas axlDbidDoc.txt:635-637 documents drillDiameter=0 for slots and drillSizeWidth/Height as the two slot extents, and the repo's own DrillIr treats the minor dimension as diameter_mm and the long one as slot_length_mm (parser_std.rs:1527-1540). The long axis leaks into the holeTbl grouping key (978/1031), holeGroups.diameterMm (1388, rendered as Ømm in preflight-card.tsx:398) and the fab drill-summary 'DIA (mm)' column via span min/max (992/1067-1068, 3904-3907).

---


### F186 · Medium · bug

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Dynamic-shape staleness detection uses non-existent shape attributes, and update-shape step reports success on failures
- 位置：[`Cadence/allegro/tools/quick_export.il:1596`](../../Cadence/allegro/tools/quick_export.il#L1596) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Cadence/allegro/tools/quick_export.il#L1596)
- 分类：bug ｜ 区域：skill-quick-export
- 核实状态：已对抗核实 · CONFIRMED

**证据**

IsShapeOutOfDate (1594-1608) reads sh-&gt;isDynamic, sh-&gt;needsUpdate, sh-&gt;fillStatus and sh-&gt;outOfDate. SPB 17.4 axlDbidDoc.txt documents the dynamic-shape flag as fillOOD, and axlShapeDynamicUpdate.txt states 'If g_force is nil the shape is only updated if dbid-&gt;fillOOD is t'; none of the four attributes exist, so the function always returns nil and outOfDateCnt (1519) is always 0. In Step_UpdateShapes (1636-1640) the call result is tested only with res != nil, although axlShapeDynamicUpdate returns the count of shapes that failed to update (0 = success, nil = error), so a non-zero failure count still yields {"ok":true}.

**影响**

The preflight warning for stale dynamic shapes (preflight-card.tsx:120, 304) never fires and stale copper pours can be exported; if shape updates fail, the update step reports success and the pipeline continues.

**建议**

Test sh-&gt;fillOOD (or use axlDBDynamicShapes(nil) for the count) and treat car(res) == 0 as success in Step_UpdateShapes, returning the failed count/error otherwise.

**核实备注**

SPB 17.4 SKILL docs (algroskill/02dbdesc.html, 06intedt.html) list fillOOD and shapeIsBoundary only; isDynamic/needsUpdate/fillStatus/outOfDate do not exist, so boomflow_QTE_IsShapeOutOfDate (quick_export.il:1594-1608) always returns nil and outOfDateCnt (1401-1422) stays 0, silencing preflight-card.tsx:120/304. In Step_UpdateShapes (1636-1640) errset returns a non-nil list even when axlShapeDynamicUpdate returns 0, a non-zero failure count, or nil, so ok:true is reported whenever no SKILL error is raised instead of requiring car(res)==0.

---


### F190 · Medium · robustness

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：dbdoctor runs on a discarded TempDb snapshot and its result does not affect step status
- 位置：[`Cadence/allegro/tools/quick_export.il:2105`](../../Cadence/allegro/tools/quick_export.il#L2105) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Cadence/allegro/tools/quick_export.il#L2105)
- 分类：robustness ｜ 区域：skill-quick-export
- 核实状态：已对抗核实 · CONFIRMED

**证据**

Step_ExportGerber runs boomflow_QTE_RunBatchWithTempDb("dbdoctor" "dbdoctor -drc -shapes -no_backup %s" ...) (2104-2108). RunBatchWithTempDb (512-530) calls axlRunBatchDBProgram with ?noUnload nil ?reloadDB nil, i.e. dbdoctor edits a temporary snapshot of the in-memory database that is discarded; the later artwork (2128), nctape (2140) and ncroute (2158) calls each create a fresh snapshot from the unchanged in-memory design. dbDocOk is reported only as its own field (2183) and is not part of the returned ok expression (2176).

**影响**

Enabling runDbDoctor implies DRC/shape violations were repaired before export, but exported files still contain the original violations, and a dbdoctor failure does not fail the step or influence verification.

**建议**

Either present dbdoctor as check-only and surface its findings as diagnostics, or run it against the in-memory design (and reload the result) before the artwork steps; include dbDocOk in the step ok/status contract.

**核实备注**

axlRunBatchDBProgram docs confirm ?noUnload nil saves the active DB to a temporary #T snapshot and ?reloadDB nil discards it, so dbdoctor's -drc -shapes repairs (quick_export.il:2105-2108) never reach the in-memory design that artwork/nctape/ncroute (2128/2140/2158) snapshot afresh. dbDocOk is only exposed as its own field (2183), excluded from ok (2176), and ignored by quick_export.rs:1476-1518, so a dbdoctor failure cannot fail the step.

---


### F185 · Medium · bug

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Fab Drawing places on and clears the built-in MANUFACTURING/XSECTION_CHART subclass, deleting user objects
- 位置：[`Cadence/allegro/tools/quick_export.il:4608`](../../Cadence/allegro/tools/quick_export.il#L4608) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Cadence/allegro/tools/quick_export.il#L4608)
- 分类：bug ｜ 区域：skill-quick-export
- 核实状态：已对抗核实 · CONFIRMED

**证据**

PlaceFabDrawing clears MANUFACTURING/XSECTION_CHART whenever the cross-section toggle is off (4607-4611); ClearFabDrawing lists the same subclass unconditionally (4468); DrawXSectionChart draws on and clears it (3369, 3375). The file's own comment at 1335-1336 notes this subclass 'exists by default on all .brd files' and is not BoomFlow-owned.

**影响**

Any existing cross-section chart, notes or graphics a user has on Allegro's standard MANUFACTURING/XSECTION_CHART subclass are deleted when BoomFlow places or clears its fab drawing, even when only BoomFlow's own objects were meant to be removed.

**建议**

Draw the cross-section on a BoomFlow-owned subclass (e.g. MANUFACTURING/BF_XSEC_CHART), stop clearing the built-in subclass in ClearFabDrawing/PlaceFabDrawing, and update CollectFabDrawingLayers (1759) and the unselected-layer clearing list (4607) accordingly.

**核实备注**

ClearLayerObjs/SelectLayerNonSymObjs (quick_export.il:2997-3050) deletes every non-symbol object on the subclass with no BoomFlow-ownership filter, and MANUFACTURING/XSECTION_CHART — a Cadence-standard subclass used by SPB 17.4's own Cross Section Generator (toolbox.cxt) and acknowledged as built-in at 1335-1336 — is cleared in ClearFabDrawing (4468), in PlaceFabDrawing's toggle-off branch (4607-4611), and inside DrawXSectionChart (3369, 3375). Existing user charts/notes on that subclass are therefore deleted.

---


### F168 · Medium · bug

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Virtual-form list proxies diverge from documented axlFormList* semantics, including a 4-arg call to 3-arg native axlFormListSelect in native mode
- 位置：[`Cadence/allegro/tools/skill_host.il:1076`](../../Cadence/allegro/tools/skill_host.il#L1076) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Cadence/allegro/tools/skill_host.il#L1076)
- 分类：bug ｜ 区域：skill-bridge-core
- 核实状态：已对抗核实 · PARTIAL（真实但原描述部分夸大/仅部分成立，以核实备注为准）

**证据**

bf_vf_axlFormListSelect (1076-1101): the virtual branch appends the target to the selection list (1089-1091) although Cadence docs for axlFormListSelect(r_form t_field t_listItem/nil) state only one item can be selected and selecting deselects the previous; passing nil is documented to deselect and reset to top, but line 1084 converts nil via boomflow_vf_to_str to "" or "nil" (both non-nil in SKILL) and appends it as a bogus selected item. The non-vform branch (1099) always forwards (form field item selectFlag) - 4 args - to the native 3-argument axlFormListSelect, which raises an argument error in native/useNative runs. bf_vf_axlFormListDeleteItem (1018-1047) does not implement documented -1 (last), nil (delete last) or list-of-strings overloads (it deletes nothing for -1 and returns t anyway); bf_vf_axlFormListGetItem (1171-1184) returns nil for -1 instead of the last item; bf_vf_axlFormListChangeItem (1050-1074) edits items without updating bf_listSel.

**影响**

Uploaded SKILL scripts using documented list APIs behave differently from native Allegro (multi selections instead of single, bogus ""/"nil" selection, no-op deletes) or error out when dispatched natively; snapshots/GetSelItems can report items no longer in the list.

**建议**

Match documented semantics: Select replaces the selection, nil clears it; forward exact argument counts to native calls; implement -1/nil/list overloads in DeleteItem and -1 in GetItem; update selection state in ChangeItem; add host-level tests for both virtual and native branches.

**核实备注**

SPB 17.4/16.3 docs confirm axlFormListSelect is single-select with nil deselecting, DeleteItem supports -1/nil/list-of-strings, and GetItem(-1) returns the last item; the virtual branch (skill_host.il:1076-1101) instead appends without clearing, converts nil via boomflow_vf_to_str (33-40) to "" and adds it as a selected item (and Deselect at 1106 passes nil, which makes doSel=t), while 1018-1184 lack the -1/nil/list overloads and ChangeItem leaves bf_listSel stale. Line 1099 does always forward a 4th arg (selectFlag, nil when omitted) to the 3-arg native axlFormListSelect, but native exec_mode loads the raw un-rewritten script (custom_skill.rs:3695-3699), so the claim that this errors in native/useNative runs is overstated.

---


### F167 · Medium · bug

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：boomflow_vf_launch permanently prepends each skill's sourceDir to getSkillPath(), causing wrong helper resolution after multiple launches
- 位置：[`Cadence/allegro/tools/skill_host.il:1783`](../../Cadence/allegro/tools/skill_host.il#L1783) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Cadence/allegro/tools/skill_host.il#L1783)
- 分类：bug ｜ 区域：skill-bridge-core
- 核实状态：已对抗核实 · CONFIRMED

**证据**

boomflow_vf_launch lines 1778-1786 prepend axlOSSlash(sourceDir) to getSkillPath() when not already a member (setSkillPath(cons(normDir sp))). The member check prevents moving an existing directory back to the front on relaunch, and boomflow_vf_cleanup_session (2029-2048) never restores or removes it. bf_vf_load/bf_vf_loadi fall back to plain load(filePath) (448, 463) when st-&gt;depRewrites has no mapping; prepare_sibling_dep_rewrites only copies dependencies that themselves contain rewritable calls (custom_skill.rs:3065-3072) and runtime-computed load paths are never rewritten. boomflow_bridge.il also scans getSkillPath() for allegro.ilinit (1350, 1400).

**影响**

After launching skill A (dirA), then skill B (dirB), then relaunching A, a helper loaded as load("helper.il") resolves through the skill path to dirB/helper.il instead of dirA/helper.il (wrong code or load error). getSkillPath() grows with every skill ever launched and stale directories can shadow later launches or be picked up by boomflow_install.

**建议**

Save and restore getSkillPath() around a session, or move sourceDir to the front on every launch and remove it on cleanup; resolve relative helper loads against st-&gt;currentSourceDir before falling back to getSkillPath().

**核实备注**

skill_host.il:1782-1784 prepends sourceDir to getSkillPath() only when not already present, and boomflow_vf_cleanup_session (2029-2048) never removes it, so launching A then B then A again leaves dirB ahead of dirA. bf_vf_load/bf_vf_loadi (448/463) fall back to plain load(filePath) for deps absent from depRewrites (custom_skill.rs:3070 skips deps with zero rewritable calls), so a relative helper load resolves via the skill path to the stale earlier directory; boomflow_bridge.il:1351/1400 also scans getSkillPath() for allegro.ilinit.

---


### F214 · Medium · security

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Legacy Tcl fallback listens on all interfaces with a public key and fail-open HMAC
- 位置：[`Cadence/capture/capture_bridge.tcl:1371`](../../Cadence/capture/capture_bridge.tcl#L1371) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Cadence/capture/capture_bridge.tcl#L1371)
- 分类：security ｜ 区域：tcl-bridge
- 核实状态：已对抗核实 · CONFIRMED
- 备注：审查员原报严重度 `high`，核实员下调为 `medium`。

**证据**

`socket -server ::BoomFlowCapture::acceptClient $bridgePort` omits `-myaddr 127.0.0.1`, so Tcl binds all interfaces (Go/JS routers bind loopback). The HMAC key is the public literal at line 367 (also published in `BRIDGE_DEBUG.md:21`), and `computeHmac` returns `""` when sha2 is unavailable (lines 1036-1044), so `handleClient` skips comparison via `if {$expectedHmac ne "" &amp;&amp; $clientHmac ne $expectedHmac}` (line 1084).

**影响**

When the preferred router fails to start and Capture falls back to legacy Tcl socket mode (e.g. missing/blocked `boomflow_bridge_server.exe` or Node), any LAN peer can connect to port 8330 and authenticate using the published key, or with any hmac when verification is skipped, then invoke board-mutating commands such as `applyOffpage`, `updatePartProperties`, `batchApplyPropertyEdits`, and `placeFromLibrary`.

**建议**

Bind legacy mode with `socket -server -myaddr 127.0.0.1 ...`; fail closed (reject/close) rather than skip verification when HMAC cannot be computed; replace the repo-wide constant key with a per-session random secret shared out-of-band with the Rust client, compared in constant time. Consider making legacy socket mode opt-in.

**核实备注**

Confirmed with Tcl 8.6 that `socket -server` without -myaddr (line 1371) binds 0.0.0.0/::, that hmacKey is the published constant at 367 (also BRIDGE_DEBUG.md:21 and every client), and that handleClient:1084 skips HMAC verification when computeHmac returns "" if tcllib sha256 is unavailable. Impact is conditioned on the Go/Node router failing so startBridge falls through to legacy mode (1310-1369), so medium rather than high; SPB 17.4's tclsh does load `package require sha256`, so the fail-open branch is latent, but any LAN peer can still authenticate with the repo key and invoke board-mutating commands.

---


### F221 · Medium · concurrency

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Legacy JS router stalls its queue when the active request times out
- 位置：[`Cadence/capture/capture_router_server.js:317`](../../Cadence/capture/capture_router_server.js#L317) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Cadence/capture/capture_router_server.js#L317)
- 分类：concurrency ｜ 区域：tcl-bridge
- 核实状态：已对抗核实 · CONFIRMED

**证据**

On timeout the loop runs `if (!pending.active &amp;&amp; clearActiveRequest(requestId)) { processQueue(); }` (317-319). An active request has `pending.active = true` (set at line 153), so `!pending.active` is false; a queued request has `activeRequestId !== requestId`, so `clearActiveRequest` returns false. The condition can never succeed.

**影响**

In legacy Node-router mode, when the active Tcl command exceeds its timeout (exactly when timeout recovery is needed), `activeRequestId` is never cleared and `processQueue()` is never called; all queued requests remain undispatched. If the Tcl command is genuinely hung, later requests stay queued forever and `status` keeps reporting the old `activeCommand`; the queue only resumes if the Tcl response eventually arrives.

**建议**

Call `processQueue()` when `clearActiveRequest(requestId)` succeeds (or check `pending.active` before clearing), and decide explicitly how to handle the still-running backend (e.g. restart/flag busy rather than pretending idle). Add a unit test that times out the active request and verifies the queue advances or fails clearly.

**核实备注**

capture_router_server.js:317 guards on !pending.active &amp;&amp; clearActiveRequest(requestId): the active request has pending.active=true (set at 153, never reset), and for any queued/other id clearActiveRequest (88-95) returns false, so the branch is dead. When a hung active command times out, activeRequestId is never cleared and processQueue (142) never runs, leaving new requests queued until their own timeouts and status reporting stale busy/activeCommand; the queue only resumes if a late Tcl RESPONSE arrives (293-302).

---


### F230 · Medium · bug

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Selected design (designPath) is ignored by cursor BOM and Property Manager commands
- 位置：[`Cadence/capture/tools/bom.tcl:546`](../../Cadence/capture/tools/bom.tcl#L546) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Cadence/capture/tools/bom.tcl#L546)
- 分类：bug ｜ 区域：tcl-property-bom
- 核实状态：已对抗核实 · CONFIRMED

**证据**

`set useActiveDesignOnly [::BoomFlowCapture::jsonGetBoolean $paramsJson useActiveDesign 0]` / `set designPath [expr {$useActiveDesignOnly ? "" : [::BoomFlowCapture::jsonGetString $paramsJson designPath ""]}]` (545-546). Reannotate sends `designPath: selectedDesign` together with `useActiveDesign: true` (capture-reannotate-view.tsx:304-323), so the path is always discarded and the active design is scanned. Property-manager commands never read `designPath` at all (`getPropertyManagerDataJson` 405-408, `updatePartPropertiesJson` 986-989, `deletePartPropertyJson` 1068-1071, `batchApplyPropertyEditsJson` 1213-1216; Rust capture_cmds.rs:388-393 sends only `scope`), and Rust `set_capture_active_design` (bridge.rs:903-936) only stores the footer selection without invoking Tcl `setActiveDesign` (design_session.tcl:16).

**影响**

With two or more designs open in Capture, choosing a design in the BoomFlow footer does not affect Reannotate's cursor BOM or the Property Manager: they read, and for update/delete/batch modify, whichever design is active in Capture, even though the BOM export dialog is handed `selectedDesign` as `designPath` (capture-property-manager-view.tsx:3310). Edits can therefore be applied to the wrong design.

**建议**

Honor `designPath` whenever non-empty (fall back to the active design only when empty, resolving via `GetDesignAndSchematics` as the non-cursor path does at 548-556); thread `designPath` through the property-manager read and mutation commands and their Rust payloads; or make the footer selection actually call and verify `setActiveDesign`.

**核实备注**

bom.tcl:545-546 forces designPath to empty when useActiveDesign is true, which capture-reannotate-view.tsx:315-318 always sends alongside selectedDesign, so the cursor BOM reads Capture's active design. The property-manager Tcl procs (property_manager.tcl:405-408, 989, 1071, 1216) and Rust payloads (capture_cmds.rs:388-393, 496-503, 546-552, 586-590) never pass designPath, and set_capture_active_design (bridge.rs:903-936) only stores the footer selection without invoking Tcl setActiveDesign, so with multiple designs open reads and edits target the wrong (active) design.

---


### F227 · Medium · robustness

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：DboTclHelper_sMakeCString allocations are never freed in hot read/write helpers
- 位置：[`Cadence/capture/tools/dbo_common.tcl:240`](../../Cadence/capture/tools/dbo_common.tcl#L240) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Cadence/capture/tools/dbo_common.tcl#L240)
- 分类：robustness ｜ 区域：tcl-property-bom
- 核实状态：已对抗核实 · CONFIRMED

**证据**

`makeCString` (38-45) allocates via `DboTclHelper_sMakeCString`, and `DboTclHelper_sDeleteCString` is called only at property_manager.tcl:104-105. `tryGetTextByMethod` allocates two CStrings per attempt (184, 196; up to 4 arg variants x 2 methods), `tryGetPropertyValue` creates `$nameCString` (240) plus up to six `$valueCString`s (245, 258, 271) per candidate name for up to 15 candidate names, and `trySetPropertyValue` (1207-1208), `getObjectDisplayPropByName` (1479), `tryDeleteProperty` (1526) and bom.tcl:549/779 also allocate without deleting. `getAllPartProperties` (bom.tcl:267-340) calls `tryGetTextByMethod` for every property name and value across up to five iterator types.

**影响**

Every full BOM or property-manager scan leaks thousands to hundreds of thousands of native heap strings inside the Capture process (worst when parts lack Value/Footprint and the all-properties fallback runs). Nothing reclaims them during the session, so longstanding Capture sessions degrade after repeated refreshes on large designs, directly offsetting the native-churn reduction the code comments describe (bom.tcl:161-164).

**建议**

Delete each CString via `DboTclHelper_sDeleteCString` immediately after `invokeMethod` (e.g., a small helper that creates, calls, and always frees), or hoist the name CString per propName and delete once at loop end as `getPartEffectivePropsDetailed` already does at lines 104-105; also free `$pathCString` in bom.tcl.

**核实备注**

makeCString (dbo_common.tcl:38-45) allocates a native CString and the only frees in the tree are property_manager.tcl:104-105; tryGetPropertyValue allocates per-name and per-variant CStrings at dbo_common.tcl:240,245,258,271 with no delete, tryGetTextByMethod at 184/196, plus 1207-1208, 1479, 1526 and bom.tcl:549/779. These run per part (refdes resolution, Value/Footprint/PartName lookup, and the getAllPartProperties fallback looping up to 5 iterator types), so a full BOM/refresh leaks thousands of native heap strings in the long-lived Capture process. Medium.

---


### F226 · Medium · robustness

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Native DBO iterators are leaked on the normal path of collectIteratorItems / collectIteratorItemsAll
- 位置：[`Cadence/capture/tools/dbo_common.tcl:550`](../../Cadence/capture/tools/dbo_common.tcl#L550) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Cadence/capture/tools/dbo_common.tcl#L550)
- 分类：robustness ｜ 区域：tcl-property-bom
- 核实状态：已对抗核实 · CONFIRMED

**证据**

`collectIteratorItems` (501-548) creates `iterObj` from a candidate factory (505) and returns `$items` at 540 without ever deleting it; `collectIteratorItemsAll` (550-605) deletes only on the `maxCount` early return (`catch {delete_DboBaseObjectIter $iterObj}`, 595), never on normal loop completion. Other code deletes explicitly: `delete_DboSchematicPagesIter` (632), `delete_DboLibViewsIter` (660), `delete_DboPagePartInstsIter` (756). `collectIteratorItemsAll` also never breaks after a working create method: it probes all candidates (and both `[list $status]` and `[list]` arg variants), so one call can create several iterators, each leaked.

**影响**

Each page/schematic/container traversal (BOM, Property Manager design load, reannotate, offpage audit) leaks at least one SWIG iterator per call. The bridge lives for the whole Capture session, so repeated refreshes accumulate native objects, contributing to the memory growth / instability the module comments themselves warn about (dbo_common.tcl:25-29, bom.tcl:161-164).

**建议**

Delete `iterObj` after each iteration loop in both procs (class-aware delete with a `delete_DboBaseObjectIter` fallback under `catch`), and return/break out of `collectIteratorItemsAll` once a create method yields items, as `collectIteratorItems` already does.

**核实备注**

collectIteratorItems returns at dbo_common.tcl:540/547 without deleting the iterObj created at 505 (and leaks iterators from failed/empty candidate probes), while collectIteratorItemsAll only frees on the maxCount early-return at 595 and never breaks after a working factory, probing all 10-20 candidate create methods x 2 arg variants (553-600) so several iterators leak per call. Other code deletes iterators explicitly (632, 660, 756), confirming manual release is required; cursor chunks in Reannotate multiply this per load. Medium.

---


### F225 · Medium · performance

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：appendUniqueObject dedupes with lsearch over a growing list, making part collection O(n^2) and single-page cursor pagination O(n^3)
- 位置：[`Cadence/capture/tools/dbo_common.tcl:844`](../../Cadence/capture/tools/dbo_common.tcl#L844) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Cadence/capture/tools/dbo_common.tcl#L844)
- 分类：performance ｜ 区域：tcl-property-bom
- 核实状态：已对抗核实 · CONFIRMED

**证据**

`appendUniqueObject` dedupes with `if {[lsearch -exact $objList $key] &lt; 0} { lappend objList $key }` (835-847). It runs for every item inside `collectIteratorItemsAll` (592-593) and in three passes of `getPartObjectsFromContainer` (981-986 raw, 1014-1024 filtered, 1030-1045 normalized), plus every item of `getPartObjectsFromPage` (750). The cursor handler's schematic-as-page branch (bom.tcl:637-647) calls `getPartObjectsFromContainer ... [expr {$skipCount + $probeLimit}]` from item 0 on every chunk and slices afterwards.

**影响**

Collecting n parts costs several O(n^2) lsearch passes. When the schematic itself is the part container, the stateless cursor re-collects the prefix each chunk, so loading n parts in chunks of 50 does about O(n^3) list-element comparisons (~2e8 for 2,000 parts, ~3e9 for 5,000) plus repeated iterator passes; large single-page designs make Reannotate's BOM load crawl or hit the 300 s bridge timeout.

**建议**

Track seen handles in a dict/array (`dict exists`) instead of `lsearch`, or skip dedupe where iterators already guarantee unique handles. Avoid re-walking prefixes in cursor mode (carry the resume handle/iterator position, raise or allow larger `limit`, or paginate over pages directly).

**核实备注**

appendUniqueObject (dbo_common.tcl:844) uses linear `lsearch -exact` per append, making each collection pass O(n^2): collectIteratorItemsAll (593), getPartObjectsFromContainer (982, 1023, 1044, plus 1097), and getPartObjectsFromPage (750). The cursor schematic-as-page branch (bom.tcl:637-647) calls getPartObjectsFromContainer from item 0 up to skipCount+probeLimit on every chunk (50-item chunks in capture-reannotate-view.tsx:306) and slices afterwards, so a single-sheet design load is O(n^3) and can plausibly approach the 300 s bridge timeout (capture_cmds.rs:29) for thousands of parts. Medium.

---


### F218 · Medium · bug

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Rust never sends the active-design command; the Capture design picker does not redirect mutating tools
- 位置：[`Cadence/capture/tools/design_session.tcl:16`](../../Cadence/capture/tools/design_session.tcl#L16) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Cadence/capture/tools/design_session.tcl#L16)
- 分类：bug ｜ 区域：tcl-bridge
- 核实状态：已对抗核实 · CONFIRMED

**证据**

`setActiveDesignJson` is referenced only by the command maps (`capture_bridge.tcl:395,985`); Rust `set_capture_active_design` (`bridge.rs:903-936`) only validates and stores `CAPTURE_SELECTED_DESIGN` and sends no bridge request. Only `get_capture_bom_data` uses `capture_command_with_selected_design` (`capture_cmds.rs:25`), and its sole UI caller passes `useActiveDesign:true` (`capture-reannotate-view.tsx:315-318`), which causes `bom.tcl:545-546` to discard the injected `designPath`; `capture_reannotate` also drops any designPath payload.

**影响**

In a multi-design Capture session, selecting a design in the footer (`app-footer.tsx:295-298`) updates `selectedDesign` only in BoomFlow state. Capture's active design is not switched, and NC annotation, reannotation, property manager, and off-page commands carry no design target and act on whichever design/page Capture currently has active, so a user can modify the wrong schematic while the UI shows another as selected.

**建议**

Wire `set_capture_active_design` to invoke the Tcl `setActiveDesign` command (or pass `designPath` and resolve the design object in every design-scoped command), remove the conflicting `useActiveDesign:true` use, and test multiple open designs for each mutating tool.

**核实备注**

set_capture_active_design (bridge.rs:903-935) only validates and stores CAPTURE_SELECTED_DESIGN; no Rust code ever sends the Tcl `setActiveDesign` command (capture_bridge.tcl:985). Only get_capture_bom_data uses capture_command_with_selected_design (capture_cmds.rs:25), and its only caller passes useActiveDesign:true (capture-reannotate-view.tsx:318), which makes bom.tcl:546 discard the injected designPath; capture_reannotate (capture_cmds.rs:132) and all other design-scoped tools use bridge::capture_command and Tcl resolves the active design (reannotate.tcl:160, property_manager.tcl:408, offpage_audit.tcl:291). So the footer picker (app-footer.tsx:295-298) changes only UI state while mutating tools act on Capture's active design. Medium.

---


### F219 · Medium · bug

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：`getOpenDesigns` emits `isActive` as numeric 0/1; Rust reads it as always false
- 位置：[`Cadence/capture/tools/design_session.tcl:237`](../../Cadence/capture/tools/design_session.tcl#L237) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Cadence/capture/tools/design_session.tcl#L237)
- 分类：bug ｜ 区域：tcl-bridge
- 核实状态：已对抗核实 · CONFIRMED

**证据**

Line 183 produces `[string equal -nocase ...]` (0/1), line 237 interpolates it unquoted as `"isActive":$isActive` (while fallback line 228 emits literal `true`). Rust `fetch_capture_designs` parses `.and_then(Value::as_bool).unwrap_or(false)` (`bridge.rs:837-840`), which returns `None` for JSON numbers. `docs/orcad-capture-pdf-vector-redraw.md:50` already records two DSNs returned with all `isActive` values 0.

**影响**

For iterator results `is_active` is always false. With multiple open designs, `resolve_selected_capture_design` (`bridge.rs:563`) cannot auto-select the active design, so `selectedDesign` is unset and the footer prompts for manual selection even though Capture has an active design; the field also has inconsistent JSON type (boolean `true` vs number 0/1).

**建议**

Emit a real JSON boolean, e.g. `"isActive":[expr {$isActive ? "true" : "false"}]`, and consider making Rust tolerant of both booleans and 0/1; add a contract test asserting the response field type.

**核实备注**

design_session.tcl:183 sets isActive from Tcl `string equal` (0/1) and :237 interpolates it unquoted into JSON, so the field is a number; serde_json's `Value::as_bool` at bridge.rs:839-840 returns None for numbers, so every iterator result parses as is_active=false (docs/orcad-capture-pdf-vector-redraw.md:50 records observed 0s, and the fallback at :228 emits literal `true`). Single-design sessions still auto-select at bridge.rs:557, but with &gt;=2 open designs the active-design fallback at bridge.rs:563 can never match and selection stays unset.

---


### F217 · Medium · robustness

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Package sync deletes the live package before copying and has no rollback
- 位置：[`Cadence/capture/tools/library_place.tcl:99`](../../Cadence/capture/tools/library_place.tcl#L99) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Cadence/capture/tools/library_place.tcl#L99)
- 分类：robustness ｜ 区域：tcl-bridge
- 核实状态：已对抗核实 · CONFIRMED

**证据**

Lines 97-105 delete the destination package with `catch {$existingLib DeletePackageAll $dstPkg}`, ignoring failure, then run `CopyPackageAll` and throw on `Failed`. On copy failure the temp library is removed but the original destination package is not restored; surrounding code catches/surfaces the error with the open library mutated.

**影响**

If `CopyPackageAll` fails (malformed/locked package, source read issue, API error), the user's open library is left missing the target package. Further placements fail, and a later manual or automatic save persists the missing package.

**建议**

Perform the copy into a staging library and verify before mutating the live lib, or keep the old package and restore it when `CopyPackageAll` fails; check the `DeletePackageAll` result instead of swallowing it. Only report sync success after the new package is verified.

**核实备注**

library_place.tcl:97-105 deletes the existing destination package via a catch that ignores failure, then calls CopyPackageAll and throws when its state reports Failed, with no restore of the deleted package; cleanup at 135-139 only removes the temp library/olb and no caller compensates (only call site is :242). On a copy failure the already-open DboLib is left missing a package it previously contained, which a later save could persist.

---


### F234 · Medium · robustness

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Flip and replace delete the existing off-page connector before placing its replacement, with no rollback
- 位置：[`Cadence/capture/tools/offpage.tcl:1358`](../../Cadence/capture/tools/offpage.tcl#L1358) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Cadence/capture/tools/offpage.tcl#L1358)
- 分类：robustness ｜ 区域：tcl-offpage-reannotate
- 核实状态：已对抗核实 · CONFIRMED
- 备注：审查员原报严重度 `high`，核实员下调为 `medium`。

**证据**

offpage.tcl:1358-1379 (flip): `if {![::BoomFlowCapture::deleteOffpageConnectorSafe $activePageObj $oldObj]} { ... continue }` is followed by `catch { ::BoomFlowCapture::placeOffpageConnector ... }`; the same delete-then-place order is used in createOffpageConnectors at 1711-1739 (`deleteOffpageConnectorSafe ... $existingOffpage` then `placeOffpageConnector`). placeOffpageConnector raises `error` only after every candidate fails (offpage_common.tcl:1974), and resolveOffpageLibrary can fall back to the literal string `CAPSYM.OLB` (offpage_common.tcl:1788), which PlaceOffPage cannot load.

**影响**

A single Flip or Create-over-existing action can permanently remove working off-page connectors: if the replacement placement fails (unresolvable OFF-PAGE.OLB/CAPSYM.OLB, locked page, PlaceOffPage error), the old connector is already deleted, the net loses its cross-page annotation, and the response only marks the item failed. In a batch loop, all subsequent items are also processed against the already-mutated page.

**建议**

Place and verify the replacement first at the same hotspot (and rotation), then delete the old object; or snapshot the old object/symbol/rotation/location and restore it when placement throws. At minimum, verify the target library/symbol candidate exists before the first delete of a batch.

**核实备注**

Both flip (offpage.tcl:1358-1379) and create/replace (offpage.tcl:1711-1739) call `deleteOffpageConnectorSafe` before `placeOffpageConnector`, which raises only after every candidate fails (offpage_common.tcl:1974), with no snapshot/rollback and the batch continuing against the mutated page. The non-atomic delete-then-place defect is real, though the trigger requires a placement failure (the bundled OFF-PAGE.OLB normally resolves and the claim that literal `CAPSYM.OLB` is unloadable is unverifiable external Capture behavior), so corrected to medium.

---


### F235 · Medium · bug

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Off-page placement reports success without verifying the connector exists or that the target page became active
- 位置：[`Cadence/capture/tools/offpage_audit.tcl:859`](../../Cadence/capture/tools/offpage_audit.tcl#L859) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Cadence/capture/tools/offpage_audit.tcl#L859)
- 分类：bug ｜ 区域：tcl-offpage-reannotate
- 核实状态：已对抗核实 · CONFIRMED
- 备注：审查员原报严重度 `high`，核实员下调为 `medium`。

**证据**

offpage_audit.tcl:859: `::BoomFlowCapture::openSchematicPageSafe $pageInfoMap $pageName $schName $rawName` ignores the return value (same at :755 in selectOffpageByNetJson, unlike property_manager.tcl:761,778 which checks it). offpage_common.tcl:1947-1969: after PlaceOffPage returns without a Tcl exception, `set placedOffpageObj [::BoomFlowCapture::findPlacedOffpageConnector $pageObj $previousOffpageMap $netName]` only gates the rotate/align block; when it returns empty the proc still ends with `return $symbolCandidate`. offpage_audit.tcl:901-903 then does `incr placedCount`.

**影响**

In design-scope Fill all, if OPage fails (page name mismatch, missing OPage, renamed page) PlaceOffPage still places on the previously active sheet, findPlacedOffpageConnector scans the intended page and finds nothing, yet the connector is counted as placed - it remains on the wrong sheet, unrotated and with unaligned Name. selectOffpageByNetJson then selects off-pages on the wrong page. Users get success toasts while the schematic is modified incorrectly.

**建议**

Check the return of openSchematicPageSafe and confirm the active page matches the target page before PlaceOffPage (as property_manager does); in placeOffpageConnector, treat an empty findPlacedOffpageConnector result as a candidate failure (record an error and continue to the next candidate) instead of returning success; have selectOffpageByNetJson fail explicitly when page switching fails.

**核实备注**

`applyOffpageConnectors` (line 859) and `selectOffpageByNetJson` (line 755) discard `openSchematicPageSafe`'s return, and `placeOffpageConnector` (offpage_common.tcl:1947-1969) returns success after PlaceOffPage even when `findPlacedOffpageConnector` returns empty on the target page (empty string is `isNullLike`, so only rotation/alignment is skipped), letting line 902 increment `placedCount`. When OPage fails or PlaceOffPage silently places nothing, the connector lands on the previously active sheet (or nowhere) yet is reported placed; OPage normally succeeds, so this is a silent edge-case corruption, corrected to medium.

---


### F236 · Medium · performance

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Quadratic DBO probing in wire/pin anchor scoring and wire-net placement loops
- 位置：[`Cadence/capture/tools/offpage_common.tcl:508`](../../Cadence/capture/tools/offpage_common.tcl#L508) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Cadence/capture/tools/offpage_common.tcl#L508)
- 分类：performance ｜ 区域：tcl-offpage-reannotate
- 核实状态：已对抗核实 · CONFIRMED

**证据**

offpage_common.tcl:508-566 `wireEndpointConnectionScoreDoc` iterates all parts via getPartObjectsFromPage (with getObjectBoundsDoc per part), `concat [collectPagePorts] [collectPageOffpages]`, and collectPageWires for one endpoint; resolveWirePlacementDoc calls it twice (:587-588) for every wire candidate and prepareOffpagePreviewData calls getObjectPlacementPointDoc for every net on every page (offpage_audit.tcl:381-404). Pin/port sources call findExistingOffpageNearPoint per source, which rescans all page offpages (offpage.tcl:480, 1647). Wire-net mode rebuilds collectPageWires/collectPageAliases and scans all wires/aliases per net (offpage.tcl:1106, 1115, 1119, 1134, 783).

**影响**

Work is O(candidates x page objects) in Tcl-to-DBO calls. Design-scope Fill all (audit apply calls prepareOffpagePreviewData, 300 s Rust timeout), expandPartPins on a 100+ pin part on a sheet with many off-pages, or wire-net on dozens of nets can issue tens to hundreds of thousands of DBO invocations and freeze Capture or time out.

**建议**

Snapshot page contents once per command (parts/ports/offpages/wires/aliases plus bounds, endpoints and net names) into dicts, index offpages by net name and approximate position, and reuse the snapshot across candidates; in wire-net mode collect wires/aliases once and find the new object by comparing against the previous handle set instead of rescanning for each net.

**核实备注**

No snapshot/caching exists: wireEndpointConnectionScoreDoc (offpage_common.tcl:508-566) re-enumerates all parts with per-part getObjectBoundsDoc plus all ports/offpages and collects all wires per endpoint, and resolveWirePlacementDoc calls it twice per wire (:587-588) with getSourcePlacementDirectionDoc triggering it again (:694). prepareOffpagePreviewData (offpage_audit.tcl:381-417) and createOffpageConnectors (offpage.tcl:1614-1648) run that per source on each page, findExistingOffpageNearPoint rescans all page offpages per pin/port (offpage.tcl:480,1647), and wire-net mode rebuilds wire/alias enumerations and rescans them per net (offpage.tcl:1106,1115,1119,1134,783), producing quadratic DBO call counts on the single-threaded bridge.

---


### F224 · Medium · performance

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Every property apply/delete rescans all root-schematic pages and calls ReadAllPages
- 位置：[`Cadence/capture/tools/property_manager.tcl:911`](../../Cadence/capture/tools/property_manager.tcl#L911) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Cadence/capture/tools/property_manager.tcl#L911)
- 分类：performance ｜ 区域：tcl-property-bom
- 核实状态：已对抗核实 · CONFIRMED

**证据**

`resolveTargetPartsMap` (908-969) begins with `set pageInfoMap [::BoomFlowCapture::collectDesignPageInfoMap $designObj $status]` (911) and then walks every page with `getPartObjectsFromPage` (926), calling `getPartObjectIdSafe` (927) and `resolvePartRefdes` (928) per part, although targets already carry `objectId`/`pageName` (frontend builds them at capture-property-manager-view.tsx:906-912). `batchApplyPropertyEditsJson` duplicates the walk at 1219-1253. `collectDesignPageInfoMap` (dbo_common.tcl:1621) calls `collectSchematicPageObjects` with default `readAllPages=1` (1640), which runs `ReadAllPages` (dbo_common.tcl:691). Invoked by update (992), delete (1074) and batch (1235).

**影响**

Every Apply or Delete (even one cell on the active page whose `objectId` is already known) executes `ReadAllPages` plus a full GetId/resolvePartRefdes sweep over all parts of the root schematic on the single-threaded Tcl bridge; unannotated parts additionally trigger the 8-level BFS in `resolvePartRefdes` (dbo_common.tcl:438-499). On large designs each commit stalls the bridge for seconds and freezes every other Capture tool, while `byPageRef`/`byRef` maps are built even when `byId` resolves all targets immediately.

**建议**

Resolve incrementally: when a target has `objectId`, try `SelectObjectById` or an active-page/`pageName` lookup first and build the design index only for unresolved targets; pass `readAllPages=0` when pages are already loaded; do not resolve refdes for parts only needed by id.

**核实备注**

resolveTargetPartsMap (property_manager.tcl:908-944) unconditionally calls collectDesignPageInfoMap and walks every page's parts doing GetId and resolvePartRefdes before consulting byId, and update/delete/batch all hit this path (:992, :1074, :1221-1253); collectDesignPageInfoMap -&gt; collectSchematicPageObjects (dbo_common.tcl:1640) uses default readAllPages=1, issuing ReadAllPages (:691). Unannotated parts also enter the depth-8 BFS in resolvePartRefdes (dbo_common.tcl:438-499) because looksLikeFullRefdes rejects 'R?' (:330-331), even though frontend targets already carry objectId/pageName (capture-property-manager-view.tsx:906-912,1624); actual latency is design-size dependent but the full-design scan per commit is real.

---


### F228 · Medium · bug

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Hand-rolled JSON request parsing does not unescape quoted/backslashed property names
- 位置：[`Cadence/capture/tools/property_manager.tcl:1189`](../../Cadence/capture/tools/property_manager.tcl#L1189) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Cadence/capture/tools/property_manager.tcl#L1189)
- 分类：bug ｜ 区域：tcl-property-bom
- 核实状态：已对抗核实 · CONFIRMED

**证据**

`parsePropertyEditsJson` reads the property name with `set propName [::BoomFlowCapture::jsonGetString $objJson "propName" ""]` (1189). `jsonGetString` (capture_bridge.tcl:544-549) matches `"([^"]*)"` and returns the raw capture: it stops at an escaped quote and never decodes `\"`, `\\`, or `\uXXXX`; `jsonGetRawString` (551-556) decodes only `\\ \" \/ \n \r \t`, not `\b \f \uXXXX`. The UI accepts arbitrary property names: add-column (capture-property-manager-view.tsx:1438-1440) and inspector add-property (2989-2993) only `.trim()`.

**影响**

A property name containing a double quote or backslash is serialized escaped by serde_json (`\"`, `\\`) but parsed truncated or still escaped: `Vendor "Alt"` becomes `Vendor \` and `Note\1` becomes `Note\\1`. `batchApplyPropertyEditsJson` then writes a different property than the one the user edited, and the returned `appliedEdits` key does not match the frontend's key (capture-property-manager-view.tsx:920-945), so the edit is reported failed or leaves a junk property on the part. Control characters escaped as `\u00XX` in property values are stored literally.

**建议**

Replace the regex field getter with a proper minimal JSON unescape handling `\" \\ \/ \b \f \n \r \t \uXXXX` for both keys and values (or one tokenizer shared with the array scanners); optionally reject ASCII quotes/backslashes in new column names.

**核实备注**

Verified in tclsh: `jsonGetString` (Cadence/capture/capture_bridge.tcl:544-549) turns serde_json's `"propName":"Vendor \"Alt\""` into `Vendor \` (truncated at the escaped quote) and `"A\\B"` into literal `A\\B`, while `jsonGetRawString` (551-556) leaves `\b`, `\f`, `\uXXXX` undecoded. Both UI entry points only `.trim()` the name, the request is serde_json-encoded in bridge.rs:326, so such names write the wrong property and the returned `appliedEdits` key mismatches the frontend's `${id}::${propName}` set (capture-property-manager-view.tsx:920-945), leaving edits dirty despite the success toast.

---


### F237 · Medium · bug

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Reannotate traversal errors are reported with failedCount 0 and can silently leave partial renames
- 位置：[`Cadence/capture/tools/reannotate.tcl:332`](../../Cadence/capture/tools/reannotate.tcl#L332) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Cadence/capture/tools/reannotate.tcl#L332)
- 分类：bug ｜ 区域：tcl-offpage-reannotate
- 核实状态：已对抗核实 · CONFIRMED

**证据**

reannotate.tcl:332-341: on `if {$rc != 0}` the handler appends a `"TRAVERSAL_ERROR"` entry to failureJsonList but never increments `$failedCount`, and the message is `format "Reannotation complete: %d succeeded, %d failed out of %d requested." $successCount $failedCount $totalItems`. The view accumulates only `result.failedCount` and shows an error toast only when it is &gt; 0 (Frontend/src/features/boomflow/views/capture-reannotate-view.tsx:413-431).

**影响**

An exception during traversal (e.g. DboSession unavailable, Tcl error on one object) is returned as a success-shaped response with failedCount 0 and one failure record. The UI shows no error at all (both successCount and failedCount can be 0), while items already applied before the exception stay renamed and the rest are silently skipped.

**建议**

Increment failedCount in the error handler (and report remaining unprocessed items), and/or return an explicit error status so the frontend surfaces the failure; track how many items were applied before the exception.

**核实备注**

reannotate.tcl:332-340 appends a TRAVERSAL_ERROR failure but never increments `failedCount`, and the returned message uses that zero count; this path is hit e.g. by the explicit `DboSession_s_pDboSession is unavailable` error at lines 87-94. capture-reannotate-view.tsx:413-432 only reacts to `result.failedCount`/`successCount`, so with 0/0 no toast at all appears, and edits already applied before an exception remain silently renamed.

---


### F246 · Medium · bug

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：OTA publisher and latest.json generator pick artifacts without matching the version being released
- 位置：[`Frontend/scripts/publish-tauri-ota.cjs:123`](../../Frontend/scripts/publish-tauri-ota.cjs#L123) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/scripts/publish-tauri-ota.cjs#L123)
- 分类：bug ｜ 区域：build-ci-backend
- 核实状态：已对抗核实 · CONFIRMED

**证据**

`findUpdaterArtifacts(artifactDir)` collects every `*.sig` with a matching artifact and sorts by priority then `left.artifactName.localeCompare(right.artifactName)` (lines 101-133), returning `candidates[0]`; the `--version` passed on the CLI is never used to filter candidates. With stale `BoomFlow_0.3.14_x64-setup.exe(.sig)` beside new `BoomFlow_0.3.15_x64-setup.exe(.sig)` in `src-tauri/target/release/bundle/nsis`, lexicographic sorting selects 0.3.14. `Frontend/scripts/generate-github-latest-json.cjs:36` has the same issue via unsorted `files.find((name) =&gt; /-setup\.exe$/i.test(name))`.

**影响**

`npm run publish:desktop-ota -- --version 0.3.15` (or syncing a release dir holding multiple versions) uploads the 0.3.14 installer and its signature under a 0.3.15 manifest. Minisign verification passes because it is a genuine 0.3.14 signature, so Tauri installs 0.3.14 while being told 0.3.15, causing an endless update prompt; latest.json can similarly pair an old exe/sig with the current version.

**建议**

Pass the expected version/platform/arch into both lookup functions and filter filenames containing that version (e.g. `_${version}_` / `v${version}`), then require exactly one match and throw if zero or several; keep priority sorting only as a tie-breaker.

**核实备注**

`findUpdaterArtifacts` sorts by artifact priority then `localeCompare` and returns `candidates[0]` without ever filtering by the `--version` argument (publish-tauri-ota.cjs:101-132, 465, 512); since Tauri leaves older installers in `target/release/bundle/nsis`, the documented local workflow (build, bump version, rebuild, publish in resource-ota.md:265-294) picks the older `0.3.14` file over `0.3.15`. `generate-github-latest-json.cjs:36` likewise ignores `--version` when choosing the first `-setup.exe`; CI runs on fresh runners so usually only one version is present, but the scripts themselves are not version-safe and the server accepts the mispairing.

---


### F81 · Medium · robustness

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Unbounded line reads from localhost bridge sockets allow memory exhaustion
- 位置：[`Frontend/src-tauri/src/bridge.rs:351`](../../Frontend/src-tauri/src/bridge.rs#L351) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src-tauri/src/bridge.rs#L351)
- 分类：robustness ｜ 区域：rust-core-bridge
- 核实状态：已对抗核实 · CONFIRMED

**证据**

`reader.read_line(&amp;mut challenge_line)` (bridge.rs:284) and `reader.read_line(&amp;mut response_line)` (bridge.rs:351) grow a `String` with no length cap; bridge_events.rs does the same for challenge/ping/ack/event lines (bridge_events.rs:170, 200, 230, 254). `BufReader::read_line` keeps reading as long as bytes arrive before the per-read socket timeout (250 ms for probes, 200 ms for scans, up to the configured command timeout for responses).

**影响**

A local process listening on 127.0.0.1:8330 or 8331-8345 that streams bytes without a newline (or a malfunctioning bridge) forces unbounded allocation in the desktop app. Capture's 8330 is probed on every status poll and all 15 Allegro ports are scanned in parallel, so one listener can OOM/kill the app or stall a worker until the read timeout never fires.

**建议**

Bound every line read with `Read::take(limit)` or `read_until` into a capped buffer, returning a `BRIDGE_LINE_TOO_LONG` error past a small limit for handshake/ack lines and a generous limit for responses/events; also enforce a single total deadline for each exchange.

**核实备注**

`BufReader::read_line` loops until newline/EOF, and the socket read timeout only bounds each individual read, so a peer streaming bytes without a newline (or trickling faster than the timeout) makes `challenge_line` (bridge.rs:284), `response_line` (351), and the handshake/event buffers in bridge_events.rs:170,200,230,254 grow without bound; there is no `take()` or cap anywhere. The 250/200 ms probe timeout (probed on status polls and on 15 Allegro ports in parallel, bridge.rs:242-244, 449-478) does not protect against allocation growth, making local OOM/thread starvation plausible against a buggy or hostile localhost listener.

---


### F192 · Medium · robustness

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：to_skill_literal does not escape backslashes, so free-text revision can break or escape the SKILL string
- 位置：[`Frontend/src-tauri/src/bridge.rs:1078`](../../Frontend/src-tauri/src/bridge.rs#L1078) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src-tauri/src/bridge.rs#L1078)
- 分类：robustness ｜ 区域：skill-quick-export
- 核实状态：已对抗核实 · CONFIRMED

**证据**

bridge::to_skill_literal (bridge.rs:1075-1080) escapes only CR/LF and double quotes: value.replace(['\r','\n'], " ").replace('"', "\\\""). Backslashes pass through verbatim, so a value ending in a backslash makes the closing quote escaped and a value containing backslash-plus-quote emits \\" (escaped backslash + terminating quote) which closes the SKILL string early. Free-text revision from the UI (export-config-panel.tsx:881) is sent unvalidated through this function to boomflow_QTE_PlaceFabDrawing (quick_export.rs:951) and also to iBOM (ibom.rs:593, 798); paths are only safe because callers pre-convert them with to_forward_slash.

**影响**

A revision such as REV\A (any backslash) can corrupt the generated SKILL call so Fab Drawing placement or iBOM fails with an opaque QUICK_EXPORT_SKILL_FAILED error; a backslash followed by a quote escapes the literal and lets the remaining input alter the generated SKILL expression.

**建议**

Escape backslashes before escaping quotes (replace('\\', "\\\\") first), and reject or strip control characters; add unit tests for to_skill_literal with backslash, trailing backslash, backslash+quote and Unicode/control characters.

**核实备注**

to_skill_literal (bridge.rs:1075-1080) escapes only CR/LF and double quotes and leaves backslashes verbatim; SKILL treats backslash as an escape (the matching unescape is in normalize_skill_result_text at bridge.rs:1113-1114), so a value ending in `\` escapes the closing quote and `\"` emits `\\"` which closes the literal early. Free-text revision/company (quick_export.rs:944-951, ibom.rs:593-594 and 798-800) reach this via build_skill_call_expression/to_skill_value_literal after only trim(), so e.g. `REV\A` breaks the SKILL call and crafted input can escape the string.

---


### F175 · Medium · bug

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：`validate_allegro_result` ignores `BridgeCommandResult.status`: SKILL eval failures are reported as success
- 位置：[`Frontend/src-tauri/src/commands/allegro_cmds.rs:13`](../../Frontend/src-tauri/src/commands/allegro_cmds.rs#L13) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src-tauri/src/commands/allegro_cmds.rs#L13)
- 分类：bug ｜ 区域：skill-tools
- 核实状态：已对抗核实 · CONFIRMED

**证据**

`validate_allegro_result` (`Frontend/src-tauri/src/commands/allegro_cmds.rs:13-42`) only errors when `result.result` is nil-like or starts with the optional failed prefix; it never reads `result.status`. `allegro_expression_on_port` returns `Ok(BridgeCommandResult{ok:true, status, result})` whenever the response has no `error` field (`bridge.rs:1245-1271`), and the Go bridge sends `{id, status:"ERROR", result:"EVAL_FAILED"}` for `RESPONSE:&lt;id&gt;:ERROR:EVAL_FAILED` (`Native/cadence_bridge_server/main.go:777-803`); `is_skill_nil_like("EVAL_FAILED")` is false (`bridge.rs:1086-1100`). Callers that ignore status and return `Ok(result)`: auto_via (line 108), quick_grids (145), quick_export (225), add_dyn_shape (285). quick-grids UI then shows `toast.success(t("gridSet", ...))` (`Frontend/src/features/boomflow/views/quick-grids-view.tsx:60-63`). Contrast `custom_skill.rs:3770`: `if !result.status.eq_ignore_ascii_case("OK") { return Err(...) }`.

**影响**

Any SKILL-side error — tool file load/syntax error, missing Allegro API, runtime exception — makes Quick Grids, Quick Export, Auto Via and Add Dynamic Shape report success to the user (e.g. 'Grid set' toast) even though nothing ran.

**建议**

Reject any response where `!result.status.eq_ignore_ascii_case("OK")` (and surface status/result in the CommandError detail) at the top of `validate_allegro_result` and inside `parse_skill_json_result`/`parse_skill_json_ok`; add a regression test with `status:"ERROR", result:"EVAL_FAILED"`.

**核实备注**

validate_allegro_result (allegro_cmds.rs:13-42) never reads result.status; on eval failure boomflow_bridge.il:732-741 emits `RESPONSE:&lt;id&gt;:ERROR:EVAL_FAILED`, which main.go:777-803 forwards as `{id, status:"ERROR", result:"EVAL_FAILED"}` with no `error` field, so bridge.rs:1245-1271 returns Ok(ok:true) and is_skill_nil_like("EVAL_FAILED") is false. auto_via, quick_grids, quick_export and add_dyn_shape all return Ok(result) and the UI shows success toasts (quick-grids-view.tsx:60-63, auto-via-view.tsx:86-88, add-dyn-shape-view.tsx:65-67), whereas custom_skill.rs:3770 correctly checks status == "OK".

---


### F89 · Medium · robustness

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：export_symbols ignores SKILL failure result and reports success when nothing was exported
- 位置：[`Frontend/src-tauri/src/commands/allegro_cmds.rs:351`](../../Frontend/src-tauri/src/commands/allegro_cmds.rs#L351) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src-tauri/src/commands/allegro_cmds.rs#L351)
- 分类：robustness ｜ 区域：rust-commands
- 核实状态：已对抗核实 · CONFIRMED

**证据**

`export_symbols` runs `let _ = bridge::execute_allegro_expression(&amp;app, &amp;expression, Some("export_symbol"), Some("boomflow_ExportSymbols"), false, 120_000)?; Ok(())` (lines 351-359), discarding the returned `BridgeCommandResult`. The SKILL proc returns `nil` (not an error) when symbols are empty, when `outputDir` is not a directory, or when no design is open (`Cadence/allegro/tools/export_symbol.il:60-78`), and `execute_allegro_expression` returns `Ok` for that normal return; `execute_package_action` uses the same ignored-result pattern at lines 60-68.

**影响**

The frontend (`export-symbol-view.tsx:104-116`) shows a success toast whenever the promise resolves. If the output directory is missing from Allegro's view, no design is loaded, or the list is empty, nothing is exported yet the user is told export succeeded.

**建议**

Inspect `BridgeCommandResult.result` and fail on nil-like/non-`t` results with a structured error such as `EXPORT_SYMBOLS_FAILED`; add tests covering the nil paths.

**核实备注**

export_symbols discards the BridgeCommandResult (allegro_cmds.rs:351-359) and execute_package_action does the same (lines 60-68); export_symbol.il returns nil for empty symbol list, empty/non-directory outputDir, and no open design (lines 60-78), and unconditionally returns t at line 89 even when every axlDBExportSymbol call fails (success/count unused). Frontend export-symbol-view.tsx:108-116 shows a success toast whenever the promise resolves, so failed exports are reported as success (error-reporting-only impact, with narrow but plausible triggers such as a non-ASCII output path or unexportable symbol names).

---


### F87 · Medium · security

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：lcsc_fetch_3d_mesh passes unvalidated modelUuid into cache file path and URL
- 位置：[`Frontend/src-tauri/src/commands/lcsc_cmds.rs:285`](../../Frontend/src-tauri/src/commands/lcsc_cmds.rs#L285) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src-tauri/src/commands/lcsc_cmds.rs#L285)
- 分类：security ｜ 区域：rust-commands
- 核实状态：已对抗核实 · CONFIRMED

**证据**

`let code = string_field(&amp;payload, "lcscCode", ""); let model_uuid = string_field(&amp;payload, "modelUuid", "");` (lines 284-285) passes `model_uuid` unrevalidated to `lcsc::fetch_3d_mesh` (lcsc/mod.rs:73-89), which only normalizes the `C\d{3,}` code. `ensure_obj_model` computes `let obj_path = cache_dir.join(format!("{model_uuid}.obj"));` (lcsc/client.rs:639) and builds `https://modules.lceda.cn/3dmodel/{model_uuid}` (line 648). `Path::join` with an absolute path or `..\..\` components escapes the per-code cache directory; an existing &gt;64-byte target is read and parsed (lines 640-645), otherwise downloaded bytes are written there (lines 665-671). The same unchecked identifier reaches `ensure_obj_model` from remote LCSC metadata through `calibrate_step_model` (lcsc/mod.rs:30) and generator.rs:122.

**影响**

A crafted `modelUuid` payload (or tampered LCSC metadata) can read or overwrite arbitrary `*.obj` files outside `%APPDATA%\boomflow\lcsc-cache`, with bytes from the remote model host, and can shape the upstream URL path.

**建议**

Validate identifiers centrally with `^[A-Za-z0-9_-]{1,64}$` inside `ensure_obj_model`/`ensure_step_model`, reject separators and absolute paths, verify the canonical joined path stays under `cache_dir`, and URL-encode the URL segment.

**核实备注**

modelUuid from the payload (lcsc_cmds.rs:285) and step.uuid parsed from LCSC metadata with only trim() (parser_std.rs:1814) are never validated before client.rs:639 `cache_dir.join(format!("{model_uuid}.obj"))` and the URL at line 648; an existing &gt;64-byte file at a `..\` or absolute path is returned and parsed without any network call, and downloaded bytes are written to that joined path (write is bounded to `.obj`/`.step` extensions, existing parent directories, and a successful remote fetch). The same unchecked uuid reaches ensure_step_model via calibrate_step_model (mod.rs:35) and generator.rs:122.

---


### F109 · Medium · robustness

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Non-atomic registry write plus silent default on parse error can wipe all custom skills
- 位置：[`Frontend/src-tauri/src/custom_skill.rs:824`](../../Frontend/src-tauri/src/custom_skill.rs#L824) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src-tauri/src/custom_skill.rs#L824)
- 分类：robustness ｜ 区域：rust-silk-custom
- 核实状态：已对抗核实 · CONFIRMED

**证据**

`read_registry` returns `serde_json::from_str(&amp;raw).unwrap_or_default()` (824) on any read/parse failure, and `write_registry` writes `fs::write(&amp;path, content)` (837) directly over registry.json with no temp-file+rename.

**影响**

With `panic = "abort"` in the release profile, a crash, forced exit or power loss during any registry write can leave registry.json truncated; the next list returns an empty skill list and refresh_outdated_entries or the next import/update writes that empty registry over the file, permanently dropping every imported skill from the UI (directories stay orphaned on disk). A single JSON syntax error has the same effect.

**建议**

Write to a sibling temp file, sync, then atomically rename over registry.json while keeping a .bak; on parse failure surface an error or recover from backup rather than defaulting to an empty registry that is then persisted.

**核实备注**

read_registry silently returns an empty CustomSkillRegistry on any read/parse failure (custom_skill.rs:814-825) and write_registry overwrites registry.json in place via fs::write with no temp+rename or backup (827-845). After a crash/power loss or transient read error leaves the file corrupt, the next custom_skill_import/import_demo (3220-3222) writes a registry containing only the new entry, permanently dropping all prior skills from the registry (refresh_outdated_entries does not write an empty list and update_meta errors NOT_FOUND, so those two sub-claims in the finding are slightly off, but the data-loss path stands).

---


### F108 · Medium · concurrency

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Registry.json read-modify-write is unlocked across commands, so concurrent commands lose updates
- 位置：[`Frontend/src-tauri/src/custom_skill.rs:3841`](../../Frontend/src-tauri/src/custom_skill.rs#L3841) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src-tauri/src/custom_skill.rs#L3841)
- 分类：concurrency ｜ 区域：rust-silk-custom
- 核实状态：已对抗核实 · CONFIRMED

**证据**

Each mutating command takes its own snapshot from read_registry and writes the entire file back later: launch reads at 3607 and after the up-to-45 s Allegro call runs `let _ = write_registry(&amp;app, &amp;registry)` (3839-3842); import (3220-3222), delete (3457-3462), update_meta (3475, 3521-3522) and list/refresh (3331, 3341-3344) do the same. `skill_lifecycle_lock` guards only launch/cleanup and is not shared with these paths.

**影响**

An import, delete or update_meta completing while a launch is in flight is overwritten by launch's stale snapshot: a newly imported skill vanishes from registry.json (its directory remains but is unreachable in the UI), or a deleted/edited entry is resurrected.

**建议**

Guard every registry read-modify-write (including refresh_outdated_entries' write-back) with one shared registry mutex also held by launch, and propagate write errors instead of discarding them with `let _ =`.

**核实备注**

custom_skill_launch holds skill_lifecycle_lock across the up-to-45s Allegro call and uses a registry snapshot read at custom_skill.rs:3607, writing it back only when registry_dirty (3839-3842), while import (3220-3222), delete (3457-3461), update_meta (3475/3522) and refresh_outdated_entries (3331) do unlocked read-modify-write. Because launch is async on spawn_blocking and the sync commands run concurrently (e.g. after leaving the tool mid-launch, remount resets `working` and lets the user import/delete/edit), registry_dirty launches (newly discovered commands or saved-password change) can clobber those edits with the stale snapshot; errors are also discarded via `let _ =`.

---


### F169 · Medium · concurrency

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Shared _runtime sweep can delete in-flight request files (sync/snapshot) while other dispatch/launch tasks are running
- 位置：[`Frontend/src-tauri/src/custom_skill.rs:3926`](../../Frontend/src-tauri/src/custom_skill.rs#L3926) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src-tauri/src/custom_skill.rs#L3926)
- 分类：concurrency ｜ 区域：skill-bridge-core
- 核实状态：已对抗核实 · CONFIRMED

**证据**

sweep_runtime_temp_files (custom_skill.rs:2952-2965) deletes every file in _runtime. It is called from custom_skill_dispatch_event (3922-3927) whenever a response shows no open forms, from custom_skill_close_form (3958-3964), and from cleanup_allegro_session_best_effort (2998). Only custom_skill_launch (3605) and cleanup (2968) hold skill_lifecycle_lock; dispatch/close do not. Concurrent tasks write sync_&lt;uuid&gt;.il, snap_evt_&lt;uuid&gt;.json and snap_launch_&lt;uuid&gt;.json into the same directory (3740, 3873-3876) before awaiting the Go bridge queue. boomflow_vf_dispatch silently skips a missing sync file (skill_host.il:1983-1985) and a deleted snapshot makes parse_host_snapshot fail with CUSTOM_SKILL_NO_SNAPSHOT (2778-2783). The rejected cleanup call from the whitelist bug returns immediately, widening the window.

**影响**

A completion/cleanup sweep can delete a queued request's sync file so the callback runs with stale field values yet reports success, or delete another request's snapshot causing spurious launch/dispatch failures. Race likelihood increases with slow Allegro commands.

**建议**

Serialize dispatch, close and cleanup RPCs with skill_lifecycle_lock (and avoid double sweeps); delete only files owned by the finished request or older than a grace period; make boomflow_vf_dispatch return an explicit error when the sync file cannot be loaded instead of silently skipping it.

**核实备注**

Confirmed: sweep_runtime_temp_files deletes every file in _runtime (custom_skill.rs:2952-2965) and is called from dispatch/close/cleanup, none of which take skill_lifecycle_lock (only launch and cleanup do). On leaving the skill page, cleanup's queued RPC only waits SKILL_CLEANUP_TIMEOUT_MS (5s); the bridge timer expires queued requests at deadline (Native/cadence_bridge_server/main.go:685,821-847), cleanup ignores the error (`let _ = bridge::allegro_expression`) and sweeps anyway (2998), which can delete a still-queued dispatch's sync_*.il or a snapshot/.form_N.txt; skill_host.il:1983-1985 silently skips a missing sync file and parse_host_snapshot fails with CUSTOM_SKILL_NO_SNAPSHOT (2778-2783). Frontend busy-flag gating reduces double dispatch but does not gate cleanup.

---


### F143 · Medium · robustness

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Design QA waiver store is written non-atomically and any read/parse error silently resets all boards' waivers
- 位置：[`Frontend/src-tauri/src/design_qa.rs:562`](../../Frontend/src-tauri/src/design_qa.rs#L562) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src-tauri/src/design_qa.rs#L562)
- 分类：robustness ｜ 区域：rust-design-qa-ibom-env (Design QA backend, iBOM backend, ENV shortcut backend)
- 核实状态：已对抗核实 · CONFIRMED
- 备注：审查员原报严重度 `high`，核实员下调为 `medium`。

**证据**

`read_waiver_store` returns an empty store on any read or JSON error: `fs::read_to_string(&amp;path).ok().and_then(|raw| serde_json::from_str::&lt;WaiverStoreFile&gt;(&amp;raw).ok()).unwrap_or_default()` (design_qa.rs:562-573). `save_waivers` then does `let mut store = read_waiver_store(app); ... fs::write(&amp;path, body)` (585-611) with no mutex, temp file, rename, or backup.

**影响**

If `design_qa_waivers.json` is truncated by a crash/power loss during `fs::write`, is transiently unreadable (AV/backup lock), or contains a manual-edit JSON syntax error, reads silently return zero waivers. The next waive/unwaive on any board starts from that empty store and writes a file containing only that board's key, permanently erasing the waiver lists for every other board; two overlapping saves also lose one update.

**建议**

Serialize waiver writes (a Mutex in DesignQaState), write to a temp file and `fs::rename`, and do not treat parse/read failures as an empty store: return an error or quarantine/back up the corrupt file and refuse to overwrite until resolved. Make `load_waivers` report read errors instead of returning infallibly.

**核实备注**

Confirmed: read_waiver_store (design_qa.rs:562-573) maps any read/JSON error to an empty store, and save_waivers (585-616) does an unguarded read-modify-write with plain fs::write and no mutex/temp-file/rename (each Tauri command runs in spawn_blocking and the frontend does not await saves). A crash-truncated, transiently locked, or manually malformed design_qa_waivers.json therefore silently drops all boards' waivers on the next save for any board. Severity corrected to medium: genuine data loss, but limited to non-critical waiver records and requires corruption or a race to trigger.

---


### F197 · Medium · robustness

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Waiver store is a lock-free non-atomic read-modify-write that silently resets to empty on a corrupt file
- 位置：[`Frontend/src-tauri/src/design_qa.rs:605`](../../Frontend/src-tauri/src/design_qa.rs#L605) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src-tauri/src/design_qa.rs#L605)
- 分类：robustness ｜ 区域：skill-design-qa (28-rule QA engine: Cadence/allegro/tools/design_qa.il + Rust orchestrator design_qa.rs + React Design QA view)
- 核实状态：已对抗核实 · CONFIRMED

**证据**

`Frontend/src-tauri/src/design_qa.rs:562-573`: `read_waiver_store` does `fs::read_to_string(&amp;path).ok().and_then(|raw| serde_json::from_str::&lt;WaiverStoreFile&gt;(&amp;raw).ok()).unwrap_or_default()` — any read or parse failure is swallowed as an empty store. `save_waivers` (585-616) performs an unsynchronized read-modify-write of the single `&lt;appData&gt;/design_qa_waivers.json` map and writes it with `fs::write(&amp;path, body)` (605), i.e. truncate-then-write, no temp file + rename, no mutex. Commands are dispatched through `run_blocking_command` (allegro_qa_cmds.rs:75-88), so two rapid waive/unwaive calls can run concurrently; `normalize_board_key` (618-625) keys boards only by trimmed lowercase design name, not path.

**影响**

A crash/disk-full during `fs::write` leaves a truncated JSON file; the next load silently returns zero waivers for every board, and the next save overwrites the file with only the current board's list — permanent loss of all boards' waivers. Concurrent saves can complete out of order so an older snapshot overwrites a newer one (lost waiver), or one board's update is lost in the whole-map read-modify-write. Two different boards sharing a file name share/overwrite waivers.

**建议**

Guard the store with a `Mutex` in `DesignQaState` (serialize load/save), write atomically to a temp file in the same directory then `fs::rename`, propagate parse errors instead of `unwrap_or_default` (or back up/rename corrupt files), and key boards by full design path or hash (migrating existing name keys).

**核实备注**

Confirmed: read_waiver_store (design_qa.rs:562-573) swallows read/parse errors as an empty store, and save_waivers (585-616) does an unsynchronized whole-file read-modify-write with plain fs::write (truncate + write, no temp/rename). Both commands run via run_blocking_command/spawn_blocking (allegro_qa_cmds.rs:75-88) and the frontend fires waive/unwaive saves without awaiting or disabling (design-qa-view.tsx:399-435, qa-issue-table.tsx:308), so overlapping saves can lose updates or read a truncated file and then overwrite all boards with only the current board; normalize_board_key (618-625) uses only the lowercased design name although ctx.design_path is available.

---


### F146 · Medium · concurrency

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：DesignQaState shares one cancel flag across runs and allows overlapping scans, clobbering cancellation and Allegro state
- 位置：[`Frontend/src-tauri/src/design_qa.rs:682`](../../Frontend/src-tauri/src/design_qa.rs#L682) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src-tauri/src/design_qa.rs#L682)
- 分类：concurrency ｜ 区域：rust-design-qa-ibom-env (Design QA backend, iBOM backend, ENV shortcut backend)
- 核实状态：已对抗核实 · CONFIRMED

**证据**

`DesignQaState` has a single `cancel_flag: Arc&lt;AtomicBool&gt;`, `last_report`, and `overlay_registered` (design_qa.rs:471-475). `run_rules` calls `state.reset_cancel()` unconditionally (684) and polls `state.is_cancelled()` only at the top of each rule iteration (733); `design_qa_cancel` merely stores `true` (allegro_qa_cmds.rs:31-35). There is no busy/running guard.

**影响**

A second `design_qa_run` (other window, retry, programmatic call) resets the first run's cancel request, interleaves `boomflow_QA_RunRule` RPCs that each save/restore Allegro visibility and find filters (design_qa.il:2780-2786), and overwrites `last_report`. A cancel issued while a rule is executing cannot take effect until that rule's RPC returns (up to the 120 s timeout per rule), and is silently lost if another run starts.

**建议**

Add a run lock / running flag (try-lock and return e.g. DESIGN_QA_BUSY) and a per-run cancel token or generation counter so one run cannot reset another's cancellation; consider shorter per-rule time slices or documenting cancel latency.

**核实备注**

Confirmed: DesignQaState has a single cancel_flag and run_rules unconditionally calls reset_cancel() (design_qa.rs:684) with no running/busy guard, while design-qa-view.tsx has no unmount cancel and resets its local running state when the view is left and reopened, so a second scan can overlap the first, cancel the first's cancellation request, and last-writer-wins last_report (used by export_report at 1089). Cancellation is only polled at rule boundaries (733), so an in-flight rule RPC (120s timeout) cannot be interrupted; the Allegro visibility/filter save-restore is serialized by the bridge queue, so that sub-claim is weaker.

---


### F144 · Medium · robustness

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：ENV edits are committed to disk before live sync; sync failure returns Err with file and Allegro diverged and unrecoverable by retry
- 位置：[`Frontend/src-tauri/src/env_shortcut.rs:2116`](../../Frontend/src-tauri/src/env_shortcut.rs#L2116) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src-tauri/src/env_shortcut.rs#L2116)
- 分类：robustness ｜ 区域：rust-design-qa-ibom-env (Design QA backend, iBOM backend, ENV shortcut backend)
- 核实状态：已对抗核实 · CONFIRMED

**证据**

`env_shortcut_toggle_entry` writes `write_env_bytes_safely(&amp;app, &amp;env_path, &amp;next_bytes, true)?;` (env_shortcut.rs:2109) and then propagates `sync_result = Some(apply_live_ops(&amp;app, &amp;ops)?);` (2113-2118). The same write-then-sync-then-? order is used by `delete_entry` (2191-2200), `apply_template` (2492-2501), `save_raw` (2638-2647) and `fix_source_telenv` (2335-2362); only `save_entry` reconciles the effective map against live bindings (1975-2008).

**影响**

If the bridge RPC or temp-file exchange in `apply_live_ops` fails/times out (15 s), the command returns an error even though pcbenv/env was already modified and the frontend keeps its stale snapshot. Retrying the same toggle/template/raw save parses the already-updated file, so `compute_live_diff_ops(before, after)` is empty and the live Allegro session never receives the change (delete surfaces LINE_NOT_FOUND after refresh). Until the user runs Sync All Live, live shortcuts and the env file disagree.

**建议**

Return the new snapshot with `live_sync_failed`/errors on sync failure (or roll back the file write), and/or always reconcile the effective file map against `live_before.bindings` like `save_entry` (1975-2008) instead of relying only on before/after diff.

**核实备注**

Confirmed: env_shortcut_toggle_entry writes the env file at env_shortcut.rs:2109 then propagates apply_live_ops(...)? at 2116, and delete (2191-2198), apply_template (2492-2499), save_raw (2638-2645) and fix_source_telenv (2335-2360) use the same write-then-sync order while the frontend keeps its stale snapshot on error (env-shortcut-view.tsx:392-396). Retrying the same toggle/template/raw save parses the already-updated file, so compute_live_diff_ops (1441-1486) is empty and returns success without pushing anything to Allegro; only save_entry (1975-2008), Sync All Live, and undo reconcile. fix_source_telenv re-sends all effective shortcuts, so its retry can recover.

---


### F101 · Medium · performance

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：External search batch path is serial with per-request 15s timeout and uncapped limit
- 位置：[`Frontend/src-tauri/src/external_search.rs:327`](../../Frontend/src-tauri/src/external_search.rs#L327) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src-tauri/src/external_search.rs#L327)
- 分类：performance ｜ 区域：rust-system-install-ota
- 核实状态：已对抗核实 · CONFIRMED

**证据**

`search_external` accepts `limit` and `sources` from the IPC payload (external_search.rs:63-121); commands/lcsc_cmds.rs:199-203 casts `payload.limit` with `as usize` and no upper bound, and `sources` are neither deduplicated nor validated. For a batch LCSC-code query, `search_szlcsc` loops `for code in codes.into_iter().take(limit.max(20))` (325-327) and per code does up to two blocking HTTPS calls (`search_pro_lceda` then `search_pro_lceda_devices`, 328-335), each with DEFAULT_TIMEOUT_SECS = 15 (53, client builder 659-662). The frontend sends limit 20 (search-flow.tsx:170) and the command runs in spawn_blocking without cancellation; results are only trimmed after collection (`take(max_results * 2)`, line 114).

**影响**

Pasting a list of LCSC C-codes (an explicitly supported feature) triggers 40+ sequential requests (up to 200+ if IPC limit is large); on a slow or flaky network the search blocks for many minutes with no progress/cancel path and hammers upstream APIs, while a malicious/erroneous payload limit can make memory/response size grow without bound.

**建议**

Clamp limit to a small max (e.g. 1..=100) and cap batch codes (e.g. 20), dedupe sources, add an overall deadline with partial-result return, and optionally parallelize the per-code lookups with a bounded concurrency (e.g. 4).

**核实备注**

Verified: `search_szlcsc` (external_search.rs:325-357) iterates batch codes serially and each code calls `search_pro_lceda` then optionally `search_pro_lceda_devices`; those use blocking clients with DEFAULT_TIMEOUT_SECS=18 (lcsc/client.rs:16,90-104), not 15, and each call tries direct then proxy (up to ~36s per endpoint), so worst-case latency is even worse than claimed. `search_external` runs in spawn_blocking with no overall deadline/cancel (util.rs:94-108), and lcsc_cmds.rs:199-212 passes `limit` and `sources` through unbounded/unduplicated; frontend sends limit=20 (search-flow.tsx:170). Duplicate `sources` only cause redundant parallel requests, minor.

---


### F139 · Medium · bug

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Orphan-pad completeness counts failed loads as indexed, flagging pads used by failed footprints as orphans
- 位置：[`Frontend/src-tauri/src/footprint_hub.rs:1461`](../../Frontend/src-tauri/src/footprint_hub.rs#L1461) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src-tauri/src/footprint_hub.rs#L1461)
- 分类：bug ｜ 区域：rust-footprint-hub
- 核实状态：已对抗核实 · CONFIRMED

**证据**

Cached entries created by `record_load_error` (2360-2409, empty `padstacks`) still set `item.indexed = true; item.load_error = meta.load_error.clone()` (1371-1375), and `summary.indexed += 1` counts them (1414-1416). `referenced_pads` is filled only from cached `meta.padstacks` (1386-1392), then `summary.orphan_pads_complete = summary.total &gt; 0 &amp;&amp; summary.indexed == summary.total;` (1461) and `orphan_pads` is user pads minus `referenced_pads` (1462-1468).

**影响**

After indexing a library where any footprint failed to load (missing pad, locked file, transient Allegro/license error), `indexed == total` so `orphanPadsComplete` becomes true and audit-panel.tsx:162 drops the 'partial index' caveat. Every `.pad` referenced only by the failed footprint is listed as an unreferenced orphan, misleading users (or cleanup scripts) into believing needed padstacks are unused.

**建议**

Track successful indexes separately (`indexed &amp;&amp; load_error.is_none()`), set `orphan_pads_complete` only when all items were successfully indexed (or keep it false whenever any entry has `load_error`), and consider retrying cached load errors when the user requests re-index.

**核实备注**

Verified: `record_load_error` stores an entry with empty `padstacks` and `load_error: Some(..)` (footprint_hub.rs:2360-2409); during scan that cached entry sets `item.indexed = true` and copies `load_error` (1371-1375), `summary.indexed` counts it (1414-1416), and `orphan_pads_complete` is just `indexed == total` (1461), so no `referenced_pads` are contributed while indexed counts as complete. `audit-panel.tsx:162` then hides the partial-index caveat, and a non-force re-index skips the item because `item.indexed` is true (footprint_hub.rs:4165).

---


### F140 · Medium · robustness

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Non-ASCII and control characters in footprint text corrupt export JSON, batch receipts, and SPB 16.6 SKILL scripts
- 位置：[`Frontend/src-tauri/src/footprint_hub.rs:2417`](../../Frontend/src-tauri/src/footprint_hub.rs#L2417) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src-tauri/src/footprint_hub.rs#L2417)
- 分类：robustness ｜ 区域：rust-footprint-hub
- 核实状态：已对抗核实 · CONFIRMED

**证据**

SKILL `bfh_jsonEsc` (2417-2433) escapes only `\\`, `"`, `\r`, `\n`, `\t`; other bytes &lt;0x20 are emitted raw (invalid JSON) and bytes &gt;=0x80 are written verbatim. Rust reads export JSON with `fs::read_to_string` (2345) and receipts with `fs::read_to_string` (3228), both failing on non-UTF-8 (e.g. GBK text on Chinese Windows/SPB 16.6). `parse_receipt_lines` returns an empty map on read error (3228-3230), so `ingest_receipt_map` (3780-3789) treats every target in the chunk as 'no result', and the warm-worker tier (3866-3884) mistakes it for a broken worker, kills it, and reruns the chunk one-shot. Independently, generated `.il` scripts embed user text raw via `to_skill_literal` (5089-5092, 4818, 4831), producing non-ASCII files that SPB 16.6's SKILL reader rejects (comments at 3080-3082 explicitly call this out).

**影响**

One `.dra` containing non-UTF-8 legacy text or a control character can make a whole export chunk fail without per-file diagnostics (and waste a full worker restart/retry); a single detail JSON with such a character fails `DETAIL_PARSE_FAILED`. On SPB 16.6, editing/normalizing text that contains Chinese or symbol characters (e.g. `µ`, `Ω`, Chinese notes) makes the generated script fail to load; on non-UTF-8 systems even merely indexing footprints with such text fails.

**建议**

Escape all control characters and encode non-ASCII code points (`\uXXXX` or SKILL escapes) in `bfh_jsonEsc` and in SKILL string construction; read receipt/detail files with `fs::read` + lossy UTF-8 (or per-line byte decoding) and report per-file errors; pass free text out-of-band (temp file read by SKILL) when non-ASCII is possible. Add fixtures with GBK/Unicode/control-char text.

**核实备注**

Verified: `bfh_jsonEsc` (footprint_hub.rs:2417-2433) handles only backslash, quote, \r (strips it), \n and \t; other control chars and bytes &gt;=0x80 are written raw, and `fs::read_to_string` at 2345 and 3228 rejects non-UTF-8, yielding an empty receipt map that kills the warm worker and reruns the chunk one-shot (3864-3884) and fails every target without per-file error recording (3780-3789). `bridge::to_skill_literal` (bridge.rs:1075-1080) embeds non-ASCII and backslash user text raw into `.il` scripts despite the comment at footprint_hub.rs:3080-3082 stating SPB 16.6 SKILL rejects non-ASCII bytes.

---


### F136 · Medium · bug

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Backups of `.pad`/`.ssm` are written with a `.dra` extension, collide by stem+second, and some backup failures are ignored
- 位置：[`Frontend/src-tauri/src/footprint_hub.rs:3057`](../../Frontend/src-tauri/src/footprint_hub.rs#L3057) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src-tauri/src/footprint_hub.rs#L3057)
- 分类：bug ｜ 区域：rust-footprint-hub
- 核实状态：已对抗核实 · CONFIRMED

**证据**

`make_backup_copy` always builds `let dst = backup_dir.join(format!("{stem}_{ts}.dra"));` (3037-3065) with `ts` in whole seconds (`as_secs()`), regardless of source extension. It is called for `.ssm` (`save_pad` 7502), `.pad` (7516) and `.dra` (7550). If `X.dra` and `X.pad` (or an `.ssm` with the same stem) share a parent directory and are backed up within one second during a single save, both target `.boomflow_backup/X_&lt;ts&gt;.dra`; the `.dra` backup written at 7550 overwrites the `.pad` backup from 7516. Separately, 7502 and 7550 discard the result (`let _ = make_backup_copy(...)`) so the save proceeds with no backup on copy failure, while 7516 propagates the error.

**影响**

The pre-edit `.pad` backup is either misnamed (cannot be restored as `.pad` without renaming) or destroyed by the same-second `.dra` backup; repeated edits in the same second overwrite the previous backup. A backup copy failure while refreshing `.dra`/writing derived `.ssm` in `save_pad` is silently ignored, so the command reports success even though no rollback copy exists.

**建议**

Preserve the original extension (`{stem}_{ts_millis_or_uuid}{ext}`) or use a unique timestamp/counter and create with `create_new`; propagate or explicitly report backup failures everywhere (consistently with 7516), and add a test covering `.dra` + `.pad` with the same stem.

**核实备注**

Verified: `make_backup_copy` (footprint_hub.rs:3037-3066) always names the destination `{stem}_{epoch_secs}.dra` regardless of source extension, and is called for `.ssm` (7502), `.pad` (7516) and `.dra` (7550). With co-located `X.pad`/`X.dra` (or `X.ssm`) in one save within the same second, the `.dra` backup overwrites the `.pad`/`.ssm` backup, and `.pad`/`.ssm` backups are misnamed; results at 7502 and 7550 are discarded with `let _ =` while 7516 propagates.

---


### F138 · Medium · concurrency

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Warm-worker mutex is held across the whole job (up to 240 s), blocking app exit and shutdown
- 位置：[`Frontend/src-tauri/src/footprint_hub.rs:3835`](../../Frontend/src-tauri/src/footprint_hub.rs#L3835) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src-tauri/src/footprint_hub.rs#L3835)
- 分类：concurrency ｜ 区域：rust-footprint-hub
- 核实状态：已对抗核实 · CONFIRMED

**证据**

`run_export_chunk_headless` locks `let mut slot = hub_state.warm_worker.lock()...` (3835) and keeps the guard while calling `worker.run_job_skill(&amp;worker_il_path, Duration::from_secs(timeout_secs))` (3862-3863), where `timeout_secs = (45 + targets.len()*3).min(240)` (3819); `run_single_hub_skill_job` does the same at 6713/6740. `FootprintHubState::shutdown_worker_sync` (66-73) needs the same mutex and is called from `FootprintHubModule::on_shutdown` during `RunEvent::Exit` (runtime.rs:97-100), from `footprint_hub_shutdown_worker` (4062-4073, fired 350 ms after leaving the hub page), and from `footprint_hub_open_in_allegro` (5576, after already waiting on `allegro_lock` held for entire batches). `WarmAllegroWorker::run_job_skill` (lcsc/allegro_builder.rs:3286-3394) polls the relay/flag file with no cancellation hook.

**影响**

Closing the app while an index/export/warm job is running can freeze shutdown on the main event-loop thread for the rest of the job timeout (tens of seconds up to ~4 minutes). Leaving the page or clicking open-in-Allegro similarly blocks a background thread until the current job ends, and the job cannot be interrupted by `footprint_hub_cancel_index` once started.

**建议**

Do not hold `warm_worker` across `run_job_skill`: take the worker into a local (or use a separate job-serialization token/JobHandle) and put it back afterwards, or add a shared cancel flag/control channel so `run_job_skill` can write `QUIT`/kill the child when shutdown is requested. Make `shutdown_worker_sync` bounded and non-blocking on an active job.

**核实备注**

Verified: `run_export_chunk_headless` locks `warm_worker` at footprint_hub.rs:3835 and holds the guard across `run_job_skill` at 3862-3863 (timeout = (45 + 3*n).min(240) at 3819); `run_single_hub_skill_job` does the same at 6713/6740. `run_job_skill` (lcsc/allegro_builder.rs:3286-3394) only polls until its deadline with no cancellation hook. `shutdown_worker_sync` (footprint_hub.rs:66-73) blocks on that same mutex and is called synchronously from `RunEvent::Exit` via runtime.rs:97-100 and lib.rs:266-270 on the event loop thread, as well as from `footprint_hub_open_in_allegro` (5576, after waiting on `allegro_lock` held for whole batches at 4137).

---


### F141 · Medium · performance

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Previews are embedded in the global index and rewritten per chunk; scans reserialize everything and stale entries are never pruned
- 位置：[`Frontend/src-tauri/src/footprint_hub.rs:4279`](../../Frontend/src-tauri/src/footprint_hub.rs#L4279) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src-tauri/src/footprint_hub.rs#L4279)
- 分类：performance ｜ 区域：rust-footprint-hub
- 核实状态：已对抗核实 · CONFIRMED

**证据**

Every `CachedFootprintMeta` stores `preview: Option&lt;FootprintPreview&gt;` (662), built by `summarize_detail_json` (2304-2312) with `preview_pad_geoms` and `preview_filled_etch` uncapped (only pads/insts/holes are capped at `MAX_PREVIEW_PADS=400`, lines 37-38). `write_cache_index` (774-787) serializes and clones the entire `CachedIndexFile`; `index_batch` calls it after every chunk (`write_cache_index(&amp;cache_dir, &amp;cache)` at 4279), and `read_cache_index` clones the full cache on each call (735-740). `footprint_hub_scan` (4083-4097) re-walks directories and returns all items with previews, and the frontend calls scan after every progress chunk (Frontend/src/features/boomflow/views/footprint-hub/footprint-hub-view.tsx:588). `cache.entries` only ever receives `insert` (726, 2356, 2371); entries/detail files for deleted or renamed footprints are never removed.

**影响**

For multi-thousand-part libraries `index_v1.json` grows to many megabytes (much more with large ETCH/TOP shapes or many unique pad geometries), and indexing performs O(chunks x index size) serialization/clone + O(chunks x items x preview) IPC, causing slow indexing, UI stalls and steady disk bloat as libraries change.

**建议**

Keep the index metadata-only and store previews separately (or lazily on detail fetch), cap `pad_geoms`/`filled_etch` point counts and rings, prune `cache.entries` and orphan detail files against the current scan key set during write, avoid rewriting the full index on every chunk (or write only changed entries/incremental log), and have scan return deltas rather than all previews.

**核实备注**

All mechanics verified: CachedFootprintMeta stores preview (footprint_hub.rs:662) built by summarize_detail_json (2304-2312); write_cache_index serializes and clones the whole index (774-787) and is invoked after every batch chunk (4279); read_cache_index clones the cached index on memory hit (738) and build_scan_result clones every preview into each item (1408); cache.entries only ever receives inserts (726/2356/2371) and detail files are never pruned; the frontend calls full footprintHubScan on every chunk event (footprint-hub-view.tsx:582-594). Minor overstatement: filled_etch is capped at 32 shapes (2032) and lines at 420, but pad_geoms count and per-ring point counts are uncapped, so the index bloat/rewrite/IPC claims hold.

---


### F142 · Medium · bug

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Batch normalize `center_ref_des`/`center_value` resets every centered text object's rotation to 0°
- 位置：[`Frontend/src-tauri/src/footprint_hub.rs:4857`](../../Frontend/src-tauri/src/footprint_hub.rs#L4857) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src-tauri/src/footprint_hub.rs#L4857)
- 分类：bug ｜ 区域：rust-footprint-hub
- 核实状态：已对抗核实 · CONFIRMED

**证据**

The center block emits `when(bfh_replaceTextObj(tObj tObj-&gt;text list(0.0 0.0) 0.0 "center" tObj-&gt;isMirrored tObj-&gt;textBlock) ...)` (4856-4858). `bfh_replaceTextObj` is declared `(txtObj newText newXy newRot newJust newMir newTb @optional newLayer)` (2958) and builds `make_axlTextOrientation(?rotation float(or(newRot 0.0)) ...)` before creating a new text and deleting the old one (2964-2973). The 4th argument is therefore the rotation, hard-coded to `0.0`, whereas the text-block branch correctly passes `tObj-&gt;rotation` (4831).

**影响**

Running batch normalize with centering enabled silently rotates every existing 90°/custom-angle REF DES and COMPONENT VALUE text on silkscreen/assembly layers to horizontal, altering silkscreen/assembly drawings even though the user only asked to center them; the only recovery is the `.boomflow_backup` copy.

**建议**

Pass `tObj-&gt;rotation` instead of `0.0` in the center branch (matching 4831), and add a regression check that centering preserves rotation/justification-independent attributes.

**核实备注**

The center branch passes `0.0` in the 4th positional slot (newRot) of `bfh_replaceTextObj(txtObj newText newXy newRot newJust newMir newTb)` (footprint_hub.rs:2958-2976, call at 4857), which builds `make_axlTextOrientation(?rotation float(or(newRot 0.0)) ...)` and then deletes the old text. The text-block branch (4831) and live text-edit branch (5134) both pass the real rotation, and the UI only promises centering to (0,0) (edit-batch-panel.tsx:1320-1325), so centering silently flattens rotated REF DES / COMPONENT VALUE text to 0 degrees.

---


### F137 · Medium · bug

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Derived `.ssm` names truncate to 24 chars, so long pad names collide and overwrite another pad's shape symbol
- 位置：[`Frontend/src-tauri/src/footprint_hub.rs:5989`](../../Frontend/src-tauri/src/footprint_hub.rs#L5989) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src-tauri/src/footprint_hub.rs#L5989)
- 分类：bug ｜ 区域：rust-footprint-hub
- 核实状态：已对抗核实 · CONFIRMED

**证据**

`sanitize_derived_ssm_name` truncates the cleaned pad name: `let max_base = 24usize.saturating_sub(suffix.len()).max(4); if clean.len() &gt; max_base { clean.truncate(max_base); ... } format!("{clean}{suffix}")` (5971-5995). `prepare_derived_ssm_tasks` uses it with suffixes `_cu`, `_sm`, `_smb`, `_pm`, `_pmb`, `_ap` (7067-7172), and `footprint_hub_save_pad` copies each staged `.ssm` unconditionally to `ssm_out_dir/{ssm_name}.ssm` (7490-7512). Two long descriptive names sharing the first 21 chars (very common for imported names such as `SMD_0603_1608Metric_Pad0.98x0.95mm_HandSolder` and `...Pad1.00x0.95mm...`) both derive `smd_0603_1608metric_p_sm`.

**影响**

Saving the second pad overwrites the shape symbol still referenced by the first saved pad (its `.pad`/`?figure` name points to the same `.ssm`). Both footprints now use the wrong mask/paste/anti-pad geometry, silently corrupting an earlier asset in a shared shape directory.

**建议**

Make derived names collision-resistant by appending a short hash of the full target name (e.g. 6-8 hex chars from sha256) while staying within the 24-char limit, and refuse to overwrite an existing `.ssm` that was not generated from the same full target name; add a test with two long names sharing a prefix.

**核实备注**

sanitize_derived_ssm_name truncates the cleaned name to 24 - suffix.len() (20-21 chars for the suffixes used at footprint_hub.rs:7067-7173) with no hash or collision check; target_name has no length limit (7332-7349); footprint_hub_save_pad copies each staged .ssm unconditionally to ssm_out_dir/{ssm_name}.ssm (7500-7512) while the .pad stores only `?figure "{shape_name}"`. Two long pad names sharing the first ~20 normalized chars derive the same `*_sm`/`*_pmb` name, so saving the second overwrites the .ssm still referenced by the first .pad (the backup at 7501-7503 is not restored).

---


### F210 · Medium · test-gap

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：ibom.rs has no unit tests for SKILL-literal, receipt, cache and runner-template protocol logic
- 位置：[`Frontend/src-tauri/src/ibom.rs:434`](../../Frontend/src-tauri/src/ibom.rs#L434) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src-tauri/src/ibom.rs#L434)
- 分类：test-gap ｜ 区域：skill-ibom
- 核实状态：已对抗核实 · CONFIRMED

**证据**

Frontend/src-tauri/src/ibom.rs has no `#[cfg(test)]` module (0 matches), while sibling modules do (quick_export.rs:2, silk.rs:1, footprint_hub.rs:1, custom_skill.rs:2). Untested protocol logic includes `parse_receipt_file` (ibom.rs:434-446, splits tabs after `fs::read_to_string`, so a non-UTF-8 receipt from a 16.6/GBK design name returns Err -&gt; `None` and silently skips ERR detection), `cache_file_path` (223-246), `parse_ibom_json_file` (409-432), `is_probably_ibom_json` (312-322), and the generated SKILL expression/runner templates (596-602, 802-824) including the v0.3.15 pure-ASCII requirement.

**影响**

Regressions in SKILL literal quoting, 16.6 ASCII constraints, receipt parsing and cache invalidation are caught only by manual testing on a real Allegro install; the dropped-ERR-on-non-UTF-8-receipt path can mask the true Allegro error behind `IBOM_OUTPUT_MISSING` or a JSON parse error.

**建议**

Add unit tests for receipt parsing (CRLF, invalid UTF-8/GBK bytes, embedded tabs), cache key stability and option sensitivity, JSON validation, and assert that all generated SKILL expressions/runner scripts are pure ASCII and balanced for Chinese/quote/backslash metadata. Read the receipt as bytes with lossy decoding so `ERR` lines are never lost.

**核实备注**

ibom.rs has zero `#[cfg(test)]`/`#[test]` items while sibling modules (quick_export.rs, silk.rs, footprint_hub.rs, custom_skill.rs) have them, and parse_receipt_file (ibom.rs:434-446) uses fs::read_to_string, returning None on invalid UTF-8 so callers (610-629, 857-882) skip ERR detection and surface IBOM_OUTPUT_MISSING/parse errors instead. No ASCII/balance assertions exist for the generated SKILL expression/runner templates (596-602, 802-824), and to_skill_literal (bridge.rs:1075-1080) does not escape non-ASCII, so a Chinese title/revision/company flows straight into the Allegro 16.6 script; only the exact runtime receipt encoding (GBK vs UTF-8) is external to the code.

---


### F98 · Medium · robustness

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Non-UTF-8 allegro.ilinit breaks bridge install, diagnostics and uninstall cleanup
- 位置：[`Frontend/src-tauri/src/install.rs:356`](../../Frontend/src-tauri/src/install.rs#L356) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src-tauri/src/install.rs#L356)
- 分类：robustness ｜ 区域：rust-system-install-ota
- 核实状态：已对抗核实 · CONFIRMED

**证据**

`upsert_boomflow_ilinit` reads the target with `fs::read_to_string(&amp;target_path)` and maps any error to ILINIT_READ_FAILED (install.rs:355-362). The same UTF-8-only read is used by `check_allegro_bridge_configured` (669-678), `check_capture_bridge_configured` (727-730), `remove_boomflow_from_ilinit` (912-915, where the error silently returns false), and `remove_capture_autoload_script` (961). On Chinese Windows, Cadence user ilinit/tcl files are commonly ANSI/GBK (or contain GBK-encoded paths/comments).

**影响**

With a GBK-encoded allegro.ilinit, run_install warns 'Allegro: Cannot read allegro.ilinit' and leaves that Cadence version unconfigured; diagnose reports 'Cannot read'; and --uninstall-cleanup silently leaves the stale `load(.../boomflow_bridge.il)` line behind, so Capture/Allegro later error on startup or reference a removed path after uninstall or move. Writing UTF-8 back into an ANSI file would likewise corrupt existing non-ASCII content if decoding were loosened without encoding preservation.

**建议**

Decode with fallback (UTF-8/BOM, then GB18030/Windows ANSI via encoding detection), remember the detected encoding, and write the result back in that encoding (line endings already preserved). In remove_*, operate on a lossy/byte-level matching path so cleanup still works for non-UTF-8 files. Add GBK fixture tests for upsert/check/remove.

**核实备注**

upsert_boomflow_ilinit (install.rs:356), check_allegro_bridge_configured (670), check_capture_bridge_configured (727), remove_boomflow_from_ilinit (913) and remove_capture_autoload_script (961) all use UTF-8-only fs::read_to_string. A GBK/ANSI allegro.ilinit therefore produces ILINIT_READ_FAILED during install, 'Cannot read' in diagnostics, and a silent `false` during uninstall cleanup (which then deletes the hook manifest at 1065), leaving stale `load(...)` lines behind. The repo already implements CP_ACP/GBK decode+encode helpers for Cadence files in env_shortcut.rs:290-440 and custom_skill.rs:431-530, confirming GBK user files in pcbenv are an expected scenario on Chinese Windows.

---


### F117 · Medium · robustness

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：`build_allegro_batch` runs Allegro without a timeout while holding the process-wide UI-guard lock
- 位置：[`Frontend/src-tauri/src/lcsc/allegro_builder.rs:279`](../../Frontend/src-tauri/src/lcsc/allegro_builder.rs#L279) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src-tauri/src/lcsc/allegro_builder.rs#L279)
- 分类：robustness ｜ 区域：rust-lcsc
- 核实状态：已对抗核实 · CONFIRMED

**证据**

allegro_builder.rs:253-331: both the encrypted/visible branch (line 279) and the headless branch (line 322) call `cmd.output()` directly, with no deadline or kill path. `let _ui_guard = AllegroUiStateGuard::capture(&amp;guard_pcbenv_dirs);` is created at line 251 before the run and dropped at line 332; `AllegroUiStateGuard::capture` takes the single global `ALLEGRO_UI_GUARD_LOCK` (2261, 2536). By contrast, `run_allegro_script_batch` uses `run_command_with_timeout` (lines 574/618, helper 455-526).

**影响**

If Allegro hangs (e.g. a prompt/dialog in visible encrypted-env mode, stalled license checkout, wedged compile), the generator's blocking task never returns and the global UI-guard mutex stays held; `wait_for_allegro_ui_guard` (2519), other guard captures, and warm-worker startup/jobs all block behind it. The user cannot cancel a stuck LCSC generation job.

**建议**

Route `build_allegro_batch` launches through `run_command_with_timeout` (with a configurable overall timeout, kill-on-timeout including child processes, and a bounded number of license-spec retries), drop the guard promptly on timeout, and return the standard `ALLEGRO_*` timeout diagnostic.

**核实备注**

In build_allegro_batch, both launch branches invoke cmd.output() directly (allegro_builder.rs:279 and :322) with no timeout or kill path, and execute_allegro_plan can retry multiple launch specs sequentially, each unbounded. The global AllegroUiStateGuard is held from :251 to :332, and capture (:2535-2536) locks the process-wide ALLEGRO_UI_GUARD_LOCK (:2261), so a hung Allegro blocks wait_for_allegro_ui_guard (:2519) and warm-worker start (:3061) with no cancel path, unlike run_allegro_script_batch which uses run_command_with_timeout (:455-526, calls at :574/:618).

---


### F113 · Medium · security

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Path traversal in STEP/OBJ cache paths from untrusted upstream `uuid` and IPC `modelUuid`
- 位置：[`Frontend/src-tauri/src/lcsc/client.rs:590`](../../Frontend/src-tauri/src/lcsc/client.rs#L590) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src-tauri/src/lcsc/client.rs#L590)
- 分类：security ｜ 区域：rust-lcsc
- 核实状态：已对抗核实 · PARTIAL（真实但原描述部分夸大/仅部分成立，以核实备注为准）
- 备注：审查员原报严重度 `high`，核实员下调为 `medium`。

**证据**

client.rs:590 `let step_path = cache_dir.join(format!("{step_uuid}.step"));`; client.rs:639 `let obj_path = cache_dir.join(format!("{model_uuid}.obj"));`; upstream value comes unvalidated from EasyEDA JSON: parser_std.rs:1814 `let uuid = attrs.get("uuid").and_then(Value::as_str)?.trim().to_string();` and from IPC: commands/lcsc_cmds.rs:285 `let model_uuid = string_field(&amp;payload, "modelUuid", "");` -&gt; mod.rs:73 fetch_3d_mesh. The same value is also interpolated raw into URLs at client.rs:599 `format!("{LCEDA_STEP_BASE_URL}/{step_uuid}")` and client.rs:648. Only the lcsc_code component is validated; uuid/modelUuid are not.

**影响**

A `uuid` containing `..\`, `/`, or an absolute path escapes `&lt;app_data&gt;/lcsc-cache/&lt;code&gt;/`. `ensure_step_model`/`ensure_obj_model` will treat an existing `*.step`/`*.obj` file at the traversed path as the cached model (then copy/parse it), and if the constructed URL returns valid bytes (`ISO-10303-21...` for STEP, &gt;64 bytes with `v ` for OBJ) `fs::write` overwrites that path with downloaded content (e.g., a user's existing `.step`/`.obj` CAD model). With upstream JSON compromise or a crafted `modelUuid` IPC call this is arbitrary path escape / file overwrite or read within the user's write permissions.

**建议**

Validate before any path/URL use: require UUIDs to match a strict charset (e.g. 1..=64 chars of `[A-Za-z0-9_-]`, ideally 32 hex for EasyEDA UUIDs), reject `..`, separators, drive prefixes and empty values in both `fetch_3d_mesh` (`model_uuid`) and `parse_svgnode_step`/`ensure_*`; after joining, assert the result has exactly one Normal component beyond `cache_dir` (or canonicalize and check `starts_with(cache_dir)`); URL-encode the UUID in the request.

**核实备注**

Confirmed the missing validation: `step_uuid`/`model_uuid` from upstream SVGNODE JSON (parser_std.rs:1814) and IPC (lcsc_cmds.rs:285, fed from stepModel.uuid in search-flow.tsx:451) are joined raw into cache paths and URLs (client.rs:590,599,639,648), unlike `lcsc_code` which is regex-validated (client.rs:53). Absolute/`..`/UNC paths can escape the cache dir and make `ensure_*` accept/read/copy existing local `.step`/`.obj` files (UNC also triggers SMB), but the claimed arbitrary overwrite is overstated: the URL host is fixed to modules.lceda.cn, simple traversal URLs 404, and URL-normalized `..` aliases constrain any write to `&lt;ancestor&gt;/3dmodel/&lt;uuid&gt;.obj` or `&lt;ancestor&gt;/qAxj.../&lt;uuid&gt;.step` whose parent dirs normally do not exist. Real path-traversal hardening gap, not a proven arbitrary file overwrite.

---


### F120 · Medium · security

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Tcl scripts interpolate paths without escaping in OLB build and inspection
- 位置：[`Frontend/src-tauri/src/lcsc/olb_builder.rs:373`](../../Frontend/src-tauri/src/lcsc/olb_builder.rs#L373) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src-tauri/src/lcsc/olb_builder.rs#L373)
- 分类：security ｜ 区域：rust-lcsc
- 核实状态：已对抗核实 · CONFIRMED

**证据**

olb_builder.rs:373-402 builds `load "{dll}"`, `XMATIC_XML2OLB "{xml}" "{olb}" {ow} "{log}" ""` with raw `to_tcl_path(...)` values (no `escape_tcl_quoted`). olb_builder.rs:680-699 (`list_existing_olb_packages`) similarly emits `load "{dll}"` and `set lLibName [DboTclHelper_sMakeCString "{olb}"]` raw. `to_tcl_path` only replaces `\` with `/`. `is_tcl_safe_ascii_path` (625-631) is applied only to `work_dir` (`use_staging`, line 252), not to `toolchain.db_dll`/`cadence_root`, and when work_dir is rejected the fallback uses `target_olb` directly. `find_broken_multipart_packages` (755/761) and `generate_dbo_tcl_script` (1016 etc.) do use `escape_tcl_quoted` (1329-1347).

**影响**

Paths containing Tcl metacharacters (`$`, `[`, `]`, `;`) inside double quotes undergo variable/command substitution: e.g. an output/target path or TEMP/cadence root with `[1]` or `$lib` breaks the generated Tcl (OLB build/verify errors), and a folder literally named `[exec ...]` causes Tcl to execute attacker/user-chosen commands while building the library. Trigger conditions are when `work_dir` fails the staging guard (e.g. TEMP contains `[`/`$`, non-ASCII) or `cadence_root` contains such characters.

**建议**

Use `escape_tcl_quoted(&amp;to_tcl_path(path))` for every interpolated path in the inline XMATIC script and `list_existing_olb_packages` (or pass arguments via `argv`/env instead of string interpolation), and make the staging decision/guard inspect `target_olb`, `db_dll`, and `cadence_root` as well (or always use a safe temp staging path for the working copy).

**核实备注**

Lines 373-402 and 680-699 interpolate `to_tcl_path(...)` results into double-quoted Tcl with no substitution escaping (only `\`→`/`), whereas `find_broken_multipart_packages` (755/761) and `generate_dbo_tcl_script` (1016) use `escape_tcl_quoted`; `is_tcl_safe_ascii_path` (252) only checks `work_dir`, and `choose_ascii_temp_dir` (util.rs:40-47) only checks ASCII, so a TEMP/PUBLIC/cadence_root containing `$`, `[`, `]` or `;` disables staging and leaves raw `target_olb` (267) plus raw `db_dll` in the script, causing Tcl variable/command substitution that breaks the build or executes embedded commands. Mitigation: when work_dir is safe, staged paths all live under the safe dir, so only an unsafe TEMP/PUBLIC/cadence_root triggers it. Real escaping oversight and injection/breakage vector.

---


### F129 · Medium · robustness

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：quick_export_save_ibom silently swallows ZIP-append failures and leaks .zip.tmp; paths are unscoped
- 位置：[`Frontend/src-tauri/src/quick_export.rs:875`](../../Frontend/src-tauri/src/quick_export.rs#L875) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src-tauri/src/quick_export.rs#L875)
- 分类：robustness ｜ 区域：rust-quick-export
- 核实状态：已对抗核实 · CONFIRMED

**证据**

`quick_export_save_ibom` calls `let _ = append_file_to_zip(zip_path, &amp;entry_name, payload.html.as_bytes());` (866-877) and returns success regardless. `append_file_to_zip` loads the entire existing archive with `fs::read(zip_path)` (3134), recompresses every entry, and writes `zip_path.with_extension("zip.tmp")` (3138); on any error the temp file is never removed and `fs::rename` errors are returned but discarded by the caller. `payload.asm_dir` (848) and `payload.full_zip_path` (872) are used verbatim (arbitrary directory write / arbitrary ZIP rewrite from the renderer).

**影响**

If the full archive is locked, corrupt, or huge, the iBOM HTML is written to the ASM folder but silently omitted from `*_Delivery_Full.zip` while the UI marks the iBOM step done; a stray `*.zip.tmp` remains in the output root; large archives are duplicated in memory. Any frontend-supplied path can be written/rewritten outside the export workspace.

**建议**

Propagate `append_file_to_zip` failures into the returned result/diagnostics and surface them in the UI; clean up `tmp_path` on all error paths; stream entries via `io::copy` rather than `fs::read`; canonicalize and require `asm_dir`/`full_zip_path` to reside under the run's `output_root`.

**核实备注**

Line 875 discards `append_file_to_zip`'s Result, so the command returns Ok and the frontend marks the iBOM step done even when the archive was not updated; `append_file_to_zip` (3134-3163) reads the whole existing zip, recompresses all entries, writes `*.zip.tmp` with no cleanup on any error (including a failed rename), and `asm_dir`/`full_zip_path` (848/872) are used without canonicalization or containment under `output_root`. All claimed failure modes are present in the current code.

---


### F127 · Medium · robustness

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Backup-before-export snapshots a stale on-disk .brd and the pipeline mutates the live session without rollback
- 位置：[`Frontend/src-tauri/src/quick_export.rs:1265`](../../Frontend/src-tauri/src/quick_export.rs#L1265) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src-tauri/src/quick_export.rs#L1265)
- 分类：robustness ｜ 区域：rust-quick-export
- 核实状态：已对抗核实 · CONFIRMED

**证据**

The backup copies `context.design_path` from disk with `fs::copy(&amp;src, &amp;bak_file)` into `designDir/.boomflow_backup` (1265-1294). `QuickExportContext.is_dirty` (declared 253, filled by SKILL `boomflow_QTE_GetContext` at quick_export.il:1477) is never read in quick_export.rs. When the source `.brd` is missing the step is finished as `skipped` without any warning (1292-1294). The same run then mutates in-memory state: `Step_UpdateShapes` → `axlShapeDynamicUpdate` (quick_export.il:1636), rebuild `SetGerber` → `axlDeleteObject(axlGetParam("artwork"))` (1868), `AddDrill` deletes all `NCLEGEND*` objects (1660-1679), and `PlaceFabDrawing` changes design extents (4629). `.boomflow_backup` is never pruned.

**影响**

When the board is dirty (typical before a first save), the 'backup' does not contain the current design; restoring it loses unsaved work. A failed/interrupted export leaves user artwork films deleted/replaced, NCLEGEND objects rewritten and extents changed in the Allegro session; a later Ctrl+S persists export artifacts into the user's .brd. Unsaved designs get no backup at all yet the run reports only 'skipped'.

**建议**

Check `context.is_dirty` and warn/require a save (or clearly label backup as disk-only); treat a missing source file as a warning; prune old backups (keep N); restore in-memory film/legend state on failure or avoid destructive in-session rebuilds when possible.

**核实备注**

The backup copies the on-disk `context.design_path` with `fs::copy` (1267-1271) and `is_dirty` (253; emitted at quick_export.il:1477) is never read in quick_export.rs; a missing source is reported as `skipped` with 0 warnings (1292-1294) and `.boomflow_backup` is never pruned. The same run mutates in-session state without rollback (`axlShapeDynamicUpdate` il:1636, `axlDeleteObject(axlGetParam("artwork"))` il:1868, NCLEGEND deletion il:1660-1679, `EnsureDesignExtents` il:4629) and `run_pipeline` has no restore path on failure; the preflight card (preflight-card.tsx:150) only shows a generic unsaved-edits warning but does not change the backup step reporting success on a stale snapshot.

---


### F126 · Medium · bug

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Stale outputs of previously enabled steps are verified and packed into the delivery ZIP
- 位置：[`Frontend/src-tauri/src/quick_export.rs:1950`](../../Frontend/src-tauri/src/quick_export.rs#L1950) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src-tauri/src/quick_export.rs#L1950)
- 分类：bug ｜ 区域：rust-quick-export
- 核实状态：已对抗核实 · CONFIRMED

**证据**

Subdirectories are fixed by board name (1181-1185). Only a directory whose step runs is cleaned: SKILL `boomflow_QTE_CleanDirFiles` is called per step (quick_export.il:2072 gerber, 2200 asm, 2475 smt, 2618 pdf, 2686 dxf). `verify_outputs_scoped` unconditionally scans all five dirs (1950-1956), and `create_full_delivery_zip` packs every `dir.is_dir()` (1900-1907, 3104-3107). `generate_readme` also writes into an existing `cam_dir` even when `steps.gerber` is off (1836-1841).

**影响**

With the default `useTimestampFolder=false`, run 1 with all steps followed by run 2 into the same `output_dir` with e.g. only Gerber enabled: run 2's `files` list reports old `*_ASM`, `*_SMT`, `*_PDF`, `*_DXF` artifacts as outputs, and `*_Delivery_Full.zip` silently includes previous-revision (or previous-board, if the same design name is reused) files. A user can ship mixed/stale CAD files.

**建议**

At the start of `run_pipeline`, clean or remove all managed `{pcbname}_{CAM,ASM,SMT,PDF,DXF}` directories (or scope verify/zip to the directories whose steps are enabled this run and flag pre-existing dirs).

**核实备注**

Only directories whose step runs are cleaned (quick_export.il:2072/2200/2475/2618/2686), while verify_outputs_scoped unconditionally scans all five fixed-name dirs (quick_export.rs:1950-1956) and create_full_delivery_zip packs every existing dir (1900-1907, 3104-3107). With useTimestampFolder=false (the default in quick-export-presets.ts:105), a second run with fewer steps reports previous-run files in `files` and, when Full ZIP is enabled, includes stale ASM/SMT/PDF/DXF artifacts; generate_readme also writes into a pre-existing cam_dir even when steps.gerber is off (1836-1841).

---


### F125 · Medium · bug

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Hard failures of asm/smt/pdf/dxf/ipc/fab steps still return ok=true
- 位置：[`Frontend/src-tauri/src/quick_export.rs:1994`](../../Frontend/src-tauri/src/quick_export.rs#L1994) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src-tauri/src/quick_export.rs#L1994)
- 分类：bug ｜ 区域：rust-quick-export
- 核实状态：已对抗核实 · CONFIRMED

**证据**

`overall_ok` is set to `false` only for `drill` (1372), `setGerber` (1447) and `gerber` (1519, 1536). Errors from `fabDrawing` (1402-1404), `asm` (1568-1570), `smt` (1643-1645), `pdf` (1681-1683), `fabPdf` (1738-1740), `dxf` (1778-1780) and `ipc` (1807-1809) only push a `"warning"` diagnostic and finish the step as `warning`. The final line is `let final_ok = overall_ok &amp;&amp; error_count == 0;` (1994), then `tracker.emit("finished", ... "Export complete")`.

**影响**

If a user selects e.g. only DXF or PDF, or ADT/ADB films are missing (`boomflow_QTE_Step_ExportPdf` returns `{"ok":false,...}`), `call_skill_json` returns `Err` yet `QuickExportRunResult.ok` is `true`, `errorCount` is 0 and the only signal is an amber warning count; the UI shows 'completed with warnings' and the chained iBOM runs. A requested deliverable can be completely missing while the run is reported successful.

**建议**

Set `overall_ok = false` (or record an `error` diagnostic) whenever an explicitly enabled step fails with `Err`, and reserve `warning` for non-fatal log notices; only treat optional steps as warnings if they are clearly marked optional in the payload.

**核实备注**

Only drill/setGerber/gerber set overall_ok=false and push error diagnostics (quick_export.rs:1372-1374, 1447-1449, 1519-1524, 1536-1538); hard Err branches for fabDrawing/asm/smt/pdf/fabPdf/dxf/ipc instead push a warning diagnostic and call finish_step(..., "warning", ..., 1, 0) (1402-1404, 1568-1570, 1643-1645, 1681-1683, 1738-1740, 1778-1780, 1807-1809). Consequently final_ok at 1994 stays true with errorCount 0 when an explicitly selected DXF/PDF step fails, and the frontend shows an amber warning state and still chains iBOM (quick-export-workbench.tsx:459).

---


### F124 · Medium · robustness

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：pcbenv/env guard is not crash-safe and blindly overwrites concurrent user edits
- 位置：[`Frontend/src-tauri/src/quick_export.rs:2133`](../../Frontend/src-tauri/src/quick_export.rs#L2133) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src-tauri/src/quick_export.rs#L2133)
- 分类：robustness ｜ 区域：rust-quick-export
- 核实状态：已对抗核实 · CONFIRMED
- 备注：审查员原报严重度 `high`，核实员下调为 `medium`。

**证据**

`PcbEnvAdsSdartGuard::new` snapshots the entire user `pcbenv/env` into `original_bytes` (2090-2098); `set_ads_sdart` overwrites it with `set ads_sdart = &lt;target_dir&gt;` (2121-2130), and restoration only happens in `Drop` (2133-2140): `let _ = fs::write(env_path, orig_bytes);`. Nothing registers this cleanup with `SessionScopeManager` or a `RuntimeModule::on_shutdown`, no journal is written, and `[profile.release] panic = "abort"` (Frontend/src-tauri/Cargo.toml:63) means any panic, app exit/force-kill, or crash skips `Drop`. `set_ads_sdart` also ignores a failed `fs::write` (no diagnostic).

**影响**

A crash/force-quit/panic during a multi-minute export leaves the user's global `pcbenv/env` permanently pinned to `.../boomflow_temp/boomflow_qte` or an export directory, so later manual Allegro `artwork`/`nctape` runs silently read/write there. On normal completion, `Drop` writes back the pre-run bytes, silently discarding any edits the user or `env_shortcut.rs` made to `pcbenv/env` during the export. If the env file is read-only, the override silently no-ops while the pipeline assumes `ads_sdart` is pinned.

**建议**

Persist a restore journal (`env_path` + only the replaced `ads_sdart` line) before the first write and reconcile it on startup/shutdown instead of relying on `Drop` under `panic = "abort"`; register restoration via `SessionScopeManager`; on restore, re-read the file and only revert the `ads_sdart` assignment rather than clobbering the whole file; emit a diagnostic when the write fails.

**核实备注**

Verified: PcbEnvAdsSdartGuard snapshots and rewrites the real user pcbenv/env (quick_export.rs:1252, 2090-2130), restores only in Drop (2133-2141, ignoring write errors), and is not registered with SessionScopeManager or any RuntimeModule::on_shutdown (grep found no register_cleanup for quick_export); release profile has panic = "abort" (Cargo.toml:63), so crash/force-kill/abort skips restoration and leaves ads_sdart pinned. Drop also rewrites original_bytes and discards concurrent edits (including env_shortcut.rs writes) made during the export, and set_ads_sdart silently swallows fs::write failure (2127). Downgraded to medium because the permanent corruption requires abnormal termination or a concurrent edit; normal return/error paths do restore.

---


### F95 · Medium · security

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Cached update path bypasses minisign signature verification before install
- 位置：[`Frontend/src-tauri/src/resource_update.rs:441`](../../Frontend/src-tauri/src/resource_update.rs#L441) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src-tauri/src/resource_update.rs#L441)
- 分类：security ｜ 区域：rust-system-install-ota
- 核实状态：已对抗核实 · CONFIRMED
- 备注：审查员原报严重度 `high`，核实员下调为 `medium`。

**证据**

When `run_check` gets an update from the manifest, it calls `load_matching_cached_update_size(&amp;file_path, &amp;meta_path, &amp;update.version, &amp;update.signature)` (resource_update.rs:434-439). On a hit it sets `runtime.downloaded_update = Some(update.clone()); runtime.downloaded_file = Some(file_path);` (441-451) and returns as 'downloaded' without ever calling `update.download()`. The helper (1598-1617) only compares `PendingUpdateMeta` (version/signature) and SHA-256 of the file against the sibling JSON written in the same directory (1540-1546, 1581-1596) — both file and sidecar are attacker-writable local data. `apply_update` then does `let bytes = fs::read(&amp;file_path)...` (209) and `update.install(&amp;bytes)` (220). tauri-plugin-updater verifies minisign inside `Update::download`; `Update::install(bytes)` only runs the installer (on Windows, NSIS /P /UPDATE via ShellExecuteW), so the cached branch never performs signature verification.

**影响**

Any process or user able to write `&lt;app_data&gt;/updater/pending_update.bin` and `pending_update.json` (e.g. Roaming AppData on a redirected/shared profile, backup/sync restore, or the `env::temp_dir()` fallback at 1541-1542) can pre-fetch the public latest.json for an upcoming release, plant an arbitrary EXE plus matching SHA-256 sidecar, and have BoomFlow show 'Update ready to apply'; clicking Apply executes the unverified binary as the user, defeating the signed-update guarantee. The same re-read from disk also leaves a TOCTOU window between verified `run_download` (716-774) and `apply_update` (209).

**建议**

Never treat a local SHA-256 sidecar as verification. Keep verified bytes in memory from `Update::download` and pass those bytes to `install`, or re-verify the on-disk bytes with minisign against the pinned pubkey, `update.signature` and `update.version` immediately before `install` (reading the file once). If cache reuse is required, re-run `update.download()` (which verifies) or call a minisign verify over the file contents; add a unit test asserting tampered pending files are rejected.

**核实备注**

Confirmed against the tauri-plugin-updater source: Update::download verifies minisign (updater.rs:837-845) while Update::install only invokes the platform installer (updater.rs:854-856, 938+). The cache-hit branch (resource_update.rs:434-478) only compares version/signature strings and a SHA-256 stored in the sibling JSON (1598-1616), both attacker-modifiable, and apply_update re-reads the file from disk before install (209-220), so a planted pending_update.bin+json matching the manifest version/signature is installed without any signature verification (also a TOCTOU window). Severity medium rather than high because exploitation requires write access to the per-user app_data/updater directory (same-user privilege, and the app has no admin manifest).

---


### F96 · Medium · security

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Runtime environment variables override updater public key and feed URL
- 位置：[`Frontend/src-tauri/src/resource_update.rs:1120`](../../Frontend/src-tauri/src/resource_update.rs#L1120) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src-tauri/src/resource_update.rs#L1120)
- 分类：security ｜ 区域：rust-system-install-ota
- 核实状态：已对抗核实 · PARTIAL（真实但原描述部分夸大/仅部分成立，以核实备注为准）

**证据**

`resolve_updater_pubkey` reads `env::var("BOOMFLOW_TAURI_UPDATER_PUBKEY")` at runtime before the compile-time `option_env!` values, which include the tauri.conf.json key injected by build.rs:59-71 (resource_update.rs:1120-1125). `resolve_updater_feed_url_templates` (1224-1242) similarly prefers runtime `BOOMFLOW_RESOURCE_OTA_FEED_URL`, `BOOMFLOW_RESOURCE_OTA_BASE_URL`, `BOOMFLOW_RESOURCE_OTA_FALLBACK_FEED_URL`, `BOOMFLOW_GITHUB_REPO`, and `BOOMFLOW_RESOURCE_OTA_CHANNEL` (1300-1306, 1503-1515). These are not debug-only: the same functions run in release builds, and the selected feed URL is returned to the UI in ResourceUpdateStatus.feed_url.

**影响**

The OTA trust anchor is read from the process environment at runtime. Anything that can set environment for BoomFlow's process (persistent HKCU\Environment values written by any same-user code, a wrapper .cmd/shortcut, a launcher script, or CI/portable build wrappers) can set both an attacker feed URL and an attacker minisign public key; the updater then accepts and installs attacker-signed installers. Even feed-only tampering enables rollback pairing (Cargo.lock:5272 pins tauri-plugin-updater 2.10.1, whose signature check does not bind the announced version to the signed trusted comment; that hardening is in 2.13.1).

**建议**

For release builds pin `pubkey` and endpoints to compile-time constants (only `option_env!`/tauri.conf.json key), and gate runtime env overrides behind `cfg(debug_assertions)` or an explicit opt-in feature. Upgrade `tauri-plugin-updater` to &gt;=2.13.1 and consider enabling `require_signed_version` so a manifest cannot pair a newer version with an older signed artifact.

**核实备注**

Runtime env::var values take precedence over compile-time values in all builds (resource_update.rs:1120-1125, 1224-1242, 1300-1306, 1503-1515), and the resulting pubkey is passed to updater_builder().pubkey (1253-1258) for auto-check/auto-download (974-975) and apply (220), so the env-based trust-anchor/feed override is real. However, the signed-version hardening is in tauri-plugin-updater 2.14.0 (where `require_signed_version` defaults to false), not 2.13.1 as claimed, so the suggested &gt;=2.13.1 upgrade would not fix rollback pairing; 2.10.1 itself does not bind the manifest version to the artifact signature. Core defect confirmed, but the dependency-version and remediation detail is inaccurate.

---


### F244 · Medium · security

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Client updater accepts runtime environment override of the minisign public key and feed URLs
- 位置：[`Frontend/src-tauri/src/resource_update.rs:1121`](../../Frontend/src-tauri/src/resource_update.rs#L1121) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src-tauri/src/resource_update.rs#L1121)
- 分类：security ｜ 区域：build-ci-backend
- 核实状态：已对抗核实 · PARTIAL（真实但原描述部分夸大/仅部分成立，以核实备注为准）

**证据**

`resolve_updater_pubkey` checks `env::var("BOOMFLOW_TAURI_UPDATER_PUBKEY")` before compile-time `option_env!("BOOMFLOW_TAURI_UPDATER_PUBKEY_DEFAULT")` (lines 1120-1124); `resolve_updater_feed_url_templates` similarly prefers runtime `BOOMFLOW_RESOURCE_OTA_FEED_URL`/`BASE_URL`/`FALLBACK_FEED_URL` over baked values (lines 1224-1242). `ResourceUpdateConfig::new` enables auto-check and `auto_download: !portable_mode` (lines 974-975), and `check_single_endpoint` passes `config.pubkey` into `updater_builder().pubkey(...)` (lines 1253-1258), so the env pubkey becomes the signature trust anchor for `apply_update`'s `update.install(&amp;bytes)` (line 220).

**影响**

Any wrapper script, launcher, or per-user environment setting (e.g. HKCU environment) can set both the pubkey and feed URL. The app auto-downloads a manifest signed by the attacker's key, minisign verification succeeds, and clicking Apply installs the attacker's NSIS package, defeating the documented `docs/resource-ota.md` P1 guarantee that the public key is fixed in the binary.

**建议**

In release builds, ignore process env for pubkey and feed templates and use only `option_env!` compile-time values; restrict runtime overrides to `cfg!(debug_assertions)` or an explicit opt-in dev flag, and update docs/resource-ota.md accordingly.

**核实备注**

The runtime env override of pubkey/feed and the auto-check, auto-download, and apply path are real (resource_update.rs:1121-1124, 1225-1231, 974-975, 1253-1258, 220). The claim that this defeats a documented P1 guarantee that the public key is fixed in the binary is wrong: docs/resource-ota.md:430-434 explicitly documents runtime BOOMFLOW_TAURI_UPDATER_PUBKEY/feed overrides. The underlying risk remains (auto_apply_on_next_start is false, so the user must click Apply before an attacker-signed installer is installed).

---


### F82 · Medium · bug

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Session-scope disposers carry no target context, so cleanup runs against the newly selected Allegro port
- 位置：[`Frontend/src-tauri/src/session_scope.rs:14`](../../Frontend/src-tauri/src/session_scope.rs#L14) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src-tauri/src/session_scope.rs#L14)
- 分类：bug ｜ 区域：rust-core-bridge
- 核实状态：已对抗核实 · CONFIRMED

**证据**

`type Disposer = Box&lt;dyn FnOnce() + Send&gt;` (session_scope.rs:14) takes no session or port argument. `dispose_prefix("allegro:")` is called on port switch in `set_allegro_bridge_target_port` after `bridge::set_allegro_target_port` already stored the new selected port (commands/bridge_cmds.rs:146-151; bridge.rs:763, 767), and in the event loop when `desired_port` changes (bridge_events.rs:322). Registered disposers call `execute_allegro_command`/`allegro_expression` (design_qa.rs:524-532; custom_skill.rs:3846-3851 -&gt; 2993), which resolve the target through `current_selected_allegro_port()` (bridge.rs:957-963).

**影响**

With two Allegro sessions A and B, switching the footer target from A to B (or seeing the event-stream disconnect for A after the switch) sends `boomflow_vf_cleanup_session`/`boomflow_QA_ClearOverlay` to B: A keeps its custom-skill form/timers and overlay alive, while B's unrelated active custom-skill session or overlay is torn down and the UI is told `all: true`.

**建议**

Give disposers the owning session context (e.g. `FnOnce(&amp;SessionContext)` with the port, or key scopes as `allegro:&lt;port&gt;:...`) and run cleanups with `allegro_expression_on_port`/an explicit port; capture the old port before `set_allegro_target_port` mutates global selection.

**核实备注**

The Disposer type carries no session context (session_scope.rs:14), and the port-switch command stores the new port before calling dispose_prefix("allegro:") (commands/bridge_cmds.rs:146-147), while both registered disposers resolve the target at call time via current_selected_allegro_port (design_qa.rs:524-532; custom_skill.rs:3846-3851 -&gt; 2993; bridge.rs:957-963). Thus cleanup for session A is sent to newly selected B (and the bridge_events.rs:322 disconnect path can likewise route to B if A dies and B becomes the sole remaining session), leaving A's overlay/custom-skill state alive while tearing down B's and emitting all:true.

---


### F38 · Medium · bug

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Switching scope or refreshing silently discards all staged Property Manager edits and undo history
- 位置：[`Frontend/src/features/boomflow/views/capture-property-manager-view.tsx:770`](../../Frontend/src/features/boomflow/views/capture-property-manager-view.tsx#L770) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src/features/boomflow/views/capture-property-manager-view.tsx#L770)
- 分类：bug ｜ 区域：fe-capture-views
- 核实状态：已对抗核实 · CONFIRMED
- 备注：审查员原报严重度 `high`，核实员下调为 `medium`。

**证据**

On every successful load, `handleReadData` runs `setData(result); setDirtyMap({}); setUndoStack([]); setPageFilter("__ALL__"); ...` (lines 768-774). It is invoked by the auto-load effect on every scope change (`void handleReadData(scope, true)`, lines 794-798), by the scope Tabs (`onValueChange={(v) =&gt; setScope(v as CapturePropertyManagerScope)}`, line 1849) and by the Refresh button (line 1758). There is no dirtyCount guard or confirmation; `dirtyCount` is only used to render the amber bar (line 3227).

**影响**

A user with pending staged cells (including bulk paste/fill/replace results) who clicks another scope tab or Refresh loses every draft and the entire undo stack without warning; only already-applied values survive. Inspecting another scope or refreshing to verify a change before Apply is a normal workflow, so this is a plausible data-loss path.

**建议**

If `dirtyCount &gt; 0`, prompt Apply / Discard / Cancel before reloading (or keep the dirty map keyed by item key and reconcile it against the reloaded base values). Do not clear undo snapshots when the loaded data is unchanged.

**核实备注**

Confirmed: handleReadData unconditionally runs setData/setDirtyMap({})/setUndoStack([]) on every successful load (capture-property-manager-view.tsx:768-774), and it is invoked by the auto-load effect on scope change (794-798), the scope Tabs onValueChange (1849), and both Refresh buttons (1758, 2361), with no dirtyCount guard or confirmation (dirtyCount only gates discard/apply handlers and the amber banner). Switching scope or refreshing therefore silently wipes staged edits and undo history.

---


### F36 · Medium · bug

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Reannotate apply reads result fields one level too high: outcomes are never reported and the preview never reloads
- 位置：[`Frontend/src/features/boomflow/views/capture-reannotate-view.tsx:413`](../../Frontend/src/features/boomflow/views/capture-reannotate-view.tsx#L413) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src/features/boomflow/views/capture-reannotate-view.tsx#L413)
- 分类：bug ｜ 区域：fe-capture-views
- 核实状态：已对抗核实 · CONFIRMED
- 备注：审查员原报严重度 `high`，核实员下调为 `medium`。

**证据**

`capture_reannotate` is declared `-&gt; CommandResult&lt;BridgeCommandResult&gt;` (Frontend/src-tauri/src/commands/capture_cmds.rs:115-133), and `bridge::capture_command` places the Tcl JSON under `result` (bridge.rs:1045-1054; BridgeCommandResult {ok, via, status, result}). The view consumes the invoke response as flat: `const result = await boomflowApi.captureReannotate({ items: batch }); successCount += result?.successCount ?? 0; failedCount += result?.failedCount ?? 0; failures.push(...(result?.failures || []));` (lines 413-416). At runtime `result` is `{ok:true, via:"capture-bridge", status:"OK", result:{successCount, failedCount, failures, message}}`, so the three reads are always undefined/0.

**影响**

After Apply the Tcl renames happen, but `successCount` stays 0 (line 442), so `handleLoad({preserveState:true})` never runs and the preview keeps showing old-&gt;new pairs; a second Apply re-submits already-renamed refdes and fails Tcl's object-mismatch check. Partial/per-item failures are silently swallowed because `failedCount` is also 0, so the user gets no success or failure toast at all. Every sibling Capture command unwraps `result.result` server-side, making this the only outlier.

**建议**

Change the Rust command to `CommandResult&lt;Value&gt;` returning `Ok(result.result.unwrap_or_else(|| json!({...})))` (matching annotate_capture_parts), or read `(result.result as ReannotateSummary)` in the view; fix `ReannotateResult` type and assert `successCount &gt; 0` triggers reload.

**核实备注**

Confirmed: capture_reannotate returns CommandResult&lt;BridgeCommandResult&gt; (capture_cmds.rs:115-133) with the Tcl payload nested under `result` (bridge.rs:1045-1054, models.rs:340-347), and bindApiMethod passes the invoke response through unchanged (transport.ts:137-139). The view reads result?.successCount/failedCount/failures at top level (capture-reannotate-view.tsx:413-416), so they are always undefined/0: no toast fires, handleLoad never reloads (442-444), and a retry resubmits the old refdes that Tcl rejects (reannotate.tcl:116-127); sibling commands unwrap result.result server-side (e.g. capture_cmds.rs:31, 66, 103, 174).

---


### F49 · Medium · concurrency

- 复核结论：☐ 属实　☐ 部分属实　☐ 不属实　☐ 无法确认
- 标题：Design QA scans are not single-flight: actionBusy race launches two runs; unmount leaves scans running
- 位置：[`Frontend/src/features/boomflow/views/design-qa/design-qa-view.tsx:452`](../../Frontend/src/features/boomflow/views/design-qa/design-qa-view.tsx#L452) ｜ 固定快照：[GitHub permalink](https://github.com/boooomkoko/BoomFlow/blob/a47b455/Frontend/src/features/boomflow/views/design-qa/design-qa-view.tsx#L452)
- 分类：concurrency ｜ 区域：fe-quick-export-qa
- 核实状态：已对抗核实 · CONFIRMED
- 备注：审查员原报严重度 `high`，核实员下调为 `medium`。

**证据**

`runScan` guards with React state `if (!bridgeAvailable || running || ruleIds.length === 0) return;` (235). The Run Selected button disables only `!bridgeAvailable || !context || prefs.enabledRuleIds.length === 0` (671), not `actionBusy`, and QaRuleTree rerun buttons disable only `running` (qa-rule-tree.tsx:239). `handleFixDangling` captures the pre-await `runScan` closure (running=false) and calls `await runScan(...)` after `design_qa_fix_dangling` (437-455): clicking Run during the fix starts scan A, then fix completion starts scan B. The progress listener writes `activeRunIdRef.current = ev.runId` (148) but never reads it (only declaration at 97). Unmount only unlistens (170-172); no `designQaCancel`; Rust `run_rules` has no in-flight guard and resets one shared cancel flag (design_qa.rs:682-684).

**影响**

Two `design_qa_run` invocations overlap on the bridge: interleaved `rule_done`/`finished` events, the first run's `finally` clearing `running` while the second still executes, conflicting toasts/cancel state, and corrupted `resultsByRule`. Leaving the view during a long scan lets the user start a second concurrent scan on return.

**建议**

Enforce single-flight with a synchronous ref/lock and include `actionBusy` in Run/rerun disabled conditions; cancel a running scan on unmount; reject concurrent `design_qa_run` in Rust; filter progress events by runId.

**核实备注**

While design_qa_fix_dangling is in flight (actionBusy=true, running=false), the Run Selected button (design-qa-view.tsx:671) and QaRuleTree rerun buttons (qa-rule-tree.tsx:239) remain enabled; clicking one starts scan A, then handleFixDangling's stale pre-await runScan closure (running=false) starts scan B at 452-454. Rust run_rules has no in-flight guard and resets one shared cancel AtomicBool (design_qa.rs:492-502, 682-684) with unserialized spawn_blocking (util.rs:94-108), the progress listener applies events regardless of runId (activeRunIdRef written at 148, never read), and unmount (170-172) only unlistens without cancel. Severity is medium rather than high: scans are read-only and recovery is a re-run.

---


## 5. Low（已对抗核实，18 条）


均为核实员从原报 medium 下调为 low 的条目。


- **F178 · Low · bug · 已核实 · CONFIRMED** — [`Cadence/allegro/tools/add_dyn_shape.il:29`](../../Cadence/allegro/tools/add_dyn_shape.il#L29) — add_dyn_shape (maintenance) hides all layers without restoring them, ignores most declared parameters, and returns success when nothing was created。证据：`boomflow_AddDynShape_action` calls `axlVisibleDesign(nil)` (`Cadence/allegro/tools/add_dyn_shape.il:29`) and enables only `BOUNDARY/&lt;layer&gt;` and `ROUTE KEEPIN` (30-31); `axlVisibleGet`/`axlVisibleSet` are never called in the file, so visibility is never restored even on success. `boomflow_AddDynShape_Run` (78) declares `fillType shapeType voidSpacingMils thermalReliefGap priority createKeepout` but never reads the first five; `createKeepout` is parsed into `form-&gt;var-&gt;create_keepout` (119-129) and also never read. Lines 132-138: `ret = errset(axlDBCloak(boomflow_AddDynShape_action(form) 'shape) t); if(ret then t else nil)` returns `t` whenever no SKILL error occurred — even when `_action` returned nil (no ROUTE KEEPIN matched, net not found, `axlDBCreateShape` failed, `axlDeleteObject` at line 40 silently failed). `boomflow_RunScrFile` replays a hard-coded `version 16.6` / `setwindow form.dyn_xshape` script (58-67).。建议：The tool is disabled as `maintenance` (`tools/definitions.ts:309-322`, `tools/types.ts:84`); either remove it from `lib.rs:196`/definitions or fix it: save `axlVisibleGet()` and restore via `axlVisibleSet`/`axlVisibleUpdate` in `unwindProtect`, implement or remove the unused parameters, return nil when no shape was created or a delete failed, and replace the legacy form replay script.

- **F207 · Low · performance · 已核实 · PARTIAL** — [`Cadence/allegro/tools/ibom_export.il:40`](../../Cadence/allegro/tools/ibom_export.il#L40) — Per-number/per-string regex compilation dominates hot serialization loops。证据：`boomflow_ibom_fmt` executes `rexCompile("0+$")` + `rexReplace` + `rexCompile("\\.$")` + `rexReplace` for every number (ibom_export.il:40-43); `boomflow_ibom_esc` executes five `rexCompile`/`rexReplace` pairs for every string (12-21). `boomflow_ibom_writeSeg` calls `fmt` five times plus `wStr` once per track/arc segment (281-292, 331-342), and the same helpers are used per drawing, via, zone and component property.。建议：Remove regex from the hot paths: format fixed-point decimals by splitting `round(v*1000)` into integer/fraction (or strip trailing zeros with a small `substring` loop), and escape strings with a single-pass character loop like `boomflow_QTE_JsonEscape` (quick_export.il:25-47) which also handles all JSON control characters. Benchmark on a large board.

- **F188 · Low · bug · 已核实 · CONFIRMED** — [`Cadence/allegro/tools/quick_export.il:1197`](../../Cadence/allegro/tools/quick_export.il#L1197) — isDirty preflight relies on non-existent axlDBIsDesignModified()/dsn-&gt;modified, so unsaved changes are never reported。证据：GetContext computes isDirty from axlDBIsDesignModified() and falls back to dsn-&gt;modified (1196-1202). Neither symbol exists in the installed SPB 17.4 SKILL documentation (share/pcb/examples/skill/DOC, including the 15.7-17.2 API index), and modified is not a documented design attribute; both errset wrappers swallow the lookup and leave isDirty nil.。建议：Remove the dead check or replace it with a supported signal (e.g. track the file mtime/size observed at last export, or a BoomFlow-maintained dirty marker); do not derive a preflight flag from undocumented attributes.

- **F187 · Low · bug · 已核实 · CONFIRMED** — [`Cadence/allegro/tools/quick_export.il:1296`](../../Cadence/allegro/tools/quick_export.il#L1296) — existingFilms[].isNegative always false because filmType/plotMode are not artwork film parameters。证据：GetContext computes fNeg as upperCase(sprintf(nil "%s" or(fParam-&gt;filmType ""))) == "NEGATIVE" || fParam-&gt;plotMode == 0 (1296). The documented artwork film parameters (axlParamDoc.txt: 'negative t/nil - Is film positive (nil) or negative (t)') expose negative and groupMembers, not filmType or plotMode, so both accesses yield nil and fNeg stays nil for every film.。建议：Read the documented flag directly: when(fParam &amp;&amp; fParam-&gt;negative fNeg = t).

- **F189 · Low · robustness · 已核实 · PARTIAL** — [`Cadence/allegro/tools/quick_export.il:2224`](../../Cadence/allegro/tools/quick_export.il#L2224) — ExportAsm/ExportSmt reuse a stale workDir/art_param.txt instead of the requested Gerber format。证据：Step_ExportAsm writes art_param.txt only unless(isFile(workDir/art_param.txt)) (2224-2227) and then copies it to asmNorm; Step_ExportSmt does the same (2504-2507). Step_ExportGerber never removes workDir/art_param.txt (it only calls CleanTempParams(artNorm) at 2169), and workDir is the session-wide Allegro working directory (164).。建议：Always write a fresh art_param.txt into the target directory from the step's own gerberUnits/intPlaces/decPlaces arguments instead of reusing workDir/art_param.txt.

- **F222 · Low · robustness · 已核实 · CONFIRMED** — [`Cadence/capture/capture_bridge.tcl:888`](../../Cadence/capture/capture_bridge.tcl#L888) — `reload {"restart":true}` drops the caller's response and leaves the bridge down if sourcing fails。证据：The restart branch calls `stopBridge` (closing `$routerPipe`, which makes the router exit and close pending client sockets), then executes an uncaught `uplevel #0 [list source $scriptPath]` (887-890). `source` auto-starts a new router (1390), so when `handleRouterReadable` later writes `RESPONSE:` at line 1171 it writes to the new router's pipe or a closed channel, never to the caller's old connection. The documented command is in `BRIDGE_DEBUG.md:60`.。建议：Load/validate the new core before stopping the live bridge (or catch and restore on failure), deliver the reload acknowledgement on the old connection before shutdown, and defer stop/restart with `after 0` or a supervisor process so the response can flush and a failed start is reported.

- **F220 · Low · robustness · 已核实 · CONFIRMED** — [`Cadence/capture/capture_bridge.tcl:1236`](../../Cadence/capture/capture_bridge.tcl#L1236) — Design poller and annotation leak fresh SWIG DboState objects。证据：`dbo_common.tcl:25-35` explicitly documents that allocating a fresh `DboState` per call leaks a SWIG object and provides `getSharedDboState` to avoid it. `pollActiveDesignChange` still calls `newDboState` every 2.5 s and never deletes it (line 1236). `nc_annotation.tcl` allocates fresh states per part/display prop (lines 38, 55, 76) and per `MarkModified` attempt (42, 60, 63, 146, 242, 276, 431); none are released, nor are the temporary states created in `design_session` and `debug_selection`.。建议：Use `getSharedDboState` for scratch status in read-only polling and per-part helpers; avoid allocating a state solely for `MarkModified` (reuse one status or the no-arg form where supported); for any state that must be fresh, delete it in both success and error cleanup paths and audit the `newDboState` call sites.

- **F229 · Low · bug · 已核实 · CONFIRMED** — [`Cadence/capture/tools/bom.tcl:685`](../../Cadence/capture/tools/bom.tcl#L685) — Cursor BOM mode hardcodes lightweight=1 and ignores the lightweight parameter。证据：`getBomDataCursorResultJson` (510-726) never reads `lightweight`, and always builds items with `set itemJson [::BoomFlowCapture::buildBomItemJson $pageName $partObj 1]` (685). The lightweight branch (409-424) emits `value`, `footprint`, `partName` as `""` and `properties` as `"{}"`. The non-cursor handler reads `lightweight` from params (749) and passes it through (982).。建议：Read `set lightweight [::BoomFlowCapture::jsonGetBoolean $paramsJson lightweight 1]` (or 0 for parity with the non-cursor path) and pass `$lightweight` to `buildBomItemJson`; document the cursor default.

- **F239 · Low · robustness · 已核实 · PARTIAL** — [`Cadence/capture/tools/offpage_common.tcl:1588`](../../Cadence/capture/tools/offpage_common.tcl#L1588) — Five off-page MarkModified calls use only the status-argument form, which catch silently swallows。证据：offpage_common.tcl:1479, 1588, 1602, 1968 and offpage.tcl:603 wrap only `catch {$obj MarkModified [::BoomFlowCapture::newDboState]}`. Other call sites deliberately try both forms, e.g. offpage.tcl:326-327 `catch {$obj MarkModified [::BoomFlowCapture::newDboState]}` followed by `catch {$obj MarkModified}` (also offpage.tcl:466-467, 738-739, 950-951; dbo_common.tcl:1534-1535, 1544-1545; nc_annotation.tcl:42-43).。建议：Add one helper (markModified(obj)) that tries the status-argument form then the bare form, and replace all direct MarkModified calls in offpage/offpage_common/offpage_audit (and reannotate) with it.

- **F238 · Low · robustness · 已核实 · PARTIAL** — [`Cadence/capture/tools/reannotate.tcl:140`](../../Cadence/capture/tools/reannotate.tcl#L140) — Reannotate treats any rc==0 property setter call as success and never refreshes the page。证据：reannotate.tcl:140-149: `set setOk [::BoomFlowCapture::trySetPropertyValue $partObj $propName $newRef]` / `if {$setOk} { incr successCount ... }` with no read-back; trySetPropertyValue returns 1 on the first method call whose Tcl return code is 0 without checking the stored value (dbo_common.tcl:1217-1219). reannotate.tcl contains no MarkModified, DboTclHelper_sEvalPage or redraw invocation, unlike property_manager.tcl:1032-1041.。建议：After each write, re-read resolvePartRefdesLightweight (or the chosen property) and fail the item on mismatch; call MarkModified (both arg forms) on the part and refresh affected pages via DboTclHelper_sEvalPage plus a redraw, as property_manager.tcl and the off-page paths do.

- **F90 · Low · robustness · 已核实 · CONFIRMED** — [`Frontend/src-tauri/src/commands/system_cmds.rs:114`](../../Frontend/src-tauri/src/commands/system_cmds.rs#L114) — write_text_file/write_binary_file perform blocking non-atomic FS I/O directly in async commands。证据：`pub async fn write_text_file` (lines 114-131) and `write_binary_file` (lines 134-155) call `fs::create_dir_all` and `fs::write` inline on the async runtime thread, bypassing `run_blocking_command` used by every bridge command. `fs::write` truncates the destination before writing, so a crash or full disk leaves a partial file. `get_settings`/`save_settings` (lines 18-26) are non-async commands that also do FS I/O via `settings::read_settings`/`settings::save_settings`, which Tauri runs on the main thread.。建议：Wrap both writes in `run_blocking_command`, write to a sibling temp file and `fs::rename` into place; move settings read/write into `run_blocking_command` too.

- **F88 · Low · bug · 已核实 · CONFIRMED** — [`Frontend/src-tauri/src/commands/window_cmds.rs:100`](../../Frontend/src-tauri/src/commands/window_cmds.rs#L100) — parse_hex_background_color slices by byte offsets and panics on non-ASCII color strings。证据：`parse_hex_background_color` matches `raw.len()` in bytes and for lengths 6 and 3 slices `&amp;raw[0..2]`, `&amp;raw[2..4]`, `&amp;raw[4..6]`, `&amp;raw[0..1]`, etc. (lines 97-109) without an ASCII check. `set_window_size` feeds `payload.get("backgroundHex").and_then(Value::as_str).and_then(parse_hex_background_color)` from raw IPC JSON (lines 204-207). A 6-byte non-ASCII string such as `"你好"` or a 3-byte string such as `"€"` places the slice index inside a multi-byte character and panics; `Frontend/src-tauri/Cargo.toml:63` sets `panic = "abort"` for release.。建议：Reject non-ASCII first (`if !raw.is_ascii() { return None; }`) and check every byte is an ASCII hex digit before slicing, or parse 3/6 byte chunks with `u8::from_str_radix`; add unit tests for `€`, `你好`, odd lengths, and invalid hex.

- **F110 · Low · robustness · 已核实 · PARTIAL** — [`Frontend/src-tauri/src/custom_skill.rs:3622`](../../Frontend/src-tauri/src/custom_skill.rs#L3622) — Failed launch leaves ACTIVE_SKILL_SESSION claimed by the failed skill。证据：`if let Ok(mut active) = active_skill_session().lock() { *active = Some(entry.id.clone()); }` (3622-3624) runs before the Allegro call, but error returns at 3768 (`?`), 3770-3781 (status != OK) and 3783 (`?`) never restore or clear it. `cleanup_allegro_session_best_effort` (2973-2977) returns early when `cur != exp`.。建议：Set ACTIVE_SKILL_SESSION only after a successful launch response, or record the previous value and restore it on every error path (e.g., a drop guard); do not steal ownership from A when the failed launch never executed in Allegro.

- **F107 · Low · concurrency · 已核实 · PARTIAL** — [`Frontend/src-tauri/src/custom_skill.rs:3922`](../../Frontend/src-tauri/src/custom_skill.rs#L3922) — Dispatch/close races launch: clears ACTIVE_SKILL_SESSION and sweeps shared _runtime files without the lifecycle lock。证据：custom_skill_dispatch_event (3867) and custom_skill_close_form (3941) never take `skill_lifecycle_lock()`, yet after responding run `if !host_resp.forms.iter().any(|f| f.displayed &amp;&amp; !f.closed) { *active = None; sweep_runtime_temp_files(&amp;app); }` (3922-3927, 3958-3964). `sweep_runtime_temp_files` (2952-2965) deletes every file in `&lt;app_data&gt;/custom_skills/_runtime`, shared with launch (`snap_launch_&lt;uuid&gt;.json` at 3740) and dispatches (`sync_&lt;uuid&gt;.il`, `snap_evt_&lt;uuid&gt;.json` at 3875-3876).。建议：Serialize all session-state transitions and runtime-dir sweeps under the lifecycle lock (or track a per-request generation/skill id), clear active only when it still matches the completing request's skill, and make sweeps delete only that request's own files.

- **F145 · Low · bug · 已核实 · CONFIRMED** — [`Frontend/src-tauri/src/design_qa.rs:647`](../../Frontend/src-tauri/src/design_qa.rs#L647) — apply_waivers_to_rule never downgrades a fail rule to warn when only non-fail items remain active。证据：`if rule.active_count == 0 { rule.status = "pass".to_string(); } else if rule.items.iter().any(|it| !it.waived &amp;&amp; it.severity == "fail") { rule.status = "fail".to_string(); }` (design_qa.rs:644-650) has no else branch. The frontend's equivalent `applyWaiversClientSide` does `status = hasFail ? "fail" : "warn"` (design-qa-view.tsx:57-64).。建议：Add the missing else branch mirroring the frontend (set `"fail"` only if an active fail item exists, otherwise `"warn"`), and add a unit test with one waived fail item plus one active warn item.

- **F11 · Low · bug · 已核实 · CONFIRMED** — [`Frontend/src-tauri/src/models.rs:297`](../../Frontend/src-tauri/src/models.rs#L297) — ts-rs declares serde-skipped Vec fields as required in generated TypeScript。证据：`CaptureBridgeStatus` has `#[serde(skip_serializing_if = "Vec::is_empty")] pub designs: Vec&lt;CaptureDesignSession&gt;` without `ts(optional)` (`models.rs:297-298`), so `generated/CaptureBridgeStatus.ts:4` emits `designs: Array&lt;CaptureDesignSession&gt;` as required. `InstallResult` skips `ilinit_paths`, `capture_autoload_paths`, `cadence_versions`, `warnings` when empty (`models.rs:362-369`) yet `generated/InstallResult.ts:3` types all four as required. `LcscGenerateResult.olb_paths` is skipped when empty (`lcsc/ir.rs:470-471`) but `generated/LcscGenerateResult.ts:4` marks `olbPaths: Array&lt;string&gt;` required. Hand-written types in `types.ts` already contradict the generated files (`designs?`, `ilinitPaths?`, `olbPaths?` at `types.ts:119,231-234,1347`).。建议：Add `#[cfg_attr(feature = "ts-export", ts(optional))]` to every `skip_serializing_if` field (or drop `skip_serializing_if` on these response DTOs), run `npm run gen:types`, and replace the duplicate hand-written types in `types.ts` with re-exports of the generated ones.

- **F128 · Low · concurrency · 已核实 · PARTIAL** — [`Frontend/src-tauri/src/quick_export.rs:1110`](../../Frontend/src-tauri/src/quick_export.rs#L1110) — No serialization or cancellation across export runs; shared env, temp dir and output dirs race。证据：`run_pipeline` has no process-wide lock/run registry. Each invocation constructs its own `PcbEnvAdsSdartGuard` (1252), reuses the same fixed `ascii_temp_dir().join("boomflow_qte")` directory (1323), and reuses/wipes `{pcbname}_{CAM,ASM,SMT,PDF,DXF}` (SKILL `CleanDirFiles`). The drill step blocks in `wait_for_sentinel(&amp;sentinel_path, 90s)` (1347-1350) with no cancellation hook, and a timeout is downgraded to a warning (1363-1366). Legacy `quick_export` (commands/allegro_cmds.rs:156-234) writes the same `designDir/Output/{pcbname}_*` dirs without the env guard.。建议：Serialize exports with a static `Mutex`/run state (return `QUICK_EXPORT_BUSY`), route legacy `quick_export` through the same lock, allocate per-run temp directories, and add a cooperative cancellation flag checked in `wait_for_sentinel` and between steps; treat a drill sentinel timeout as an error or surface it for retry.

- **F47 · Low · bug · 已核实 · PARTIAL** — [`Frontend/src/features/boomflow/views/quick-export/quick-export-presets.ts:294`](../../Frontend/src/features/boomflow/views/quick-export/quick-export-presets.ts#L294) — Persisted disabledFilms leak across boards and can disable the wrong film。证据：`disabledFilms` lives in the single global config (`STORAGE_KEY = "boomflow.quick-export.config.v2"`, 66; reloaded at 294; persisted at 309-316), and the `design.changed` handler only resets `outlineTouchedByUser` (quick-export-workbench.tsx:234-241). Rebuild-mode film names are position-based `${pad2(seq++)}_...` (quick-export-presets.ts:410-542), matching SKILL `boomflow_QTE_Step_SetGerber` (`%02d_%s`, Cadence/allegro/tools/quick_export.il:1926-2030), so numbering shifts with stackup (2-layer `05_SILK_TOP` vs 4-layer `05_OUTLINE`). `buildRunPayload` forwards `disabledFilms` (quick-export-presets.ts:343) and `boomflow_QTE_Step_ExportGerber` filters films by upper-cased name (quick_export.il:2085-2123).。建议：Scope disabled films to the board (key by designName/layer signature, or clear on `design.changed` / context design-name change), or address films by stable role/layer instead of sequence-numbered names; warn prominently at export when any film is disabled.

## 6. Medium · 未核实（48 条）


> 以下条目**只有单一审查员报告、没有第二方核实**，请优先怀疑。证据/影响/建议取自审查员原始输出。


### 6.1 已送审但核实员未返回结论（8 条）


- **F180 · Medium · robustness · 未核实 · 核实员未回结论** — [`Cadence/allegro/tools/auto_via.il:55`](../../Cadence/allegro/tools/auto_via.il#L55) — auto_via (maintenance) leaks hidden-layer visibility on exceptions, ignores its `layers` argument, and calls Oops on a possibly nil transaction mark
  - 证据：`boomflow_AutoVia_Matrix` saves `visfirst = axlVisibleGet()` then calls `axlVisibleDesign(nil)` (`Cadence/allegro/tools/auto_via.il:54-55`); `axlVisibleSet(visfirst)` runs only on explicit early-return paths (68, 82, 120, 137, 175, 180). Work between 141-180 (`axlSingleSelectBox` 144, `axlPathStart`/`axlPathArcCenter` 149-150, `axlDBCreateVia` 169, `axlHighlightObject` 179) is unguarded, so an exception unwinds to `_Run`'s `errset(axlDBCloak(...) t)` (256) and skips the restore, leaving every layer invisible. `boomflow_AutoVia_Run(..., @optional layers)` (187) never references `layers`, although Rust passes it (`commands/allegro_cmds.rs:78,102`). `form-&gt;mark = axlDBTransactionStart()` (27) can return nil, yet lines 216/233/261 call `axlDBTransactionOops(form-&gt;mark)` unconditionally (e.g. a non-existent net hits Oops at 216 before returning `AUTO_VIA_FAILED`).
  - 影响：On any exception or failed validation after visibility is cleared, the board stays blank after the command returns an error; the caller's `layers` selection is silently ignored; with a nil transaction mark, error paths raise a secondary error that can mask the real failure message.
  - 建议：Restore visibility inside an `unwindProtect` cleanup block (or limit the visibility change to the selection step); guard transaction calls with `when(form-&gt;mark ...)`; either implement layer filtering or drop `layers` from the SKILL signature and Rust call; retire the maintenance tool if unsupported.

- **F179 · Medium · bug · 未核实 · 核实员未回结论** — [`Cadence/allegro/tools/color_preset.il:162`](../../Cadence/allegro/tools/color_preset.il#L162) — color_preset backup omits palette RGB and custom net colors while Apply defaults to `resetPalette = true`
  - 证据：`boomflow_cp_save_backup` (`Cadence/allegro/tools/color_preset.il:162-191`) stores only layer color indices (`list(path param-&gt;color)` 169-172) and display-control color indices (175-185). `boomflow_ColorPreset_Apply` (376-592) saves that backup (389) and, when `doReset` is set, runs `axlColorLoad(nil)` (400-402), which reloads the default `lallegro.col` palette (`doc/algroskill/04parmgt.html`), then custom-colors GND nets via `axlCustomColorObject(gndNets gndColor)` (419-424). `resetPalette` defaults to `true` in Rust (`Frontend/src-tauri/src/commands/allegro_layout_cmds.rs:396`) and the UI (`Frontend/src/features/boomflow/views/color-preset-view.tsx:147`). `boomflow_ColorPreset_RestoreBackup` (596-623) only re-applies the saved indices and display controls; palette RGB values and custom net colors are neither captured nor reset, although Cadence documents `axlColorSet('all ll_rgb)` as 'intended to use with axlColorGet('all) to save or restore color values'.
  - 影响：After a default Apply, Restore reports 'Restored previous colors (N layers)' but the 192-color palette stays reset to defaults and GND nets stay custom-colored; because the restored layer indices now resolve to different RGBs the board does not return to its pre-Apply appearance, and any user-customized palette is lost.
  - 建议：Store `axlColorGet('all)` and `axlColorGet('background)` (and any custom-colored nets) in the backup and restore them with `axlColorSet('all ...)`, `axlColorSet('background ...)`, clearing/reapplying `axlCustomColorObject`, then `axlVisibleUpdate`; alternatively default `resetPalette` to false and reset only when needed.

- **F177 · Medium · security · 未核实 · 核实员未回结论** — [`Cadence/allegro/tools/create_library.il:435`](../../Cadence/allegro/tools/create_library.il#L435) — create_library interpolates free-text `partName` unescaped into .scr files and an executed .bat (cmd.exe injection / masked build failure)
  - 证据：`partName` is only checked non-empty (`Cadence/allegro/tools/create_library.il:105-108`); Rust passes it verbatim (`Frontend/src-tauri/src/footprint.rs:14-23,60`) from a free-text `&lt;Input&gt;` (`Frontend/src/features/boomflow/views/library-creator/step-preview-generate.tsx:95-100`) that AI recognition can auto-fill (`ai-recognize-flow.tsx:205`). It is interpolated raw into the footprint script (`newdrawfillin "%s.dra"` 241, `Text %s*` 307, `fillin "%s"` 397/399) and into BuildFootprint.bat (`echo ... %s` 435/459/466, `"%s" -s "%s_footprint.scr"` 460), which is executed via `shell(sprintf(nil "cmd /c call \"%s\"" batPath))` (476). `&amp;`, `|`, `%` and quotes are interpreted by cmd.exe; `_bfWritePadstackScr` results (131, 142) and the `shell` result are ignored; the final check only tests `isFile(draPath)` (482-489), so a stale .dra from a previous build masks a failed build.
  - 影响：A part name containing `&amp;`, `|`, `%` or quotes (typed or auto-filled from LCSC/AI text) either corrupts the generated SCR/BAT (broken or missing footprint, masked by a stale .dra) or executes arbitrary extra cmd.exe commands with the user's privileges when the batch runs.
  - 建议：Whitelist `partName` (e.g. `^[A-Za-z0-9_.+-]+$`) in both `footprint.rs` and `boomflow_CreateFootprint` and reject invalid names; avoid raw `%s` in the .bat (quote and escape `%`, `^`, `&amp;`, or pass values via environment/arguments); delete or record the mtime of the target .dra before building and verify regeneration; check the padstack-scr writes and the batch exit status.

- **F196 · Medium · bug · 未核实 · 核实员未回结论** — [`Cadence/allegro/tools/design_qa.il:893`](../../Cadence/allegro/tools/design_qa.il#L893) — Issue IDs embed a per-scan ordinal, so persisted waivers silently stop matching after board edits and stale tables grow forever
  - 证据：`boomflow_qa_emit_fp_item` builds the item id as `sprintf(nil "%s:%d:%s:%.2f,%.2f" ruleId total primaryLyr float(x) float(y))` (design_qa.il:893), where `total` is the running ordinal count of findings in the current scan. Waivers are keyed solely by this `item.id` (`issueId`) and applied in `run_rules` (`waiver_map` from `DesignQaWaiverEntry.issue_id`, design_qa.rs:704-709, 627-651; frontend `handleWaiveItem` stores `item.id`, design-qa-view.tsx:416-428). The design plan specified a stable fingerprint `{ruleId}:{layer}:{refdes|net}:{x:.2},{y:.2}` without an ordinal. Tables `issueSpecs`, `issueAnchors`, `issueLayers`, `danglingMap` are never cleared or pruned between runs (design_qa.il:748-786, 823-835, 897-905; only `danglingMap[key] = nil` after delete at 3593).
  - 影响：Any board edit that adds or removes an earlier finding shifts `total` for every later finding of that rule, so previously waived items get new ids and silently reappear as active; waivers are also lost if object traversal order changes after a reload. Conversely a waiver could match a different finding only in the unlikely case of same ordinal, layer and rounded coordinates. Stale id entries accumulate in `boomflow_qa_state` for the life of the Allegro session (unbounded memory, slower anchor scans).
  - 建议：Remove the ordinal from the id and build a deterministic fingerprint from ruleId + primary layer + normalized refdes/net (or rule-specific stable key such as net+padstack/pin number) + coordinates quantized consistently; keep a local ordinal only for reporting. Clear per-scan tables (or swap in fresh tables at the start of each full scan and throw away old entries) so removed findings cannot linger.

- **F115 · Medium · bug · 未核实 · 核实员未回结论** — [`Frontend/src-tauri/src/lcsc/allegro_builder.rs:359`](../../Frontend/src-tauri/src/lcsc/allegro_builder.rs#L359) — Stale `.dra`/`.psm` files + ignored compile result let failed overwrite builds report success
  - 证据：allegro_builder.rs:359-373: post-run verdict is purely `if dra.is_file() &amp;&amp; psm.is_file() { status "created_with_3d"/"created" ... }`; pre-existing outputs are never removed/moved when `skip_existing` is false (`duplicate_policy == "overwrite"`, generator.rs:371). The embedded SKILL ignores compilation failure and always logs completion: emit_package_skill calls `_bfLcscCompileSymbol(...)` (defined at 905-914 returning nil on `errset` failure) without checking, then `_bfLcscSaveDesign` and `_bfLcscLog("PKG:{code}=DONE")` (1460-1467; legacy finish hook 1430-1437 does the same).
  - 影响：Re-exporting into an existing library/pcb folder with `duplicatePolicy: "overwrite"` (or a leftover output dir) where the new Allegro compile fails silently leaves the previous `.dra`/`.psm` on disk; `build_allegro_batch` then reports `created`/`created_with_3d`; `generator.rs:518-520` computes `ok: true`. The user believes the footprint was regenerated while an older footprint is actually used in the board.
  - 建议：Before launching Allegro for overwrite runs, delete or rename active components' `.dra`/`.psm` (and dependent `.ssm`/`.pad` if regenerated), or record pre-run file hashes/mtimes and require them to change; make the SKILL check `_bfLcscCompileSymbol`/`_bfLcscSaveDesign` return values and log `PKG:&lt;code&gt;=FAIL` on error; require the receipt `PKG:&lt;code&gt;=DONE` (not just file existence) for `created`/`created_with_3d`.

- **F119 · Medium · bug · 未核实 · 核实员未回结论** — [`Frontend/src-tauri/src/lcsc/client.rs:556`](../../Frontend/src-tauri/src/lcsc/client.rs#L556) — Search fallback accepts the first non-matching result, binding wrong part metadata and datasheet URL
  - 证据：client.rs:552-561: `let pick_for_code = |mut list| { list.iter().position(|item| item.lcsc_code.eq_ignore_ascii_case(lcsc_code)).map(|idx| list.remove(idx)).or_else(|| list.into_iter().next()) }; let search_meta = search_pro_lceda(lcsc_code, 5).ok().and_then(pick_for_code).or_else(|| search_pro_lceda_devices(lcsc_code, 5).ok().and_then(pick_for_code));`. If the product search returns fuzzy results with no exact code match (or items with empty `code`, accepted by `parse_pro_search_item`), `.or_else(|| list.into_iter().next())` returns an unrelated item and short-circuits the device-library search. `parse_standard_component` gives `search_meta` priority for mpn/manufacturer/package/description/datasheet_url/product_url/price/stock (parser_std.rs:36-105), and the bundle is cached for 7 days (client.rs:563-572).
  - 影响：For delisted/renamed or code-less search hits, the IR and generated OLB/footprint metadata can carry another part's MPN, manufacturer, description, price, and especially `datasheet_url`/`product_url`; `download_datasheet` can then save an unrelated PDF under this part's filename. The exact match available from `/api/devices/search` is never tried once the first endpoint returned any item.
  - 建议：Only accept a search hit whose `lcsc_code` exactly equals the requested code (and matches `^C\d{3,}$`); return `None` instead of `.next()` otherwise. Try both endpoints and pick the exact match, never bind metadata from a different code.

- **F118 · Medium · robustness · 未核实 · 核实员未回结论** — [`Frontend/src-tauri/src/lcsc/generator.rs:79`](../../Frontend/src-tauri/src/lcsc/generator.rs#L79) — A single invalid/failed component aborts the entire generation job
  - 证据：generator.rs:78-96: `for (idx, raw_code) in payload.lcsc_codes.iter().enumerate() { let code = client::normalize_lcsc_code(raw_code)?; let bundle = client::fetch_component_raw(app, &amp;code, false)?; let mut ir = parser_std::parse_standard_component(&amp;code, &amp;bundle)?; ... }` — all three failures use `?` and abort the whole job. In contrast `batch_fetch_components` (mod.rs:91-115) records per-code errors in `LcscFetchErrorItem`, and `LcscGenerateResult` / `LcscComponentGenStatus` are explicitly per-component.
  - 影响：In a multi-part generation batch, one malformed code, one delisted part without EasyEDA footprint data, or one transient HTTP/parse error cancels the entire job before any STEP download/OLB/Allegro work, discarding all other components the user selected. Frontend sees only one error for the first culprit.
  - 建议：Collect failures per component (like `batch_fetch_components`): push an `LcscFetchErrorItem`/warning, emit a progress event, and continue with the remaining codes; return `ok: false` with partial `components` statuses (e.g. `failed`) instead of `Err` for item-level failures.

- **F116 · Medium · bug · 未核实 · 核实员未回结论** — [`Frontend/src-tauri/src/lcsc/olb_builder.rs:311`](../../Frontend/src-tauri/src/lcsc/olb_builder.rs#L311) — Merged OLB build silently drops distinct components whose sanitized symbol names collide
  - 证据：olb_builder.rs:310-325: `let key = comp.symbol_name.to_uppercase(); if seen_in_batch.contains(&amp;key) { per_component_status.insert(..., "skipped_duplicate"); continue; }`; the merge call passes all components together (generator.rs:301-308). `symbol_name` is `sanitize_cadence_identifier(mpn)` (fixer.rs:65-91), which maps punctuation to `_`, preserves case and truncates long names with a hash. `assign_component_olb_stems` only disambiguates case/punctuation collisions for per-component file stems (generator.rs:717-760), not for merged symbol names; `LcscGenerateResult.ok` only fails on status `"failed"` (generator.rs:518-520), so `skipped_duplicate` still yields `ok: true`. `build_allegro_batch` similarly reuses the first component's `.dra/.psm` by `footprint_name.to_uppercase()` (allegro_builder.rs:85-97).
  - 影响：Two different LCSC codes whose MPNs sanitize to the same identifier (e.g. `LM358` vs `lm358`, `ABC-123` vs `ABC 123`, or same MPN from two vendors) produce only one symbol in the merged `.olb`; the second is quietly marked `skipped_duplicate`, `ok` is true, and the library is missing a requested part. If two components' `footprint_name`s collide despite different pad geometry, the second silently reuses the first footprint.
  - 建议：Disambiguate names within a batch before building (e.g. append `_&lt;lcsc_code&gt;` to colliding `symbol_name`/`footprint_name` like `assign_component_olb_stems`, or reject with an explicit error), and treat unresolved `skipped_duplicate`/`reused_in_batch` collisions as failures/warnings in `LcscGenerateResult.ok` and the summary.

### 6.2 达送审上限（140 条）未送审（40 条）


- **F80 · Medium · robustness · 未核实 · 达上限未送审** — [`Frontend/src-tauri/src/settings.rs:76`](../../Frontend/src-tauri/src/settings.rs#L76) — Settings persistence is non-atomic, unsynchronized and resets to defaults on any parse error or newly added field
  - 证据：`save_settings` performs `read_settings` -&gt; `apply_patch` -&gt; `write_settings` with no lock (settings.rs:76-80), and `write_settings` writes directly to the final path with `fs::write` (settings.rs:56-73). `read_settings` returns `SettingsState::default()` on any read or `serde_json` error (settings.rs:41-54). `SettingsState` derives `Deserialize` with only `ai_provider` defaulted (models.rs:11-20); all other fields are required.
  - 影响：Concurrent commands (`save_settings` is invoked by `runToolAction` before every tool action, `switch_cadence_version` at commands/system_cmds.rs:98, and install.rs:805) can interleave so one patch is lost, or a concurrent reader can see a truncated file, get empty defaults (e.g. empty exe paths), and a following save persists those defaults. Adding any new field to `SettingsState` without a serde default makes all existing settings.json files fail to parse, silently wiping the user's Cadence paths and AI settings on the next save.
  - 建议：Serialize settings access behind a managed mutex or process-global lock, write to a temp file and rename into place, add `#[serde(default)]` to `SettingsState` with defaults for every field, log/return parse errors instead of silently defaulting, and add a test loading a settings.json missing newer fields.

- **F99 · Medium · robustness · 未核实 · 达上限未送审** — [`Frontend/src-tauri/src/system.rs:814`](../../Frontend/src-tauri/src/system.rs#L814) — Auto-detect timeout_ms is ignored; unbounded blocking scans run on async runtime
  - 证据：Both discoverers discard the timeout: `let _timeout_ms = payload.timeout_ms.unwrap_or(DEFAULT_TIMEOUT_MS);` (system.rs:814 and 865). Callers pass 9000 ms from the frontend (store.ts:279,299), 7000 ms from install.rs:771-775, and 3000 ms from telemetry.rs:96-103. Discovery performs unchecked `fs::read_dir` (411-438), recursive registry reads (528-562), PATH/common-root scans (655-709), and `Command::new("tasklist").output()` with no timeout (1038-1056). telemetry.rs:58 runs this synchronous `build_payload` (including registry reads and two tasklist subprocesses) inside `tauri::async_runtime::spawn(async ...)` instead of spawn_blocking.
  - 影响：An unresponsive network share in PATH, a stale registry-backed path, or a hung tasklist.exe can block auto-detect/install/startup indefinitely despite the advertised timeout, stalling the startup bridge-setup flow that awaits autoDetectAllegro/autoDetectCapture. Telemetry also occupies a Tokio worker thread during blocking I/O and subprocess waits on every launch.
  - 建议：Honor the deadline: check an `Instant` budget between roots/keys, run tasklist with a killable child/timeout, or remove the unused timeout field so callers are not misled. In telemetry.rs wrap `build_payload` in `tauri::async_runtime::spawn_blocking` and run the POST after it; add a test that discovery stops after the deadline.

- **F97 · Medium · security · 未核实 · 达上限未送审** — [`Frontend/src-tauri/src/telemetry.rs:127`](../../Frontend/src-tauri/src/telemetry.rs#L127) — Startup telemetry enabled by default with stable identifiers and no in-app opt-out
  - 证据：lib.rs:98 calls `telemetry::report_startup(&amp;app.handle())` on every launch. `telemetry_endpoint` (telemetry.rs:187-205) uses runtime or compile-time `BOOMFLOW_TELEMETRY_BASE_URL`; the release workflow sets it to `https://ota.flow.boooom.cn` for the upstream repo (.github/workflows/release.yml:95,100-102). `build_payload` (85-150) sends `installation_id` (persistent UUID stored in telemetry.json, 152-172), `machine_id_hash` (unsalted SHA-256 of HKLM\SOFTWARE\Microsoft\Cryptography\MachineGuid, 262-281), app version/channel, OS name/version/build, locale, timezone, platform/arch/target, Cadence/Allegro/Capture versions, present/running booleans and dev_mode. `SettingsState` (settings.rs:11-20) has no telemetry field and no UI toggle references telemetry (only lib.rs/portable.rs comments do).
  - 影响：Official builds transmit a persistent per-install ID plus a stable per-machine identifier and detailed local environment/Cadence configuration on every startup without user consent, notice, or an in-product way to disable it. This is a privacy/compliance risk (PIPL/GDPR) and enables long-term tracking of users/devices; the unsalted MachineGuid hash can also be correlated by any software hashing the same registry value.
  - 建议：Make telemetry opt-in (default off) with a persisted setting in SettingsState, a Settings toggle, and a short privacy notice. Drop `machine_id_hash` or HMAC it with a random per-install salt stored with the installation ID; also honor the setting at startup rather than relying solely on env variables, and check the setting inside `report_startup`.

- **F12 · Medium · bug · 未核实 · 达上限未送审** — [`Frontend/src/features/boomflow/components/capture-bom-export-dialog.tsx:107`](../../Frontend/src/features/boomflow/components/capture-bom-export-dialog.tsx#L107) — BOM export bypasses transport: write failures show 'Unknown error' and XLSX bytes traverse IPC as a JSON number array
  - 证据：`handleExportBom` calls `invoke("write_binary_file", { path: filePath, bytes: Array.from(bytes) })` and `invoke("write_text_file", ...)` directly (lines 621-634), bypassing `bindApiMethod`/`normalizeApiError` (`Frontend/src/features/boomflow/api/transport.ts:29-74,118-156`). Rust `write_text_file`/`write_binary_file` return `CommandError { code, message, detail }` (`Frontend/src-tauri/src/commands/system_cmds.rs:114-157`), which rejects as a plain object, not an `Error`. `getErrorMessage` (lines 107-111) only accepts `Error` or `string` and returns `"Unknown error"` for anything else. `write_binary_file` is registered in `lib.rs:208` but has no binding in the API layer, while `writeTextFile` already exists at `api/core-api.ts:270-272`.
  - 影响：When writing fails for a common reason (target file open in Excel, removed/read-only directory, permission denied), the toast reads `Failed to export BOM: Unknown error` and discards the Rust message/code/detail. On large BOMs, `Array.from(bytes)` serializes every XLSX byte as a decimal JSON number across IPC, inflating payload size and slowing export.
  - 建议：Add `writeBinaryFile` to `core-api.ts` through transport (using base64, `tauri::ipc::Request` raw body, or a raw-capable upload command) and use the existing `boomflowApi.writeTextFile` for CSV/TSV. At minimum, make `getErrorMessage` read `message`/`code`/`detail` from plain objects or call `normalizeApiError`.

- **F42 · Medium · robustness · 未核实 · 达上限未送审** — [`Frontend/src/features/boomflow/components/capture-bom-export-dialog.tsx:556`](../../Frontend/src/features/boomflow/components/capture-bom-export-dialog.tsx#L556) — BOM export and Copy Table silently apply the dialog's preview search filter, producing partial BOMs
  - 证据：`displayRows` is `bomResult.rows` filtered by `bomSearch` (lines 476-486). `buildCurrentMatrix` uses `rows: displayRows` (lines 529-542), and both `handleCopyBomTsv` (lines 544-554) and `handleExportBom` (lines 556-573) consume `displayRows`. The export button is labelled simply 'Export BOM' (line 1445) and nothing warns that the file is a searched subset; unlike the separate Property Manager scope tabs (all vs filtered), the dialog's search always filters export.
  - 影响：Typing a search string to inspect a line and then clicking Export BOM writes only matching rows (with original non-contiguous indexes), yielding a silently incomplete BOM for assembly. Copy Table has the same behavior.
  - 建议：Export/copy `bomResult.rows` unless the user explicitly opts into 'filtered', or show a warning/banner and change the button label to 'Export N filtered rows' whenever `bomSearch` is non-empty.

- **F40 · Medium · security · 未核实 · 达上限未送审** — [`Frontend/src/features/boomflow/lib/bom-export.ts:337`](../../Frontend/src/features/boomflow/lib/bom-export.ts#L337) — CSV/TSV BOM exports and copied tables are vulnerable to spreadsheet formula injection
  - 证据：`escapeCsv` only quotes cells matching `/[",\n\r]/` and never neutralizes leading formula triggers: `const escapeCsv = (raw) =&gt; { const str = String(raw ?? ""); return /[",\n\r]/.test(str) ? `"${str.replace(/"/g, '""')}"` : str; }` (lines 337-344). `buildTsvContent`'s `cleanCell` similarly only replaces `[\t\r\n]+` (lines 353-354). Cells are arbitrary Capture property strings from `row.values` (buildBomTableMatrix line 326), exported as .csv/.tsv by capture-bom-export-dialog.tsx:588-593, 630-634 and copied as TSV at lines 544-550.
  - 影响：Property values beginning with `=`, `+`, `-` or `@` (Value, Description, Manufacturer, custom columns) are evaluated as formulas when the CSV/TSV is opened in Excel/Sheets or pasted from the clipboard (e.g. `=HYPERLINK(...)`, `=WEBSERVICE(...)`, legacy DDE). A malicious or untrusted schematic/library is enough. The xlsx path uses `t="inlineStr"` and is not affected.
  - 建议：For string cells in CSV/TSV, prefix values whose first non-space character is `= + - @` or a tab/CR with a single quote (or `\t`) before quoting; keep numeric cells untouched. Add unit tests for the sanitizer.

- **F2 · Medium · bug · 未核实 · 达上限未送审** — [`Frontend/src/features/boomflow/tools/definitions.ts:264`](../../Frontend/src/features/boomflow/tools/definitions.ts#L264) — PCB Design QA declares fullWidth/flexFill but has no wide-mode expansion or toggle
  - 证据：`design-qa` is registered with `layout: { flexFill: true, fullWidth: true }` (definitions.ts:262-265), but `views/design-qa/` contains zero references to `setWindowSize`, `loadWideModePref`, `WIDE_*`, or `window.innerWidth` (grep). All other full-width tools each implement `runWindowWidthTransition` plus a toggle button: footprint-hub-view.tsx:459-529/2425, ibom-view.tsx:255-325/2346, pcb-diff-view.tsx:201-266/1682, capture-property-manager-view.tsx:481-559/1730, quick-export-workbench.tsx:134-164/622. `layout.fullWidth` only removes the `max-w-5xl` wrapper (app-content.tsx:52-53,270-271); AppContent never resizes the window for it. Design QA's split workbench is gated on Tailwind `lg:` (design-qa-view.tsx:856: `grid ... lg:grid-cols-[270px_minmax(0,1fr)]`).
  - 影响：The Tauri window opens at 400px with minWidth 400 (tauri.conf.json:17-21) and the header has no maximize button. In normal use PCB Design QA renders in a 400px single column with rule tree and issue table stacked, and users have no in-app control to enter the intended wide layout (they would have to manually drag the undecorated window past 1024px). It also exposes a trap for future tools: setting `fullWidth` looks like it enables wide mode, but expansion is copy-pasted per view.
  - 建议：Move width transition/toggle into shared shell code (e.g. a `useWideWindowMode({toolId,width,breakpoint})` hook or an AppContent toolbar driven by an explicit `wideMode` layout field) and wire `design-qa` to it; make `fullWidth` semantics explicit in `ToolLayoutSpec`.

- **F3 · Medium · robustness · 未核实 · 达上限未送审** — [`Frontend/src/features/boomflow/utils.ts:275`](../../Frontend/src/features/boomflow/utils.ts#L275) — Bridge setup errors lose backend code/detail after store rethrows a plain ResolvedError
  - 证据：`resolveError` only reads `(error as {meta?}).meta` (utils.ts:275-281) and never top-level `{code,message,detail}`. Store actions resolve an API error and `throw resolved` as a plain object (store.ts:222-225 for switchCadenceVersion, 387-389/418-420 for session/design selection, 472-475 for setupBridge). Callers catch that object and run `resolveError` again: settings-view.tsx:206-210 and 223-227, startup-bridge-setup-dialog.tsx:185-193 and 249-254, app-footer.tsx:296-313. On the second pass `detail` becomes `""` and code falls back to the fallbackCode. Worse, `setupBridge`'s own catch only logs `resolved.message` (store.ts:474), never `resolved.detail`.
  - 影响：On first-run bridge installation/repair failure, Rust `CommandError.detail` (the concrete missing file, registry, or permission cause) is dropped from both toasts and the process log; only the generic message survives. Any caller using `formatResolvedError(resolveError(err))` receives an empty detail for store-thrown errors.
  - 建议：Have `resolveError` accept an existing `ResolvedError` shape (`{code,message,detail}` at top level), or throw `Object.assign(new Error(resolved.message), {meta: resolved})` from store actions; use `logError(resolved)` in `setupBridge`'s catch and stop re-resolving already-resolved errors in callers.

- **F68 · Medium · bug · 未核实 · 达上限未送审** — [`Frontend/src/features/boomflow/views/add-dyn-shape-view.tsx:55`](../../Frontend/src/features/boomflow/views/add-dyn-shape-view.tsx#L55) — AddDynShape exposes shape/fill/void/priority options that SKILL ignores and always creates a full-extent BOUNDARY shape
  - 证据：The view collects and sends `shapeType`, `fillType`, `voidSpacingMils`, `thermalReliefGap`, and `priority` (add-dyn-shape-view.tsx:22-29, 55-64); Rust `add_dyn_shape` forwards all of them positionally (Frontend/src-tauri/src/commands/allegro_cmds.rs:267-284). SKILL `boomflow_AddDynShape_Run` (Cadence/allegro/tools/add_dyn_shape.il:78-139) receives them but only uses `netName`, `layer`, and `thermalReliefWidth`; `createKeepout` is stored (:119-129) and never read. `boomflow_AddDynShape_action` (:19-49) unconditionally builds a rectangle from `axlExtentDB()` and writes it to `BOUNDARY/&lt;layer&gt;`, independent of shapeType/fillType/spacing/gap/priority.
  - 影响：Choosing CIRCLE/POLYGON, HATCHED/OUTLINE, different void spacing, thermal gap, or priority silently produces the same full-board-extent rectangular BOUNDARY shape, which modifies the board differently from what the UI promises. The tool is marked maintenance-only (definitions.ts:309) but still reachable by URL and directly backed by a command.
  - 建议：Implement the advertised options in the SKILL action (or trim the UI/payload to the supported subset and label it accurately), have SKILL reject unsupported combinations instead of silently ignoring them, and add a test tying each payload field to its SKILL effect.

- **F67 · Medium · bug · 未核实 · 达上限未送审** — [`Frontend/src/features/boomflow/views/auto-via-view.tsx:81`](../../Frontend/src/features/boomflow/views/auto-via-view.tsx#L81) — AutoVia UI options (viaType, layer range) are ignored by the SKILL implementation
  - 证据：The form offers fixed `VIA/MICROVIA/BLIND/BURIED` (auto-via-view.tsx:131-134) and a layer-range text input defaulting to `1-2` (:50, :174-186), and sends both in the payload (:79-85). Rust `auto_via` forwards `layers` as the fifth positional argument (Frontend/src-tauri/src/commands/allegro_cmds.rs:78, 94-107). SKILL `boomflow_AutoVia_Run(netName viaName spacingMils gridMils @optional layers)` (Cadence/allegro/tools/auto_via.il:187-268) never reads `layers`; it only tries to match `viaName` against names of existing board via padstacks and, when nothing matches, silently keeps the default `viasel` (:221-231) instead of erroring.
  - 影响：Selecting Microvia/Blind/Buried or a layer span like '1-2' still places the board's default via padstack over the full matrix, silently modifying the PCB with the wrong via type/span; the layer field is inert. The tool is marked `badge: "maintenance"` (definitions.ts:273) yet still reachable by direct route.
  - 建议：Expose the board's real via padstack names through a context getter and make `viaName` match those; return `AUTO_VIA_FAILED` when an explicitly requested via is unmatched, implement layer-span filtering in the matrix routine (or remove the `layers` input/argument), and gate the view if the feature is unsupported.

- **F41 · Medium · robustness · 未核实 · 达上限未送审** — [`Frontend/src/features/boomflow/views/capture-property-manager-view.tsx:796`](../../Frontend/src/features/boomflow/views/capture-property-manager-view.tsx#L796) — Property Manager auto-load failures are silent and leave previous-scope rows displayed under the newly selected scope tab
  - 证据：The auto-load effect calls `void handleReadData(scope, true)` with `silent = true` (lines 794-798). In `handleReadData` the catch only toasts when `!silent` and never clears `data` (lines 782-786); rendering still uses `data.items` (line 2338; filteredItems line 678) while the active tab is bound to `scope` state (lines 1847-1881). `data.scope` from the response is never compared to `scope`.
  - 影响：After switching scope (e.g. design -&gt; page/selection), a failed or timed-out `get_capture_property_manager_data` call ends loading with no error message and highlights the new tab while the table still lists the old scope's parts. The user may stage and apply edits believing they target the selected scope; failures during Refresh/initial load are equally invisible.
  - 建议：Surface errors for auto-loads (toast or inline banner), clear or clearly mark stale data when scope changes, and gate rendering on `data.scope === scope` (or store data per scope / use a request sequence guard).

- **F39 · Medium · bug · 未核实 · 达上限未送审** — [`Frontend/src/features/boomflow/views/capture-property-manager-view.tsx:1068`](../../Frontend/src/features/boomflow/views/capture-property-manager-view.tsx#L1068) — Reference (RefDes) column is only protected in Delete; fill-down, fill-drag, paste and Find &amp; Replace can mass-duplicate Part Reference values
  - 证据：The Reference column is `{ key: "__refdes__", propName: "Part Reference", readOnly: false, isRefdes: true }` (lines 641-648). Delete/Backspace explicitly skips it: `if (!colDef || colDef.readOnly || colDef.isPage || colDef.isRefdes) continue;` (line 1396), but the other bulk writers check only `readOnly || isPage`: handleFillDown (line 1068), finishFillDrag (line 1110), handleDoubleClickFillHandle (line 1171), applyPastedText (lines 1234, 1251), and handleBatchReplace when replaceScope === 'activeCol' (lines 1465-1469, where activeColDef only must be non-readOnly). A row-header click selects the whole row including Reference (lines 2600-2604).
  - 影响：Ctrl+D, a fill-handle drag, a single-value paste, or an active-column replace over a multi-row selection stages the same Part Reference for every row. Apply sends them through batch_apply_capture_property_edits without uniqueness validation (property_manager.tcl:1207-1330), producing duplicate designators in Capture and breaking netlists/BOM. The explicit Delete guard shows the column is meant to be protected from accidental bulk overwrites.
  - 建议：Introduce a shared `isBulkEditableCol(colDef)` helper (`!readOnly &amp;&amp; !isPage &amp;&amp; !isRefdes`) and use it in fill/paste/replace; before apply, detect duplicate candidate Part References against the existing set and block with an explanation.

- **F61 · Medium · robustness · 未核实 · 达上限未送审** — [`Frontend/src/features/boomflow/views/custom-skill-view.tsx:576`](../../Frontend/src/features/boomflow/views/custom-skill-view.tsx#L576) — Deleting a hosted custom SKILL is a single unconfirmed click with no undo
  - 证据：Manager cards render an `X` button adjacent to the view-source button (1574-1613) whose `onClick` calls `void handleDeleteSkill(skill)` directly; `handleDeleteSkill` immediately awaits `boomflowApi.customSkillDelete({ skillId: skill.id })` (576), with no confirmation dialog or undo. Backend `custom_skill_delete` removes the registry entry, session password, and `fs::remove_dir_all(&amp;skill_dir)` (`custom_skill.rs:3452-3468`). Drag/paste imports have empty `originalPath` (`custom-skill-view.tsx:537-570`), so `skill_dir` is the only copy.
  - 影响：A misclick permanently deletes the user's imported script and its saved password; unlike ENV shortcuts there is no backup or undo stack. There is no recovery for drag-and-drop imports.
  - 建议：Show a confirmation AlertDialog naming the skill (and warn when `originalPath` is empty) before calling `customSkillDelete`; consider soft-deleting into a trash folder or keeping a backup, and disable the button while `working`.

- **F59 · Medium · concurrency · 未核实 · 达上限未送审** — [`Frontend/src/features/boomflow/views/custom-skill-view.tsx:659`](../../Frontend/src/features/boomflow/views/custom-skill-view.tsx#L659) — Custom SKILL dispatch/close responses are unsequenced and uncancelled, allowing stale form state to overwrite a newer skill session
  - 证据：`handleDispatchEvent` awaits `customSkillDispatchEvent` and then unconditionally calls `applyHostResponse(resp)` with NO `skillId` argument (line 673; store lines 133-143 then write `activeForms`, `lastLaunchMode`, `lastError` into the global store while leaving `runningSkillId` untouched) and clears `working` in `finally` (685). `handleCloseForm` is identical (691-712). Unlike `launchSkill`, there is no `launchSeqRef` guard, no unmount cancellation. On the Rust side `custom_skill_dispatch_event` (`custom_skill.rs:3867-3876`) does NOT take `skill_lifecycle_lock` (launch at 3605 does), and each request opens its own TCP connection (`bridge.rs:246-260`) while the Go bridge dispatches per connection and queues by arrival (`Native/cadence_bridge_server/main.go:550,688`).
  - 影响：A slow callback (dispatch timeout is 45s) followed by navigating Home leaves the dispatch in flight; after the view cleanup clears the store, the late response repopulates `activeForms` with the old skill's form. Opening a different skill from a Home card then calls `setLastError(null, skill.id)` which sets `runningSkillId` (line 265), making `isSessionForCurrentSkill` true while the stale `activeForms` are still present, so the old skill's form renders under the new skill's header until (or unless) the new launch response replaces it. The same lack of ordering lets concurrent or reordered dispatches roll back newer field values and clear `working` early.
  - 建议：Give each session a sequence/token and always pass the expected skillId to `applyHostResponse`; ignore responses when the view is unmounted or the token changed. Serialize dispatches through a promise queue (or ref count) instead of a boolean `working`, and take `skill_lifecycle_lock` (or a per-session mutex) in `custom_skill_dispatch_event`/`custom_skill_close_form`.

- **F53 · Medium · robustness · 未核实 · 达上限未送审** — [`Frontend/src/features/boomflow/views/design-qa/design-qa-view.tsx:401`](../../Frontend/src/features/boomflow/views/design-qa/design-qa-view.tsx#L401) — Waiver save failures leave UI optimistically waived; overlapping saves can lose entries
  - 证据：`persistWaivers` calls `setWaivers(nextWaivers)` and `setResultsByRule(prev =&gt; applyWaiversClientSide(prev, nextWaivers))` before awaiting `designQaSaveWaivers` (399-412); the catch only toasts (410) with no rollback. Each save sends the whole array, and Rust `save_waivers` performs read-modify-write plus `fs::write` without locking (src-tauri/src/design_qa.rs:585-616), while `handleWaiveItem`/`handleUnwaiveItem` fire saves without serialization (416-435).
  - 影响：If the waivers JSON cannot be written (locked/unwritable AppData), the UI shows items waived and rule status downgraded while nothing is persisted; the next scan (server-applied waivers) silently un-waives them, and an exported report based on displayed state mismatches the stored waivers. Rapid successive waives can let the slower write overwrite the newer array.
  - 建议：Persist before committing UI state or snapshot and roll back `waivers`/`resultsByRule` on error; serialize saves via a promise queue/version counter; make the Rust write atomic (temp file + rename) under a mutex.

- **F51 · Medium · bug · 未核实 · 达上限未送审** — [`Frontend/src/features/boomflow/views/design-qa/qa-issue-table.tsx:234`](../../Frontend/src/features/boomflow/views/design-qa/qa-issue-table.tsx#L234) — Focusing non-spatial QA issues sends (0,0) and zooms Allegro to the board origin
  - 证据：Every row is clickable (`onClick={() =&gt; onFocus(item)}`, 234; focus button 294) and `handleFocusItem` always sends `x: current.x, y: current.y, bbox: current.bbox, layer: current.layer` (design-qa-view.tsx:322-331). SKILL emits `general_design_unit`, `process_via_kind`, and `process_copper_rate` items with `0.0 0.0 nil nil` (Cadence/allegro/tools/design_qa.il:1045-1050, 2018-2024, 2619-2683); `boomflow_QA_FocusItem` then builds `winBox` around x/y +/-65 mil (3253-3255) and unconditionally calls `axlWindowBoxSet(winBox)` (3296).
  - 影响：Clicking or arrow-navigating to via-kind, design-unit or copper-rate rows jumps the Allegro viewport to (0,0) with a focus marker off the board; outer copper-rate items also create a saved view because their layer string is `ETCH/TOP`.
  - 建议：Mark non-spatial findings explicitly or treat `bbox === null &amp;&amp; !layer &amp;&amp; x === 0 &amp;&amp; y === 0` as non-focusable (hide/disable focus affordance and skip `design_qa_focus_item`); also guard `boomflow_QA_FocusItem` to skip `axlWindowBoxSet` when no valid anchor exists.

- **F50 · Medium · bug · 未核实 · 达上限未送审** — [`Frontend/src/features/boomflow/views/design-qa/qa-issue-table.tsx:479`](../../Frontend/src/features/boomflow/views/design-qa/qa-issue-table.tsx#L479) — Global ArrowUp/ArrowDown handler steals keys from Radix selects/dialogs and issues Allegro focus calls
  - 证据：A window `keydown` listener (474-502) ignores only `waiveTarget` and the tag names `INPUT`/`TEXTAREA`/`SELECT` (477-480); it never checks `e.defaultPrevented`, open dialogs, or listboxes. Radix Select triggers/content and dialog buttons render as button/div (components/ui/select.tsx:4, dialog.tsx:4), and both the layer-filter Select and QaConfigDrawer (design-qa-view.tsx:881-892) stay mounted while the listener is active. Every arrow key then runs `e.preventDefault()` (482) and `onFocusItem(nextRow.item)` (497).
  - 影响：Operating the layer-filter Select, any threshold/artwork Select in the Config drawer, or pressing arrows inside an open dialog/popover both moves issue focus and calls `design_qa_focus_item` in Allegro, causing unexpected zooms/overlays and interfering with normal keyboard selection.
  - 建议：Skip when `e.defaultPrevented` or when the event target is inside `[role=dialog]`, `[role=listbox]`, `[role=menu]`, or any non-table control; prefer an `onKeyDown` handler on a focusable table container instead of a global window listener.

- **F52 · Medium · bug · 未核实 · 达上限未送审** — [`Frontend/src/features/boomflow/views/design-qa/qa-presets.ts:274`](../../Frontend/src/features/boomflow/views/design-qa/qa-presets.ts#L274) — Disabling all QA rules does not persist — reload re-enables all 28 rules
  - 证据：`loadDesignQaPrefs` filters stored IDs then uses `enabledRuleIds: enabled.length &gt; 0 ? enabled : fallback.enabledRuleIds` (266-275), where `fallback` is `defaultDesignQaPrefs()` containing every rule (250-256). The UI permits unchecking all rules (category/rule checkboxes; Run is then disabled at design-qa-view.tsx:671) and `saveDesignQaPrefs` writes the empty array (283-290).
  - 影响：A user who intentionally unchecks everything (e.g. to reset or stage a single-rule run) finds all 28 rules re-enabled after switching tools or restarting; pressing Run then executes the entire catalog instead of the intended selection.
  - 建议：Treat an explicitly stored empty array as valid (`Array.isArray(parsed.enabledRuleIds) ? enabled : fallback.enabledRuleIds`) and use the fallback only when the field is missing or malformed.

- **F69 · Medium · bug · 未核实 · 达上限未送审** — [`Frontend/src/features/boomflow/views/export-symbol-view.tsx:110`](../../Frontend/src/features/boomflow/views/export-symbol-view.tsx#L110) — Export symbols reports success even when Allegro exported nothing
  - 证据：`handleExport` treats any resolved promise as full success and toasts `exportedSymbols` with `selectedSymbols.size` (export-symbol-view.tsx:104-110). Backend `export_symbols` discards the SKILL result with `let _ = bridge::execute_allegro_expression(...)` (Frontend/src-tauri/src/commands/allegro_cmds.rs:351-359) and never calls `validate_allegro_result`/`parse_skill_json_*`. `boomflow_ExportSymbols` returns `t` even when `axlDBExportSymbol` fails for every symbol (Cadence/allegro/tools/export_symbol.il:81-89) and returns `nil` on missing symbol list/dir/no design (:60-78); `allegro_expression_on_port` returns `Ok` for any response status (Frontend/src-tauri/src/bridge.rs:1266-1271). Additionally `selectedSymbols` is never pruned when `loadSymbols` refreshes `symbols` (export-symbol-view.tsx:28, 46-48).
  - 影响：When the output directory is invalid, no design is open, or every per-symbol export fails, the UI shows a green 'Exported N symbols' toast with the output path while zero `.dra` files were written; stale selections from a previous design can also be exported/counted.
  - 建议：Return JSON counts `{exported, failed, errors[]}` from the SKILL, parse and validate it in `export_symbols` (fail when exported == 0 or report partial failures), surface actual counts/errors in the view, and prune `selectedSymbols` against the refreshed symbol list.

- **F22 · Medium · robustness · 未核实 · 达上限未送审** — [`Frontend/src/features/boomflow/views/footprint-hub/edit-batch-panel.tsx:105`](../../Frontend/src/features/boomflow/views/footprint-hub/edit-batch-panel.tsx#L105) — Empty coordinate inputs silently become 0 and stage pin/text moves to the origin
  - 证据：`toMm` (104-108) does `const n = Number(valStr); if (!Number.isFinite(n)) return null; const` — `Number("")` and `Number("  ")` are 0, not NaN. `stagePinUpdate` (273-276) and `stageTextSave` (412-413) only reject `null`, and rotation uses `Number(pinRot)`/`Number(txtRot)` with the same coercion. Clearing the X/Y field and clicking 暂存修改/暂存字符修改 therefore stages `xMm: 0` / `yMm: 0` without the validation toast.
  - 影响：A blank coordinate field is accepted and stages the pin or text at (0,0); if the user then clicks 写入保存 .dra the .dra is written with the pad/text at the origin. A blank rotation similarly becomes 0 degrees.
  - 建议：Reject empty/whitespace input in toMm and rotation parsing (return null when `!valStr.trim()`); keep the raw string mirror only while typing and validate again on stage.

- **F18 · Medium · bug · 未核实 · 达上限未送审** — [`Frontend/src/features/boomflow/views/footprint-hub/footprint-canvas.tsx:578`](../../Frontend/src/features/boomflow/views/footprint-hub/footprint-canvas.tsx#L578) — Diff view renders unchanged pins of footprint B as "only B" and ignores showSame/showOnlyB
  - 证据：The B-side call at lines 574-583 passes `new Set()` as `sameSet`, although `computeFootprintDiff` computes and returns `samePinIdxB` (geometry.ts:824-825, 874, 918) and no other consumer exists (grep confirms). In `drawDiffPins` (532-562) `isSame` is therefore always false for B: unchanged pins are not filtered by `showSame` (line 546), not filtered by `showOnlyB` (line 547), and are filled with `pal.diffOnlyB` (line 554 `ctx.fillStyle = isSame ? pal.diffSame : onlyColor`).
  - 影响：In Diff mode every identical pin on B is painted cyan as if it existed only in B, and the "显示一致" / "显示 B (青)" toggles have no effect on unchanged B pins. Two identical footprints still look like the entire B footprint differs, misleading pad-outline/location review.
  - 建议：Pass `diffResult.samePinIdxB` instead of `new Set()` and add a classification test for diff pin rendering under all combinations of showSame/showOnlyA/showOnlyB.

- **F1 · Medium · bug · 未核实 · 达上限未送审** — [`Frontend/src/features/boomflow/views/footprint-hub/footprint-hub-view.tsx:502`](../../Frontend/src/features/boomflow/views/footprint-hub/footprint-hub-view.tsx#L502) — Wide-mode breakpoint ignores UI zoom in Footprint Hub (and Quick Export)
  - 证据：After expanding, `setIsWide(nextWide ? window.innerWidth &gt;= WIDE_BREAKPOINT_PX : false);` (line 502) and the resize handler (451-454) compare raw `window.innerWidth` with `WIDE_BREAKPOINT_PX = 860` (line 77). The shell and newer wide tools use `getLogicalWindowWidth()` (= `window.innerWidth * uiScale`, utils.ts:449-454) precisely because StyleProvider calls native `setWindowZoom(uiScale)` (components/style-provider.tsx:209-215; Frontend/src-tauri/src/commands/window_cmds.rs:80-93), which shrinks CSS viewport width; see app-content.tsx:68,80,84,100 and ibom-view.tsx:249,302 / pcb-diff-view.tsx:195,243. Quick Export has the same raw `innerWidth` comparison at quick-export-workbench.tsx:128 (and :100).
  - 影响：With Display Scale 150% (UI_SCALE_OPTIONS allows up to 1.5 in components/style-options.ts:118-132), expanding Footprint Hub to 1240px yields `window.innerWidth` ~827 &lt; 860, so the post-transition line and the next resize event force `isWide=false`: the window is 1240px wide but the workbench stays in narrow single-pane layout. Quick Export (980px target vs 780 breakpoint) flips back to narrow at 135%/150% on resize.
  - 建议：Use `getLogicalWindowWidth()` for all wide-mode width checks (footprint-hub-view.tsx:195,453,502,512; quick-export-workbench.tsx:100,128,161) and preferably fold the five duplicated transition implementations into one shared scale-aware hook.

- **F23 · Medium · performance · 未核实 · 达上限未送审** — [`Frontend/src/features/boomflow/views/footprint-hub/footprint-hub-view.tsx:587`](../../Frontend/src/features/boomflow/views/footprint-hub/footprint-hub-view.tsx#L587) — Every indexing chunk triggers a full directory rescan and full catalog IPC transfer
  - 证据：In the progress subscription, each `phase === "chunk"` event calls `boomflowApi.footprintHubScan(cfg)` (582-594) with no coalescing or in-flight guard. Backend `footprint_hub_scan` (src-tauri/src/footprint_hub.rs:4083-4098) runs `build_scan_result` (1196-1229), which re-walks every configured dra/psm/pad directory and additionally walks each dra/psm dir again to harvest .pad names (1216-1229), then returns the whole catalog. `index_batch` emits one "chunk" event per batch (footprint_hub.rs:4280-4291; default batch 80 at 4202).
  - 影响：Indexing N footprints issues about N/80 concurrent full-tree scans plus full JSON catalog serializations on top of the Allegro exports. Overlapping scans are unordered, so an earlier slower scan can resolve later and transiently replace `items` with an older snapshot. On synced/network libraries this adds noticeable I/O and CPU contention.
  - 建议：Include a partial scan/summary (or changed ids) in the chunk event, or add a cache-only snapshot command that does not re-walk directories; skip scheduling a scan while one is in flight and throttle to the latest chunk.

- **F19 · Medium · bug · 未核实 · 达上限未送审** — [`Frontend/src/features/boomflow/views/footprint-hub/footprint-hub-view.tsx:689`](../../Frontend/src/features/boomflow/views/footprint-hub/footprint-hub-view.tsx#L689) — Stale selectedPin survives selecting an item with cached loadError, allowing cross-footprint pin edits
  - 证据：Cached-error shortcut lines 689-695: `if (meta?.indexed &amp;&amp; meta.loadError) { if (target === "primary") { setDetailLoading(false); setActiveFp(null); setDetailError(meta.loadError); } return; }` never clears `selectedPin`, unlike the cache-hit path (line 683) and catch path (line 762). The `activeId` effect (lines 285-291) resets pendingPins/pendingTexts/pendingPlaceBound/selectedTextIdx/liveTextDraft but not selectedPin.
  - 影响：After selecting a pin on footprint A, selecting footprint B whose index entry has a cached loadError leaves A's pin shown in the inspector and fed to EditBatchPanel (activeItem=B, activeFp=null, selectedPin=A's pin). Staging "暂存修改" then "写入保存 .dra" calls handleApplyDraEdits (977-1026) with current=B and A's pin payload, so B's .dra can be modified at A's pin coordinates (or fail) — an edit scoped to the wrong footprint.
  - 建议：Clear `selectedPin` and `hoveredPin` whenever the active footprint changes or becomes unavailable (in the activeId effect and before every early return in loadFootprintDetail), and disable pin/text edit controls when `activeFp` is null or `detailError` is set.

- **F21 · Medium · bug · 未核实 · 达上限未送审** — [`Frontend/src/features/boomflow/views/footprint-hub/footprint-hub-view.tsx:852`](../../Frontend/src/features/boomflow/views/footprint-hub/footprint-hub-view.tsx#L852) — Global keydown shortcuts ignore Ctrl/Meta modifiers: Ctrl+V paste also flips the footprint
  - 证据：The `onKey` handler (851-868) only skips INPUT/TEXTAREA/SELECT targets and never checks `e.ctrlKey/metaKey/altKey`: `const k = e.key.toLowerCase(); if (k === "f") canvasRef.current?.fitView(); else if (k === "v") setFlipX((v) =&gt; !v);` (855-857). The window paste handler (834-848) listens for image clipboard paste, so pressing Ctrl+V to drop in a datasheet screenshot runs onKey first and toggles flipX; Ctrl+F/Ctrl+M/Ctrl+U trigger fit/measure/unit. The listener also stays active while PadEditorDialog/DirsDialog are open whenever focus is on a button/switch rather than an input.
  - 影响：Every clipboard paste flips the footprint and overlay horizontally; stray Ctrl+letter presses mutate view state; shortcuts leak into modal editors.
  - 建议：Return early on `e.ctrlKey || e.metaKey || e.altKey` or `e.defaultPrevented`, and ignore events when a dialog is open (padEditorOpen/dirsOpen) or the target is inside `[role="dialog"]`.

- **F20 · Medium · concurrency · 未核实 · 达上限未送审** — [`Frontend/src/features/boomflow/views/footprint-hub/footprint-hub-view.tsx:1049`](../../Frontend/src/features/boomflow/views/footprint-hub/footprint-hub-view.tsx#L1049) — Batch-normalize reload and compare-detail loads can overwrite a newer selection with stale results
  - 证据：`handleBatchNormalize` captures `activeId` when invoked and after the long RPC runs `if (activeId) { void loadFootprintDetail(activeId, "primary", false); }` (1049-1051). Catalog clicks remain enabled while `busy`; `loadFootprintDetail` bumps the single global `loadSeqRef` only for primary (line 699) and discards any earlier primary load (738, 758), so selecting item B during the batch either has its in-flight load discarded or is overwritten by A's detail, leaving `activeId === B.id` with `activeFp` compiled from A. Separately, compare loads get `seq = 0` and skip the sequence checks entirely (699, 738, 758, 771-773): picking compare B1 (slow parse) then B2 (cached) lets B1 resolve last and `setCompareFp(compiled B1)` while `compareId` shows B2.
  - 影响：Canvas, inspector and edit targets disagree: the canvas shows footprint A while the selected catalog item is B, so subsequent pending edits and "编辑 .pad" act on B while the user is looking at A; the diff can compute against the wrong B footprint.
  - 建议：Keep an `activeIdRef` and only reload after a batch if it still equals the captured id (or reload the currently selected id); give compare loads their own sequence counter and apply the same stale-response guard to compareFp/compareLoading.

- **F70 · Medium · bug · 未核实 · 达上限未送审** — [`Frontend/src/features/boomflow/views/library-creator/lcsc-generate-dialog.tsx:87`](../../Frontend/src/features/boomflow/views/library-creator/lcsc-generate-dialog.tsx#L87) — Generate dialog resets prefs, progress and generated result whenever Capture bridge readiness changes
  - 证据：The initialization effect (lcsc-generate-dialog.tsx:87-98) depends on `[open, autoPlaceAfterGenerate, captureBridgeReady, refreshCadenceEnv]`; its body reloads `loadLcscPrefs()`, overwrites `prefs` and `autoPlace`, and sets `result` and `progress` to null. `captureBridgeReady` is derived from the polled store (`:69-71`; store.ts:349-356 refreshed by app-footer.tsx:228-272).
  - 影响：If the dialog is open while OrCAD Capture starts, stops, reconnects, or switches design — the exact action SearchFlow prompts the user to take (search-flow.tsx:378-380) — the effect re-runs and wipes an already-displayed generation result, discards edited prefs/checkbox choices (reloading from localStorage), and clears progress while `busy` may still be true.
  - 建议：Split the effect: load prefs/reset result only when the dialog transitions to open (depend on `open`/`autoPlaceAfterGenerate` only, guard with a ref), and read `captureBridgeReady` at action time inside `handleGenerate` (it already does) instead of re-running initialization on every bridge change.

- **F71 · Medium · robustness · 未核实 · 达上限未送审** — [`Frontend/src/features/boomflow/views/library-creator/search-flow.tsx:145`](../../Frontend/src/features/boomflow/views/library-creator/search-flow.tsx#L145) — Stale preview fetch failure overwrites the error state of the currently previewed part
  - 证据：`loadPreview` clears `previewError` when switching to a new code (:127) but its catch unconditionally calls `setPreviewError(msg)` (:140-146) without checking that `code` still equals the active preview; only `setPreviewLoadingCode` is guarded (`curr === code ? null : curr`, :147). The render shows the error whenever `!isLoadingActivePreview` (:954-958) even while a valid preview for another part is rendered (:971).
  - 影响：Clicking result A then quickly B where A's `lcsc_fetch_component` rejects after B resolves leaves A's destructive error alert above B's valid preview and keeps it there (and suppresses the empty state) until another preview is loaded, making a working part look broken.
  - 建议：Track the active code in a ref or key errors by code like `meshErrorByUuid` (:102), and only set `previewError` if the failing request is still current (or use a request token/AbortController); clear the error when switching codes as now.

- **F29 · Medium · bug · 未核实 · 达上限未送审** — [`Frontend/src/features/boomflow/views/pcb-diff/pcb-diff-canvas.tsx:1430`](../../Frontend/src/features/boomflow/views/pcb-diff/pcb-diff-canvas.tsx#L1430) — Switching layer via diff-list selection refits camera and discards focusBbox
  - 证据：`flipSign` depends on activeLayer+mirrorBack (line 836); `computeFitCamera` depends on `flipSign` (lines 862-898); the ResizeObserver effect depends on `computeFitCamera` (line 1440) and re-creates observers whose callback sees freshly initialized `lastW = 0`, hence `wasFirst = lastW === 0` is always true and line 1430 executes `camRef.current = computeFitCamera()`. The auto-fit effect (lines 1443-1447) also depends on `fitView`, which depends on `computeFitCamera`, so it re-runs a rAF `fitView()` whenever flipSign changes. In pcb-diff-view.tsx:919-929 a list click does `setActiveLayer("BOTTOM_ALL")` / `setActiveLayer("TOP_ALL")` and then synchronously calls `canvasRef.current?.focusBbox(c.focusBb)` with the old render's flipSign closure; after React commits, the effects reset `camRef.current` to the fit camera.
  - 影响：With the default `mirrorBack=true` and `activeLayer="TOP_ALL"`, clicking any changed bottom-side component in the left diff list (or a top-side component while viewing BOTTOM_ALL) switches the layer but the view zooms back to the full-board Fit instead of centering on the component. In addition, every recomputation of `diff` (each manual-offset nudge or alignment-mode switch) changes `getUnionBbox` → `computeFitCamera` → tears down/recreates the ResizeObserver and resets the user's current zoom/pan to fit.
  - 建议：Decouple camera initialization from `computeFitCamera` identity: make the ResizeObserver effect depend only on `viewMode`, read the latest fit function from a ref, and only auto-fit on actual board identity / viewMode changes (not on flipSign or diff changes). If layer flips should refit, do it after applying a pending focus request (store the requested focus bbox, apply it in the effect that handles layer change), and compute focus using the same flipSign the next render will use (or focus in world coordinates independent of layer mirroring).

- **F30 · Medium · bug · 未核实 · 达上限未送审** — [`Frontend/src/features/boomflow/views/pcb-diff/pcb-diff-engine.ts:221`](../../Frontend/src/features/boomflow/views/pcb-diff/pcb-diff-engine.ts#L221) — Diff key functions omit geometry-defining fields, causing silent false negatives
  - 证据：drawingKey text branch: `if (d.text &amp;&amp; d.pos) { return `DT:${d.text}:${q(d.pos[0] + ox)}:${q(d.pos[1] + oy)}:${q(d.angle || 0, 1)}`; }` (lines 221-223) ignores height, width, thickness, justify, mirrored attr and ref/val flags. Unrecognized drawing types fall through to `return `DO:${d.type || "?"}`` (line 240), so every `type:"rect"` drawing (supported by ibom-canvas.tsx:295 and pcb-diff-canvas.tsx:183) hashes to the same `DO:rect` key and all polygon/curve items collapse similarly. padKeysForSide (lines 251-253) keys pads as `P:pos:size:angle:shape:drillsize:net` and omits `svgpath`, `polygons`, `radius`, `offset`, `drillshape` and `pin`. zoneKey polygon fallback (lines 210-213) only hashes `polygons[0][0]` and `polygons.length`.
  - 影响：Changing an Allegro custom-figure/DONUT pad's outline while keeping its bbox size (ibom_export.il:743-761,782-785 writes shape:"custom" + svgpath) or changing a pad's drill offset/slot shape produces identical PADS_F/PADS_B keys, so the layer summary, list badge and exported report say "一致" although the XOR overlay shows differences. Text size/justification/mirroring edits in structured-text mode (`textsAsSvgPaths` disabled in IbomConfigDialog, or text longer than 80 chars per ibom_export.il:364) are invisible. For non-Allegro iBOM JSON inputs, moving/resizing a `rect` drawing or editing polygon-zone vertices beyond the first point is never detected.
  - 建议：Include every geometry-defining attribute in the keys: hash the full normalized `svgpath`/`polygons` (with coordinate shift where needed), add rect start/end, add zigzag-free polygon checksums, and append text height/width/thickness/justify/attr flags and pad svgpath/radius/offset/drillshape/pin. Prefer comparing against the compiled model objects (which already normalize layers/pads) rather than re-deriving partial fields.

- **F31 · Medium · performance · 未核实 · 达上限未送审** — [`Frontend/src/features/boomflow/views/pcb-diff/pcb-diff-html-exporter.ts:820`](../../Frontend/src/features/boomflow/views/pcb-diff/pcb-diff-html-exporter.ts#L820) — Standalone HTML diff/iBOM viewers redraw synchronously per pointer event without rAF coalescing
  - 证据：In the exported diff viewer, every pan pointermove runs `cam.cx = ...; cam.cy = ...; draw(); return;` (line 820), swipe drags call draw() per move (line 819), and `draw()` overlay mode rasterizes and composites up to 5 channels (lines 692-711): for each channel it clears/draws both offscreen canvases, then performs intersection (A∩B), A\B and B\A destination-in/out passes, each over the full `pxW*pxH` device-pixel buffer (`dpr` up to 2). The exported iBOM viewer similarly calls `drawSide(side)` on each pan move (ibom-html-exporter.ts:1467-1475) and runs `hitTest` over all raw `tracks[side]` on every pointermove (ibom-html-exporter.ts:1433-1442). The React canvases throttle through `scheduleDraw`/rAF, but neither standalone exporter does.
  - 影响：On real boards with tens of thousands of tracks/zones/pads (and HiDPI displays where buffers are 4x CSS pixels), dragging to pan or swipe in the offline HTML report can drop to single-digit FPS and make hover tooltips lag, since each pointer event triggers dozens of full-canvas composite operations and/or a full linear scan of the track list.
  - 建议：Coalesce pointermove work into a single requestAnimationFrame (`if (!rafPending) raf = requestAnimationFrame(draw)`), cache each layer/channel's rasterized masks per board/camera (invalidate on camera change only), and accelerate hit-testing with a spatial grid or bbox prefilter for tracks. Consider `willReadFrequently`/cached bitmaps for unchanged channels, and defer `hitTest` until the pointer settles.

- **F54 · Medium · robustness · 未核实 · 达上限未送审** — [`Frontend/src/features/boomflow/views/quick-export/quick-export-workbench.tsx:579`](../../Frontend/src/features/boomflow/views/quick-export/quick-export-workbench.tsx#L579) — iBOM-only failure ends with no error toast and diagnostics hidden
  - 证据：The iBOM catch (543-565) only sets `extraSteps`/`extraDiagnostics` and increments `totalWarnings` (546), with no toast. When only iBOM is selected, `runResult` stays null, so the final `if (runResult?.ok) {...} else if (runResult) { toast.error(...) }` (571-583) runs neither branch. The summary and diagnostics Collapsible are rendered only when `result` exists (export-progress-results.tsx:541 and 757-861), so the failure detail is reachable only by hovering the step row.
  - 影响：Selecting only Interactive BOM and having it fail produces no error/warning toast and no diagnostics panel; the exported failure message (`actions.ibomFailed`) is effectively hidden, and `totalWarnings` is dead on this path.
  - 建议：Raise an explicit error/warning toast in the iBOM catch (or synthesize a failed `QuickExportRunResult`) so the standard failure path runs; render the diagnostics list whenever `mergedDiagnostics.length &gt; 0` independent of `result`.

- **F60 · Medium · bug · 未核实 · 达上限未送审** — [`Frontend/src/features/boomflow/views/settings-view.tsx:141`](../../Frontend/src/features/boomflow/views/settings-view.tsx#L141) — Settings UI exposes no AI provider/API key/model controls although AI Recognize requires them
  - 证据：`SettingsView` only renders accordions `runtime`, `theme`, `update`, `about` (lines 249-850); nothing in `Frontend/src` sets `form.aiProvider`, `aiBaseUrl`, `aiApiKey` or `aiModel` (grep over `Frontend/src` finds them only in types/store/generated files). Yet `ai_recognizer.rs:124-131` errors `AI_NOT_CONFIGURED` with "AI API key is not configured. Go to Settings to add your API key.", and the Library Creator UI tells the user "Open Settings from the sidebar to configure your AI API key." (`i18n/locales/en/library-creator.json:99`, called from `views/library-creator/ai-recognize-flow.tsx:162-174`).
  - 影响：AI recognition can never succeed through the UI; users are directed to a Settings page section that does not exist, and `settings.json` can only be hand-edited. When controls are added, note `settings.rs:56-80` would persist `aiApiKey` in plaintext, unlike the DPAPI-protected SKILL password.
  - 建议：Add an AI configuration section to `SettingsView` (provider select, base URL, password-typed API key, model) bound to `setForm` and persisted via `saveSettings`; store the API key using DPAPI/Windows Credential Manager (reuse the `win_dpapi` approach from `custom_skill.rs:597-745`) and mask it in the UI.

- **F58 · Medium · concurrency · 未核实 · 达上限未送审** — [`Frontend/src/features/boomflow/views/silk-tool-view.tsx:190`](../../Frontend/src/features/boomflow/views/silk-tool-view.tsx#L190) — SILK preview can be repopulated by a stale async response after text is cleared or mode changes
  - 证据：`runTextBuild` returns early when text is empty (`if (!state.text.trim()) { setPreview(null); ... return; }`) WITHOUT incrementing `reqSeqRef`; the seq is only bumped in the non-empty path (`const seq = ++reqSeqRef.current;`, line 195). The debounce effect's clear branches (`st.setPreview(null)` for image/logo with no loaded source, lines 261-262/268-269) likewise never bump seq. `applyPreviewBuffer` accepts any response whose seq equals `reqSeqRef.current` (line 159), and `handlePickImage`'s catch sets `previewError`/`previewLoading` without checking seq (296-300).
  - 影响：Type `AB`, let the 110ms debounce fire a `silk_build_text`, then clear the text before the response arrives: the clear path leaves `reqSeqRef` unchanged, so the in-flight response passes `seq === reqSeqRef.current`, restores the `AB` preview, and sets `previewLoading=false`. `preview.meta.sourceId` now points at `AB`, so Place Silk writes the old text, and a later failure can overwrite the error state. The same applies to switching to a mode with no source while a rebuild is in flight.
  - 建议：Increment `reqSeqRef.current` on every state that cancels pending work (empty text, mode switch, image clear) and at the start of each clear branch, and guard all catch blocks with `if (seq !== reqSeqRef.current) return;`. Add an unmount cleanup that invalidates the seq, and clear `preview`/`previewError` consistently.

- **F155 · Medium · robustness · 未核实 · 达上限未送审** — [`Native/cadence_bridge_server/main.go:572`](../../Native/cadence_bridge_server/main.go#L572) — Unbounded request lines, unbounded queue and no connection read deadlines allow unauthenticated local DoS
  - 证据：`handleConn` uses `bufio.NewReaderSize(rawConn, 64*1024)` plus `reader.ReadString('\n')` (main.go:570-578; capture 1018-1030). The 64 KB value is only the initial buffer; `ReadString` grows without bound until a newline arrives. No read deadline is set anywhere, each accepted connection spawns an unrestricted `go handleConn` (550, 972), and `pending`/`queue` have no size cap (681-689, 1139-1147) unlike SKILL's 64-entry `boomflow_bridge_max_queue` (boomflow_bridge.il:503, 620). Auth is only checked after the full line is unmarshalled (611), so all of this is reachable pre-auth.
  - 影响：An unauthenticated local process can (a) open many idle connections that pin goroutines/fds forever, (b) send a multi-GB line with no newline so `ReadString` allocates until the bridge OOMs (SKILL then restarts it, dropping in-flight commands), or (c) enqueue unbounded requests, each retaining its full JSON payload in `capturePending.payload` (1143). Capture payloads can be large (BOM/symbol lists).
  - 建议：Enforce a hard per-line byte cap with a limited reader (return `{"error":"REQUEST_TOO_LARGE"}` and close), set read/write/idle deadlines on every accepted connection, bound concurrent connections, and reject requests when `len(pending)+len(queue)` exceeds a configurable maximum.

- **F156 · Medium · concurrency · 未核实 · 达上限未送审** — [`Native/cadence_bridge_server/main.go:651`](../../Native/cadence_bridge_server/main.go#L651) — Subscribe ack is written after the subscriber goroutine starts, so an event can arrive before the ack
  - 证据：In `handleClientLine`, `s.events.subscribe(client, topics)` (main.go:649-651; capture 1089-1090) inserts the subscriber into the hub map and launches its writer goroutine (main.go:290-321) before `client.writeJSON(... "subscribed": true ...)` writes the ack (652-660). `stdinLoop` publishes events concurrently (762, 769, 1212); `publish` enqueues frames on `sub.ch` (390-396) and the subscriber goroutine writes them to the same `clientConn`. `wmu` only serializes whole lines; it does not order the ack before an already-queued event.
  - 影响：If a host event (e.g. `design.changed` / `capture.design.changed`) is published in the window between registration and the ack, the client receives the event frame as the first line after `subscribe`. The Rust subscriber `connect_and_stream` reads exactly one line and requires `status == "OK"` (Frontend/src-tauri/src/bridge_events.rs:228-241); an event envelope makes `subscribed_ok` false, returns `Unsupported`, drops the event, and sleeps `LEGACY_BACKOFF` = 15 s (bridge_events.rs:36, 310-312) before retrying, delaying event-driven UI updates.
  - 建议：Guarantee ack-first ordering: write the subscribe ack before registering the subscriber/starting its writer goroutine (split subscribe into register + start), or hold initial delivery until the ack has been flushed.

- **F157 · Medium · bug · 未核实 · 达上限未送审** — [`Native/cadence_bridge_server/main.go:714`](../../Native/cadence_bridge_server/main.go#L714) — Request id/command reach the line protocol unvalidated: colon breaks correlation, newline breaks or injects frames
  - 证据：Only `strings.TrimSpace` is applied to `req.ID` and `req.Command` (main.go:596-597; capture 1052-1053), so embedded `\n`, `\r` and `:` pass through. Dispatch lines interpolate raw values: `fmt.Sprintf("REQUEST:%s:%s\n", nextID, p.command)` (714) and `fmt.Sprintf("REQUEST:%s:%s\n", nextID, p.payload)` (1173, raw `nextID`). Responses are parsed by colon: `SplitN(line, ":", 4)` (777-784) and `SplitN(line, ":", 3)` (1219-1225). On the SKILL side, `REQUEST:` is parsed with `parseString(line ":")` (requestId = cadr, command = cddr rejoined) and responses are `strcat("RESPONSE:" reqId ":" status)` (boomflow_bridge.il:849-854, 741).
  - 影响：An id containing `:` (e.g. `a:b`) makes SKILL reply `RESPONSE:a:...` while Go waits for pending key `a:b`, so the request always times out and a truncated expression runs. A newline in `command` (e.g. multi-line SKILL passed by a future caller) splits the `REQUEST:` line so SKILL drops or mis-parses the remainder, yielding `EVAL_FAILED` or partial execution. A crafted newline in `id` injects an extra `REQUEST:&lt;victim-id&gt;:&lt;expr&gt;` line that SKILL executes and whose response Go routes to the victim client.
  - 建议：Validate `id` against a strict pattern (e.g. `^[A-Za-z0-9_.-]{1,128}$`) and reject any `\r`/`\n` in `id` and `command` with `INVALID_REQUEST`; for a v3 protocol, encode the command/expression (base64 or JSON string) instead of raw interpolation.

- **F159 · Medium · bug · 未核实 · 达上限未送审** — [`Native/cadence_bridge_server/main.go:777`](../../Native/cadence_bridge_server/main.go#L777) — SKILL ERROR responses become status:"ERROR" + result:&lt;code&gt;, a shape the Rust client does not treat as failure
  - 证据：SKILL emits `RESPONSE:&lt;id&gt;:ERROR:&lt;code&gt;` for rejections/failures (`boomflow_bridge.il:623, 717, 725, 734, 741-748`). `allegroServer.handleStdinLine` splits `SplitN(line, ":", 4)` and replies `{"id":reqID,"status":status,"result":result}` (main.go:777-803), so the client receives `{"status":"ERROR","result":"EVAL_FAILED"}`. Rust `allegro_expression_on_port` only converts a top-level `error` key into `Err` and otherwise returns `Ok(BridgeCommandResult{ok:true,status:"ERROR",...})` (Frontend/src-tauri/src/bridge.rs:1238-1271); many callers rely on `validate_allegro_result`, which checks only nil-like/prefix of `result`, not `status` (Frontend/src-tauri/src/commands/allegro_cmds.rs:13-42).
  - 影响：SKILL-side failures are reported as success. `export_symbols` does `let _ = execute_allegro_expression(...)?; Ok(())` (allegro_cmds.rs:346-359) and returns success after `ERROR:EVAL_FAILED` or `ERROR:COMMAND_NOT_ALLOWED`; `execute_package_action` discards the result entirely (allegro_cmds.rs:44-69), so a rejected package add/remove silently appears to succeed while the board is unchanged.
  - 建议：In `handleStdinLine`, detect status `ERROR` (or prefix `ERROR:`) and emit the same error envelope used elsewhere, e.g. `{"id":id,"error":code,"message":"Allegro command failed"}`; add tests covering `RESPONSE:id:ERROR:EVAL_FAILED` and `ERROR:COMMAND_NOT_ALLOWED`.

- **F154 · Medium · concurrency · 未核实 · 达上限未送审** — [`Native/cadence_bridge_server/main.go:799`](../../Native/cadence_bridge_server/main.go#L799) — Blocking, deadline-less socket writes on stdinLoop let one stalled client freeze the entire bridge
  - 证据：`allegroServer.handleStdinLine` runs on the single `stdinLoop` goroutine (main.go:731-745) and synchronously writes responses: `_ = p.client.writeJSON(...)` (main.go:799); capture does the same at main.go:1240. `clientConn.writeRawLine` performs `c.conn.Write(line)` while holding `wmu` (main.go:77-88), and no code in main.go ever calls `SetWriteDeadline`/`SetReadDeadline` (grep found none). `timeoutLoop` writes to clients from its own goroutine (838, 1273) and subscriber writer goroutines also call `writeRawLine` (313), all contending on the same unbounded `Write`/`wmu`.
  - 影响：If a client sends a request and stops reading (buggy consumer, large response filling the TCP send buffer, or malicious local client), `Write` blocks indefinitely while holding `wmu`. stdinLoop can no longer read `RESPONSE:`/`EVENT:` lines from SKILL, so every other pending request times out and no further request is dispatched; timeoutLoop then blocks on `wmu` when writing a TIMEOUT to that client, stopping all expiry handling as well. The bridge is wedged until restarted.
  - 建议：Set a write deadline before every write (`conn.SetWriteDeadline(time.Now().Add(...))`, resetting after) and move client delivery off stdinLoop into bounded per-client writer goroutines/queues (the pattern already used by eventHub), so stdinLoop never performs network I/O.

- **F158 · Medium · bug · 未核实 · 达上限未送审** — [`Native/cadence_bridge_server/main.go:1104`](../../Native/cadence_bridge_server/main.go#L1104) — Capture route re-marshals params with Go's HTML-escaping encoder; Tcl JSON helpers leave \uXXXX undecoded
  - 证据：`captureRouter` re-serializes params with `json.Marshal(struct{ID,Command,Params json.RawMessage}{... normalizeCaptureParams(req.Params)})` (main.go:1104-1120, 1033-1039). Go's `json.Marshal` compacts a `json.RawMessage` with `escapeHTML=true`, rewriting `&lt;`, `&gt;` and `&amp;` inside raw params to `\u003c`, `\u003e`, `\u0026`. The Tcl consumers only decode `\\ \" \/ \n \r \t` via `string map` and do not handle `\uXXXX` (Cadence/capture/capture_bridge.tcl:544-556). The legacy Node router (`JSON.stringify`) did not emit these escapes.
  - 影响：Any Capture param containing `&amp;`, `&lt;` or `&gt;` is silently corrupted before Tcl sees it. E.g. `designPath` `C:/Projects/R&amp;D/top.dsn` arrives as `C:/Projects/R\u0026D/top.dsn` (bom.tcl:546, design_session.tcl:17), `olbPath`/`partNumber` (library_place.tcl:160-161) or net names (offpage_audit.tcl:721) fail to resolve in the database or open the wrong/nonexistent file.
  - 建议：Serialize with a `json.Encoder` configured via `SetEscapeHTML(false)` (or emit `{id,command,params}` with a compacted, non-HTML-escaped RawMessage), and/or extend Tcl's JSON helpers to decode `\uXXXX`. Add a regression test asserting `&amp;&lt;&gt;` traverse capture mode unchanged.

## 7. Low · 仅审查员报告（未核实，70 条）


> 未送独立核实；完整字段亦在 JSON 中。


- **F251 · Low · security · 未核实 · 仅审查员报告** — [`Backend/Dockerfile:8`](../../Backend/Dockerfile#L8) — OTA backend container runs as root on unpinned base images with a hardcoded third-party Go proxy。证据：`FROM golang:1.25-alpine AS builder` with `RUN GOPROXY=https://goproxy.cn,direct go mod download` (lines 1-4), `FROM alpine:latest` (line 8), `EXPOSE 8080`, `CMD ["./ota-server"]` (lines 13-14) - no `USER` directive and no digest pins. `docker-compose.yml:13,19-20` injects `OTA_ADMIN_TOKEN` into the root container and bind-mounts `${OTA_DATA_HOST_DIR}:/app/data/ota`.。建议：Pin base images by digest, drop the hardcoded GOPROXY (or make it a build arg), create and `USER` a non-root account, `chown` `/app/data`, and consider `read_only`/`no-new-privileges` in compose.

- **F182 · Low · bug · 未核实 · 仅审查员报告** — [`Cadence/allegro/tools/create_pad.il:148`](../../Cadence/allegro/tools/create_pad.il#L148) — create_pad.il (dead code) has an invalid multi-key `case` clause, breaking hole/via pad creation。证据：Inside `case(form-&gt;var-&gt;padtype ...)` the hole/via clause key is `("padtype_hole" | "padtype_via"` (`Cadence/allegro/tools/create_pad.il:148`). SKILL `case` accepts a single atom or a list of key lists `(("padtype_hole" "padtype_via") ...)` (`doc/sklangref/controlflow.html`); here `|` (integer bitwise-OR function) becomes the first body form of the `"padtype_hole"` clause, so the hole branch evaluates `|` on a string and errors, while `"padtype_via"` is never a key (case returns nil). `boomflow_CreatePad` (224-392) and `boomflow_create_pad_*` have no callers in Rust, TypeScript or other SKILL files; the wrapper also creates the padstack inside the open design via `axlDBCreatePadStack`/`axlPadstackToDisk` (143-144, 209-210) before moving the .pad to `outputDir`.。建议：Use `(("padtype_hole" "padtype_via") ...)` or split into two clauses, and either wire the tool with tests or delete create_pad.il if footprint_hub's SKILL padstack generation supersedes it.

- **F202 · Low · performance · 未核实 · 仅审查员报告** — [`Cadence/allegro/tools/design_qa.il:2460`](../../Cadence/allegro/tools/design_qa.il#L2460) — Board-wide loops recompute UI state and full polygons per object, risking long stalls and 120 s timeouts on large boards。证据：Board-wide loops with expensive per-iteration UI/geometry work: (1) `boomflow_qa_fp_text_to_solder_side` (design_qa.il:2456-2487) calls `axlVisibleDesign(nil)`, loops all solder layers (`axlVisibleLayer`), calls `axlSetFindFilter` and `axlSingleSelectBox(boxText)` for EVERY silkscreen text object (potentially thousands per board); `boomflow_qa_fp_etch_on_solder_side` (2044-2127) repeats the same visibility/filter toggling per mask shape. (2) `boomflow_qa_func_line_to_pin_acute` (2396-2446) loops all symbols × pins × connected objects, and for each does `axlPolyFromDB(p ?layer ...)`, `axlPolyFromDB(pc ?endCapType 'OCTAGON)` and `axlPolyOperation(... 'OR)` and scans every resulting vertex (2411-2415, 2366-2392) — full polygons with no `?window` bbox restriction even though the Cadence docs recommend `?window` for large shapes with voids. (3) `boomflow_qa_func_via_overlap` (1694-1727) does an O(k²) nested loop inside each exact-XY bucket, which is worst exactly when many duplicated vias share a coordinate.。建议：Hoist visibility and find-filter setup out of the per-object loops (set once per side, select all texts/masks or use `axlDBGetDesign`/`axlDBGetShapes` directly). In `line_to_pin_acute`, skip non-cline/via/shape connections or bbox-prefilter, and pass `?window` around the pin bbox to `axlPolyFromDB`. In `via_overlap`, group bucket members by net/bucket key (or compare each against the first representative per net) instead of all pairs, and stop expanding past `maxItems` when only counting is needed.

- **F212 · Low · docs · 未核实 · 仅审查员报告** — [`Cadence/allegro/tools/ibom_export.il:3`](../../Cadence/allegro/tools/ibom_export.il#L3) — Output is a BoomFlow-specific iBOM dialect despite the `spec_version: 1` / InteractiveHtmlBom header。证据：ibom_export.il:3-5 claims `Ported &amp; enhanced from exportJson.il (InteractiveHtmlBom spec_version 1)` and `All coordinates normalized to millimeters (mm), Y-down`, and line 1538 emits `"spec_version":1`. The payload is a BoomFlow-specific dialect: top-level `components` (1558) instead of iBOM's `bom`; `metadata.units` carries the native Allegro design units (`boomflow_ibom_unitName()`, 1527/1546-1547, shown as '原生单位' in ibom-view.tsx:1718-1721) while every coordinate is mm; non-fill drawings use custom `type:"circle"`/`type:"arc"` entries whose `start` is the center (303-305, 339-342); `drawings.soldermask` (1106-1109) and `stackup`/`inner_layers` (1321-1362) are extensions; SVG-path texts carry `thickness` rather than `width` (389-394). `boomflow_ibom_board_info` (1590-1606) is defined but has no caller.。建议：Document the BoomFlow iBOM dialect explicitly in the header (or a schema doc) and add a generator/schema marker; keep `metadata.units` as `"mm"` and add `native_units` for Allegro design units; note the custom drawing `type`/`start`-as-center convention; remove `boomflow_ibom_board_info` or wire it up and list it as a supported entry point.

- **F208 · Low · robustness · 未核实 · 仅审查员报告** — [`Cadence/allegro/tools/ibom_export.il:586`](../../Cadence/allegro/tools/ibom_export.il#L586) — Bridged export mutates the live Allegro Find filter, selection and visibility without restoring them。证据：Three collectors mutate live UI state: `axlVisibleDesign(nil)`, `axlVisibleLayer(...)`, `axlClearSelSet()`, `axlSetFindFilter(...)` and `axlAddSelectAll()` at ibom_export.il:577-596, 933-976 and 1266-1283. Visibility is restored via `axlVisibleSet(vis)` (595, 976, 1283) without `axlVisibleUpdate`, but the previous Find filter and selection are never saved or restored — the file contains no `axlGetFindFilter`. Sibling tools do save/restore them (quick_export.il:770-793, diff_via_keepout.il:747, pad_corner_void.il:1654), and docs/releases/v0.3.12.md:37 claims Find Filter restoration.。建议：Save `axlGetFindFilter(nil)` / `axlGetFindFilter(t)` before each selection block and restore them in an unwind-safe way as `quick_export.il` does; call `axlVisibleUpdate(nil)` after `axlVisibleSet(vis)`; consider replacing select-all with direct `axlDBGetShapes`/layer-object queries where possible.

- **F211 · Low · bug · 未核实 · 仅审查员报告** — [`Cadence/allegro/tools/ibom_export.il:821`](../../Cadence/allegro/tools/ibom_export.il#L821) — Multiple PLACE_BOUND shapes per side overwrite each other in footprint bbox。证据：ibom_export.il:817-828 loops over `symbol-&gt;children` and assigns `boxTop = boomflow_ibom_getLocalBbox(...)` (821) / `boxBot = ...` (824) for each matching `PACKAGE GEOMETRY/PLACE_BOUND_TOP|BOTTOM` shape, overwriting the previous value; only the last shape per side is used. The later `mergedBox` step (830-842) correctly unions top and bottom, showing the intended accumulation.。建议：Accumulate each side's bbox with a min/max union helper (e.g. `boomflow_ibom_mergeBox`) before merging top and bottom, instead of assigning the last shape.

- **F209 · Low · robustness · 未核实 · 仅审查员报告** — [`Cadence/allegro/tools/ibom_export.il:1566`](../../Cadence/allegro/tools/ibom_export.il#L1566) — Silent fallbacks and a generic exception string make incomplete exports indistinguishable from clean ones。证据：ibom_export.il:1537-1567 wraps the entire serialization in `errset(progn(...) t)` and writes only `errMsg = "SKILL exception occurred while serializing board iBOM JSON."` (1566) with no stage name or `errset.errset` detail; the receipt is `OK\tname\tunit\tpath` (1578) with no warning count. Per-object `errset` wrappers silently degrade: missing outline yields `xMin=0,yMin=0,xMax=100,yMax=100` with `edges:[]` (619-623), pad figure failure falls back to rect (755-761), stackup failure yields empty list (1132, 1145-1153), text-path failure falls back to plain text (365-423).。建议：Track fallback counters (outline missing, pad figure fallbacks, stackup fallback, skipped objects) and emit them as ASCII tokens/counts in the receipt; include stage and `errset.errset` text in an ASCII `ERR` token line; treat a missing board outline as an explicit error or prominent warning rather than silently inventing a 100x100 board.

- **F240 · Low · bug · 未核实 · 仅审查员报告** — [`Cadence/capture/tools/offpage.tcl:1134`](../../Cadence/capture/tools/offpage.tcl#L1134) — Wire-net alias fallback can relocate an unrelated pre-existing alias on the page。证据：offpage.tcl:837-867 findPlacedAliasByNameNear tracks `bestNewAlias` (not in previousAliasMap) and `bestFallbackAlias` (any pre-existing alias with matching GetName, no distance limit) and returns the fallback when no new alias is found. placeWireNetSourceEntry calls it at :1134 when `isAliasObject $aliasResult` is false, then alignWireNetAlias (:1139-1146, :910) sets that object's location to the new wire.。建议：Only accept a fallback alias if it is within a small distance of the requested alias point and was created after the snapshot; otherwise report the net as failed. Consider capping the search radius for new aliases as well.

- **F241 · Low · robustness · 未核实 · 仅审查员报告** — [`Cadence/capture/tools/offpage_audit.tcl:24`](../../Cadence/capture/tools/offpage_audit.tcl#L24) — selectedItems parsing in offpage audit pairs fields across item boundaries using a 300-character window。证据：offpage_audit.tcl:14-33: the first loop pairs each `"netName"` with the first `"pageName"` in the next 300 characters; the second loop pairs each `"pageName"` with the first `"netName"` in the next 300 characters. For `[{"netName":"N1","pageName":"P1"},{"netName":"N2","pageName":"P2"}]` the second loop adds the spurious key `P1::N2`; a netName whose item lacks pageName takes the next item's pageName, and JSON-escaped quotes break the `[^"]+` match.。建议：Replace the window regex with per-object extraction (brace-balanced split like reannotate.tcl:38) and read netName/pageName from each object with jsonGetString, or restrict both matches to the same object window and reject items missing either field.

- **F232 · Low · performance · 未核实 · 仅审查员报告** — [`Cadence/capture/tools/property_manager.tcl:43`](../../Cadence/capture/tools/property_manager.tcl#L43) — Per-part newDboState() calls leak SWIG status objects in Property Manager hot paths。证据：The module's own comment states that allocating a fresh DboState per per-part call leaks a SWIG object and justifies `getSharedDboState` (dbo_common.tcl:25-36). Yet `getPartEffectivePropsDetailed` allocates `[::BoomFlowCapture::newDboState]` on every call (43) and `getPartObjectIdSafe` does too (25); both run for every row in `buildPropertyManagerRow` (317, 321), which executes for every part in design scope (470, 492, 521, 543). `resolveTargetPartsMap` (927) and `batchApplyPropertyEditsJson` (1236) also call `getPartObjectIdSafe` per part.。建议：Use `getSharedDboState` in read-only helpers whose status is ignored (`getPartObjectIdSafe`, `getPartEffectivePropsDetailed`), keeping a fresh DboState only where a status is actually inspected or returned.

- **F231 · Low · bug · 未核实 · 仅审查员报告** — [`Cadence/capture/tools/property_manager.tcl:326`](../../Cadence/capture/tools/property_manager.tcl#L326) — Fallback Value/Footprint/Reference resolution can leave properties[...] out of sync with row fields。证据：`lookupPropDictCI` treats an existing key with an empty value as missing and returns "" (173-194), while `getPartEffectivePropsDetailed` stores empty values in the dict (`dict set propDict $cleanName $pVal`, 87). The fallbacks update the dict only when the key is absent: `if {$refdes ne "" &amp;&amp; ![dict exists $propDict "Part Reference"]}` (326), same for Value (333) and Footprint (341). When the key exists but is empty (or invalid, e.g. `R1_0.Normal` rejected by `isClearlyInvalidRefdes` at 323), `row.refdes`/`row.value` get the resolved value but `properties[...]` keeps the empty/old value. Frontend `getRawPropertyValue` returns `item.properties[propName]` first whenever the key exists (capture-property-manager-view.tsx:184-197), and the Reference column reads `Part Reference` (686).。建议：When a fallback resolves a non-empty value, always write it back (`dict set propDict "Part Reference" $refdes`, `"Value"`, `"PCB Footprint"`), replacing empty or invalid entries; or strip empty keys from `propDict` before fallback/serialization.

- **F242 · Low · test-gap · 未核实 · 仅审查员报告** — [`Cadence/capture/tools/reannotate.tcl:28`](../../Cadence/capture/tools/reannotate.tcl#L28) — No automated tests exist for the off-page/reannotate Tcl modules or their frontend contract。证据：Only Native/cadence_bridge_server/main_test.go exists; Frontend has no test script or *.test.*/*.spec.* files and Cadence/ has no tests. The cross-language contracts are string-based and untested: objectKey SWIG handles (bom.tcl:421, reannotate.tcl:49-67), unit-suffix stripping duplicated in reannotate.tcl:6-12 and Frontend/src/features/boomflow/lib/capture-reannotate.ts:109-119, selection key "pageName::netName" (offpage_audit.tcl:6-8), and hand-rolled JSON/regex parsing (capture_bridge.tcl:544-581, offpage_audit.tcl:10-36).。建议：Add a Node/vitest suite for capture-reannotate.ts (unit suffix, conflict precheck, buildApplyItems payload shape) and a plain tclsh harness with stubbed DBO procs covering reannotateRefdes item parsing/compatibility, parseSelectedOffpageItems, and net/source matching helpers.

- **F252 · Low · docs · 未核实 · 仅审查员报告** — [`Frontend/docs/resource-ota.md:436`](../../Frontend/docs/resource-ota.md#L436) — Docs say telemetry is off by default for open-source builds, but the official release workflow enables it; Gitea workflow doc is dead。证据：`resource-ota.md:11` and `:436` and the admin UI (`Backend/internal/httpapi/admin/admin.js:2676`) state '开源构建默认关闭遥测' / '启动统计遥测默认关闭，仅在显式配置 BOOMFLOW_TELEMETRY_BASE_URL 时启用'. However `.github/workflows/release.yml:100-102` forces `$env:BOOMFLOW_TELEMETRY_BASE_URL = "https://ota.flow.boooom.cn"` whenever the repo is boooomkoko/BoomFlow and the variable is unset; `telemetry.rs:187-205` then posts the installation UUID, MachineGuid-derived hash, OS/locale/timezone and Cadence versions on every startup. Separately, `Frontend/docs/ota-ci.md:33-36` tells users to use `.gitea/workflows/publish-ota.yml`, but no `.gitea/` directory exists in the repo.。建议：Either remove the automatic telemetry default from release.yml (require the variable to be set explicitly) or update resource-ota.md and the admin UI to disclose that official releases enable telemetry and exactly what is uploaded; add the Gitea workflow or delete the stale reference from ota-ci.md.

- **F64 · Low · test-gap · 未核实 · 仅审查员报告** — [`Frontend/package.json:8`](../../Frontend/package.json#L8) — No frontend tests or test script exist for this area's pure logic and async state machines。证据：`scripts` (lines 8-29) contain no `test` entry and there are zero `*.test.*`/`*.spec.*` files under `Frontend/src`, while the Rust side has extensive unit tests (e.g. `custom_skill.rs:3996+`, `env_shortcut.rs:2671+`, `resource_update.rs:1665+`). High-value pure modules in this area are untested: `parseReleaseNotes`/`formatReleaseDate` (`release-notes.ts:85,307`), `describeAllegroKey`/`keyboardEventToAllegroKey` (`data/allegro-shortcut-presets.ts:164,209`), `parseSilkPreviewBuffer`/`buildSilk*Options` (`stores/silk-tool-store.ts:99,141,153`), `coerceFieldValueForSkill` (`components/skill-form-renderer.tsx:70`).。建议：Add Vitest (+ React Testing Library) and a `test` script; unit-test the pure helpers listed above and add store tests with mocked `boomflowApi` (e.g. out-of-order dispatch responses, preempted SILK preview requests, key capture table).

- **F103 · Low · security · 未核实 · 仅审查员报告** — [`Frontend/src-tauri/capabilities/default.json:12`](../../Frontend/src-tauri/capabilities/default.json#L12) — Unused updater:default capability exposes full updater JS workflow to webview。证据：capabilities/default.json:8-13 grants core:default, dialog:default, opener:default and updater:default. lib.rs:65 registers tauri_plugin_updater::Builder::new().build(), which exposes plugin commands check/download/install/download_and_install; updater:default grants allow-check, allow-download, allow-install, allow-download-and-install. The frontend has no @tauri-apps/plugin-updater dependency/import and drives updates solely through custom commands check_for_resource_updates/download_resource_update/apply_resource_update (core-api.ts:321-352).。建议：Remove updater:default from capabilities/default.json; the Rust UpdaterExt calls used in resource_update.rs do not require JS permissions. Revisit opener:default/dialog:default similarly when the frontend wiring permits.

- **F83 · Low · robustness · 未核实 · 仅审查员报告** — [`Frontend/src-tauri/src/bridge.rs:260`](../../Frontend/src-tauri/src/bridge.rs#L260) — Client socket timeout equals the server timeout while the server deadline loop ticks every 500 ms。证据：`send_json_line_request` computes one `timeout = Duration::from_millis(timeout_ms.max(200))` and uses it for connect, challenge read and response read (bridge.rs:251-273, 350-357), sending the same `timeout_ms` to the bridge. Go enforces deadlines on a 500 ms ticker and only replies `TIMEOUT` / `CAPTURE_BRIDGE_TIMEOUT` after the deadline passes (Native/cadence_bridge_server/main.go:813-850, 1248-1285), so its structured error can be emitted up to 500 ms after the client has already given up.。建议：Keep the server timeout authoritative with a client grace of roughly +750 ms on the response read (or one shared deadline across connect/challenge/read), and have Go check deadlines on a finer ticker or per-request timer.

- **F104 · Low · robustness · 未核实 · 仅审查员报告** — [`Frontend/src-tauri/src/capture_hotkey.rs:592`](../../Frontend/src-tauri/src/capture_hotkey.rs#L592) — Hotkey hook swallows keystrokes when dispatcher channel is full or gone。证据：In ll_keyboard_proc, after a binding matches and debounce passes, the hook does `if let Ok(tx_guard) = DISPATCH_TX.try_lock() { if let Some(ref tx) = *tx_guard { let _ = tx.try_send(...) } }` (capture_hotkey.rs:592-601). Failures (lock failure, None sender, full channel) are ignored, yet the callback always returns `1` ('Consume the keystroke...', 603-604). The channel is a bounded `sync_channel::&lt;DispatchEvent&gt;(16)` (800), drained by a dispatcher that calls `app_handle.emit` synchronously (812-819).。建议：Return `1` only when `try_send` returns Ok; otherwise reset last_trigger and call CallNextHookEx. Use an unbounded channel or coalesce per action so emit latency cannot drop triggers, and treat a closed channel as a reason to expose a status warning.

- **F94 · Low · robustness · 未核实 · 仅审查员报告** — [`Frontend/src-tauri/src/commands/allegro_cmds.rs:307`](../../Frontend/src-tauri/src/commands/allegro_cmds.rs#L307) — get_symbol_list silently returns an empty list when SKILL emits malformed JSON。证据：`get_symbol_list` returns `Ok(parse_skill_json_array(&amp;result).into_iter().filter_map(|item| item.as_str().map(ToString::to_string)).collect())` (lines 307-310). `parse_skill_json_array` (util.rs:176-191) returns `Vec::new()` whenever parsing fails, with no error. SKILL `boomflow_GetSymbolList` builds JSON by raw concatenation `jsonStr = strcat(jsonStr "\"" sym "\"")` (`Cadence/allegro/tools/export_symbol.il:26-37`). A symbol whose name contains `"` or `\` produces invalid JSON.。建议：Escape symbol names in SKILL (the other tool files already have JSON-escape procedures) or build the JSON in Rust; change `parse_skill_json_array` to return `CommandResult&lt;Vec&lt;Value&gt;&gt;` so parse failures surface as `SYMBOL_LIST_INVALID`.

- **F93 · Low · bug · 未核实 · 仅审查员报告** — [`Frontend/src-tauri/src/commands/lcsc_cmds.rs:46`](../../Frontend/src-tauri/src/commands/lcsc_cmds.rs#L46) — save_temp_silk_bmp validates the BMP file-size field as header size and checks the size cap after copying。证据：`validate_bmp_bytes` reads `u32::from_le_bytes([bytes[2], bytes[3], bytes[4], bytes[5]])` (bfSize, offset 2-6) into `header_size` and rejects only when `header_size &gt; bytes.len()` (lines 46-57); the DIB header size is actually at offset 14-18 and is never checked, while valid BMPs with bfSize 0 or bfSize larger than the payload are mishandled. Also, the 20 MB cap (line 32) is evaluated only after lines 78-97 copy the entire arbitrary-length JSON array into a new `Vec&lt;u8&gt;` (`Vec::with_capacity(bytes.len())`), so an oversized IPC array allocates before rejection.。建议：Validate the DIB header size at offset 14 (12/40/108/124), enforce `bytes.len() &lt;= MAX_TEMP_BMP_BYTES` before copying/parsing (or accept `Vec&lt;u8&gt;` directly from Tauri's deserializer), and reject non-byte values while iterating with a bounded check.

- **F92 · Low · robustness · 未核实 · 仅审查员报告** — [`Frontend/src-tauri/src/commands/system_cmds.rs:33`](../../Frontend/src-tauri/src/commands/system_cmds.rs#L33) — Inconsistent spawn_blocking JoinError handling silently degrades to empty/offline results。证据：`auto_detect_allegro` (lines 29-34), `auto_detect_capture` (36-42) and `get_system_font_families` (44-51) call `spawn_blocking(...).await.unwrap_or_default()`, and `bridge_cmds::diagnose`/`get_bridge_status`/`get_capture_bridge_status` (bridge_cmds.rs:21-137) map join failures to hard-coded `DiagnoseResult { ok:false, checks: [] }` or offline/mode `unknown` statuses. By contrast `util::run_blocking_command` maps JoinError to `COMMAND_TASK_JOIN_FAILED` (util.rs:99-107) and is used by the other commands.。建议：Route all these tasks through `run_blocking_command` (returning `CommandResult`), or explicitly encode join failure in the result/diagnose checks.

- **F91 · Low · maintainability · 未核实 · 仅审查员报告** — [`Frontend/src-tauri/src/commands/system_cmds.rs:105`](../../Frontend/src-tauri/src/commands/system_cmds.rs#L105) — Dead, duplicate and placeholder commands remain wired into generate_handler and the frontend API。证据：`lcsc_get_cadence_env` (lines 104-111) duplicates `get_cadence_env` (53-60) byte-for-byte; only `get_cadence_env` has a UI caller (`core-api.ts:198-202`), while `lcsc-api.ts:69-73` exposes unused `lcscGetCadenceEnv`. `install_package`/`uninstall_package`/`update_package`/`get_installed_packages` (allegro_cmds.rs:365-420) call empty SKILL placeholders (`Cadence/allegro/tools/package_manager.il:1-22`) and ignore results, so they always report success. No non-API callers exist in `Frontend/src` for `capture_ping` (bridge_cmds.rs:170), `save_temp_silk_bmp` (lcsc_cmds.rs:62), `update_capture_part_properties` (capture_cmds.rs:466), `lcsc_batch_fetch` (lcsc_cmds.rs:255), or legacy `quick_export` (allegro_cmds.rs:157), which also defaults every step flag to `true` when `steps`/keys are absent (lines 174-188). `lcsc_place_in_capture`'s `OLB_OPEN_IN_CAPTURE` branch (lcsc_cmds.rs:361-366) is unreachable (`library_place.tcl:198` only emits `NO_ACTIVE_PAGE`) and hardcodes Chinese UI text unlike other commands.。建议：Remove or gate the duplicate/unused handlers and API wrappers, delete or implement package-manager commands without swallowing results, drop the dead `OLB_OPEN_IN_CAPTURE` branch, move messages to frontend i18n, and delete legacy `quick_export` or make missing step flags an error rather than all-true.

- **F111 · Low · robustness · 未核实 · 仅审查员报告** — [`Frontend/src-tauri/src/custom_skill.rs:3645`](../../Frontend/src-tauri/src/custom_skill.rs#L3645) — Launch ignores write_skill_for_allegro failure and can execute a stale hosted.il。证据：`let _ = write_skill_for_allegro(&amp;rw_path, &amp;analysis.rewritten_source, was_utf8);` (3645); the same pattern appears in reanalyze_entry_in_place (3294), and launch uses entry.rewritten_path regardless of the write result.。建议：Propagate write failures with `?` (CUSTOM_SKILL_WRITE_FAILED) instead of discarding them, and only fall back to stored_path when no rewritten file is required.

- **F148 · Low · bug · 未核实 · 仅审查员报告** — [`Frontend/src-tauri/src/design_qa.rs:1018`](../../Frontend/src-tauri/src/design_qa.rs#L1018) — Overlay cleanup disposer accumulates on every clear→focus cycle。证据：`clear_overlay` executes `if !parsed.has_saved_view { app.state::&lt;DesignQaState&gt;().overlay_registered.store(false, Ordering::SeqCst); }` (design_qa.rs:1018-1022) but the disposer registered by `ensure_overlay_scope_registered` (515-539) stays in `SessionScopeManager`, whose `register_cleanup` pushes into a Vec per scope id (session_scope.rs:26-30). `dispose_prefix("allegro:")` runs on bridge disconnect (bridge_events.rs:322) and `dispose_all` on exit (session_scope.rs:98-103).。建议：Remove the registered disposer when resetting the flag (e.g. call `dispose_scope(OVERLAY_SCOPE_ID)`), keep the one-shot registration for the app lifetime, or make SessionScopeManager replace existing disposers for the same scope id instead of pushing duplicates.

- **F149 · Low · security · 未核实 · 仅审查员报告** — [`Frontend/src-tauri/src/design_qa.rs:1311`](../../Frontend/src-tauri/src/design_qa.rs#L1311) — Markdown report does not escape HTML or table-breaking characters (HTML report is correctly escaped)。证据：`render_markdown_report` escapes only `|` in issue cells: `it.title.replace('|', "\\|")`, `it.detail.replace('|', "\\|")`, `state.replace('|', "\\|")` (design_qa.rs:1311-1322); `error_message` (1283-1289), `display_rule` headings (1267-1281) and `design_name`/`design_path` inside backtick spans (1201-1206, 1220-1225) are inserted raw. `render_html_report` (1330-1535) consistently uses `escape_html` (1139-1145).。建议：HTML-escape `&lt;`, `&gt;`, `&amp;` and normalize newlines (and pipes) for every Markdown cell/heading/message interpolation, escape backticks in inline code; add a test with HTML tags and newlines in title/detail/waiver reason.

- **F150 · Low · bug · 未核实 · 仅审查员报告** — [`Frontend/src-tauri/src/env_shortcut.rs:1264`](../../Frontend/src-tauri/src/env_shortcut.rs#L1264) — HOME is used as a Windows path before USERPROFILE, producing a bogus candidate when HOME is MSYS-style。证据：`discover_env_candidates` adds `HOME/pcbenv/env` as candidate #3 (`env_shortcut.rs:1263-1278`) before `USERPROFILE/pcbenv/env` (1295-1304). `push_candidate` runs `system::normalize_windows_path`, which merely replaces `/` with `\` (system.rs:71-86), so `HOME=/c/Users/alice` becomes `\c\Users\alice\pcbenv\env`. `resolve_target_env` falls back to the first candidate when none exists on disk (1410-1417).。建议：On Windows ignore HOME values that are not drive-absolute (e.g. not matching `^[A-Za-z]:[\\/]`), prefer USERPROFILE before HOME, or convert `/c/...` to `C:\...`; cover candidate discovery with unit tests for POSIX-style HOME.

- **F147 · Low · concurrency · 未核实 · 仅审查员报告** — [`Frontend/src-tauri/src/env_shortcut.rs:1919`](../../Frontend/src-tauri/src/env_shortcut.rs#L1919) — No serialization for env_shortcut read-modify-write commands and undo stack。证据：Every mutating command runs via `run_blocking` -&gt; `spawn_blocking` (env_shortcut.rs:1822-1836) and independently performs `read_env_document` -&gt; mutate lines -&gt; `write_env_bytes_safely` (save_entry 1919-1970, toggle 2089-2109, delete 2187-2191, template 2444-2492, raw 2629-2638, undo 2534-2555); only the undo HashMap has its own Mutex (239).。建议：Guard the entire read-diff-write-sync-undo section with a process-wide Mutex (analogous to `IbomState::export_lock`) shared by all env_shortcut mutation commands.

- **F152 · Low · robustness · 未核实 · 仅审查员报告** — [`Frontend/src-tauri/src/env_shortcut.rs:2459`](../../Frontend/src-tauri/src/env_shortcut.rs#L2459) — env_shortcut_apply_template skips the newline validation that save_entry enforces, allowing raw env-line injection。证据：`save_entry` rejects `\r`/`\n` in command and comment (`env_shortcut.rs:1864-1877`), but `apply_template` loops `for item in &amp;payload.items { let key = normalize_input_key(&amp;item.key)?; ... format_env_shortcut_line("", item.kind, &amp;key, &amp;item.command, &amp;item.comment, true)` (2459-2476) and its session branch (2415-2429) performs no newline check; the formatted string is inserted as one `lines` element and joined by `serialize_env_lines`.。建议：Extract one validation helper (non-empty key; reject CR/LF in key, command and comment) and call it from save_entry, apply_template (env and session paths), and any new env mutation command.

- **F151 · Low · bug · 未核实 · 仅审查员报告** — [`Frontend/src-tauri/src/ibom.rs:1024`](../../Frontend/src-tauri/src/ibom.rs#L1024) — ibom_reveal_in_explorer passes /select,path as one quoted argv, breaking selection for paths with spaces。证据：`Command::new("explorer.exe").arg(format!("/select,{target}")).spawn()` (ibom.rs:1021-1028). Rust's Windows command-line builder wraps an argument containing spaces in quotes, producing `explorer.exe "/select,C:\Users\John Doe\board.brd"`.。建议：Use `std::os::windows::process::CommandExt::raw_arg(format!("/select,\"{}\"", target))` (or quote only the path segment) and manually verify paths containing spaces and commas.

- **F100 · Low · bug · 未核实 · 仅审查员报告** — [`Frontend/src-tauri/src/install.rs:556`](../../Frontend/src-tauri/src/install.rs#L556) — Tcl autoload script does not escape [, ] or $ in the bridge path。证据：`build_capture_autoload_script` only normalizes `capture_bridge_path` with `.replace('\\', "/").replace('"', "\\\"")` (install.rs:556) and then interpolates it inside Tcl double quotes: `if {{[file exists "{}"]}}` and `set rc [catch {{source "{}"}} err]` (561-562). Tcl still performs command substitution for `[...]` and variable substitution for `$` inside double quotes. The path comes from `bridge::get_boomflow_root()` (bridge.rs:130-151), i.e. install dir, portable dir, or repo path; `[`, `]`, `$` are ASCII and therefore allowed by the NSIS non-ASCII path guard.。建议：Escape every Tcl-special character (`[`, `]`, `$`, `{`, `}`, backslash, quote) or remove interpolation entirely: emit `set p {...}` with proper brace quoting (or pass via Tcl `list`/`file normalize`) and then `file exists $p` / `catch {source $p}`. Add a unit test with `[` and `$` in capture_bridge_path.

- **F122 · Low · security · 未核实 · 仅审查员报告** — [`Frontend/src-tauri/src/lcsc/allegro_builder.rs:2494`](../../Frontend/src-tauri/src/lcsc/allegro_builder.rs#L2494) — Crash-recovery JSON file is trusted to rewrite arbitrary registry keys and files。证据：allegro_builder.rs:2494-2508 `recover_pending_ui_state_locked` reads a fixed `std::env::temp_dir().join("boomflow_allegro_ui_guard_pending.json")` (2295) and deserializes `PersistedAllegroUiSnapshot` without validation, then `restore_ui_snapshot` (2420-2492) does `hkcu.delete_subkey_all(&amp;snap.root_path)` when `root_existed` is false (2428), creates/opens arbitrary `saved.path` registry keys and sets raw values (2431-2464), deletes non-original subkeys (2473-2478), and writes arbitrary `fs::write(p, orig_bytes)` paths from `snap.files` (2483-2489). This runs on app startup/first guard (`runtime.rs:71`, `runtime.rs`/`install.rs` call recovery).。建议：Store the pending snapshot in the app-data directory (not TEMP), include an integrity check/HMAC or a nonce from app state, and validate that `root_path` equals `Software\Cadence Design Systems`, each `keys[].path` is under it, and each `files[].path` is under a known pcbenv directory before restoring; treat validation failure as a no-op.

- **F121 · Low · robustness · 未核实 · 仅审查员报告** — [`Frontend/src-tauri/src/lcsc/generator.rs:135`](../../Frontend/src-tauri/src/lcsc/generator.rs#L135) — Silent filesystem errors in generator report STEP files as downloaded。证据：generator.rs:130-145: `let _ = fs::write(&amp;dest, cleaned);` / `let _ = fs::copy(&amp;cached_step, &amp;dest);` ignore all write/copy errors, yet lines 146-160 still insert `step_files_by_code`, `step_paths_by_code` and set `step_status` to `"downloaded_cleaned"`/`"downloaded"`. Manifest/summary writes are also ignored (`let _ = fs::write(&amp;manifest_path, ...)` line 491; `let _ = fs::write(&amp;summary_txt_path, ...)` line 509).。建议：Handle `fs::write`/`fs::copy`/manifest/summary results: on failure record `step_status = "failed"`, append a global warning (and skip adding `step_files_by_code`), and propagate/report manifest and summary write errors in the result (`LcscGenerateResult.warnings` or return `Err`).

- **F130 · Low · security · 未核实 · 仅审查员报告** — [`Frontend/src-tauri/src/quick_export.rs:1877`](../../Frontend/src-tauri/src/quick_export.rs#L1877) — Unvalidated fab_preset is used in the Gerber ZIP path (traversal outside output root)。证据：`let zip_name = format!("{pcbname}{rev_part}_Gerber_{}.zip", payload.fab_preset.to_uppercase()); let target_zip = output_root.join(&amp;zip_name);` (1874-1879). `fab_preset` is an unvalidated `String` (`#[serde(default = "default_fab_preset")] pub fab_preset: String`, 494-496) and unknown values silently behave as raw in `matches!(fab_preset, "jlcpcb" | "hqpcb" | "protel")` (2251/2386). On the frontend, `loadQuickExportConfig` spreads raw localStorage (`...parsed`, quick-export-presets.ts:289-292) and `buildRunPayload` forwards `config.fabPreset` unchecked (line 349). Contrast `revision`, which is cleaned by `sanitize_tag` (1151).。建议：Deserialize enum-like payload fields (`fab_preset`, `gerber_format`, `film_mode`, `pdf_mode`, `assembly_source`, `smt_unit`, `ipc_class`, `surface_finish`, `*_color`, `outline_class`) as Rust enums with serde renames (or validate against allowlists in `run_pipeline` and return `QUICK_EXPORT_VALUE_INVALID`), and pass `fab_preset` through `sanitize_tag` before building filenames.

- **F131 · Low · bug · 未核实 · 仅审查员报告** — [`Frontend/src-tauri/src/quick_export.rs:3277`](../../Frontend/src-tauri/src/quick_export.rs#L3277) — Verifier's raw-mode top/bottom copper check false-positives on SILK/PAST/SOLD .art files。证据：`verify_file_list` sets `has_top_copper` when `low.ends_with(".gtl") || low.contains("_top.art") || first_copper...map(|suf| low.ends_with(suf))` (3276-3283) and `has_bottom_copper` on `low.contains("_bottom.art")` or `last_copper` suffix `_&lt;layer&gt;.art` (3285-3291). In raw/keep-existing mode films are named `NN_SOLD_TOP.art`, `NN_PAST_TOP.art`, `NN_SILK_TOP.art`, `NN_SILK_BOTTOM.art`, `NN_PAST_BOTTOM.art`, `NN_SOLD_BOTTOM.art` (quick_export.il:1983-2031).。建议：Match copper films by parsing the `NN_` index and exact film/subclass name (e.g. `01_TOP.art`, `NN_&lt;copper_layer.name&gt;.art`) instead of substring/suffix matching; add a test with SILK_TOP/PAST_TOP present and the copper `.art` removed.

- **F132 · Low · test-gap · 未核实 · 仅审查员报告** — [`Frontend/src-tauri/src/quick_export.rs:3619`](../../Frontend/src-tauri/src/quick_export.rs#L3619) — Pipeline orchestration and failure paths are largely untested。证据：`mod tests` (3619-4243) covers pure helpers (mapping, log parser, SMT CSV, ZIP creation/append happy path, README, env-guard happy path with Drop, renaming case-only, verifier happy path and missing .ROU). There is no test for `run_pipeline` step ordering/final-ok semantics, stale dirs across runs with disabled steps, `keep_existing`/`allegro_raw` verifier matches, `append_file_to_zip` failure or `.zip.tmp` cleanup, `apply_fab_gerber_renaming` partial failure/duplicate targets, `rewrite_env_ads_sdart` duplicate/missing-newline variants, or `quick_export_save_ibom` path handling.。建议：Extract pure orchestration helpers (planned-keys computation, final-ok aggregation, zip-name building, verifier filename matching, stale-dir cleanup plan) so they can be unit-tested without `AppHandle`, and add fault-injection tests for zip append and stale output directories.

- **F102 · Low · bug · 未核实 · 仅审查员报告** — [`Frontend/src-tauri/src/resource_update.rs:1296`](../../Frontend/src-tauri/src/resource_update.rs#L1296) — Fallback update guard compares semver prerelease identifiers lexicographically。证据：`compare_version_core` (resource_update.rs:1265-1298) splits the version, lowercases it via `normalize_version_core`, and compares prerelease parts with `(Some(l), Some(r)) =&gt; l.cmp(&amp;r)` (1296). `run_download` uses this to reject fallback candidates whose version is `Ordering::Less` than the primary target (664).。建议：Parse with the `semver` crate (`semver::Version`, already in the dependency tree via the updater) for ordering, or implement numeric identifier comparison; only strip the leading `v` for parsing.

- **F84 · Low · concurrency · 未核实 · 仅审查员报告** — [`Frontend/src-tauri/src/runtime.rs:41`](../../Frontend/src-tauri/src/runtime.rs#L41) — RuntimeRegistry holds its mutex across module callbacks and silently ignores poisoned locks。证据：`setup_all` locks `self.modules` and invokes `module.on_setup(app)` while holding the guard (runtime.rs:39-51); `shutdown_all` does the same around `on_shutdown` (runtime.rs:53-60). Every lock site uses `if let Ok(...)` (runtime.rs:34, 40, 54), so a poisoned mutex silently skips all remaining setup or shutdown work.。建议：Store `Arc&lt;dyn RuntimeModule&gt;` in the mutex, clone the list (or `mem::take` it on shutdown) under the lock and drop the guard before calling callbacks; recover or explicitly handle poison errors and report per-module failures.

- **F112 · Low · robustness · 未核实 · 仅审查员报告** — [`Frontend/src-tauri/src/silk.rs:1582`](../../Frontend/src-tauri/src/silk.rs#L1582) — silk_get_allegro_layers ignores bridge failure status and reports an empty layer list。证据：`let text = result.result.as_ref().map(bridge::normalize_skill_result_text).unwrap_or_default();` then splits on '|' and '/' and returns Ok(layers) (1582-1600); unlike silk_undo_last (1550) and place_vector_sync (1245), it never checks `result.status` or an `ERROR:` prefix. On SKILL eval failure the bridge returns status "ERROR" with result "EVAL_FAILED" (boomflow_bridge.il:734-741), which parses to zero layers.。建议：Check `result.status.eq_ignore_ascii_case("OK")` and the ERROR: prefix like the other silk commands, returning CommandError("SILK_LAYERS_FAILED", ...) with the normalized detail.

- **F16 · Low · test-gap · 未核实 · 仅审查员报告** — [`Frontend/src-tauri/src/ts_bindings.rs:108`](../../Frontend/src-tauri/src/ts_bindings.rs#L108) — No CI or tooling guard for generated ts-rs output; export_bindings rewrites in place and never prunes stale files。证据：`export_bindings` (`ts_bindings.rs:31-131`) calls `T::export_all_to` directly into the checked-in `Frontend/src/features/boomflow/generated` directory and rebuilds `index.ts` from every `.ts` file present (lines 108-130); deleted/renamed types leave stale `.ts` files permanently, and the `exported_files`/`names` vector collected at lines 36-105 is never used. `.github/workflows/ci.yml` runs only `npm run build` (tsc+vite, line 69) and `cargo check` (line 79) — no `cargo test` and no `npm run gen:types` (`Frontend/package.json:19`) — so nothing compares the checked-in generated files with the Rust models.。建议：In CI run `npm run gen:types` followed by `git diff --exit-code -- Frontend/src/features/boomflow/generated` (or add a read-only check mode), prune stale `.ts` files or derive the barrel from `names`, and run Rust tests (at least `cargo test --features ts-export`) in CI.

- **F65 · Low · maintainability · 未核实 · 仅审查员报告** — [`Frontend/src/App.tsx:79`](../../Frontend/src/App.tsx#L79) — Cross-layer event and pop-out hooks are emitted/declared but unconsumed, leaving SKILL-side form changes unsynced。证据：Rust emits `custom-skill:scope-disposed` (`custom_skill.rs:2995`) but no FE listener exists; `skill.form.event` is emitted by `skill_host.il:663` and only appended to the log in `App.tsx:79`, never applied to `useCustomSkillStore`; `layout: { popoutable: true }` for custom-skill (`tools/definitions.ts:340`, declared `tools/types.ts:18-19`) has no consumer; `hooks/use-bridge-status.ts` is unreferenced (AppFooter polls the store directly).。建议：Either subscribe to `skill.form.event`/`custom-skill:scope-disposed` in `custom-skill-store` (e.g. trigger a snapshot refresh or clear the session) or remove the dead emissions; implement multi-window pop-out via `WebviewWindowBuilder` (`lib.rs:86-95`) or drop `popoutable`; delete or wire up the unused `useBridgeStatus` hook.

- **F13 · Low · robustness · 未核实 · 仅审查员报告** — [`Frontend/src/features/boomflow/api/design-qa-api.ts:88`](../../Frontend/src/features/boomflow/api/design-qa-api.ts#L88) — pickDesignQaReportPath calls the Tauri dialog plugin directly, outside the caller's try/catch and without preview fallback。证据：`design-qa-api.ts:1` imports `save` from `@tauri-apps/plugin-dialog`; `pickDesignQaReportPath` (lines 88-101) awaits `save(...)` with no `isTauriRuntime()` check, no `window.boomflowApi` fallback, and no `tauriFallback`/`useFallback`. Contrast `pickSaveHtmlPath`/`pickSaveJsonPath` in `api/core-api.ts:260-269`, which go through `bindApiMethod` with `tauriFallback` and `useFallback: true` returning `null`. Its caller awaits it before its `try` block (`views/design-qa/design-qa-view.tsx:472` vs `try` at line 505) and invokes the handler with `onClick={() =&gt; void handleExportReport("html")}` (lines 778, 792).。建议：Route `pickDesignQaReportPath` through `bindApiMethod` with `useFallback: true` + `tauriFallback` (or guard with `isTauriRuntime()` and return `null` when unavailable), and move the `await` inside `handleExportReport`'s `try`/`catch`.

- **F62 · Low · bug · 未核实 · 仅审查员报告** — [`Frontend/src/features/boomflow/data/allegro-shortcut-presets.ts:238`](../../Frontend/src/features/boomflow/data/allegro-shortcut-presets.ts#L238) — ENV shortcut recorder cannot capture Enter, collapses Ctrl/Alt+Space to Space, and captures Esc instead of cancelling。证据：`keyboardEventToAllegroKey`'s `navMap` (238-252) has no `Enter`/`NumpadEnter` entry, so Enter returns null; the earlier Space branch `if (rawKey === " " || event.code === "Space") return { key: " ", ... }` (268-270) runs before any modifier check, so Ctrl+Space and Alt+Space are recorded as bare Space; Escape maps to `Esc` (250). The recording listener calls `event.preventDefault(); event.stopPropagation();` in window capture phase on every keydown (`env-shortcut-view.tsx:211-226`), so while recording Esc becomes the bound key and the dialog cannot be dismissed, and Enter is swallowed while recording stays active. `describeAllegroKey` (data file 137-157) and Rust `is_named_or_modified_allegro_key` (`env_shortcut.rs:455-490`) both already support "return"/"enter". Separately, `draftConflict` (`env-shortcut-view.tsx:286-298`) only checks `snapshot.entries`, ignoring `telenvEntries`/`liveOnlyEntries`, so the editor warns nothing about Telenv/live conflicts.。建议：Handle `Enter`/`NumpadEnter` (emit `return`/`enter`), check modifiers before the Space branch, and let Escape cancel recording (stopPropagation only for non-cancel keys). Include `telenvEntries` and `liveOnlyEntries` in `draftConflict` and share the canonical-key logic with Rust via tests.

- **F8 · Low · maintainability · 未核实 · 仅审查员报告** — [`Frontend/src/features/boomflow/hooks/use-bridge-status.ts:13`](../../Frontend/src/features/boomflow/hooks/use-bridge-status.ts#L13) — Unreferenced legacy hooks, constants, metadata and locale keys create parallel or dead paths。证据：`useBridgeStatus` (use-bridge-status.ts:13-75) and `useAppLogs` (use-app-logs.ts:10-50) have no imports anywhere in Frontend/src; `useBridgeStatus.startPolling` (54-59) overwrites `timerRef` without clearing a previous interval and has no unmount cleanup. `constants.ts:71` `SKILL_TOOL_ITEMS` and `constants.ts:73-116` `HOME_TOOL_FILTER_ITEMS` are unused (the filter list also omits `"utility"`, the only tag on quick-grids and calculator). `requiresBridge` (types.ts:43, set on all 22 definitions) and `layout.popoutable` (types.ts:19, definitions.ts:340) are never read in Frontend/src. Unused locale keys include home.json `tabAllegro` (HomeView hardcodes "Allegro" at home-view.tsx:659), `moreComingSoon`, `moreComingSoonDesc`, `myCustomSkillsHint`, plus common.json `skillTools`, `skillToolsDesc`, `noResults`.。建议：Delete the unused hooks/constants/locale keys or route them through the Zustand store; either implement `requiresBridge` gating (e.g. tool preflight based on BridgeStatus) and the tag filter UI or remove those fields; add an unused-export check (knip) and an i18n key usage checker.

- **F15 · Low · robustness · 未核实 · 仅审查员报告** — [`Frontend/src/features/boomflow/hooks/use-bridge-status.ts:54`](../../Frontend/src/features/boomflow/hooks/use-bridge-status.ts#L54) — Unused hooks contain a latent polling-interval leak and a duplicate log subscription。证据：Neither `useBridgeStatus` nor `useAppLogs` is imported anywhere under `Frontend/src` (grep finds only their own definitions); the live equivalents are `store.ts:331-359` (`refreshBridgeStatus`) and `App.tsx:46-121` (subscriptions). `startPolling()` (`use-bridge-status.ts:54-59`) assigns `timerRef.current = window.setInterval(...)` without clearing an existing timer and there is no unmount cleanup, so a second `startPolling()` (effect re-run / StrictMode) leaks the first interval and `stopPolling()` clears only the latest handle; the interval also captures the `bridgeAvailable` value from the render that started it. `subscribeToLogEvents()` (`use-app-logs.ts:38-40`) calls `boomflowApi.onLog(...)` while `App.tsx:65-67` already owns an `api.onLog` listener, so using it would append every log line twice.。建议：Delete `use-bridge-status.ts` and `use-app-logs.ts`, or make them the single implementation: start polling inside a `useEffect` that refreshes immediately, clears any prior interval before setting one, returns a cleanup, and drop `subscribeToLogEvents` (or remove the duplicate `App.tsx` subscription).

- **F43 · Low · bug · 未核实 · 仅审查员报告** — [`Frontend/src/features/boomflow/lib/bom-export.ts:107`](../../Frontend/src/features/boomflow/lib/bom-export.ts#L107) — Flat BOM mode duplicates multi-unit packages as two rows with the same Reference and inflates part counts。证据：`resolvePackageRefDes` maps split sections U1A/U1B to `{displayRef:"U1", packageKey:"U1"}` (lines 52-79), but the dedupe is gated to grouped mode only: `if (mode === "grouped" &amp;&amp; packageKey) { if (seenMultiUnitPackages.has(packageKey)) continue; ... }` (lines 107-112). The flat branch (lines 137-162) maps every prepared entry to its own row with `quantity: 1`, `refdesText: entry.refdes`, and returns `totalComponents: rows.length`.。建议：Apply the package dedupe before the mode branch, or dedupe flat rows by packageKey keeping one row per physical package; add tests for U1A/U1B on the same and on different pages in both modes.

- **F9 · Low · test-gap · 未核实 · 仅审查员报告** — [`Frontend/src/features/boomflow/router.ts:27`](../../Frontend/src/features/boomflow/router.ts#L27) — No frontend test suite for routing, persistence, i18n parity, or wide-mode transitions。证据：`Frontend/package.json:6-27` has no `test` script or test runner dependency, and no `*.test.*` / `*.spec.*` files or vitest/jest configs exist anywhere under Frontend (excluding node_modules). The shell contains pure, easily testable logic — `resolveAppRouteState`/`buildToolRoutePath` (router.ts:27-69), `getToolsByCategory`/`preloadTool` (tools/registry.ts:20-34), `applySavedOrder`/`hasCustomOrder`/`loadSavedCardOrder` (home-view.tsx:82-158), `resolveError`/`getLogicalWindowWidth`/wide-pref helpers (utils.ts:271-502) — plus the multi-effect `AppContent` wide/compact state machine (app-content.tsx:56-175) that already exhibits scale and race edge cases.。建议：Add Vitest + jsdom and a `test` script; cover router/registry/utils/home order sanitization, add a locale parity test that asserts en/zh key sets match and every `constants:tools.*` reference in definitions exists, and add component tests for AppContent wide/compact transitions and HomeView disabled/drag behavior.

- **F63 · Low · robustness · 未核实 · 仅审查员报告** — [`Frontend/src/features/boomflow/stores/resource-update-store.ts:39`](../../Frontend/src/features/boomflow/stores/resource-update-store.ts#L39) — OTA check/download/apply failures from the update dialog are silent to the user。证据：`runResourceUpdateAction` catches every error and only calls `logResourceUpdateError(...)` (39); it returns `void` and shows no toast. `OtaUpdateDialog`'s Install action is an `AlertDialogAction` that closes the dialog on click (`ota-update-dialog.tsx:68-70,148-150`), and the dialog returns `null` for any phase other than available/downloading/downloaded (52). On failure Rust `apply_update` sets phase `error` and emits status (`resource_update.rs:221-228`), so the dialog vanishes while the error is visible only in the footer log or Settings -&gt; App Update (`settings-view.tsx:674-678`).。建议：Show `toast.error` with the resolved message in the store catch (or return the error to callers), and keep the dialog open on `phase === "error"` with `lastError` plus a Retry button.

- **F14 · Low · maintainability · 未核实 · 仅审查员报告** — [`Frontend/src/features/boomflow/types.ts:478`](../../Frontend/src/features/boomflow/types.ts#L478) — Hand-written type duplicates shadow 20 generated exports (stale LcscPadIr, wrong BridgeCommandResult.result) and several events are bound as unknown。证据：Twenty names exported by `generated/index.ts` are redeclared in `types.ts` (`BridgeStatus`, `CaptureBridgeStatus`, `InstallResult`, `SettingsState`, `BridgeCommandResult`, `LcscComponentIr`, `LcscGeneratePayload`/`LcscGenerateResult`, etc.). `types.ts:482` declares `result?: string` on `BridgeCommandResult`, but Rust is `Option&lt;serde_json::Value&gt;` (`models.rs:346`) and `generated/BridgeCommandResult.ts:4` says `result?: JsonValue`; this wrong narrowing hides the mismatch behind the reannotate bug. `LcscPadIr` (`types.ts:1164-1179`) omits `smShapeSymbolName`, `pmShapeSymbolName`, `isThermalPad`, which Rust `PadIr` serializes (`lcsc/ir.rs:200-213`) and `generated/PadIr.ts:6` contains, so these fields cannot be read through `lcsc-footprint-preview-svg.tsx`'s typed prop. `saveSettings` is typed `void` (`api/core-api.ts:194-197`) though Rust returns `CommandResult&lt;SettingsState&gt;` (`commands/system_cmds.rs:24`). Subscriptions `onFootprintHubProgress`/`onFootprintHubEngine` (`footprint-hub-api.ts:103-110`), `onLcscProgress` (`lcsc-api.ts:74`), `onResourceUpdateStatus`/`onLog` (`core-api.ts:387-391`) use `bindSubscriptionMethod&lt;unknown&gt;` and force casts such as `raw as FootprintEngineStatus` (`footprint-hub-view.tsx:541`) and `entry as LcscProgressEvent` (`lcsc-generate-dialog.tsx:108`).。建议：Re-export generated types from `types.ts` the way QuickExport is re-exported (`types.ts:419-444`), delete duplicated interfaces, and add ts-rs exports for footprint-hub/IBOM/event models so subscriptions can be typed (`bindSubscriptionMethod&lt;FootprintHubProgress&gt;(...)`). Keep hand-written interfaces only for TS-only or `Value`-backed contracts (`DiffViaKeepoutContext`), and align `saveSettings`'s return type with `SettingsState`.

- **F44 · Low · concurrency · 未核实 · 仅审查员报告** — [`Frontend/src/features/boomflow/views/capture-property-manager-view.tsx:902`](../../Frontend/src/features/boomflow/views/capture-property-manager-view.tsx#L902) — Edits staged while a batch apply is in flight are dropped for any property already in the batch。证据：`handleApplyAllEdits` reads `dirtyMap` and `itemByKeyMap` from the render closure (edits built at lines 902-914, merge at 926-972), then in `setDirtyMap((prev) =&gt; ...)` deletes every prop in `appliedKeySet` from the *current* map (lines 975-993) and calls `setUndoStack([])` (line 994). Only the dirty-bar buttons are disabled via `applyingEdits` (lines 3251, 3268, 3283); `handleGridKeyDown`, inline editing, paste and Undo remain active during the up-to-120 s IPC call.。建议：Version staged edits (e.g. include a monotonic revision or compare `prev[itemKey][propName] === appliedValue`) before deleting, or lock/queue grid editing while `applyingEdits` is true; do not clear the undo stack for failed/remaining drafts.

- **F45 · Low · bug · 未核实 · 仅审查员报告** — [`Frontend/src/features/boomflow/views/capture-property-manager-view.tsx:1479`](../../Frontend/src/features/boomflow/views/capture-property-manager-view.tsx#L1479) — Find &amp; Replace passes user replacement text as a String.replace pattern, so `$&amp;`, `$'` and `$$` expand unexpectedly。证据：The search term is escaped (`replaceFind.replace(/[.*+?^${}()|[\]\\]/g, "\\$&amp;")`, line 1470) but the replacement is passed as a raw string: `const nextVal = cur.replace(regex, replaceWith);` (line 1479). JS replacement patterns apply even without capture groups: `$$` -&gt; `$`, `$&amp;` -&gt; matched text, `` $` `` / `$'` -&gt; prefix/suffix of the cell.。建议：Use a replacer function so the replacement is literal: `cur.replace(regex, () =&gt; replaceWith)`.

- **F55 · Low · test-gap · 未核实 · 仅审查员报告** — [`Frontend/src/features/boomflow/views/design-qa/qa-issue-i18n.ts:28`](../../Frontend/src/features/boomflow/views/design-qa/qa-issue-i18n.ts#L28) — No frontend tests guard SKILL-coupled i18n regexes or export/QA pure logic。证据：`localizeTitle`/`localizeDetail` (28-496) are hundreds of lines of rule-specific regexes coupled to exact SKILL `sprintf` formats in Cadence/allegro/tools/design_qa.il (e.g. `"VIA: %s  Drill: %.4f (x%d)"`, design_qa.il:2020); any wording change silently falls back to raw English. Frontend/package.json:8-28 defines only sync/dev/build/lint scripts with no test runner, and pure helpers such as `buildPlannedFilms`/`buildRunPayload` (quick-export-presets.ts:318-575), `applyWaiversClientSide` (design-qa-view.tsx:36-68) and `loadDesignQaPrefs` (qa-presets.ts:258-281) have no tests despite Rust unit tests existing for the backend modules.。建议：Add a frontend test runner (e.g. Vitest) with table-driven fixtures matching representative SKILL issue strings for every localization branch, plus unit tests for presets, payload builders, waiver application and preference loading.

- **F72 · Low · bug · 未核实 · 仅审查员报告** — [`Frontend/src/features/boomflow/views/diff-via-keepout-view.tsx:299`](../../Frontend/src/features/boomflow/views/diff-via-keepout-view.tsx#L299) — DiffViaKeepout unit toggle truncates released values, silently changing keepout expansion and max pitch。证据：`handleUnitChange` (:293-308) converts the stored input strings with `.toFixed(2)` for mm (:299-300) and `.toFixed(1)` for mil (:302-303) and writes them back into the same state. Round trips drift: 6 mil → 0.15 mm → 5.9 mil; 60 mil → 1.52 mm → 59.8 mil; 4 mil → 0.10 mm → 3.9 mil (presets at :41-42).。建议：Keep a canonical value (e.g., mils) and only format for display, or convert with high precision (toFixed(4-6) / strip trailing zeros); add a round-trip test asserting 6 mil ↔ 0.1524 mm preserves the geometry.

- **F74 · Low · robustness · 未核实 · 仅审查员报告** — [`Frontend/src/features/boomflow/views/diff-via-keepout-view.tsx:447`](../../Frontend/src/features/boomflow/views/diff-via-keepout-view.tsx#L447) — Batch/apply error counters returned by SKILL are never surfaced in results or toasts。证据：`DiffViaKeepoutBatchResult.shapesError` (types.ts:1671) is produced by SKILL (Cadence/allegro/tools/diff_via_keepout.il:920-925), but the view only checks `shapesCreated`/`shapesSkipped` (:445-459) and its result card only renders scanned/matched/created/skipped (:984-1040); an all-failure run falls into the informational `batchEmptyToast`. Likewise `PadCornerVoidApplyResult.cornersError` (types.ts:1733, returned at pad_corner_void.il:1758-1765) is never toasted or rendered: `pad-corner-void-view.tsx:660-710` only inspects `keepoutsCreated`, `cornersVoided`, `cornersSkipped`, `cornersNoCopper`, and the result card shows only skipped/noCopper (:1518, :1531).。建议：Include `shapesError`/`cornersError` in toast selection and result cards (warn when &gt; 0, error if nothing succeeded), and log the counts; cover mixed success/error counts in tests.

- **F26 · Low · performance · 未核实 · 仅审查员报告** — [`Frontend/src/features/boomflow/views/footprint-hub/footprint-canvas.tsx:1941`](../../Frontend/src/features/boomflow/views/footprint-hub/footprint-canvas.tsx#L1941) — Measure-mode pointermove runs snapping plus a full-scene redraw and state updates per event without rAF coalescing。证据：`handlePointerMove` calls `setCoordText(...)` on every move (1903), and in measure mode (1941-1959) runs `findMeasureSnap(snapIndex, ...)` over all snap points/segments, `setLiveMeasureEnd(...)`, and a synchronous `draw()`. `draw` (381-1500) re-traces the entire scene — all pin polygons, shapes, paths, texts, dimensions and overlays — per call; text drag similarly calls `onMoveTextDraft` (1923), causing a parent setState, rerender and redraw per event. No requestAnimationFrame throttle exists.。建议：Coalesce pointermove into requestAnimationFrame (store latest cursor/snap in refs, redraw once per frame), skip state updates when the snap result is unchanged, and cache static footprint rendering in an OffscreenCanvas or redraw only overlay/measure layers.

- **F24 · Low · bug · 未核实 · 仅审查员报告** — [`Frontend/src/features/boomflow/views/footprint-hub/footprint-hub-view.tsx:419`](../../Frontend/src/features/boomflow/views/footprint-hub/footprint-hub-view.tsx#L419) — Pad-save detail cache entry uses a different key format than the reader and is never hit。证据：`handlePadSaved` stores `putDetailCache(`${res.updatedItem.id}:${res.updatedItem.draMtimeMs}:${res.updatedItem.psmMtimeMs}`, compiled)` (419-420). `loadFootprintDetail` builds/reads keys as `${id}:${draMtimeMs || psmMtimeMs}:${draSize || psmSize}` (673-674, 742-744) and `handleApplyDraEdits` uses the same `${mtime}:${size}` format (1006-1007). The key formats never match; the prior-version entry for the same id also stays in `MODULE_DETAIL_CACHE`.。建议：Extract one `detailCacheKey(item)` helper (id + mtime + size) and use it in handlePadSaved, loadFootprintDetail and handleApplyDraEdits; delete older keys for the same id when refreshing.

- **F27 · Low · test-gap · 未核实 · 仅审查员报告** — [`Frontend/src/features/boomflow/views/footprint-hub/geometry.ts:803`](../../Frontend/src/features/boomflow/views/footprint-hub/geometry.ts#L803) — No automated tests for footprint-hub frontend geometry/diff/snap logic。证据：No `*.test.*` or `*.spec.*` files exist under Frontend/, and Frontend/package.json has no test script or test runner. Pure exported logic such as `computeFootprintDiff` (geometry.ts:803-928), `compileFootprintDetail` (466-619), `parseHeightToMm` (937-957), and `buildSnapIndex`/`findMeasureSnap` (measure-snap.ts:160-507) has no tests, although the backend footprint_hub.rs has Rust unit tests.。建议：Add a test runner (vitest or node:test+tsx) with unit tests for parseHeightToMm unit hints, computeFootprintDiff align modes/tolerances/unnumbered pins, compileFootprintDetail arc/slot sampling, findMeasureSnap snapping/perp/ortho, and a drawDiffPins classification test using a mock 2D context.

- **F25 · Low · bug · 未核实 · 仅审查员报告** — [`Frontend/src/features/boomflow/views/footprint-hub/geometry.ts:842`](../../Frontend/src/features/boomflow/views/footprint-hub/geometry.ts#L842) — Diff treats every unnumbered pin as removed+added even when unchanged。证据：`byNumB` skips pins without a number (`if (!pb.num) continue;`, 835) and candidate lookup returns [] when `pa.num` is empty: `const candidates = pa.num ? (byNumB.get(pa.num) || []).filter(...) : []` (842). Such A pins hit `if (!best) { onlyPinIdxA.add(pa.idx); entries.push({ kind: "removed" ... }) }` (852-861) and every unnamed B pin is reported as `added` in the second loop (902-913). SKILL exports `n` as `or(p-&gt;number "")` (footprint_hub.rs:2809-2810), and the UI itself labels empty `num` as MECH.。建议：For pins with empty/duplicate numbers, match remaining candidates by nearest transformed position within tolerance before classifying them as only-A/only-B.

- **F6 · Low · bug · 未核实 · 仅审查员报告** — [`Frontend/src/features/boomflow/views/home-view.tsx:118`](../../Frontend/src/features/boomflow/views/home-view.tsx#L118) — `disabled: true` tool override is ignored by HomeView badge, hero, drag and ordering logic。证据：`ToolDefinitionSpec.disabled` is a public override (`types.ts:40,84`), and click blocking uses `isToolDisabled` (`home-view.tsx:537`), but `isMaintenanceTool` checks only `tool.badge === "maintenance"` (`home-view.tsx:117-119`). `getToolBadge` checks maintenance, then beta, then falls through to `{label: "New"}` (`home-view.tsx:567-583`); hero selection, drag filtering, maintenance-last sorting and reset comparison all use `isMaintenanceTool` (`home-view.tsx:361/366, 407-418, 465-471, 696-697`). No definition currently uses `disabled: true` without a maintenance badge.。建议：Treat `tool.disabled` as disabled everywhere in HomeView (e.g. `isInactiveTool = t =&gt; t.disabled || t.badge === 'maintenance'`), render a localized disabled/maintenance badge for badge-less disabled tools, and exclude them from sortable ids and hero selection.

- **F4 · Low · bug · 未核实 · 仅审查员报告** — [`Frontend/src/features/boomflow/views/home-view.tsx:551`](../../Frontend/src/features/boomflow/views/home-view.tsx#L551) — Dormant HomeView keeps a global Ctrl+K listener and focusable/aria-hidden content while tools are open。证据：`AppContent` permanently mounts `&lt;HomeView /&gt;` behind the active view (`app-content.tsx:225-236`), setting `pointer-events-none`, `aria-hidden={!shouldRenderHome}`, and `contentVisibility:"hidden"` only once `homeDormant` is true (after a 280ms delay for non-wide routes, app-content.tsx:162-164). HomeView's window `keydown` effect (`home-view.tsx:548-563`) never checks whether Home is active: on Ctrl/Cmd+K it calls `event.preventDefault()` and `homeSearchInputRef.current?.focus()` for the entire app lifetime. Clicking a card also leaves focus on a Link inside the Home subtree that then becomes `aria-hidden`.。建议：Pass an `active`/`currentView` prop from AppContent and only bind the keydown listener (and allow focus) while Home is active; use the `inert` attribute or blur activeElement when suspending Home, and ignore Ctrl+K when the event target is an input/textarea.

- **F34 · Low · robustness · 未核实 · 仅审查员报告** — [`Frontend/src/features/boomflow/views/ibom/ibom-canvas.tsx:1258`](../../Frontend/src/features/boomflow/views/ibom/ibom-canvas.tsx#L1258) — React onWheel preventDefault is ineffective because React delegates wheel listeners as passive。证据：`const handleWheel = useCallback((side, e: React.WheelEvent&lt;HTMLCanvasElement&gt;) =&gt; { if (!board) return; e.preventDefault(); ...` (lines 1255-1258), wired via JSX `onWheel={(e) =&gt; handleWheel(side, e)}` (line 1415). pcb-diff-canvas.tsx:1483-1485 does the same (`e.preventDefault()` in handleWheel bound through `onWheel` at line 1624/1653/1681). React 17+ registers `wheel`/`touchstart`/`touchmove` delegated listeners on the root container as passive, so `e.preventDefault()` from a synthetic handler is ignored and Chrome logs "Unable to preventDefault inside passive event listener invocation". By contrast the standalone exporters attach native `addEventListener("wheel", ..., { passive: false })` (ibom-html-exporter.ts:1451-1461, pcb-diff-html-exporter.ts:801-808).。建议：Attach the wheel handler natively in a `useEffect` with `ref.current.addEventListener("wheel", handler, { passive: false })` (and remove it on cleanup), or wrap the canvas in a container whose wheel listener is non-passive, matching the pattern already used in the HTML exporters.

- **F33 · Low · bug · 未核实 · 仅审查员报告** — [`Frontend/src/features/boomflow/views/ibom/ibom-html-exporter.ts:808`](../../Frontend/src/features/boomflow/views/ibom/ibom-html-exporter.ts#L808) — DNP detection duplicated in standalone HTML exporter and diverges from model。证据：The exported page re-implements DNP classification: `if (/dnp|no_stuff/i.test(c.attr || "")) return true;` (line 809) and extra-field keys `/^(dnp|no_stuff|do_not_populate)$/i` (line 813). `ibom-model.ts:795-813` `isDnpComponent` additionally treats `attr` containing `DO_NOT_POPULATE` (line 797) and extra-field key `BOM_IGNORE` (line 807) as DNP, and its `val` handling is shared elsewhere in the app. The standalone copy is a static JS string that cannot reuse the TS function directly.。建议：Eliminate the duplicate logic: either export `isDnpComponent` into a small shared module referenced by both, or have `compileIbomDocument` record a normalized `dnp`/marker on components in `normalizedRaw` so the standalone exporter simply reads it. Add a test listing every DNP marker form and asserting identical classification in model and exporter.

- **F32 · Low · security · 未核实 · 仅审查员报告** — [`Frontend/src/features/boomflow/views/ibom/ibom-html-exporter.ts:1052`](../../Frontend/src/features/boomflow/views/ibom/ibom-html-exporter.ts#L1052) — Unescaped component layer string concatenated into innerHTML in standalone iBOM exporter。证据：`tdSide.innerHTML = '&lt;span class="side-pill mono"&gt;' + r.side + "&lt;/span&gt;";` inserts `r.side` without escaping, where `r.side` comes from component `layer` values of `IBOM_RAW.components` (lines 818-822, 976) or the group's first layer. All other dynamic strings are passed through `esc()` (line 654), which only escapes `&amp;`, `&lt;`, `&gt;` and not quotes. Today `IbomView.handleExportHtml` passes `board.raw` whose components were normalized to F/B by `compileIbomDocument` (ibom-model.ts:1142,1297), and quick-export-workbench.tsx:484 passes raw Allegro SKILL output (writes only F/B at ibom_export.il:1407), so the string is safe for the current callers. However `buildStandaloneIbomHtml(doc: IbomRawDocument)` is a public seam and the quick-export call site casts `unknown as IbomRawDocument` (quick-export-workbench.tsx:484); `IbomRawDocument` is the same type used for foreign/JSON iBOM inputs, whose layer strings are not validated at runtime.。建议：Wrap the value: `+ esc(r.side) +`, and normalize/whitelist layers inside the exporter (`r.side` should only ever be F/B/F+B). Also escape quotes in `esc()` (or use textContent) so the helper is safe if reused in attribute contexts.

- **F76 · Low · maintainability · 未核实 · 仅审查员报告** — [`Frontend/src/features/boomflow/views/library-creator/library-creator-view.tsx:4`](../../Frontend/src/features/boomflow/views/library-creator/library-creator-view.tsx#L4) — Library creator's live flow is Chinese-only while its localized manual/AI flow is orphaned dead code。证据：`LibraryCreatorView` renders only `&lt;SearchFlow /&gt;` (:1-5). `search-flow.tsx` has no `useTranslation`/`t(` usage (imports :1-60) and hard-codes Chinese strings (e.g., :156, :181, :500, :537, :950); `lcsc-generate-dialog.tsx` does the same (:148, :181-193, :373-376, :422-428). The `library-creator` i18n namespace registered at Frontend/src/i18n/index.ts:108,137 is consumed only by `ai-recognize-flow.tsx` and `step-*.tsx`, and `ai-recognize-flow.tsx`, `step-dimensions.tsx`, `step-package-select.tsx`, `step-pin-definition.tsx`, `step-preview-generate.tsx`, `footprint-preview-svg.tsx`, `symbol-preview-svg.tsx`, and `stores/library-creator-store.ts` have no importers outside that orphaned cluster (step-preview also pulls the generic previews; the store also drives `createFootprint`/`createSymbol`).。建议：Decide the fate of the manual/AI flow: wire `AiRecognizeFlow`/step components back into `LibraryCreatorView` (and localize them) or delete/move them to a legacy area; move SearchFlow/dialog strings into the `library-creator` (or a new) namespace in both en and zh locales and add an i18n key-parity check.

- **F75 · Low · bug · 未核实 · 仅审查员报告** — [`Frontend/src/features/boomflow/views/library-creator/search-flow.tsx:286`](../../Frontend/src/features/boomflow/views/library-creator/search-flow.tsx#L286) — Datasheet HTML fallback opens an in-app WebView window instead of the system browser。证据：When backend signals `LCSC_DATASHEET_NOT_PDF`, `handleOpenDatasheet` calls `window.open(url, "_blank", "noopener,noreferrer")` (search-flow.tsx:283-286). The codebase already exposes `boomflowApi.openExternalUrl` (api/core-api.ts:154-164, bound at :386) which uses the Tauri opener `openUrl` under Tauri and only falls back to `window.open` in the browser preview; it is not used here.。建议：Validate the URL is http/https and call `boomflowApi.openExternalUrl(url)` (or a dedicated Tauri command) for the fallback path.

- **F73 · Low · bug · 未核实 · 仅审查员报告** — [`Frontend/src/features/boomflow/views/pad-corner-void-view.tsx:556`](../../Frontend/src/features/boomflow/views/pad-corner-void-view.tsx#L556) — PadCornerVoid quick-select helpers use ETCH layers for keepout selection。证据：`selectOuterLayers` correctly branches on `voidMethod` between `keepoutLayers` and `etchLayers` (:544-553), but `selectInnerLayers` (:555-564) and `selectPlaneLayers` (:566-575) always read `etchLayers` and then assign the names to `selectedKeepoutLayers` when `voidMethod === 'keepout'`. The keepout picker renders only `keepoutLayers` (:1218-1220), context reload prunes against `res.keepoutLayers` (:442-448), and SKILL accepts only members of `axlSubclasses("ROUTE KEEPOUT")` (Cadence/allegro/tools/pad_corner_void.il:634-656), failing with 'No valid target layers selected.' if none survive (:1318-1324).。建议：Source names from `voidMethod === 'keepout' ? keepoutLayers : etchLayers` (same pattern as `selectOuterLayers`), filter by that list's `layerType`, and intersect `activeSelectedLayers` with the active list in `buildValidatedPayload`.

- **F35 · Low · test-gap · 未核实 · 仅审查员报告** — [`Frontend/src/features/boomflow/views/pcb-diff/pcb-diff-engine.ts:350`](../../Frontend/src/features/boomflow/views/pcb-diff/pcb-diff-engine.ts#L350) — No automated tests for pure diff engine / model / exporters。证据：`computePcbDiff`, `compileIbomDocument` (ibom-model.ts:824), `buildStandaloneIbomHtml` and `buildStandalonePcbDiffHtml` are pure string/data functions, but Frontend/package.json defines no `test` script and the repository contains zero `*.test.*` / `*.spec.*` files (Glob across Frontend returned none); only Rust has unit tests. The core layer-change bug in `shiftedSvgSignature`/`makeCopperDiff` (finding #1) and the key-omission bugs in `drawingKey`/`padKeysForSide` are deterministic and would have been caught immediately by fixtures of two translated boards.。建议：Add a minimal test runner (vitest is natural for Vite) and unit tests for: (1) identical boards with zero and non-zero alignment offsets produce zero layer changes; (2) moved/rotated/flipped/value/footprint/DNP/pin-net component cases; (3) net add/remove/pin changes; (4) normalized-raw round-trip; (5) exporter output sanity (no raw `&lt;/script` in output, DNP classification parity, layer counts).

- **F5 · Low · bug · 未核实 · 仅审查员报告** — [`Frontend/src/features/boomflow/views/quick-export/quick-export-workbench.tsx:161`](../../Frontend/src/features/boomflow/views/quick-export/quick-export-workbench.tsx#L161) — Quick Export restores wide preference unconditionally on mount (no bridge/width guard)。证据：`useEffect(() =&gt; { if (loadWideModePref(WIDE_PREF_TOOL_ID)) { void applyWindowWidth(true, false); } }, [applyWindowWidth]);` (lines 160-164) has no `bridgeAvailable` or width guard, and `applyWindowWidth` sets `isWide(nextWide)` unconditionally in `finally` after awaiting `setWindowSize({width: 980})` (lines 134-158). Every other wide tool guards the restore: footprint-hub-view.tsx:512 (`window.innerWidth &lt; WIDE_BREAKPOINT_PX`), ibom-view.tsx:302, pcb-diff-view.tsx:243 (`getLogicalWindowWidth() &lt; breakpoint`), capture-property-manager-view.tsx:537 (`bridgeAvailable &amp;&amp; ...`).。建议：Guard the mount restore with `bridgeAvailable &amp;&amp; getLogicalWindowWidth() &lt; WIDE_BREAKPOINT_PX` (or compare against `WIDE_WINDOW_WIDTH`) and derive `isWide` from measured logical width after resize, matching the other four views.

- **F162 · Low · robustness · 未核实 · 仅审查员报告** — [`Native/cadence_bridge_server/main.go:120`](../../Native/cadence_bridge_server/main.go#L120) — resolveTimeout arithmetic overflows for large timeout values, turning a long timeout into immediate expiry。证据：`ms := int64(*raw)` followed by `time.Duration(ms) * time.Millisecond` (main.go:116-125) has no upper bound. Any value above about 9.22e12 ms overflows the nanosecond multiplication (e.g. `timeout: 1e13` wraps negative ≈ 267 years in the past), while float-to-int64 conversion of out-of-range values like 1e30 yields MinInt64 (then clamped to 200 ms on amd64). The resulting `deadline` is `time.Now().Add(timeout)` (685, 1144).。建议：Validate `*raw` with `math.IsNaN`/`math.IsInf` and clamp to an explicit maximum (e.g. 10 minutes or 1 hour); return `INVALID_REQUEST` for non-positive or over-limit values rather than silently wrapping.

- **F160 · Low · test-gap · 未核实 · 仅审查员报告** — [`Native/cadence_bridge_server/main_test.go:129`](../../Native/cadence_bridge_server/main_test.go#L129) — Bridge tests omit key error/race paths and rely on sleeps; CI never runs -race。证据：There are only five tests (main_test.go:75, 174, 291, 414, 507) and none cover: `parseFlags`/env defaults, exhausted port pool, `PARSE_ERROR`/`INVALID_REQUEST`/`DUPLICATE_REQUEST`, `cleanupConn` of a queued request on disconnect, Allegro-mode active or queued timeout, `eventHub.unsubscribeClient`/`closeAll`, slow-subscriber drops, subscribe ack ordering, or newline/colon framing. Tests synchronize with `time.Sleep(40 * time.Millisecond)` after writing `NOTIFY:` (128-129) and `time.Sleep(50 * time.Millisecond)` (377), which is flaky on loaded CI runners. CI runs `go test -v ./...` without `-race` (.github/workflows/ci.yml:49; release.yml:56).。建议：Add table-driven tests for validation/error envelopes and disconnect cleanup, a stalled-client test proving stdinLoop stays responsive after the write-deadline fix, replace sleeps with synchronization channels or polling helpers, and run `go test -race ./...` in CI.

- **F7 · Low · docs · 未核实 · 仅审查员报告** — [`README.md:216`](../../README.md#L216) — README/TODO tool inventory is stale: missing PCB Design QA and wrong counts。证据：README:14 badge says `Built-in Tools-21 (Capture 5 · Allegro 17)`; README:216 says '内置 21 个独立工具（… Capture 5 个 · Allegro PCB Editor 17 个…）'; the Allegro table at README:228-248 has 17 rows and omits PCB Design QA; README:293 says '全部 21 项工具'. `definitions.ts:251-269` registers `design-qa` in category allegro and not disabled, giving 22 unique tools and 18 Allegro placements (5 capture incl. dual-listed library-creator + 18 allegro - 1 = 22). TODO.md:3 still says '当前版本：v0.3.3' while package.json:5 / tauri.conf.json:4 are 0.3.15, and TODO.md:43-46 lists Capture bulk property editing as planned although capture-property-manager is registered in definitions.ts:399-417.。建议：Update README counts/table to 22 unique tools (Capture 5 · Allegro 18, noting the shared library-creator) and add a PCB Design QA row; refresh TODO.md's version and planned/shipped classifications, or generate counts/table from TOOL_REGISTRY in CI.

- **F161 · Low · docs · 未核实 · 仅审查员报告** — [`docs/tcp_bridge.md:12`](../../docs/tcp_bridge.md#L12) — Architecture docs still describe the retired Node.js/Electron port-12345 bridge。证据：docs/tcp_bridge.md:12-26 and 238-256 describe `Cadence/allegro/tcp_bridge_server.js` launched via Node on fixed port 12345, an Electron client `Frontend/electron/main.cjs`, and no HMAC/`protocol:2`/subscribe/`EVENT:`/FIFO. docs/bridge_architecture.md:22-33 repeats the same stale design. The actual implementation is the Go server on 127.0.0.1:8331-8345 (pool) and 8330 with HMAC challenge, FIFO queues and eventHub (`Native/cadence_bridge_server/main.go`); only docs/plans/2026-12-13-p0-p1-architecture-design.md:141-163 reflects the Go design.。建议：Rewrite or redirect docs/tcp_bridge.md and docs/bridge_architecture.md to the Go bridge (modes, flags, port pool, HMAC handshake, REQUEST/RESPONSE/EVENT framing, protocol v2 subscribe, build scripts), marking the old Node/Electron content as historical.

## 8. 被核实推翻（Refuted）


**0 条。** 核实阶段没有任何发现被核实员明确否定（CONFIRMED 118 · PARTIAL 14 · 未回结论 8）。


这本身也是「已核实」条目仍需你复核的原因之一：核实员未推翻任何一条，可能偏宽。审查者本人已亲自复核列在第 1 节的 15 个编号。


---


## 9. 附录


### 9.1 按区域统计


| 区域 | Critical | High | Medium | Low | 合计 |
| --- | ---: | ---: | ---: | ---: | ---: |
| fe-footprint-hub | 0 | 1 | 6 | 4 | 11 |
| fe-other-tools | 0 | 1 | 5 | 5 | 11 |
| build-ci-backend | 0 | 2 | 6 | 2 | 10 |
| fe-capture-views | 0 | 1 | 6 | 3 | 10 |
| fe-quick-export-qa | 0 | 2 | 6 | 2 | 10 |
| go-bridge (Native/cadence_bridge_server) | 0 | 1 | 6 | 3 | 10 |
| rust-commands | 0 | 2 | 2 | 6 | 10 |
| rust-design-qa-ibom-env (Design QA backend, iBOM backend, ENV shortcut backend) | 0 | 0 | 3 | 7 | 10 |
| rust-footprint-hub | 0 | 3 | 7 | 0 | 10 |
| rust-lcsc | 0 | 1 | 7 | 2 | 10 |
| rust-quick-export | 1 | 0 | 5 | 4 | 10 |
| rust-system-install-ota | 0 | 0 | 6 | 4 | 10 |
| skill-bridge-core | 0 | 2 | 8 | 0 | 10 |
| skill-design-qa (28-rule QA engine: Cadence/allegro/tools/design_qa.il + Rust orchestrator design_qa.rs + React Design QA view) | 0 | 1 | 8 | 1 | 10 |
| skill-ibom | 0 | 1 | 4 | 5 | 10 |
| skill-quick-export | 0 | 2 | 5 | 3 | 10 |
| skill-tools | 0 | 1 | 7 | 2 | 10 |
| tcl-bridge | 1 | 2 | 5 | 2 | 10 |
| tcl-offpage-reannotate | 0 | 1 | 4 | 5 | 10 |
| tcl-property-bom | 0 | 1 | 6 | 3 | 10 |
| fe-custom-silk-env-settings | 0 | 1 | 4 | 4 | 9 |
| fe-shell | 0 | 0 | 3 | 6 | 9 |
| rust-core-bridge | 0 | 4 | 3 | 2 | 9 |
| fe-ibom-diff | 0 | 1 | 3 | 4 | 8 |
| rust-silk-custom | 0 | 2 | 2 | 4 | 8 |
| fe-api | 0 | 1 | 1 | 5 | 7 |

### 9.2 按类别统计


| 类别 | 数量 |
| --- | ---: |
| bug | 114 |
| robustness | 64 |
| security | 27 |
| concurrency | 16 |
| test-gap | 11 |
| performance | 11 |
| maintainability | 5 |
| docs | 4 |

### 9.3 核实状态统计


| verification | 数量 | 含义 |
| --- | ---: | --- |
| manual-verified | 2 | Critical；审查者直接读源码确认（工作流核实漏掉） |
| reviewer-only | 70 | Low；未送审（仅审查员报告） |
| unreviewed-capped | 40 | 达送审上限未送审（仅审查员报告） |
| unreviewed-no-verdict | 8 | 已送核实但核实员未返回该条结论 |
| verified | 132 | 已送独立核实并返回 CONFIRMED / PARTIAL |

### 9.4 审查覆盖范围（26 个审查区域 + 1 个扩展链路追踪）

- fe-shell
- fe-api
- fe-footprint-hub
- fe-ibom-diff
- fe-capture-views
- fe-quick-export-qa
- fe-custom-silk-env-settings
- fe-other-tools
- rust-core-bridge
- rust-commands
- rust-system-install-ota
- rust-silk-custom
- rust-lcsc
- rust-quick-export
- rust-footprint-hub
- rust-design-qa-ibom-env (Design QA backend, iBOM backend, ENV shortcut backend)
- go-bridge (Native/cadence_bridge_server)
- skill-bridge-core
- skill-tools
- skill-quick-export
- skill-design-qa (28-rule QA engine: Cadence/allegro/tools/design_qa.il + Rust orchestrator design_qa.rs + React Design QA view)
- skill-ibom
- tcl-bridge
- tcl-property-bom
- tcl-offpage-reannotate
- build-ci-backend
- extension-playbook（新增功能端到端链路追踪：pad-corner-void 与 capture-part-annotation 两条参考路径）

### 9.5 方法与可追溯信息

- 工作流运行：`wf_1a393d1d-978`，55 个 agent，全部完成无失败。
- 初审：26 个区域审查员 + 1 个扩展链路追踪（extension-playbook）；审核：28 批独立对抗核实（每批 5 条，核实员被要求重读源码并给出 CONFIRMED / PARTIAL / REFUTED / UNVERIFIABLE）。
- 数量漏斗：原始发现 257 -> 去重（按 文件+行号 保留最高严重度）252 -> 送审 140（Critical/High/Medium）-> CONFIRMED 118 / PARTIAL 14 / 无结论 8；因上限截断未送审 40（medium）；仅审查员报告 low 70；Critical 2（手工复核）。
- 审查基线：`main` @ `a47b455`（v0.3.15）；文档日期 2026-12-19。
- 聚合脚本说明：Critical 2 条在核实阶段被误分入 low 桶（`sevRank.critical === 0` 的 falsy 判断缺陷）而未送核实，之后由审查者直接读源码确认；本文件与 JSON 已按正确严重度归类。

> 本文档为记录用途，未附带任何代码修复。
