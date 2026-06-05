# 0011 - 迁移至 rust-gui-template 脚手架方案

## 概述

将 `token-fleet-switch` 项目的基础设施（构建系统、CI/CD、前端架构、配置规范）迁移至 `rust-gui-template` 模板的现代化模式，同时完整保留所有业务逻辑（领域模型、数据库层、密钥链、成本分析、会话扫描、代理配置、6 个前端页面）。

---

## 一、Crate 结构迁移

### 当前状态（7 crates + 1 外部依赖）

```
crates/core              # 领域实体、仓库 trait
crates/keychain          # OS 密钥链抽象
crates/storage-sqlite    # SQLite 仓库实现
crates/cost-analyzer     # 多维成本聚合
crates/session-scanner   # AI 会话文件扫描
crates/agent-config      # 代理配置与钩子
apps/desktop/src-tauri   # Tauri 2 桌面应用
  (外部) agent-proxy-rust # Sidecar 代理引擎
```

### 目标状态（5 crates + 1 外部依赖）

```
crates/core              # 合并：领域实体 + cost-analyzer + session-scanner
crates/keychain          # 保留（平台相关，不能合并）
crates/storage           # 保留（曾用名 storage-sqlite）
crates/agent-config      # 保留
apps/desktop/src-tauri   # 保留（Tauri 后端）
  (外部) agent-proxy-rust # 保留（如仍需集成）
```

### 合并理由

| Crate | 操作 | 原因 |
|-------|------|------|
| `cost-analyzer` | 合并入 `core` | 纯内存计算，无 I/O 依赖，属于领域逻辑 |
| `session-scanner` | 合并入 `core` | 输出纯领域类型，适合归属 core |

### 需要更新的 Cargo.toml

- 根 `Cargo.toml`：采用模板结构（`rust-version`, `dev-dependencies`, 扩展 lint 规则集），合并所有项目依赖
- `members` 从 `["crates/*", "apps/desktop/src-tauri"]` 扩展为 `["crates/*", "apps/*"]`（适配模板 glob 模式）

---

## 二、前端迁移

### 版本升级

| 组件 | 当前版本 | 目标版本 |
|------|---------|---------|
| React | 18.3.1 | 19.x |
| react-router-dom | 6.28.0 | 7.x |
| @types/react | 18.3.x | 19.x |

### 架构变更

| 当前模式 | 模板模式 | 行动 |
|---------|---------|------|
| App.tsx 内联布局（`style={{}}`) | 独立组件 + Tailwind 类 | 提取 Header/Sidebar/StatusBar 为独立组件，全部使用 Tailwind |
| react-i18next（270 键） | 零依赖 i18n（~40 键） | **保留 react-i18next**（270 键无法用 92 行零依赖方案维护） |
| recharts 图表库 | SVG sparkline（零依赖） | **保留 recharts**（成本趋势、通道健康等需要完整图表能力） |
| shadcn/ui 组件 | 纯 Tailwind | **保留 shadcn/ui**（复杂表单和数据表重建成本极高） |
| 无 ESLint | ESLint 9 flat config | **采用**模板配置 |
| Vite 端口 5173 | Vite 端口 1420 | 采用模板的 `TAURI_DEV_HOST` 动态 host 模式 |
| tsconfig 含 `baseUrl`/`paths` | 更严格的 tsconfig | 采用模板（`moduleDetection: "force"`, `forceConsistentCasingInFileNames`） |

### 布局重构

```
当前 App.tsx (~200 行):
  <div style={...}>  // 全内联样式
    <div style={...}> // 224px 侧边栏
    <div style={...}> // 56px 顶部栏
    <div style={...}> // 主内容区
      <Suspense><Routes>...</Routes></Suspense>
  </div>

目标 App.tsx (~50 行):
  <div className="flex h-screen flex-col bg-slate-950 text-slate-100">
    <Header />
    <div className="flex flex-1 overflow-hidden">
      <Sidebar />
      <main className="flex-1 overflow-auto p-4">
        <Suspense><Routes>...</Routes></Suspense>
      </main>
    </div>
    <StatusBar />
  </div>
```

### 依赖变更

**添加**：
```json
{
  "eslint": "^9",
  "typescript-eslint": "^8",
  "eslint-plugin-react-hooks": "^5",
  "eslint-plugin-react-refresh": "^0.4"
}
```

