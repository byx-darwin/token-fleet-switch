-- Seed data from agent-proxy-rust specs/0005-builtin-channels.md
-- Pricing: USD models use USD, CNY models use CNY (no conversion)
-- INSERT OR IGNORE ensures idempotent re-runs

-- ── Providers (厂商) ──
INSERT OR IGNORE INTO providers (id, name, created_at) VALUES ('019a0000-0000-7000-0000-000000000001', 'Anthropic', datetime('now'));
INSERT OR IGNORE INTO providers (id, name, created_at) VALUES ('019a0000-0000-7000-0000-000000000002', 'OpenAI', datetime('now'));
INSERT OR IGNORE INTO providers (id, name, created_at) VALUES ('019a0000-0000-7000-0000-000000000003', 'DeepSeek', datetime('now'));
INSERT OR IGNORE INTO providers (id, name, created_at) VALUES ('019a0000-0000-7000-0000-000000000004', 'Alibaba Bailian', datetime('now'));
INSERT OR IGNORE INTO providers (id, name, created_at) VALUES ('019a0000-0000-7000-0000-000000000005', 'Moonshot (Kimi)', datetime('now'));
INSERT OR IGNORE INTO providers (id, name, created_at) VALUES ('019a0000-0000-7000-0000-000000000006', 'Zhipu AI', datetime('now'));
INSERT OR IGNORE INTO providers (id, name, created_at) VALUES ('019a0000-0000-7000-0000-000000000007', 'MiniMax', datetime('now'));

-- ── Models (USD) ──

-- Anthropic (USD)
INSERT OR IGNORE INTO models (id, provider_id, client_name, price_input, price_output, currency, context_window, created_at)
VALUES ('019a0000-0000-7000-0000-000000010001', '019a0000-0000-7000-0000-000000000001', 'claude-opus-4-7', 5.0, 25.0, 'USD', 200000, datetime('now'));
INSERT OR IGNORE INTO models (id, provider_id, client_name, price_input, price_output, currency, context_window, created_at)
VALUES ('019a0000-0000-7000-0000-000000010002', '019a0000-0000-7000-0000-000000000001', 'claude-sonnet-4-7', 3.0, 15.0, 'USD', 200000, datetime('now'));
INSERT OR IGNORE INTO models (id, provider_id, client_name, price_input, price_output, currency, context_window, created_at)
VALUES ('019a0000-0000-7000-0000-000000010003', '019a0000-0000-7000-0000-000000000001', 'claude-haiku-4-7', 1.0, 5.0, 'USD', 200000, datetime('now'));

-- OpenAI (USD)
INSERT OR IGNORE INTO models (id, provider_id, client_name, price_input, price_output, currency, context_window, created_at)
VALUES ('019a0000-0000-7000-0000-000000020004', '019a0000-0000-7000-0000-000000000002', 'gpt-5.5', 5.0, 30.0, 'USD', 400000, datetime('now'));
INSERT OR IGNORE INTO models (id, provider_id, client_name, price_input, price_output, currency, context_window, created_at)
VALUES ('019a0000-0000-7000-0000-000000020005', '019a0000-0000-7000-0000-000000000002', 'gpt-5.4', 2.5, 15.0, 'USD', 256000, datetime('now'));
INSERT OR IGNORE INTO models (id, provider_id, client_name, price_input, price_output, currency, context_window, created_at)
VALUES ('019a0000-0000-7000-0000-000000020006', '019a0000-0000-7000-0000-000000000002', 'gpt-5-codex', 1.25, 10.0, 'USD', 256000, datetime('now'));

-- ── Models (CNY, original pricing from spec) ──

-- DeepSeek (CNY)
INSERT OR IGNORE INTO models (id, provider_id, client_name, price_input, price_output, currency, context_window, created_at)
VALUES ('019a0000-0000-7000-0000-000000030007', '019a0000-0000-7000-0000-000000000003', 'deepseek-v4-flash', 1.0, 2.0, 'CNY', 1000000, datetime('now'));
INSERT OR IGNORE INTO models (id, provider_id, client_name, price_input, price_output, currency, context_window, created_at)
VALUES ('019a0000-0000-7000-0000-000000030008', '019a0000-0000-7000-0000-000000000003', 'deepseek-v4-pro', 3.0, 6.0, 'CNY', 1000000, datetime('now'));

