# 版本检查与升级设计

**日期：** 2026-06-25
**状态：** 已批准
**版本范围：** token-fleet-switch 1.1.0

## 概述

为 token-fleet-switch 添加版本检查和自升级能力。系统管理三个组件：

1. **token-fleet-switch** 自身 — 通过 Tauri Updater Plugin + GitHub Releases
2. **tokenless** — CLI 工具，从 GitHub Releases 下载二进制文件
3. **rtk** — CLI 工具，从 GitHub Releases 下载二进制文件

三个项目均位于 `TokenFleet-AI` GitHub 组织下。

## 架构

```
token-fleet-switch (Tauri 2 桌面应用)
│
├── 自更新模块 (tauri-plugin-updater)
│   ├── 启动时检查 + 设置页手动触发
│   ├── GitHub Releases API 端点
│   ├── 弹窗展示 changelog → 用户确认 → 下载 → 安装/重启
│   └── 24 小时防打扰 + "跳过此版本"
│
├── tokenless 版本管理 (AgentManager 扩展)
│   ├── 检测本地二进制 + 解析版本号
│   ├── 对比 GitHub Releases 最新版本
│   └── 下载新二进制，替换本地文件
│
└── rtk 版本管理 (与 tokenless 相同模式)
    ├── 检测本地二进制 + 解析版本号
    ├── 对比 GitHub Releases 最新版本
    └── 下载新二进制，替换本地文件
```

### 关键边界

- **自更新**：完全由 `tauri-plugin-updater` 处理（签名验证、平台差异、权限提升）。
- **tokenless / rtk**：Rust 侧 `AgentManager` 扩展，复用已有的 `download_cli_deps` 模式，增加版本比对逻辑。
- **前端**：Agent 配置页新增 tokenless / rtk 工具卡片，与现有 agent 条目并列。

## 自更新模块（token-fleet-switch）

### 版本检查流程

```
应用启动
  │
  ├─ 读取本地缓存：last_check_time, skipped_version
  │
  ├─ 是否需要检查？
  │   ├─ last_check 距今 > 24 小时 → 检查
  │   └─ last_check 距今 < 24 小时 → 跳过（除非用户手动触发）
  │
  ├─ GET https://api.github.com/repos/TokenFleet-AI/token-fleet-switch/releases/latest
  │
  ├─ 比对版本号（当前 vs 最新）
  │   ├─ 相同 → 无需更新
  │   ├─ latest == skipped_version → 静默跳过
  │   └─ 有新版本 → 触发通知
  │
  └─ 更新 last_check_time
```

### 通知与交互

1. **系统托盘**：图标闪烁或显示小红点 + 原生系统通知 "v1.1.0 可用"
2. **App 内横幅**：页面顶部蓝色横幅 "发现新版本 v1.1.0 — [查看详情] [稍后]"
3. **更新弹窗**（用户点击"查看详情"后）：
   ```
   ┌─────────────────────────────────────┐
   │  🎉 发现新版本                       │
   │                                     │
   │  v1.0.0 → v1.1.0                   │
   │                                     │
   │  ── 更新内容 ──────────────────     │
   │  • 新增自更新功能                    │
   │  • 修复端口隔离问题                  │
   │  • 改进 agent 配置管理               │
   │  ──────────────────────────────     │
   │                                     │
   │  [立即更新]  [稍后提醒]  [跳过此版本] │
   └─────────────────────────────────────┘
   ```
4. 点击"立即更新" → 后台下载 → 进度条 → 完成后提示重启

### 设置页入口

设置页新增 **"关于"** 区域：
- 显示当前版本号
- "检查更新"按钮
- 上次检查时间

### Tauri Updater 配置

在 `Cargo.toml` 中添加 `tauri-plugin-updater`，并在 `tauri.conf.json` 中配置：

```json
{
  "plugins": {
    "updater": {
      "active": true,
      "endpoints": [
        "https://github.com/TokenFleet-AI/token-fleet-switch/releases/latest/download/latest.json"
      ],
      "pubkey": "<UPDATE_SIGNING_PUBLIC_KEY>"
    }
  }
}
```

CI 发布流水线必须生成 `latest.json`，包含各平台下载链接和签名，并附加到每个 GitHub Release。

### 更新签名

使用 `tauri-plugin-updater` 内置的 Ed25519 签名机制。私钥存储为 GitHub Actions secret；公钥嵌入应用二进制文件。

