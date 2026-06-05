-- Seed data from agent-proxy-rust specs/0005-builtin-channels.md
-- Pricing: USD models use USD, CNY models use CNY (no conversion)
-- INSERT OR IGNORE ensures idempotent re-runs

-- ── Providers (厂商) ──
INSERT OR IGNORE INTO providers (id, name, created_at) VALUES ('anthropic', 'Anthropic', datetime('now'));
INSERT OR IGNORE INTO providers (id, name, created_at) VALUES ('openai', 'OpenAI', datetime('now'));
INSERT OR IGNORE INTO providers (id, name, created_at) VALUES ('deepseek', 'DeepSeek', datetime('now'));
INSERT OR IGNORE INTO providers (id, name, created_at) VALUES ('alibaba-bailian', 'Alibaba Bailian', datetime('now'));
INSERT OR IGNORE INTO providers (id, name, created_at) VALUES ('moonshot', 'Moonshot (Kimi)', datetime('now'));
INSERT OR IGNORE INTO providers (id, name, created_at) VALUES ('zhipu', 'Zhipu AI', datetime('now'));
INSERT OR IGNORE INTO providers (id, name, created_at) VALUES ('minimax', 'MiniMax', datetime('now'));

-- ── Models (USD) ──

-- Anthropic (USD)
INSERT OR IGNORE INTO models (id, provider_id, client_name, price_input, price_output, currency, context_window, created_at)
VALUES ('anthropic:claude-opus-4-7', 'anthropic', 'claude-opus-4-7', 5.0, 25.0, 'USD', 200000, datetime('now'));
INSERT OR IGNORE INTO models (id, provider_id, client_name, price_input, price_output, currency, context_window, created_at)
VALUES ('anthropic:claude-sonnet-4-7', 'anthropic', 'claude-sonnet-4-7', 3.0, 15.0, 'USD', 200000, datetime('now'));
INSERT OR IGNORE INTO models (id, provider_id, client_name, price_input, price_output, currency, context_window, created_at)
VALUES ('anthropic:claude-haiku-4-7', 'anthropic', 'claude-haiku-4-7', 1.0, 5.0, 'USD', 200000, datetime('now'));

-- OpenAI (USD)
INSERT OR IGNORE INTO models (id, provider_id, client_name, price_input, price_output, currency, context_window, created_at)
VALUES ('openai:gpt-5.5', 'openai', 'gpt-5.5', 5.0, 30.0, 'USD', 400000, datetime('now'));
INSERT OR IGNORE INTO models (id, provider_id, client_name, price_input, price_output, currency, context_window, created_at)
VALUES ('openai:gpt-5.4', 'openai', 'gpt-5.4', 2.5, 15.0, 'USD', 256000, datetime('now'));
INSERT OR IGNORE INTO models (id, provider_id, client_name, price_input, price_output, currency, context_window, created_at)
VALUES ('openai:gpt-5-codex', 'openai', 'gpt-5-codex', 1.25, 10.0, 'USD', 256000, datetime('now'));

-- ── Models (CNY, original pricing from spec) ──

-- DeepSeek (CNY)
INSERT OR IGNORE INTO models (id, provider_id, client_name, price_input, price_output, currency, context_window, created_at)
VALUES ('deepseek:deepseek-v4-flash', 'deepseek', 'deepseek-v4-flash', 1.0, 2.0, 'CNY', 1000000, datetime('now'));
INSERT OR IGNORE INTO models (id, provider_id, client_name, price_input, price_output, currency, context_window, created_at)
VALUES ('deepseek:deepseek-v4-pro', 'deepseek', 'deepseek-v4-pro', 3.0, 6.0, 'CNY', 1000000, datetime('now'));