-- Alibaba Bailian / Qwen (CNY)
INSERT OR IGNORE INTO models (id, provider_id, client_name, price_input, price_output, currency, context_window, created_at)
VALUES ('019a0000-0000-7000-0000-000000040009', '019a0000-0000-7000-0000-000000000004', 'qwen3.7-max', 6.0, 18.0, 'CNY', 256000, datetime('now'));
INSERT OR IGNORE INTO models (id, provider_id, client_name, price_input, price_output, currency, context_window, created_at)
VALUES ('019a0000-0000-7000-0000-000000040010', '019a0000-0000-7000-0000-000000000004', 'qwen3.6-max', 9.0, 54.0, 'CNY', 256000, datetime('now'));
INSERT OR IGNORE INTO models (id, provider_id, client_name, price_input, price_output, currency, context_window, created_at)
VALUES ('019a0000-0000-7000-0000-000000040011', '019a0000-0000-7000-0000-000000000004', 'qwen3.6-plus', 2.0, 12.0, 'CNY', 1000000, datetime('now'));
INSERT OR IGNORE INTO models (id, provider_id, client_name, price_input, price_output, currency, context_window, created_at)
VALUES ('019a0000-0000-7000-0000-000000040012', '019a0000-0000-7000-0000-000000000004', 'qwen3.6-flash', 1.20, 7.20, 'CNY', 1000000, datetime('now'));
INSERT OR IGNORE INTO models (id, provider_id, client_name, price_input, price_output, currency, context_window, created_at)
VALUES ('019a0000-0000-7000-0000-000000040013', '019a0000-0000-7000-0000-000000000004', 'qwen3.5-plus', 0.80, 4.80, 'CNY', 1000000, datetime('now'));
INSERT OR IGNORE INTO models (id, provider_id, client_name, price_input, price_output, currency, context_window, created_at)
VALUES ('019a0000-0000-7000-0000-000000040014', '019a0000-0000-7000-0000-000000000004', 'qwen3.5-flash', 0.20, 2.0, 'CNY', 1000000, datetime('now'));

-- Kimi / Moonshot (CNY)
INSERT OR IGNORE INTO models (id, provider_id, client_name, price_input, price_output, currency, context_window, created_at)
VALUES ('019a0000-0000-7000-0000-000000050015', '019a0000-0000-7000-0000-000000000005', 'kimi-k2.6', 6.50, 27.0, 'CNY', 256000, datetime('now'));
INSERT OR IGNORE INTO models (id, provider_id, client_name, price_input, price_output, currency, context_window, created_at)
VALUES ('019a0000-0000-7000-0000-000000050016', '019a0000-0000-7000-0000-000000000005', 'kimi-k2.5', 4.0, 21.0, 'CNY', 256000, datetime('now'));

-- Zhipu AI / GLM (CNY)
INSERT OR IGNORE INTO models (id, provider_id, client_name, price_input, price_output, currency, context_window, created_at)
VALUES ('019a0000-0000-7000-0000-000000060017', '019a0000-0000-7000-0000-000000000006', 'glm-5.1', 6.0, 24.0, 'CNY', 200000, datetime('now'));
INSERT OR IGNORE INTO models (id, provider_id, client_name, price_input, price_output, currency, context_window, created_at)
VALUES ('019a0000-0000-7000-0000-000000060018', '019a0000-0000-7000-0000-000000000006', 'glm-5-turbo', 5.0, 22.0, 'CNY', 200000, datetime('now'));
INSERT OR IGNORE INTO models (id, provider_id, client_name, price_input, price_output, currency, context_window, created_at)
VALUES ('019a0000-0000-7000-0000-000000060019', '019a0000-0000-7000-0000-000000000006', 'glm-5', 4.0, 18.0, 'CNY', 200000, datetime('now'));
INSERT OR IGNORE INTO models (id, provider_id, client_name, price_input, price_output, currency, context_window, created_at)
VALUES ('019a0000-0000-7000-0000-000000060020', '019a0000-0000-7000-0000-000000000006', 'glm-4.7-flash', 0.0, 0.0, 'CNY', 200000, datetime('now'));

-- MiniMax (CNY)
INSERT OR IGNORE INTO models (id, provider_id, client_name, price_input, price_output, currency, context_window, created_at)
VALUES ('019a0000-0000-7000-0000-000000070021', '019a0000-0000-7000-0000-000000000007', 'minimax-m2.7', 2.10, 8.40, 'CNY', 256000, datetime('now'));

