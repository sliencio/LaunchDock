# LaunchDock

面向 Windows、macOS 和 Linux 的分类快速启动器：把常用网址、文件、文件夹和应用放进分类，点击条目即可用系统默认方式打开。数据保存在本机，重启后保留。

界面使用 Svelte 5 + TypeScript + Vite，桌面外壳与本地能力使用 Tauri 2 + Rust。

## 界面预览

按分类整理常用网址、文件夹和应用：

![LaunchDock 主界面](docs/screenshots/main.png)

使用“选择”批量移动或删除条目：

![批量选择条目](docs/screenshots/batch-select.png)

添加链接时选择目标类型、填写目标并指定分类：

![添加链接](docs/screenshots/add-link.png)

在设置中调整外观和界面语言：

![设置界面](docs/screenshots/settings.png)

## 功能

- **分类浏览**：首次启动带「常用 / 工作 / 工具」三个分类，其中「常用」是默认分类，不可删除。下次启动时恢复上次查看的分类；如果该分类已不存在，则回到默认分类。
- **分类管理**：新建、重命名、上下排序、删除；删除有内容的分类前会说明条目去向，确认后条目移入默认分类。分类也可以直接拖动排序。
- **链接管理**：添加、改名、修改目标、跨分类移动、上下排序、删除。网址可直接粘贴，本地目标可通过系统选择器挑选。按住条目主体或拖拽手柄可上下排序，拖动时其他条目会让位。拖到分类即可移动条目，也可以按 Esc 取消。
- **批量操作**：在当前分类选择多个条目，支持全选、批量移动到其他分类以及确认后批量删除。
- **拖入添加**：从资源管理器/Finder 把文件、文件夹或应用直接拖进窗口，会按当前类型识别并加入当前分类；无效路径会显示在跳过提示中。
- **启动参数**：应用类型支持自定义参数，例如给 `.exe` 传命令行开关，给 `.bat/.cmd/.ps1`（Windows）或可执行脚本（macOS/Linux）传参数。Windows 快捷方式（`.lnk`）会解析到其指向的程序，目标支持参数时同样可用。参数支持引号，例如 `--profile "work file"`。
- **点击打开**：HTTP/HTTPS 交给默认浏览器，文件/文件夹交给系统关联程序，应用通过系统入口启动（Windows 验证 .exe/.lnk，macOS 验证 .app，Linux 验证可执行文件/.desktop）。
- **条目菜单**：右键或点击更多按钮，打开所在目录、复制路径或网址、编辑、调整顺序或删除。行尾提供执行或打开按钮。
- **设置与版本**：侧栏底部显示应用版本。设置支持浅色、深色和跟随系统。界面语言与 VS Code 官方文档的列表一致，支持英语（美国）、简体中文、繁体中文、法语、德语、意大利语、西班牙语、日语、韩语、俄语、葡萄牙语（巴西）、土耳其语、波兰语、捷克语和匈牙利语。选择保存在本机。 [VS Code 界面语言列表](https://code.visualstudio.com/docs/configure/locales#available-locales)
- **失效提示**：目标被移动或打开失败时显示原因，并在提示中提供「编辑目标」入口，其他条目不受影响。
- **本地保存**：应用数据目录中的版本化 JSON（`launchdock.json`），每次修改后写入；写入失败时保留上一次有效数据并提示。

## 开发

需要 Node.js 18+、Rust 1.85+，以及对应平台的 Tauri 依赖（Windows 为 WebView2，Linux 需 WebKitGTK 等，见 [Tauri 前置条件](https://v2.tauri.app/start/prerequisites/)）。

```bash
npm install
npm run tauri dev     # 启动桌面应用
npm run dev           # 只启动浏览器界面（没有本地能力）
```

## 检查与测试

```bash
npm test              # 前端工具函数的单元测试（Vitest）
npm run check         # Svelte + TypeScript 类型检查
npm run build         # 前端生产构建
cd src-tauri && cargo test   # Rust 数据、校验与持久化测试
```

## 打包

```bash
npm run tauri build                    # 生成当前平台的全部安装包
npm run tauri build -- --bundles nsis  # 仅 Windows NSIS 安装程序
```

产物位于 `src-tauri/target/release/bundle/`：

- Windows：`nsis/*.exe`（也支持 MSI）
- macOS：`macos/*.app`、`dmg/*.dmg`
- Linux：`deb/*.deb`、`appimage/*.AppImage`

各平台的安装、启动、添加、分类、打开与重启恢复仍需在对应系统上实际验收。

### macOS 提示应用已损坏

未使用 Apple Developer ID 签名并公证的安装包，在下载后可能被 macOS Gatekeeper 提示“已损坏”。确认安装包来自本项目且可信后，先将 LaunchDock 拖入“应用程序”，然后在终端执行：

```bash
xattr -dr com.apple.quarantine /Applications/LaunchDock.app
```

再打开 LaunchDock。如果仍然无法打开，请重新下载安装包；该命令不能修复真正损坏或签名被修改的文件。

要让下载的安装包通过 Gatekeeper，仓库管理员需要在 GitHub Actions secrets 中配置 `APPLE_CERTIFICATE`（Developer ID Application 证书及私钥导出的 `.p12` 文件的 base64 内容）、`APPLE_CERTIFICATE_PASSWORD`、`APPLE_SIGNING_IDENTITY`、`APPLE_ID`、`APPLE_PASSWORD`（Apple ID 专用 App 密码）和 `APPLE_TEAM_ID`。六项必须全部配置，构建时 Tauri 才能签名并提交 Apple 公证；工作流会检查签名、架构和公证票据。未配置时仍可构建，但安装包未公证，可能需要上述步骤。配置前生成的安装包不会自动获得公证，需要重新构建。

### GitHub Actions 打包

推送到 `main` 会运行前端检查与测试。需要测试包时，可以在 **Actions → Desktop packages → Run workflow** 手动打包，从该次运行的 **Artifacts** 下载对应平台的压缩包。 [GitHub Actions](https://github.com/sliencio/LaunchDock/actions/workflows/desktop-packages.yml)

推送与应用版本一致的 `v` 标签（例如 `v0.1.0`）会检查并打包 Windows x64、macOS Apple Silicon 和 Intel、Linux x64。全部成功后，五个安装包会进入对应的 GitHub Release，带预发布后缀的标签会标记为预发布。 [GitHub Releases](https://github.com/sliencio/LaunchDock/releases)

## 数据位置

数据文件名为 `launchdock.json`，位于 Tauri 的应用数据目录：

| 平台 | 路径 |
| --- | --- |
| Windows | `%APPDATA%\com.launchdock.desktop\launchdock.json` |
| macOS | `~/Library/Application Support/com.launchdock.desktop/launchdock.json` |
| Linux | `~/.local/share/com.launchdock.desktop/launchdock.json`（或 `$XDG_DATA_HOME`） |

保存时先写临时文件，再把上一份文件留作 `launchdock.json.bak`；读取失败时会尝试备份，并把损坏文件保留为 `launchdock.json.corrupt`，必要时重置为默认分类并在界面提示。

数据格式版本为 `2`（版本 1 的文件会在读取时自动补齐空的 `args` 字段）：

```json
{
  "version": 2,
  "categories": [{ "id": "…", "name": "常用" }],
  "links": [
    {
      "id": "…",
      "name": "示例",
      "target": "https://example.com",
      "kind": "url",
      "categoryId": "…",
      "args": ""
    }
  ],
  "defaultCategoryId": "…"
}
```

`kind` 取值为 `url`、`file`、`directory`、`app`。`args` 只对 `app` 生效。

### 自定义启动参数

| 平台 | 支持情况 |
| --- | --- |
| Windows | `.exe` / `.com` 直接以参数启动；`.bat` / `.cmd` 通过 `cmd /C call` 执行；`.ps1` 通过 `powershell.exe -NoProfile -File` 执行；`.lnk` 解析到其目标程序后按上述规则启动，并保留快捷方式自带的参数和工作目录 |
| macOS | `.app` 通过 `open --args` 传递；`.sh`、`.bash`、`.zsh` 和 `.command` 在终端中运行，支持参数，无需设置可执行权限 |
| Linux | 可执行文件和带可执行权限的脚本直接启动；`.desktop` 不支持参数 |

参数按 shell 规则拆分，支持单双引号，例如 `--profile "work file"`。保存时会检查引号是否成对；只有「应用」类型允许填写参数。

在应用条目右侧的 **⋯ → 显示参数** 开启行内编辑。参数可以按 Enter 或「保存」写入，直接点击执行也会先保存并使用新参数。「显示参数」按条目独立保存，关闭开关只收起输入框。

Windows 的批处理和控制台程序可能打开终端窗口。带参数的批处理通过 `cmd /C call` 启动，命令结束后窗口通常会关闭。

可以从文件选择器选取或从系统拖入 `.ps1` 与 `.command`，二者都归为「应用」，可从列表直接编辑参数。`.ps1` 遵循系统的 PowerShell 执行策略。macOS 的 Shell 脚本会在终端中使用脚本指定的 sh、bash 或 zsh 解释器运行；首次启动可能需要在系统提示中允许 LaunchDock 控制“终端”。

快捷方式按其目标程序启动，因此不会继承 `.lnk` 中「以管理员身份运行」的设置；目标不是 `.exe/.com/.bat/.cmd/.ps1`（例如文档）、快捷方式损坏或目标不存在时，会给出原因并拒绝保存参数。

## 项目结构

```
src/                     Svelte 界面
  App.svelte             状态、命令调用、对话框编排
  lib/api.ts             Tauri 命令封装
  lib/detect.ts          目标类型推断、URL 规范化、名称建议
  lib/components/        侧栏、条目列表、对话框、提示
src-tauri/
  src/model.rs           分类、条目、数据模型
  src/store.rs           持久化、排序、增删改与恢复策略
  src/validate.rs        目标校验与默认名称
  src/shortcut.rs        Windows 快捷方式解析（目标、自带参数、工作目录）
  src/launcher.rs        系统打开与带参数启动
  src/commands.rs        Tauri 命令
```

## 首版验收路径

1. 每个平台新建一个分类，添加一个网址、一个本地文件夹和一个应用，调整顺序后重启，再逐个点击打开。
2. 移动一个已添加的文件后点击该条目，确认提示原因并可通过「编辑目标」修复，同时其他条目仍可正常使用。
3. 拖动条目调整顺序、拖到左侧分类完成移动，并从系统把文件/文件夹拖进窗口；为 `.exe` 或 `.bat/.cmd` 填写启动参数后点击，确认参数生效。