## tokenless / rtk 版本管理

### 版本检测

```
Agent 配置页加载
  │
  ├─ 检查本地二进制
  │   ├─ 路径：~/.tokenfleet-ai/bin/tokenless（和 rtk）
  │   ├─ 不存在 → 状态："未安装"
  │   └─ 存在 → 执行 `tokenless --version` / `rtk --version`
  │       ├─ 解析输出版本号（如 "tokenless 0.3.1"）
  │       └─ 解析失败 → 状态："版本未知"
  │
  ├─ 检查 GitHub Releases 最新版本
  │   ├─ GET https://api.github.com/repos/TokenFleet-AI/tokenless/releases/latest
  │   ├─ GET https://api.github.com/repos/TokenFleet-AI/rtk/releases/latest
  │   └─ 缓存结果（1 小时 TTL，避免重复请求）
  │
  └─ 比对版本号
      ├─ 未安装 → 显示 "安装" 按钮
      ├─ 版本相同 → 显示 "✓ 已是最新版本 (v0.3.1)"
      └─ 版本落后 → 显示 "升级到 v0.4.0" 按钮
```

### Agent 配置页 UI

在 Agent 配置页新增工具卡片，与 Claude/Codex 等 agent 平级：

```
┌───────────────────────────────────────────┐
│  🔧 开发工具                               │
│                                           │
│  ┌─ tokenless ──────────────────────────┐ │
│  │  已安装：v0.3.1                       │ │
│  │  最新版：v0.4.0                       │ │
│  │  [升级到 v0.4.0]                      │ │
│  └───────────────────────────────────────┘ │
│                                           │
│  ┌─ rtk ────────────────────────────────┐ │
│  │  已安装：v1.2.0                       │ │
│  │  最新版：v1.2.0                       │ │
│  │  ✓ 已是最新版本                        │ │
│  └───────────────────────────────────────┘ │
└───────────────────────────────────────────┘
```

### 升级流程

1. 用户点击"升级"
2. 根据当前平台选择对应 asset（如 `tokenless-x86_64-apple-darwin.tar.gz`）
3. 备份当前二进制到 `~/.tokenfleet-ai/bin/tokenless.bak`
4. 下载新二进制到临时文件 → 如有 checksum 则验证
5. 替换 `~/.tokenfleet-ai/bin/tokenless`
6. `chmod +x` 设置可执行权限
7. 再次执行 `--version` 验证升级成功
8. 如验证失败，从 `.bak` 恢复并报告错误
9. UI 更新状态

### 错误处理

| 场景 | 处理方式 |
|---|---|
| 网络不可用 | 显示"无法检查更新"，保留上次已知版本 |
| GitHub API 限流 | 使用缓存版本，提示稍后重试 |
| 下载失败 | 保留旧版本不受影响，提示重试 |
| Release 没有匹配平台的 asset | 显示"当前平台暂不支持自动升级" |
| 升级后二进制执行失败 | 从备份恢复上一版本 |

## 后端改动

### 新增 Rust 模块：`crates/core/src/version_check.rs`

共享版本比对逻辑：

- `semver_compare(current: &str, latest: &str) -> VersionStatus` — 比对两个 semver 字符串
- `fetch_latest_release(org: &str, repo: &str) -> Result<ReleaseInfo>` — 调用 GitHub API
- `parse_version_output(stdout: &str) -> Option<String>` — 从 CLI `--version` 输出中提取版本号
- `ReleaseInfo { version, assets, published_at, body }` — Release 元数据结构体

### AgentManager 扩展：`crates/agent-config/src/manager.rs`

新增方法：

- `check_tool_version(tool: &str) -> ToolVersionStatus` — 检查本地二进制版本 vs GitHub 最新版本
- `upgrade_tool(tool: &str) -> Result<String>` — 下载并替换二进制
- `list_dev_tools() -> Vec<DevToolInfo>` — 列出 tokenless 和 rtk 及其状态

### Tauri 命令：`apps/desktop/src-tauri/src/commands/`

新增命令文件 `version.rs`：

- `check_app_update() -> Result<UpdateInfo>` — 触发更新检查
- `install_app_update() -> Result<()>` — 触发更新下载 + 安装
- `skip_update_version(version: String) -> Result<()>` — 持久化跳过决定
- `check_tool_version(tool: String) -> Result<ToolVersionStatus>` — 检查 tokenless/rtk
- `upgrade_tool(tool: String) -> Result<String>` — 升级 tokenless/rtk
- `get_current_app_version() -> String` — 返回当前应用版本

