# AGENTS.md —— 项目开发工作备忘

> 面向接手本项目的 AI 代理与开发者。记录当前状态、构建/验证的正确姿势、历史决策与踩坑。修改代码后请同步更新本文档与 README（见“文档维护规则”）。

## 1. 当前状态快照（2026-11-17）
- **项目已更名为 ED**（原 CDictionary）：包名 `ed`、identifier `com.ahpx.ed`、窗口/托盘标题 `ED`、产物 `ED_0.1.0_x64-setup.exe` / `ED-0.1.0-Portable.zip`、自检环境变量 `ED_SELFTEST=install`、中文反查测试字典变量 `ED_TEST_DICT`。运行时数据目录随之变为 `%APPDATA%/com.ahpx.ed/`（旧 com.ahpx.cdictionary 数据不会自动迁移，首次使用重新“解压词库”即可）
- **git**：仓库根 = 本仓库；`main` 为稳定线，2026-11-16 的 UI 重构在分支 `feat/vertical-rail-nav`（b88b5c2 / a8a41a0 / 47895f9），合并前以该分支为准
- **产物**（本地路径，未入库；`tauri/release/` 下保留四份）：
  - 标准版 NSIS：`ED-Standard_0.1.0_x64-setup.exe`（约 54.2 MiB，内置 25,179 条合并词库）
  - 标准版 Portable：`ED-Standard-0.1.0-Portable.zip`（约 57.2 MiB）
  - 完整版 NSIS：`ED-Full_0.1.0_x64-setup.exe`（约 63.4 MiB，内置 770,109 条 ECDICT）
  - 完整版 Portable：`ED-Full-0.1.0-Portable.zip`（约 65.6 MiB）
  - 2026-12-06 18:04 重建（主视觉区直角 + 按实际底色自动黑白 + 中性黑深色 + 毛玻璃）：标准版 56.9 MB NSIS / 60.0 MB portable；完整版 66.5 MB NSIS / 68.9 MB portable；portable 按版本分开（ED-Standard-Portable-* / ED-Full-Portable-*）
- **运行时数据**：`%APPDATA%/com.ahpx.ed/`（settings.json、index.bin、stats.json、wordbooks.json、tts-cache/、dictionary/）；旧目录 com.ahpx.cdictionary 为历史遗留可自行删除

## 2. Git 约定
- 提交身份：`git -c user.name=CDictionary -c user.email=dev@local commit ...`（本机无全局身份时用 -c 内联）
- `.gitignore` 要点：排除 `node_modules/ dist/ dist-electron/ release/ target/ tauri/src-tauri/gen/`、根级 `dictionary/` 语料（5 万文件）、`*.zip`（**例外**：`!tauri/src-tauri/resources/dictionary.zip` 必须入库，它是标准版随包词库）、`*.*log`。完整版数据包 `tauri/src-tauri/resources/ecdict.jsonl.gz`（约 50 MB）也入库（在 GitHub 单文件 <100 MB 限制内）
- **远端**：`origin = https://github.com/Catsmum2025/ED.git`。⚠️ 2026-11-17 起 **electron/ 已从全部 git 历史中剔除**（filter-branch）且加入 .gitignore——远端仓库只含 Tauri 版；本地磁盘上的 `electron/` 目录保留作参考但不再入库。重写前的完整历史保存在本地 tag `archive/pre-ed-history`（勿推送）
- 提交历史（下列 SHA 为 2026-11-17 历史重写**前**的存档值，见 tag `archive/pre-ed-history`；重写后 SHA 全部变化但顺序与信息不变）：
  1. `6c96643` 初始导入（electron 原版 + tauri 移植源码；历史重写后 electron 路径已不存在）
  2. `548e767` Tauri 编译修复 + NSIS/portable 打包链路 + README
  3. `b590627` 解压词库功能修复（前端竞态、save 重试、单元测试、自检钩子、electron-builder.yml 补档）
  4. `b88b5c2` UI 重构一期：左侧竖向图标导航、全局面板占位、设置二级菜单、三档动效
  5. `a8a41a0` 文档：根 README + 本工作备忘
  6. `47895f9` UI 重构二期：自定义下拉、统一圆角、中文反查打分增强 + 单元测试