-- Alibaba Bailian / Qwen (CNY)
INSERT OR IGNORE INTO models (id, provider_id, client_name, price_input, price_output, currency, context_window, created_at)
VALUES ('alibaba-bailian:qwen3.7-max', 'alibaba-bailian', 'qwen3.7-max', 6.0, 18.0, 'CNY', 256000, datetime('now'));
INSERT OR IGNORE INTO models (id, provider_id, client_name, price_input, price_output, currency, context_window, created_at)
VALUES ('alibaba-bailian:qwen3.6-max', 'alibaba-bailian', 'qwen3.6-max', 9.0, 54.0, 'CNY', 256000, datetime('now'));
INSERT OR IGNORE INTO models (id, provider_id, client_name, price_input, price_output, currency, context_window, created_at)
VALUES ('alibaba-bailian:qwen3.6-plus', 'alibaba-bailian', 'qwen3.6-plus', 2.0, 12.0, 'CNY', 1000000, datetime('now'));
INSERT OR IGNORE INTO models (id, provider_id, client_name, price_input, price_output, currency, context_window, created_at)
VALUES ('alibaba-bailian:qwen3.6-flash', 'alibaba-bailian', 'qwen3.6-flash', 1.20, 7.20, 'CNY', 1000000, datetime('now'));
INSERT OR IGNORE INTO models (id, provider_id, client_name, price_input, price_output, currency, context_window, created_at)
VALUES ('alibaba-bailian:qwen3.5-plus', 'alibaba-bailian', 'qwen3.5-plus', 0.80, 4.80, 'CNY', 1000000, datetime('now'));
INSERT OR IGNORE INTO models (id, provider_id, client_name, price_input, price_output, currency, context_window, created_at)
VALUES ('alibaba-bailian:qwen3.5-flash', 'alibaba-bailian', 'qwen3.5-flash', 0.20, 2.0, 'CNY', 1000000, datetime('now'));

-- Kimi / Moonshot (CNY)
INSERT OR IGNORE INTO models (id, provider_id, client_name, price_input, price_output, currency, context_window, created_at)
VALUES ('moonshot:kimi-k2.6', 'moonshot', 'kimi-k2.6', 6.50, 27.0, 'CNY', 256000, datetime('now'));
INSERT OR IGNORE INTO models (id, provider_id, client_name, price_input, price_output, currency, context_window, created_at)
VALUES ('moonshot:kimi-k2.5', 'moonshot', 'kimi-k2.5', 4.0, 21.0, 'CNY', 256000, datetime('now'));

-- Zhipu AI / GLM (CNY)
INSERT OR IGNORE INTO models (id, provider_id, client_name, price_input, price_output, currency, context_window, created_at)
VALUES ('zhipu:glm-5.1', 'zhipu', 'glm-5.1', 6.0, 24.0, 'CNY', 200000, datetime('now'));
INSERT OR IGNORE INTO models (id, provider_id, client_name, price_input, price_output, currency, context_window, created_at)
VALUES ('zhipu:glm-5-turbo', 'zhipu', 'glm-5-turbo', 5.0, 22.0, 'CNY', 200000, datetime('now'));
INSERT OR IGNORE INTO models (id, provider_id, client_name, price_input, price_output, currency, context_window, created_at)
VALUES ('zhipu:glm-5', 'zhipu', 'glm-5', 4.0, 18.0, 'CNY', 200000, datetime('now'));
INSERT OR IGNORE INTO models (id, provider_id, client_name, price_input, price_output, currency, context_window, created_at)
VALUES ('zhipu:glm-4.7-flash', 'zhipu', 'glm-4.7-flash', 0.0, 0.0, 'CNY', 200000, datetime('now'));

-- MiniMax (CNY)
INSERT OR IGNORE INTO models (id, provider_id, client_name, price_input, price_output, currency, context_window, created_at)
VALUES ('minimax:minimax-m2.7', 'minimax', 'minimax-m2.7', 2.10, 8.40, 'CNY', 256000, datetime('now'));

-- ── Channels & channel_models are now seeded by agent-proxy-rust (001_init.sql).
-- token-fleet-switch obtains channel data via Admin API (GET /admin/channels).
-- This file only seeds UI-catalog data: providers + models.