-- ── Builtin Channels (multi-protocol merged, base_url = domain only) ──
INSERT OR IGNORE INTO channels (id, name, api_key_ref, base_url, protocol, protocols, billing_type, priority, enabled, monthly_quota, quota_policy, health_status, consecutive_failures, created_at)
VALUES
    ('019a0000-0000-7000-0000-000000c00003', 'DeepSeek Official', '', 'https://api.deepseek.com', 'OpenaiChat', '[{"protocol":"OpenaiChat","path":"/v1/chat/completions"},{"protocol":"AnthropicMessages","path":"/anthropic"}]', 'Metered', 1, 1, 500000, 'FallbackToMetered', 'Unavailable', 0, datetime('now')),
    ('019a0000-0000-7000-0000-000000c00005', 'DashScope Token Plan', '', 'https://token-plan.cn-beijing.maas.aliyuncs.com', 'OpenaiChat', '[{"protocol":"OpenaiChat","path":"/compatible-mode/v1"},{"protocol":"AnthropicMessages","path":"/apps/anthropic"}]', 'Metered', 2, 1, 1000000, 'FallbackToMetered', 'Unavailable', 0, datetime('now')),
    ('019a0000-0000-7000-0000-000000c00007', 'DashScope Coding Plan', '', 'https://coding.dashscope.aliyuncs.com', 'OpenaiChat', '[{"protocol":"OpenaiChat","path":"/v1"},{"protocol":"AnthropicMessages","path":"/apps/anthropic"}]', 'FlatFee', 1, 1, NULL, 'Block', 'Unavailable', 0, datetime('now')),
    ('019a0000-0000-7000-0000-000000c00009', 'DashScope Pay-as-you-go', '', 'https://dashscope.aliyuncs.com', 'OpenaiChat', '[{"protocol":"OpenaiChat","path":"/compatible-mode/v1"},{"protocol":"AnthropicMessages","path":"/apps/anthropic"}]', 'Metered', 3, 1, NULL, 'FallbackToMetered', 'Unavailable', 0, datetime('now')),
    ('019a0000-0000-7000-0000-000000c00011', 'Zhipu GLM Official', '', 'https://open.bigmodel.cn', 'OpenaiChat', '[{"protocol":"OpenaiChat","path":"/api/paas/v4"}]', 'Metered', 1, 1, NULL, 'FallbackToMetered', 'Unavailable', 0, datetime('now')),
    ('019a0000-0000-7000-0000-000000c00012', 'Kimi Official', '', 'https://api.moonshot.cn', 'OpenaiChat', '[{"protocol":"OpenaiChat","path":"/v1"}]', 'Metered', 1, 1, 200000, 'FallbackToMetered', 'Unavailable', 0, datetime('now')),
    ('019a0000-0000-7000-0000-000000c00013', 'MiniMax Official', '', 'https://api.minimax.chat', 'OpenaiChat', '[{"protocol":"OpenaiChat","path":"/v1"}]', 'Metered', 1, 1, NULL, 'FallbackToMetered', 'Unavailable', 0, datetime('now'));