- 根目录 `merged_dict_json/`、`_work/` 是用户的空目录/工作目录，git 不跟踪，**不要动**
- **存在并行编辑者时（本项目实际发生过）**：提交一律显式限定路径（`git add -- <paths>` + `git commit -m ... -- <paths>`），绝不 `git add -A`/`git commit -a`，避免把对方未完成的 WIP 卷进自己的提交；遇 `.git/index.lock` 说明另一 git 进程在跑，等它结束再重试，勿删锁强攻；编辑 AGENTS.md 前后注意对方也在改同一文件，改前先读

## 3. 工具链与环境（本机实测版本）
| 工具 | 版本/位置 | 备注 |
|---|---|---|
| Node | v24.12.0 | pnpm 10.27.0；`pnpm exec tauri ...` 走本地 @tauri-apps/cli |
| Rust | cargo 1.98.1（`~/.cargo/bin`） | crates.io 可达（HEAD 探测可能 403，实际 fetch 正常） |
| Git | 2.52 | |
| WebView2 | 系统自带 | Win10/11；Win7/8 不可用 |

## 4. 构建 / 验证的正确姿势（重要！）
### 构建
```powershell
# 1) 先杀掉所有实例，否则链接/打包报 os error 5（拒绝访问）
Get-Process ed, cdictionary -ErrorAction SilentlyContinue | ForEach-Object { taskkill /pid $_.Id /T /F }
# 1b) 清空打包暂存目录：tauri 不会自动清理，上一版的词库会被 portable 脚本一起打进去
Remove-Item -Recurse -Force src-tauri/target/release/resources -ErrorAction SilentlyContinue
# 2) 标准版：tauri CLI（会先跑 pnpm build 再 cargo release + NSIS），约 6-8 分钟
Set-Location <仓库根>/tauri; pnpm exec tauri build --config src-tauri/tauri.conf.standard.json
# 2b) 完整版（内置 77 万 ECDICT，只打 ecdict.jsonl.gz）：
#     pnpm exec tauri build --config src-tauri/tauri.conf.full.json
#     数据包由本地 ECDICT 目录生成（约 30 秒）：
#     node scripts/make-ecdict-pack.mjs "<dict_json 目录>" src-tauri/resources/ecdict.jsonl.gz
# 3) portable zip（Tauri 2.x 无内置 portable bundle 目标，脚本手动组装）
powershell -ExecutionPolicy Bypass -File .\make-portable.ps1                                              # 标准版 → ED-Standard-0.1.0-Portable.zip
powershell -ExecutionPolicy Bypass -File .\make-portable.ps1 -Edition Full -Resource ecdict.jsonl.gz,popup-icon.png   # 完整版 → ED-Full-0.1.0-Portable.zip
```
- **构建脚本偶发“拒绝访问 (os error 5)”**：tauri-build 构建脚本/链接阶段偶发失败（疑似杀软扫描 target 里的新 exe）。**解法：`cargo clean` 后重试即可**（2026-11-17 实测一次 clean 彻底解决）；先杀进程再构建可预防大部分
- pnpm 安装时 esbuild 的 build script 警告可忽略（vite 构建正常）

### 验证（改完必跑）
1. `cd src-tauri && cargo test --bins` —— 含对真实 dictionary.zip 的解压/flatten 单元测试与中文检索打分单测（约 25s）
   - 可选（中文反查回归）：`$env:ED_TEST_DICT = "$env:APPDATA\com.ahpx.ed\dictionary"` 后运行 `cargo test --bins chinese_search_against_real_dictionary_when_available -- --nocapture`；全量 2.5 万词条扫库受杀软 IO 影响可能很慢，可先拷约 400 个样本目录验证
   - 可选（完整版数据包）：`$env:EDICT_TEST_PACK='<仓库根>/tauri/src-tauri/resources/ecdict.jsonl.gz'; cargo test --bins imports_full_ecdict_pack_when_available -- --ignored --nocapture`；实测 770,109 条记录 → 769,804 条入库（305 条字段类型异常，与 zip 导入行为一致），导入约 345 s
