# Codex 模型别名映射方案设计

## 问题背景

Codex GUI 只显示 OpenAI 官方模型(gpt-5.5, gpt-4o 等),用户无法选择自定义模型。CLI 模式可以通过 `/model` 选择模型,但 GUI 不行。

另外,如果用户在 CLI 模式用 `/model` 选择了自定义模型(如 `qwen3.7-plus`),`config.toml` 的 `model` 字段会被修改,切换到 GUI 模式时 GUI 无法识别该模型。

## 解决方案:始终使用别名映射

**核心原则:**
- `config.toml` 始终保持官方模型(如 `gpt-5.5`)
- Proxy alias 映射: `gpt-5.5` → `qwen3.7-plus`
- CLI 和 GUI 用同样的配置,无需切换模式

**数据流:**
```
Codex 请求: POST /v1/responses { model: "gpt-5.5", ... }
    ↓
[Model Alias Middleware]  ← 新增
    ├── 1. 读取 body.model = "gpt-5.5"
    ├── 2. 查别名映射表: gpt-5.5 → qwen3.7-plus
    └── 3. 替换 body.model = "qwen3.7-plus"
    ↓
[Model Router Middleware]
    └── 路由: qwen3.7-plus → dashscope-coding 渠道
    ↓
[Bridge Middleware]
    └── responses → chat 转换
    ↓
[Upstream] DashScope
    └── POST /v1/chat/completions { model: "qwen3.7-plus", ... }
```

**用户体验:**

| 场景 | 用户操作 | 实际行为 |
|---|---|---|
| GUI 选 `gpt-5.5` | 从下拉菜单选 | Proxy 映射到 `qwen3.7-plus` |
| CLI `/model` 选 `gpt-5.5` | 在 CLI 里选 | Proxy 映射到 `qwen3.7-plus` |
| CLI `/model` 选 `gpt-4o` | 在 CLI 里选 | Proxy 映射到 `deepseek-v4-pro` |

**优势:**
- 无需模式切换
- `config.toml` 不用改(始终保持官方模型)
- CLI 和 GUI 体验一致
- 用户始终看到官方模型名

### 存储方案

**方案 A: 数据库表 (推荐)**

```sql
-- 新建表
CREATE TABLE model_aliases (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    alias_name TEXT NOT NULL UNIQUE,     -- 别名,如 "gpt-5.5"
    target_model TEXT NOT NULL,          -- 目标模型,如 "qwen3.7-plus"
    enabled BOOLEAN NOT NULL DEFAULT 1,  -- 是否启用
    created_at TEXT DEFAULT CURRENT_TIMESTAMP,
    updated_at TEXT DEFAULT CURRENT_TIMESTAMP
);

-- 示例数据
INSERT INTO model_aliases (alias_name, target_model) VALUES
    ('gpt-5.5', 'qwen3.7-plus'),
    ('gpt-4o', 'deepseek-v4-pro'),
    ('gpt-4', 'glm-5.1');
```

**优点:**
- 运行时可动态修改,不需要重启 proxy
- 可以通过 Admin API 管理
- 支持启用/禁用单个映射

**方案 B: 配置文件**

```json
// ~/.tokenfleet-ai/model_aliases.json
{
  "gpt-5.5": "qwen3.7-plus",
  "gpt-4o": "deepseek-v4-pro",
  "gpt-4": "glm-5.1"
}
```

**缺点:**
- 修改后需要重启 proxy
- 不方便管理

### 代码实现

#### 1. 数据模型

```rust
// crates/storage/src/types.rs
pub struct ModelAlias {
    pub id: i64,
    pub alias_name: String,
    pub target_model: String,
    pub enabled: bool,
}

// crates/storage/src/lib.rs
pub trait ModelAliasRepo {
    async fn get_all_aliases(&self) -> Result<Vec<ModelAlias>>;
    async fn get_target_model(&self, alias: &str) -> Result<Option<String>>;
    async fn upsert_alias(&self, alias: &str, target: &str) -> Result<()>;
    async fn delete_alias(&self, alias: &str) -> Result<()>;
}
```

#### 2. 中间件实现

```rust
// crates/core/src/middleware.rs

pub struct ModelAliasMiddleware {
    alias_repo: Arc<dyn ModelAliasRepo>,
}

impl ModelAliasMiddleware {
    pub async fn process_request(
        &self,
        req: &mut ProxyRequest,
    ) -> Result<(), ProxyError> {
        // 1. 解析请求 body
        let mut body: serde_json::Value = serde_json::from_slice(&req.body)
            .map_err(|e| ProxyError::BadRequest(e.to_string()))?;

        // 2. 读取 model 字段
        let model = body.get("model")
            .and_then(|v| v.as_str())
            .ok_or_else(|| ProxyError::BadRequest("missing model field".into()))?;

        // 3. 查别名映射
        if let Some(target) = self.alias_repo.get_target_model(model).await? {
            tracing::info!(
                alias = model,
                target = target,
                "model alias mapping applied"
            );

            // 4. 替换 model 字段
            body["model"] = serde_json::Value::String(target);

            // 5. 重新序列化 body
            req.body = serde_json::to_vec(&body)
                .map_err(|e| ProxyError::Internal(e.into()))?;
        }

        Ok(())
    }
}
```

#### 3. 中间件注册顺序