-- ── Channel-Model bindings (M:N with per-binding pricing) ──
INSERT OR IGNORE INTO channel_models (channel_id, model_id, upstream_name, protocols, price_input, price_output, currency) VALUES
    ('019a0000-0000-7000-0000-000000c00003', '019a0000-0000-7000-0000-000000030007', 'deepseek-v4-flash', '[{"protocol":"OpenaiChat","path":"/v1/chat/completions"},{"protocol":"AnthropicMessages","path":"/anthropic"}]', 1.0, 2.0, 'CNY'),
    -- DashScope Token Plan
    ('019a0000-0000-7000-0000-000000c00005', '019a0000-0000-7000-0000-000000040011', 'qwen3.6-plus', '[{"protocol":"OpenaiChat","path":"/compatible-mode/v1"}]', 2.0, 12.0, 'CNY'),
    ('019a0000-0000-7000-0000-000000c00005', '019a0000-0000-7000-0000-000000030007', 'deepseek-v4-flash', '[{"protocol":"OpenaiChat","path":"/compatible-mode/v1"}]', 1.0, 2.0, 'CNY'),
    ('019a0000-0000-7000-0000-000000c00005', '019a0000-0000-7000-0000-000000060019', 'glm-5', '[{"protocol":"OpenaiChat","path":"/compatible-mode/v1"}]', 4.0, 18.0, 'CNY'),
    ('019a0000-0000-7000-0000-000000c00005', '019a0000-0000-7000-0000-000000050016', 'kimi-k2.5', '[{"protocol":"OpenaiChat","path":"/compatible-mode/v1"}]', 4.0, 21.0, 'CNY'),
    ('019a0000-0000-7000-0000-000000c00005', '019a0000-0000-7000-0000-000000070021', 'minimax-m2.7', '[{"protocol":"OpenaiChat","path":"/compatible-mode/v1"}]', 2.1, 8.4, 'CNY'),
    -- DashScope Coding Plan (FlatFee)
    ('019a0000-0000-7000-0000-000000c00007', '019a0000-0000-7000-0000-000000040011', 'qwen3.6-plus', '[{"protocol":"OpenaiChat","path":"/v1"}]', 0, 0, 'CNY'),
    ('019a0000-0000-7000-0000-000000c00007', '019a0000-0000-7000-0000-000000040013', 'qwen3.5-plus', '[{"protocol":"OpenaiChat","path":"/v1"}]', 0, 0, 'CNY'),
    ('019a0000-0000-7000-0000-000000c00007', '019a0000-0000-7000-0000-000000060019', 'glm-5', '[{"protocol":"OpenaiChat","path":"/v1"}]', 0, 0, 'CNY'),
    ('019a0000-0000-7000-0000-000000c00007', '019a0000-0000-7000-0000-000000050016', 'kimi-k2.5', '[{"protocol":"OpenaiChat","path":"/v1"}]', 0, 0, 'CNY'),
    ('019a0000-0000-7000-0000-000000c00007', '019a0000-0000-7000-0000-000000070021', 'minimax-m2.7', '[{"protocol":"OpenaiChat","path":"/v1"}]', 0, 0, 'CNY'),
    ('019a0000-0000-7000-0000-000000c00007', '019a0000-0000-7000-0000-000000060020', 'glm-4.7-flash', '[{"protocol":"OpenaiChat","path":"/v1"}]', 0, 0, 'CNY'),
    -- DashScope Pay-as-you-go
    ('019a0000-0000-7000-0000-000000c00009', '019a0000-0000-7000-0000-000000040009', 'qwen3.7-max', '[{"protocol":"OpenaiChat","path":"/compatible-mode/v1"}]', 6.0, 18.0, 'CNY'),
    ('019a0000-0000-7000-0000-000000c00009', '019a0000-0000-7000-0000-000000040010', 'qwen3.6-max', '[{"protocol":"OpenaiChat","path":"/compatible-mode/v1"}]', 9.0, 54.0, 'CNY'),
    ('019a0000-0000-7000-0000-000000c00009', '019a0000-0000-7000-0000-000000040011', 'qwen3.6-plus', '[{"protocol":"OpenaiChat","path":"/compatible-mode/v1"}]', 2.0, 12.0, 'CNY'),
    ('019a0000-0000-7000-0000-000000c00009', '019a0000-0000-7000-0000-000000040012', 'qwen3.6-flash', '[{"protocol":"OpenaiChat","path":"/compatible-mode/v1"}]', 1.2, 7.2, 'CNY'),
    ('019a0000-0000-7000-0000-000000c00009', '019a0000-0000-7000-0000-000000040013', 'qwen3.5-plus', '[{"protocol":"OpenaiChat","path":"/compatible-mode/v1"}]', 0.8, 4.8, 'CNY'),
    ('019a0000-0000-7000-0000-000000c00009', '019a0000-0000-7000-0000-000000040014', 'qwen3.5-flash', '[{"protocol":"OpenaiChat","path":"/compatible-mode/v1"}]', 0.2, 2.0, 'CNY'),
    -- Zhipu GLM Official
    ('019a0000-0000-7000-0000-000000c00011', '019a0000-0000-7000-0000-000000060017', 'glm-5.1', '[{"protocol":"OpenaiChat","path":"/api/paas/v4"}]', 6.0, 24.0, 'CNY'),
    ('019a0000-0000-7000-0000-000000c00011', '019a0000-0000-7000-0000-000000060018', 'glm-5-turbo', '[{"protocol":"OpenaiChat","path":"/api/paas/v4"}]', 5.0, 22.0, 'CNY'),
    ('019a0000-0000-7000-0000-000000c00011', '019a0000-0000-7000-0000-000000060019', 'glm-5', '[{"protocol":"OpenaiChat","path":"/api/paas/v4"}]', 4.0, 18.0, 'CNY'),
    ('019a0000-0000-7000-0000-000000c00011', '019a0000-0000-7000-0000-000000060020', 'glm-4.7-flash', '[{"protocol":"OpenaiChat","path":"/api/paas/v4"}]', 0, 0, 'CNY'),
    -- Kimi Official
    ('019a0000-0000-7000-0000-000000c00012', '019a0000-0000-7000-0000-000000050015', 'kimi-k2.6', '[{"protocol":"OpenaiChat","path":"/v1"}]', 6.5, 27.0, 'CNY'),
    ('019a0000-0000-7000-0000-000000c00012', '019a0000-0000-7000-0000-000000050016', 'kimi-k2.5', '[{"protocol":"OpenaiChat","path":"/v1"}]', 4.0, 21.0, 'CNY'),
    -- MiniMax Official
    ('019a0000-0000-7000-0000-000000c00013', '019a0000-0000-7000-0000-000000070021', 'minimax-m2.7', '[{"protocol":"OpenaiChat","path":"/v1"}]', 2.1, 8.4, 'CNY');