2. **无头端到端自检**：`ED_SELFTEST=install` 启动 release exe → 完整执行词库安装管线并打印后自动退出：
   ```powershell
   $env:ED_SELFTEST = "install"
   Start-Process <exe路径> -PassThru -RedirectStandardOutput out.log -RedirectStandardError err.log
   # 等进程退出后再读 %APPDATA%\com.ahpx.ed\settings.json 验证 dictionaryPath
   ```
   ⚠️ 进程退出后 settings.json **可能还会被补写一次**（前端 watcher 的落盘在退出竞态中完成），读校验前 sleep 几秒或稍后重读，勿以第一瞬间的值定论
3. GUI 冒烟：启动 exe（ed.exe），8 秒后 `Get-Process` 应存活且 MainWindowWindowTitle=ED

## 5. 环境怪癖 / 踩坑记录
- **PowerShell 重定向日志是 UTF-16LE**：`cmd *> file.log` 产物用 Node 读时要先 `new TextDecoder('utf-16le')`，失败再按 utf-8；曾因把乱码当“无错误”误判 cargo check 通过
- **release exe 是 GUI subsystem**：stdout 需 `Start-Process -RedirectStandardOutput` 才能捕获 println
- **pwsh7 的 Start-Process 无 -Environment 参数**：先设 `$env:VAR` 再启动（子进程继承）
- **run_code / TS 模板字符串**：内容里绝不能出现字面反引号（Rust 代码中的三反引号用 `"\x60"\u00d73` 拼接；文档里的 markdown 代码块用 ``` 时改用 write 工具直写）
- **Tauri v2 配置**：`bundle.targets` 无 `portable`（只有 nsis/msi/…）；NsisConfig 无 `oneClick`/`allowToChangeInstallationDirectory`（v1 字段，deny_unknown_fields 会拒绝）
- **Tauri 命令参数映射**：Rust snake_case ↔ JS camelCase 自动转换；JS 保留字参数写 `r#type`；async 命令带 `State<'_>` 引用参数必须返回 `Result`
- **global-shortcut 插件**：每快捷键回调是 `on_shortcut(accel.parse::<Shortcut>()?, handler)`，不是 `register_with`；accelerator 需把 Electron 的 `CommandOrControl` 归一化为 `CmdOrCtrl`（见 windows.rs::normalize_accel）
- **本地模型启动命令只在“保存 / 下次启动 / 手动点击”时执行**：settings_set 不再因 llm.local_model_command/bat 变化重启进程（旧逻辑每次按键都 sync→taskkill，导致终端闪现 + 输入阻塞）；LLM 设置页两个输入框改为本地草稿，点“保存”才写 store，应用启动时由 main.rs setup 自动启动，或点“启动”用当前草稿手动执行
- **毛玻璃由系统 acrylic + CSS 透明度实现**：主窗口 `transparent: true`，启动时 `window_vibrancy::apply_acrylic`（Win10 1809+/Win11）；导航栏与主视觉区分别用 `--nav-alpha` / `--panel-alpha`（1=不透明）控制表面透明度，默认透光 50% / 10%；任一面开启时 `html[data-glass='on']` 让 `.app-bg` 透明，桌面/其他窗口经 acrylic 透出。导航底色由 `var(--accent)` 派生，不要写死蓝灰
- **前景色跟随毛玻璃实际底色**：commands::sample_screen_luminance 在导航/内容面板顶部各采一个“无文字”点（屏幕合成后的真实像素），Layout 的 useBackdropContrast 每 1.5s/聚焦时采样并设置 `data-nav-tone`；深色主题 + 浅面板时给 `.app-panel[data-flip='1']` 翻转常用深色 token，浅色主题 + 深面板时给面板加 `.dark` 类复用深色样式
- **深色以纯黑为基**：Tailwind 的 `slate` 在 tailwind.config.js 里重映射为 `neutral`；自定义 CSS 的深色值改为 #000/#0d0d0d/#171717，不再用蓝黑（#0b1224/#020617）；导航/内容表面由黑色 + 强调色少量混合派生
- **外壳固定一屏高、内容面板内滚动**：`.app-bg` 高 100vh、`overflow:hidden`；`.app-main` 高 100vh、`overflow-y:auto`；`.app-panel` 四角为直角。长页面在面板内部滚动，不再有“滚到底才看到圆角”的问题
- **透明窗口禁用 DWM 圆角**：Win11 会给窗口加圆角，透明窗口角落会露出桌面；启动时用 `DwmSetWindowAttribute(33, DWMWCP_DONOTROUND)` 让窗口保持直角，主视觉区本身也不做圆角
- **导航激活态只有强调色 13% 圆角底**：不要侧边竖条/括号描边（旧 `.rail-indicator` 已删除），设计系统预览同步
- **解压/卸载确认不再用 window.confirm()**：原生 confirm 是系统样式、阻塞渲染，进度弹窗只能在它关闭后才渲染（看起来“弹窗出现在进度之后”）。现改用 components/ConfirmDialog.tsx（主题化、Esc/Enter、危险操作红色），确认后才 setRunning()
- **release 构建不再回退到开发机路径**：find_bundled_dictionary 的 CARGO_MANIFEST_DIR 回退只在 debug 编译；release 只认 resource_dir，避免把构建机路径带进安装包
- **解压失败会写 install.log**：%APPDATA%/com.ahpx.ed/install.log，记录源路径与错误；若源包无法就地打开（网络盘/占位文件/句柄无效），先复制到 %TEMP% 再解压
- **“在资源管理器中显示”不要用 opener 插件**：plugin-opener 的 open_path 受 ACL/作用域限制，对词典目录静默失败；改用 windows.rs::open_in_explorer（explorer.exe 直接打开，目录不存在先创建，错误会回传界面）
- **模态背景不做毛玻璃**：ConfirmDialog / ExtractionOverlay 只保留半透明遮罩（bg-slate-900/35），去掉 backdrop-blur，避免整页发虚
- **崩溃不再静默**：panic hook 与启动失败都会写 crash.log 并弹 MessageBox（含 WebView2 缺失提示），后台启动失败也能看到
- **自绘标题栏拖动需要 ACL**：Tauri v2 的 `startDragging()` 走 IPC 命令，必须在 `capabilities/default.json` 加 `core:window:allow-start-dragging`；缺权限时 Promise 直接 reject，PopupFrame 里的 `.catch(() => {})` 会把它吞掉，表现为“完全拖不动”
- **tray**：`TrayIconBuilder.menu(&menu)` 只传 menu（不传 app、无 Result）；图标用 `Image::new_owned(rgba,w,h)`（image crate 解码 png），2.12 无 `Image::from_path`
- **chrono**：`NaiveDate` 没有 `overflowing_sub_days`，用 `checked_sub_days(Days::new(n))`
- **杀软/索引器偶发锁定 settings.json**：save_settings 已内置 5 次×150ms 重试；写失败会 eprintln（stderr），排错时别把 stderr 重定向到 NUL
- **词库文件名要唯一且 Windows 合法**：ECDICT 有 con/aux/nul/prn/com1… 这类真实词条（写 con.json 会失败），还有 `'hood` 与 `-hood` 这类清洗后同名的词条（10,036 组冲突）。json_file_name 对含非字母数字的词条和 22 个设备名追加 FNV-1a 短哈希（如 hood_1a2b3c4d.json），770,109 条实测文件名全唯一、全合法