### 设置持久化

存储在 `settings` SQLite 表中：

| 键 | 值 | 用途 |
|---|---|---|
| `update.last_check_time` | ISO 8601 时间戳 | 24 小时防打扰控制 |
| `update.skipped_version` | semver 字符串 | 跳过该版本的通知 |
| `update.auto_check` | `"true"` / `"false"` | 用户偏好：是否自动检查 |

## 前端改动

### 新增组件

1. **`UpdateBanner`** — 页面顶部蓝色横幅，用于更新通知
2. **`UpdateDialog`** — 模态对话框，展示 changelog 和操作按钮
3. **`ToolVersionCard`** — tokenless/rtk 版本状态卡片组件
4. **`AboutSection`** — 设置页"关于"区域，显示应用版本 + 检查按钮

### Invoke 扩展（`apps/desktop/src/invoke.ts`）

为新增 Tauri 命令添加类型化封装：

```typescript
export interface UpdateInfo {
  available: boolean;
  currentVersion: string;
  latestVersion: string;
  releaseNotes: string;
  downloadUrl?: string;
}

export interface ToolVersionStatus {
  tool: string;
  installed: boolean;
  currentVersion?: string;
  latestVersion?: string;
  needsUpgrade: boolean;
}

export async function checkAppUpdate(): Promise<UpdateInfo>;
export async function installAppUpdate(): Promise<void>;
export async function skipUpdateVersion(version: string): Promise<void>;
export async function checkToolVersion(tool: string): Promise<ToolVersionStatus>;
export async function upgradeTool(tool: string): Promise<string>;
export async function getCurrentAppVersion(): Promise<string>;
```

## CI 改动

### 发布流水线更新

现有的 `build-release` + `release` 工作流需要扩展：

1. 构建安装包后，生成 `latest.json`：
   ```json
   {
     "version": "1.1.0",
     "notes": "git-cliff 生成的 changelog 文本",
     "pub_date": "2026-06-25T00:00:00Z",
     "platforms": {
       "darwin-aarch64": { "url": "...", "signature": "..." },
       "darwin-x86_64": { "url": "...", "signature": "..." },
       "linux-x86_64": { "url": "...", "signature": "..." },
       "windows-x86_64": { "url": "...", "signature": "..." }
     }
   }
   ```
2. 使用 Ed25519 私钥签名 `latest.json`
3. 将 `latest.json` 和 `latest.json.sig` 附加到 GitHub Release

### tokenless / rtk 发布产物

tokenless 和 rtk 的每次发布必须包含各平台二进制文件：
- `tokenless-x86_64-apple-darwin.tar.gz`
- `tokenless-aarch64-apple-darwin.tar.gz`
- `tokenless-x86_64-unknown-linux-gnu.tar.gz`
- `tokenless-x86_64-pc-windows-msvc.zip`
- （rtk 同理）

## 测试策略

### 单元测试

- `version_check::semver_compare` — 比对各种版本字符串（相等、更大、更小、预发布版本）
- `version_check::parse_version_output` — 解析不同格式的 `--version` 输出
- `AgentManager::check_tool_version` — mock HTTP 响应，验证状态计算

### 集成测试

- 自更新流程：mock GitHub API → 验证更新检测 → 验证跳过/防打扰逻辑
- 工具升级流程：mock 二进制下载 → 验证解压 → 验证权限设置

### 端到端测试

- 向 staging 仓库发布测试版本 → 运行应用 → 验证更新通知出现
- 安装旧版本 tokenless → 验证升级流程成功完成

## 范围边界

### 包含在 1.1.0 中

- 通过 Tauri Updater + GitHub Releases 实现自更新
- tokenless 版本检查 + 升级
- rtk 版本检查 + 升级
- 更新通知 UI（托盘 + 横幅 + 弹窗）
- 设置页"关于"区域 + 手动检查
- 24 小时防打扰 + 跳过版本
- CI 流水线更新，生成 `latest.json`

### 不包含

- 强制更新 / 最低版本限制
- 自建更新服务器
- 未经用户确认的自动安装
- 更新代理 / 镜像支持
- 增量更新（二进制 diff）
- 更新后回滚到上一版本