---

## 三、构建系统迁移

### Makefile 改造

模板有 25 个目标，当前项目有 8 个。采用模板结构并适配路径：

| 新增目标 | 用途 |
|---------|------|
| `help` | 自文档化目标列表 |
| `dev` | `cd apps/desktop && pnpm tauri dev` |
| `check` | `cargo check --workspace --all-targets --all-features` |
| `frontend` | 启动 Vite 开发服务器 |
| `frontend-build` | 生产构建 React 前端 |
| `bundle` | 构建平台安装包（dmg/msi/deb） |
| `test-watch` | TDD 工作流（`cargo watch`） |
| `audit` | 安全审计（deny + audit + vet） |
| `install-tools` | 一键安装开发工具链 |
| `watch` | `cargo watch -x check` |
| `bench` | `cargo bench --workspace` |
| `coverage` | `cargo llvm-cov --html --open` |
| `docs` | `cargo doc --no-deps --open` |
| `release-dry-run` | `cargo release --dry-run` |

**路径适配**：模板中所有 `apps/gui` → `apps/desktop`

---

## 四、CI/CD 整合

### 当前问题
- 两个 CI 文件（`ci.yml` + `_github/build.yml`），重复配置
- 仅 ubuntu 单平台，无 macOS 构建验证
- 无 MSRV 检查
- `_github/build.yml` 为非标准路径

### 目标方案

单一 `build.yml`，三作业并行：

```yaml
jobs:
  build-rust:
    strategy:
      matrix:
        platform: [ubuntu-latest, macos-latest]  # 新增 macOS
    steps:
      - checkout (含 submodules)
      - install Rust stable + llvm-tools
      - install nextest, cargo-deny, cargo-audit
      - rust-cache
      - cargo +nightly fmt -- --check        # 仅 Linux
      - cargo check --workspace --all-targets --all-features
      - cargo clippy --all-targets --all-features -- -D warnings
      - cargo deny check                      # 仅 Linux
      - cargo audit                           # 仅 Linux
      - cargo nextest run --all-features

  msrv:
    - 从 Cargo.toml 解析 rust-version
    - 安装对应工具链
    - cargo check

  frontend:
    - pnpm setup (v10)
    - Node 22
    - pnpm install
    - pnpm lint           # 新增 ESLint 检查
    - pnpm build
```

### 删除的文件
- `.github/workflows/ci.yml`
- `_github/workflows/build.yml`

---

## 五、配置文件迁移清单

### 新增文件（从模板采用）

| 文件 | 说明 |
|------|------|
| `.cargo/config.toml` | 平台链接器加固标志（RELRO/dead_strip/ASLR），`check-all` 别名 |
| `.env.example` | 环境变量模板（`RUST_LOG=info`） |
| `CODE_OF_CONDUCT.md` | 社区行为准则 |
| `CONTRIBUTING.md` | 贡献指南 |
| `SECURITY.md` | 安全策略 |
| `SYNC.md` | 模板同步文档 |
| `cargo-generate.toml` | 模板生成配置 |
| `apps/desktop/eslint.config.mjs` | ESLint 9 严格配置 |

### 合并文件（模板为基础，融合项目内容）

| 文件 | 合并策略 |
|------|---------|
| `Cargo.toml` | 模板结构 + 项目依赖 + 5 crate 成员 + 外部 agent-proxy 路径 |
| `Makefile` | 模板 25 目标 + 路径适配（`apps/gui`→`apps/desktop`）+ 项目 release 逻辑 |
| `.pre-commit-config.yaml` | 模板（含 gitleaks）+ 项目 `cargo check --all` 改为 `--workspace --all-targets --all-features` |
| `deny.toml` | 采用模板（含 openssl-sys 阻止规则）+ 项目许可证配置 |
| `apps/desktop/package.json` | 模板结构 + 项目依赖（i18next, lucide-react, recharts, shadcn/ui, Tauri plugins） |
| `apps/desktop/vite.config.ts` | 模板动态 host 模式 + 项目 `base:"./"`, `envPrefix`, `build` 配置 |
| `apps/desktop/tsconfig.json` | 模板严格配置（移除未使用的 `baseUrl`/`paths`/`@/*` 别名） |
| `apps/desktop/src-tauri/tauri.conf.json` | 模板结构 + 项目 externalBin + shell scope + withGlobalTauri |
| `apps/desktop/src-tauri/Cargo.toml` | 模板工作区依赖模式 + 项目 crate 依赖 |