## 6. 架构速览（Tauri 版）
- **前端唯一后端入口**：`src/ipc.ts`（api 形状 = Electron preload，页面零改动）。新增能力按“Rust command → generate_handler! 注册 → ipc.ts 包装 → 组件调用”四步
- **43 条命令分组**：settings_*（2）、dict_*（8 查询/索引 + 3 安装器）、stats_*（6）、llm_* / dict_generate_word（4）、tts_*（3）、llm_*_local_model（3）、wordbooks_*（10）、window_*（4）
- **事件通道**：`dict:installProgress/Done/Error`、`translate:chunk/done/error`、`popup:show`、`main:navigate`
- **窗口 label 约定**：`main` / `popup-dict` / `popup-translate`；弹窗失焦自动隐藏（main.rs 全局 on_window_event 按 label 前缀匹配），但**显示后 700ms 内的 Focused(false) 视为焦点竞争事件忽略**（Windows 首次 SetForegroundWindow 常被拒，弹窗会“闪一下消失”）；show_popup 在 70/240ms 后重试 set_focus；主窗口 CloseRequested→hide（托盘退出经 QUITTING 原子标志放行）
- **数据目录**：见 state.rs；resource_dir 里找 dictionary.zip / ecdict.jsonl.gz / popup-icon.png（兼容 `<rd>/`、`<rd>/resources/` 两种布局），标准版与完整版靠随包文件区分
- **词库安装流**：installer.rs 按扩展名分流——`.zip` 走 `extract_and_build`（zip crate，无 PowerShell 依赖，可单测）；`.jsonl.gz` 走 `import_jsonl_gz`（flate2 流式逐行解析，770,109 条落成按词拆分 JSON 并同趟建索引，包体约 50 MB）→ 写 settings.dictionaryPath → dict.update_path → 建索引 → emit Done；前端 ExtractionWatcher 负责把新路径镜像进 store（勿删！曾有陈旧回写竞态导致功能回归，见 b590627）
- **前端外壳**：`components/Nav.tsx` 左侧 fixed 竖向图标导航（**全高、贴左/上/下窗边、淡色表面、无圆角**）；`.app-main` 以 `margin-left: var(--nav-w)` 紧贴导航，`.app-panel` 作为内容面板**四角全部直角**（不做任何圆角）；入场动画只按**一级路由**重放（/settings/* 切换只让右侧面板动，Settings.tsx 按 tab key 播动画）
- **设置写盘竞态**：store/settings.ts 的 update 先乐观合并、再按自增序号只接受最新一次 settings_set 的返回；否则快速输入时后端回包乱序会把输入值回退、光标跳到末尾（LLM 的 URL / API Key 输入框曾因此“顽疾”）
- **设计系统**：圆角统一为 4/8/12/16/full（tailwind.config.js 的 borderRadius + index.css 的 --radius 变量）；下拉统一用 `components/Select.tsx`（自定义 listbox，默认下滑展开、空间不足向上翻转、键盘/ARIA 完整），**禁止原生 select**
- **动效三档**：settings.motion（lively/calm/performance）→ SettingsLoader 写到 `<html data-motion>` → index.css 的 --dur/--ease/--page-shift 等令牌驱动全部动画；performance 档全局 1ms 并去掉导航毛玻璃
- **中文反查**：dictionary.rs 的 `normalize_chinese_query`（剥离“怎么说/的英文/是什么意思”等问法）+ `score_chinese`（concise 加权、短语 > 起始 > 包含 > 相邻 bigram ≥50% > 字符覆盖 ≥60%，长度惩罚）；前端回车直接取排名第一的候选

- **ECDICT 大词库适配（已并入 main）**：支持 dict_json 单词语义（phonetic/translation/definition/tags/exchange）；isnormal=0 的词条只有 translation/definition，读取时由 normalize_entry 拆成释义卡，因此照样能查、能看基础释义；isnormal=1 的词条在索引里置 `NORMAL_BIT`（1<<16，与标签位共存），“每日随机”只从这些词条抽（一次文件读取，不再连续试探 24 次）；索引改为二进制 index.bin（紧凑 blob + 记录表，770k 约 115 MB，加载 ~0.2 s；INDEX_VERSION=5，旧索引自动重建）；索引构建用 rayon 分批并行（770k 冷盘约数分钟、热缓存约十余秒）；中文排序 = 词头 POS 40 + 首义边界 120 + 常用标签（zk/gk +60、cet4/cet6 +20、ky/toefl/ielts/gre +10、任意 +30），例句不入索引；导入 zip 时解压与解析同趟完成（extract_and_build），设置页支持“导入词库压缩包”；建索引期间 INDEXING 置位，dict_* 命令快速返回空而不是阻塞；路径变更后后台重建
- **AI 生成词条**：word_gen_prompt.md 面向本地 OpenAI 兼容模型重写（输出契约、字段约束、释义/例句/辨析要求）；llm.rs 依次尝试 response_format=json_schema → json_object → 不传，本地端点（127.0.0.1/localhost）额外带 chat_template_kwargs.enable_thinking=false，服务端拒绝时自动去掉。实测 Unsloth Studio (127.0.0.1:8888, Qwen3.8-Flash-Next) 约 45 s 返回合法 JSON
- **ECDICT 回归**：`$env:EDICT_TEST_DICT='<解压后的 dict_json 目录>'; cargo test --bins build_full_ecdict_index_when_available -- --ignored --nocapture`（大词库约数分钟，取决于磁盘缓存）；小样本可设 EDICT_TEST_MIN 并把变量指向 ~1000 个 JSON 的目录

## 7. 历史工作时间线
1. **迁移**：原 Electron 项目整体移入 `electron/app/`；根目录建 git 仓库
2. **移植**：前端整拷 + ipc.ts 适配层重写；Rust 端按 Electron services 逐模块重写（settings/dictionary/stats/wordbooks/llm/tts/localmodel/installer/windows）；用户提供的 app-icon.png 经 `pnpm exec tauri icon` 生成全套图标
3. **编译修复轮**：共 15 处错误（import 路径、builder API 差异、插件 API、chrono、?/Result 包装等），全部记录于第 5 节；最终 cargo check/test 零警告
4. **首版产物**：NSIS + portable zip，冒烟通过（提交 548e767）
5. **UI 重构**（提交 b88b5c2 / 47895f9）：竖向图标导航 + 全局面板占位 + 设置二级菜单；动效三档；原生 select 全部替换为自定义下拉；圆角统一；中文反查打分重写
6. **解压词库修复**（用户反馈“不可用”，提交 b590627），三层根因：
   - Tauri 前端：DictionaryCache done-effect 里 `update({dictionaryPath: store旧值})` 把后端已写好的新路径覆盖回滚 → 删除该行 + ExtractionWatcher 在 installDone 时镜像新路径
   - Electron 原版：仓库缺 electron-builder 配置，装机版从未打进 dictionary.zip → 补 `electron/app/electron-builder.yml`（Electron 产物未重建）
   - 附带加固：save_settings 写盘重试（杀软锁文件场景）
   - 证据链：用户数据目录里 25321 个 json + settings.json 的 dictionaryPath 停留旧值；带日志构建抓到完整写入序列（phase3 save dest → 前端 settings_set(dest) → 落盘正确）
7. **更名 ED + 开源合规 + git 重排**（2026-11-17）：全项目 CDictionary→ED（包名/identifier/标题/产物/环境变量，详见第 1 节）；新增 LICENSE(MIT)、README“词库来源与许可”（上游 ahpxex/open-dictionary，CC BY-SA 4.0 / wordfreq 署名）与致谢（ahpxex/actionary 想法原型）、关于页内嵌声明；把写死的开发机默认词库路径改为空串。git：electron/ 从全部历史剔除 + .gitignore 排除，重写前完整历史存于 tag `archive/pre-ed-history`，force push origin main。构建偶发 os error 5 用 `cargo clean` 解决
8. **合并 ECDICT 后的数据许可修正**（2026-11-17）：内置 `dictionary.zip` 为 open-dictionary（CC BY-SA 4.0）与 ECDICT（MIT）的合并数据，合并数据整体以 CC BY-SA 4.0 发布；新增 `tauri/LICENSE-DATA`（CC BY-SA 4.0 声明、Wiktionary/open-dictionary/wordfreq 署名、ECDICT MIT 全文与署名、修改说明）；`tauri/README.md` 与根 `README.md` 的许可章节改为代码 MIT / 数据 CC BY-SA 4.0 分列，并链接 `LICENSE-DATA`；根 README 删除“不随包分发 ECDICT 数据”的旧表述

9. **双版本词库（标准版 / 完整版 ECDICT）**（2026-11-17）：完整版以 solid `ecdict.jsonl.gz`（约 50 MB / 770,109 条）随包分发，安装器新增流式 JSONL.GZ 导入（flate2，逐行解析 + 同趟建索引）；`src-tauri/tauri.conf.full.json` 为完整版构建覆盖配置（只打 jsonl.gz）；`scripts/make-ecdict-pack.mjs` 从本地 ECDICT 目录生成数据包（约 30 秒）；两个数据包都含 open-dictionary 内容，均按 CC BY-SA 4.0 发布并保留 ECDICT 的 MIT 声明（LICENSE-DATA 说明）；翻译页复制按钮加入“已复制”勾选反馈

10. **弹窗修复**（2026-11-24）：自绘标题栏拖动补 core:window:allow-start-dragging（缺权限时 startDragging 的 Promise 被 catch 吞掉）；首次快捷键只闪一下的问题按“Windows 首次前台激活被拒 → 立刻收到 Focused(false)”处理：show 后 700ms 内的失焦忽略，并在 70/240ms 重试 set_focus。release 版实测：首次快捷键后弹窗保持可见、真实鼠标拖动位移 72x48 px

11. **解压/卸载交互与静默失败修复**（2026-11-27）：window.confirm() 换成主题化 ConfirmDialog（确认后才开始进度，修复“弹窗在进度之后出现”）；后台运行出错时强制重新弹出进度/错误弹窗并唤醒主窗口；新增 window_show_main；release 去掉开发机资源回退；源包打不开时复制到 %TEMP% 重试并写 install.log；panic/启动失败写 crash.log + MessageBox

12. **资源管理器与对话框细节**（2026-11-27）：去掉确认框/进度框的 backdrop-blur；“在资源管理器中显示”改走原生 explorer.exe（opener 插件的 open_path 静默失败），目录不存在时先创建，失败回传错误提示

13. **导航栏重做 + 本地模型启动命令去抖**（2026-12-06）：导航栏改为全高贴边淡色表面（不内缩、无圆角），内容区为紧贴的白色面板、四角直角；LLM 设置页的启动脚本/命令改为草稿 + 保存按钮，settings_set 不再自动重启本地模型（消除按键时的终端闪现与阻塞），只在保存后下次启动或手动点击时执行；设计系统新增 patterns/pages.md 与 preview/pages.html（全部页面骨架、占位内容，含“敬请期待”页）

14. **毛玻璃与强调色导航**（2026-12-06）：导航底色改为由用户强调色派生（橙主题不再浅蓝）；新增“毛玻璃与透光”设置，导航栏/主视觉区独立开关与透明度（默认透光 50% / 10%），窗口透明 + 系统 acrylic 透出桌面与其他窗口；导航激活态去掉侧边竖条/括号，设计系统同步更新

15. **中性黑深色 + 固定外壳 + 直角窗口**（2026-12-06）：深色基准改为纯黑（slate→neutral，去掉蓝黑表面）；外壳固定一屏高、内容卡片内部滚动，圆角常驻窗口上下沿；关闭 DWM 窗口圆角避免透明窗口角落露出桌面

16. **按实际底色自动黑白**（2026-12-06）：新增屏幕像素采样命令，导航栏与内容面板按合成后的真实背景亮度自动切换黑/白前景；深色主题遇到浅色毛玻璃底时翻转面板 token，浅色主题遇到深底时给面板挂 `.dark` 复用暗色样式；导航图标不再固定灰色

17. **主视觉区改为直角**（2026-12-06）：去掉内容面板的左侧 16px 圆角，主视觉区四角全部直角，与导航栏之间用 1px 浅色分界线；设计系统文档/预览同步

## 8. 已知差异 / 待办候选
- apiKey 明文存 settings.json（Electron 用 safeStorage/DPAPI，Tauri 无等价 API；可考虑迁移到 keyring 插件）
- Portable 版数据仍写 %APPDATA%；若要完全便携化需 `tauri build --config '{ "app": { "appDirectoriesOverride": "./app-data" } }'` 单独出一份
- Electron 版仅补了打包配置，未重新构建其安装产物（如需：`cd electron/app && pnpm dist:win`）
- 全局快捷键无默认值（与 Electron 行为一致，用户录制后生效）
- NSIS v2 向导行为由模板默认决定（无 oneClick 配置项）
- 未做 Windows ARM64 / MSIX；升级分发未规划

## 9. 文档维护规则
- 新增/修改命令、事件、构建步骤、产物 → 同步更新本文件 + `README.md`（根）+ `tauri/README.md`（如涉及移植差异）
- 每次重新交付产物后，更新第 1 节“产物”的时间与文件名
- git 提交信息用 conventional commits（feat/fix/chore/docs），一次逻辑变更一个提交