```rust
// crates/core/src/server.rs

let middleware_stack = vec![
    Box::new(RateLimitMiddleware::new(...)),
    Box::new(ModelAliasMiddleware::new(alias_repo)),  // ← 新增,在 model-router 之前
    Box::new(ModelRouterMiddleware::new(...)),
    Box::new(BridgeMiddleware),
];
```

**顺序很重要:**
- ModelAliasMiddleware 必须在 ModelRouterMiddleware **之前**
- 先替换模型名,再根据替换后的模型名路由到渠道

#### 4. Admin API

```rust
// apps/server/src/admin.rs

// GET /admin/model-aliases
async fn list_model_aliases(...) -> Json<Vec<ModelAlias>> { ... }

// POST /admin/model-aliases
async fn create_model_alias(...) -> Json<ModelAlias> { ... }

// PUT /admin/model-aliases/{id}
async fn update_model_alias(...) -> Json<ModelAlias> { ... }

// DELETE /admin/model-aliases/{id}
async fn delete_model_alias(...) -> StatusCode { ... }
```

### 前端 UI

在 TokenFleet Switch 的 Agent 配置页,增加"模型别名管理"区域:

```typescript
// apps/desktop/src/pages/AgentConfigPage.tsx

function ModelAliasManager() {
  const [aliases, setAliases] = useState<ModelAlias[]>([]);

  return (
    <div>
      <h3>模型别名映射</h3>
      <p className="text-xs text-slate-500">
        将 Codex 的官方模型映射到自定义模型
      </p>

      <table>
        <thead>
          <tr>
            <th>官方模型 (别名)</th>
            <th>自定义模型 (目标)</th>
            <th>状态</th>
            <th>操作</th>
          </tr>
        </thead>
        <tbody>
          {aliases.map(alias => (
            <tr key={alias.id}>
              <td>{alias.alias_name}</td>
              <td>{alias.target_model}</td>
              <td>{alias.enabled ? '✅' : '❌'}</td>
              <td>
                <button onClick={() => deleteAlias(alias.id)}>删除</button>
              </td>
            </tr>
          ))}
        </tbody>
      </table>

      <button onClick={addAlias}>+ 添加映射</button>
    </div>
  );
}
```

## 实现步骤

### Phase 1: 数据层 (TDD)

1. 定义 `ModelAlias` 类型
2. 定义 `ModelAliasRepo` trait
3. 实现 SQLite 存储 (`crates/storage-sqlite/src/model_alias_repo.rs`)
4. 编写单元测试

### Phase 2: 中间件 (TDD)

1. 实现 `ModelAliasMiddleware`
2. 编写集成测试(模拟请求,验证替换)
3. 注册到 middleware stack

### Phase 3: Admin API (TDD)

1. 实现 4 个 CRUD 端点
2. 编写 API 测试
3. 前端调用测试

### Phase 4: 前端 UI

1. 在 AgentConfigPage 添加模型别名管理区域
2. 实现增删改查 UI
3. 测试交互

## 配置示例

启动后,用户可以通过 UI 或 API 添加映射:

```bash
# API 方式
curl -X POST http://127.0.0.1:11837/admin/model-aliases \
  -H "x-admin-key: token-fleet-switch-dev-key" \
  -H "Content-Type: application/json" \
  -d '{
    "alias_name": "gpt-5.5",
    "target_model": "qwen3.7-plus"
  }'
```

然后 Codex 请求:
```json
POST /v1/responses
{
  "model": "gpt-5.5",
  "input": "hello"
}
```

Proxy 日志:
```
INFO model alias mapping applied  alias=gpt-5.5  target=qwen3.7-plus
INFO routing to channel  model=qwen3.7-plus  channel=dashscope-coding
INFO bridge converting  client=OpenaiResponses  upstream=OpenaiChat
```

下游收到:
```json
POST /v1/chat/completions
{
  "model": "qwen3.7-plus",
  "messages": [...]
}
```

## 边界情况

1. **循环映射:** gpt-5.5 → qwen3.7-plus → deepseek-v4-pro
   - 实现时需要检测循环,只替换一次

2. **目标模型不存在:** 映射到一个没有 binding 的模型
   - Model Router 会报错,返回 404
   - 可以在映射时检查目标模型是否存在 binding

3. **禁用映射:** 临时禁用某个映射
   - `enabled = false` 字段控制
   - Proxy 跳过该映射,直通到下游

4. **大小写敏感:** "GPT-5.5" vs "gpt-5.5"
   - 统一转小写存储和查询

## 测试计划

### 单元测试
- 模型别名 CRUD
- 中间件替换逻辑
- 循环映射检测

### 集成测试
- 完整请求流程: Codex → Proxy → Downstream
- 验证请求 body 的 model 字段被替换
- 验证下游收到正确的模型名

### 端到端测试
- 启动 proxy + Codex CLI
- 用 `/model` 选择 gpt-5.5
- 发送消息
- 检查 proxy 日志,确认映射生效
- 检查下游日志,确认收到 qwen3.7-plus

## 回滚方案

如果出现问题,可以:
1. 禁用所有映射: `UPDATE model_aliases SET enabled = false`
2. 或者删除中间件注册
3. 重启 proxy

## 总结

这个方案通过**模型别名映射**解决了 Codex GUI 无法选择自定义模型的问题。用户可以在 GUI 里选择官方模型,Proxy 自动替换成自定义模型,实现无缝体验。

实现复杂度: **中等** (约 500-800 行代码)
预计工期: **1-2 天**