### 保留不变的文件

| 文件 | 原因 |
|------|------|
| `rust-toolchain.toml` | 两者一致（均固定 1.89.0） |
| `rustfmt.toml` | 两者一致（max_width=100, edition=2024） |
| `clippy.toml` | 两者一致（禁止 std::fs / std::process） |
| `cliff.toml` | 项目版本更完整（含 scope 分组） |
| `_typos.toml` | 项目版本更完整 |
| `.tokeignore` | 两者一致 |
| `LICENSE.md` | 项目许可证 |

---

## 六、执行步骤（推荐顺序）

### Phase 1：基础设施（不影响编译）

1. 新增 `.cargo/config.toml`
2. 新增 `.env.example`
3. 新增 `CODE_OF_CONDUCT.md`、`CONTRIBUTING.md`、`SECURITY.md`
4. 新增 `SYNC.md`、`cargo-generate.toml`
5. 更新 `.pre-commit-config.yaml`（采用模板 + gitleaks）

### Phase 2：Rust 工作区（需验证编译）

6. 更新根 `Cargo.toml`（模板结构 + 项目依赖合并）
7. 合并 `cost-analyzer` 和 `session-scanner` 代码入 `crates/core`
8. 删除空的 `crates/cost-analyzer` 和 `crates/session-scanner`
9. 重命名 `crates/storage-sqlite` → `crates/storage`
10. 运行 `cargo check --workspace --all-targets --all-features` 验证

### Phase 3：构建系统

11. 更新 `Makefile`（模板 25 目标 + 路径适配）
12. 更新 `.github/workflows/build.yml`（整合 CI + 矩阵构建）
13. 删除 `_github/workflows/build.yml`
14. 运行 `make lint` 验证

### Phase 4：前端（需逐页验证）

15. 更新 `apps/desktop/package.json`（React 19、Router 7、ESLint 依赖）
16. 新增 `apps/desktop/eslint.config.mjs`
17. 更新 `apps/desktop/tsconfig.json`、`vite.config.ts`
18. 提取 Header/Sidebar/StatusBar 为独立组件（Tailwind 化）
19. 重写 App.tsx 布局（Tailwind 类替换内联样式）
20. 逐页验证：Dashboard → Channel → Cost → Agent → Session → Settings

### Phase 5：验证

21. `make lint`（fmt + clippy）
22. `make test`（nextest）
23. `make frontend-build`（pnpm build + ESLint）
24. `make audit`（deny + audit）
25. `make dev`（Tauri 热重载开发模式）

---

## 七、风险与缓解

| 风险 | 严重性 | 缓解措施 |
|------|--------|---------|
| React 18→19 破坏性 API 变更 | 中 | 逐页测试；`@types/react` 19 保持向后兼容 |
| react-router-dom v6→v7 路由变更 | 低 | JSX `<Routes>/<Route>` 模式在 v7 中仍可用 |
| ESLint 首次运行产生 50-100 错误 | 中 | 分页修复；最严重的是 `no-explicit-any`（来自 Tauri invoke 包装器） |
| `members` glob 变化导致 crate 未被识别 | 高 | 显式添加 `apps/desktop/src-tauri` 到 members 数组 |
| cost-analyzer/session-scanner 合并入 core 后循环依赖 | 中 | 两者均无 I/O 依赖，合并安全；如有问题则保留独立 crate |
| agent-proxy-rust 外部路径依赖失效 | 低 | 目前为存根实现；如不再需要可移除 |

---

## 八、预期成果

1. **Crate 数量**：7 → 5（合并 2 个纯逻辑 crate 入 core）
2. **Makefile 目标**：8 → 22（新增 dev、check、audit、bench、coverage 等）
3. **CI 平台覆盖**：ubuntu only → ubuntu + macOS（矩阵构建）
4. **前端依赖**：React 18→19、新增 ESLint 9、移除零价值依赖 0 个（保留 i18next/recharts/shadcn-ui）
5. **安全加固**：新增 `.cargo/config.toml` 链接器标志、gitleaks pre-commit 钩子、MSRV CI 检查
6. **开发者体验**：`make help` 自文档化、`make install-tools` 一键初始化、`make test-watch` TDD 工作流
