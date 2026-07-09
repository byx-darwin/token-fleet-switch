import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { render, screen, fireEvent, waitFor } from "@testing-library/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { BrowserRouter } from "react-router-dom";
import ChannelPage, { resolveBindingDisplay } from "./ChannelPage";
import { toast } from "sonner";
import type { Model, Protocol, BillingType, HealthStatus, QuotaPolicy } from "../invoke";

// ── 模块 Mock ─────────────────────────────────────────────────────────────────

// Mock ../invoke 模块 — ChannelPage 引入的所有后端函数
vi.mock("../invoke", () => ({
  listProviders: vi.fn().mockResolvedValue([]),
  listModels: vi.fn().mockResolvedValue([]),
  listChannels: vi.fn().mockResolvedValue([]),
  listChannelModels: vi.fn().mockResolvedValue([]),
  updateChannel: vi.fn().mockResolvedValue(true),
  updateChannelModel: vi.fn().mockResolvedValue(true),
  createChannelModel: vi.fn().mockResolvedValue(true),
  deleteChannelModel: vi.fn().mockResolvedValue(undefined),
  testChannelConnection: vi.fn().mockResolvedValue({
    success: true,
    latencyMs: 100,
    message: "OK",
  }),
}));

// Mock react-i18next — t() 直接返回 key 本身
vi.mock("react-i18next", () => ({
  useTranslation: () => ({
    t: (key: string) => key,
  }),
}));

// Mock sonner toast
vi.mock("sonner", () => ({
  toast: {
    success: vi.fn(),
    error: vi.fn(),
    info: vi.fn(),
  },
}));

// QueryClient for tests
function createTestQueryClient(): QueryClient {
  return new QueryClient({
    defaultOptions: {
      queries: {
        retry: false,
        gcTime: 0,
      },
      mutations: {
        retry: false,
      },
    },
  });
}

// Helper to render with router and query client
function renderWithProviders(
  component: React.ReactNode,
): ReturnType<typeof render> {
  const queryClient = createTestQueryClient();
  return render(
    <QueryClientProvider client={queryClient}>
      <BrowserRouter>{component}</BrowserRouter>
    </QueryClientProvider>,
  );
}

// ── 测试数据工厂 ──────────────────────────────────────────────────────────────

function makeChannel(
  overrides: Partial<{
    id: string;
    name: string;
    healthStatus: string;
    priority: number;
  }> = {},
) {
  return {
    id: overrides.id ?? "ch-1",
    name: overrides.name ?? "Channel A",
    apiKeyRef: "",
    baseUrl: "https://api.example.com",
    protocol: "OpenaiChat" as Protocol,
    protocols: "[]",
    billingType: "Metered" as BillingType,
    priority: overrides.priority ?? 1,
    enabled: true,
    healthStatus: (overrides.healthStatus ?? "Healthy") as HealthStatus,
    cooldownUntil: null,
    consecutiveFailures: 0,
    monthlyQuota: null,
    quotaPolicy: "FallbackToMetered" as QuotaPolicy,
    createdAt: "2024-01-01T00:00:00Z",
  };
}

function makeModel(
  overrides: Partial<{
    id: string;
    clientName: string;
    providerId: string;
  }> = {},
) {
  return {
    id: overrides.id ?? "m-1",
    providerId: overrides.providerId ?? "p-1",
    clientName: overrides.clientName ?? "Model A",
    priceInput: 1.0,
    priceOutput: 2.0,
    currency: "USD",
    contextWindow: 128000,
    createdAt: "2024-01-01T00:00:00Z",
    channelCount: 0,
  };
}

/** 从默认的渠道标签页切换到模型标签页 */
function switchToModelsTab(): void {
  const tab = screen.getByRole("button", { name: /channels\.models/ });
  fireEvent.click(tab);
}

/**
 * 根据名称查找渠道列表中的按钮。
 * 按钮的可访问名称包含所有文本内容（协议、计费、
 * 基础 URL 等），因此先找到包含渠道名称的 <p> 元素，
 * 再向上查找到最近的 <button>。
 */
function findChannelButton(name: string): HTMLElement {
  const nameEl = screen.getByText(name, { selector: "p" });
  return nameEl.closest("button")!;
}

/** 与 findChannelButton 类似，用于查找模型列表中的按钮 */
function findModelButton(name: string): HTMLElement {
  const nameEls = screen.getAllByText(name, { selector: "p" });
  const inButton = nameEls.find((el) => el.closest("button"));
  if (!inButton) throw new Error(`未找到包含名称 "${name}" 的模型按钮`);
  return inButton.closest("button")!;
}

// ── 测试用例 ──────────────────────────────────────────────────────────────────

describe("ChannelPage — default selection (Bug 2 & 3)", () => {
  beforeEach(() => {
    localStorage.clear();
    // 清除 ChannelPage 的 cacheGet/cacheSet 使用的 window 级缓存
    delete (window as unknown as Record<string, unknown>).tf_providers;
    delete (window as unknown as Record<string, unknown>).tf_models;
    delete (window as unknown as Record<string, unknown>).tf_channels;
    delete (window as unknown as Record<string, unknown>).tf_channelModels;
    vi.clearAllMocks();

    // 清除 ChannelPage 调试日志使用的 console 输出
    vi.spyOn(console, "log").mockImplementation(() => undefined);
    vi.spyOn(console, "error").mockImplementation(() => undefined);
    vi.spyOn(console, "warn").mockImplementation(() => undefined);
  });

  afterEach(() => {
    vi.restoreAllMocks();
  });

  // ── Bug 2: 渠道默认选中 ─────────────────────────────────────────────────────

  it("test_should_select_first_channel_when_no_saved_selection", async () => {
    const { listChannels } = await import("../invoke");
    vi.mocked(listChannels).mockResolvedValue([
      makeChannel({ id: "ch-1", name: "Channel A" }),
      makeChannel({ id: "ch-2", name: "Channel B" }),
    ]);

    renderWithProviders(<ChannelPage />);

    // 详情面板标题应显示第一个渠道的名称
    await waitFor(() => {
      expect(
        screen.getByRole("heading", { name: "Channel A" }),
      ).toBeInTheDocument();
    });

    // 第一个渠道按钮应具有选中样式
    const ch1Button = findChannelButton("Channel A");
    const ch2Button = findChannelButton("Channel B");
    expect(ch1Button).toHaveClass("bg-slate-800/60");
    expect(ch2Button).not.toHaveClass("bg-slate-800/60");
  });

  it("test_should_restore_saved_channel_selection", async () => {
    localStorage.setItem("tf_selectedChannelId", "ch-2");

    const { listChannels } = await import("../invoke");
    vi.mocked(listChannels).mockResolvedValue([
      makeChannel({ id: "ch-1", name: "Channel A" }),
      makeChannel({ id: "ch-2", name: "Channel B" }),
    ]);

    renderWithProviders(<ChannelPage />);

    // 详情面板应显示已保存的渠道（ch-2），而非第一个
    await waitFor(() => {
      expect(
        screen.getByRole("heading", { name: "Channel B" }),
      ).toBeInTheDocument();
    });

    // 第二个渠道按钮应被选中
    const ch1Button = findChannelButton("Channel A");
    const ch2Button = findChannelButton("Channel B");
    expect(ch2Button).toHaveClass("bg-slate-800/60");
    expect(ch1Button).not.toHaveClass("bg-slate-800/60");
  });

  it("test_should_fallback_to_first_when_saved_channel_id_deleted", async () => {
    localStorage.setItem("tf_selectedChannelId", "ch-deleted");

    const { listChannels } = await import("../invoke");
    vi.mocked(listChannels).mockResolvedValue([
      makeChannel({ id: "ch-1", name: "Channel A" }),
      makeChannel({ id: "ch-2", name: "Channel B" }),
    ]);

    renderWithProviders(<ChannelPage />);

    // 已保存的 ID 不存在 → 回退到第一个渠道
    await waitFor(() => {
      expect(
        screen.getByRole("heading", { name: "Channel A" }),
      ).toBeInTheDocument();
    });

    // 第一个渠道应被选中
    const ch1Button = findChannelButton("Channel A");
    expect(ch1Button).toHaveClass("bg-slate-800/60");
  });

  it("test_should_save_channel_to_localStorage_on_click", async () => {
    const { listChannels } = await import("../invoke");
    vi.mocked(listChannels).mockResolvedValue([
      makeChannel({ id: "ch-1", name: "Channel A" }),
      makeChannel({ id: "ch-2", name: "Channel B" }),
    ]);

    renderWithProviders(<ChannelPage />);

    // 等待数据加载完成，第一个渠道自动选中
    await waitFor(() => {
      expect(
        screen.getByRole("heading", { name: "Channel A" }),
      ).toBeInTheDocument();
    });

    // 点击第二个渠道
    fireEvent.click(findChannelButton("Channel B"));

    // 详情面板应切换显示 Channel B
    await waitFor(() => {
      expect(
        screen.getByRole("heading", { name: "Channel B" }),
      ).toBeInTheDocument();
    });

    // localStorage 应持久化新的选中项
    expect(localStorage.getItem("tf_selectedChannelId")).toBe("ch-2");
  });

  // ── Bug 3: 模型默认选中 ─────────────────────────────────────────────────────

  it("test_should_select_first_model_when_no_saved_selection", async () => {
    const { listModels } = await import("../invoke");
    vi.mocked(listModels).mockResolvedValue([
      makeModel({ id: "m-1", clientName: "Model Alpha" }),
      makeModel({ id: "m-2", clientName: "Model Beta" }),
    ]);

    renderWithProviders(<ChannelPage />);
    switchToModelsTab();

    // 模型详情面板标题应显示第一个模型的名称
    await waitFor(() => {
      expect(
        screen.getByRole("heading", { name: "Model Alpha" }),
      ).toBeInTheDocument();
    });

    // 第一个模型按钮应具有选中样式
    const m1Button = findModelButton("Model Alpha");
    const m2Button = findModelButton("Model Beta");
    expect(m1Button).toHaveClass("bg-slate-800/60");
    expect(m2Button).not.toHaveClass("bg-slate-800/60");
  });

  it("test_should_save_model_to_localStorage_on_click", async () => {
    const { listModels } = await import("../invoke");
    vi.mocked(listModels).mockResolvedValue([
      makeModel({ id: "m-1", clientName: "Model Alpha" }),
      makeModel({ id: "m-2", clientName: "Model Beta" }),
    ]);

    renderWithProviders(<ChannelPage />);
    switchToModelsTab();

    // 等待数据加载完成，第一个模型自动选中
    await waitFor(() => {
      expect(
        screen.getByRole("heading", { name: "Model Alpha" }),
      ).toBeInTheDocument();
    });

    // 点击第二个模型
    fireEvent.click(findModelButton("Model Beta"));

    // localStorage 应持久化新的选中项
    await waitFor(() => {
      expect(localStorage.getItem("tf_selectedModelId")).toBe("m-2");
    });
  });

  // ── 取消选中（toggle-off）行为 ───────────────────────────────────────────

  it("test_should_not_write_to_localStorage_when_channel_deselected", async () => {
    const { listChannels } = await import("../invoke");
    vi.mocked(listChannels).mockResolvedValue([
      makeChannel({ id: "ch-1", name: "Channel A" }),
      makeChannel({ id: "ch-2", name: "Channel B" }),
    ]);

    renderWithProviders(<ChannelPage />);

    // 等待数据加载完成，第一个渠道自动选中
    await waitFor(() => {
      expect(
        screen.getByRole("heading", { name: "Channel A" }),
      ).toBeInTheDocument();
    });

    // 点击已选中的第一个渠道（取消选中）
    fireEvent.click(findChannelButton("Channel A"));

    // 取消选中后 localStorage 不应包含被取消的渠道 ID
    expect(localStorage.getItem("tf_selectedChannelId")).not.toBe("ch-1");
  });

  it("test_should_not_write_to_localStorage_when_model_deselected", async () => {
    const { listModels } = await import("../invoke");
    vi.mocked(listModels).mockResolvedValue([
      makeModel({ id: "m-1", clientName: "Model Alpha" }),
      makeModel({ id: "m-2", clientName: "Model Beta" }),
    ]);

    renderWithProviders(<ChannelPage />);
    switchToModelsTab();

    // 等待数据加载完成，第一个模型自动选中
    await waitFor(() => {
      expect(
        screen.getByRole("heading", { name: "Model Alpha" }),
      ).toBeInTheDocument();
    });

    // 点击已选中的第一个模型（取消选中）
    fireEvent.click(findModelButton("Model Alpha"));

    // 取消选中后 localStorage 不应包含被取消的模型 ID
    expect(localStorage.getItem("tf_selectedModelId")).not.toBe("m-1");
  });
});

// ── 测试连接 handler（Bug 1）────────────────────────────────────────────────

describe("ChannelPage — 测试连接", () => {
  beforeEach(() => {
    localStorage.clear();
    delete (window as unknown as Record<string, unknown>).tf_providers;
    delete (window as unknown as Record<string, unknown>).tf_models;
    delete (window as unknown as Record<string, unknown>).tf_channels;
    delete (window as unknown as Record<string, unknown>).tf_channelModels;
    vi.clearAllMocks();
    vi.spyOn(console, "log").mockImplementation(() => undefined);
    vi.spyOn(console, "error").mockImplementation(() => undefined);
    vi.spyOn(console, "warn").mockImplementation(() => undefined);
  });

  afterEach(() => {
    vi.restoreAllMocks();
  });

  it("test_should_show_toast_on_successful_connection", async () => {

    const { listChannels } = await import("../invoke");
    vi.mocked(listChannels).mockResolvedValue([
      makeChannel({ id: "ch-1", name: "Channel A" }),
    ]);

    renderWithProviders(<ChannelPage />);

    await waitFor(() => {
      expect(
        screen.getByRole("heading", { name: "Channel A" }),
      ).toBeInTheDocument();
    });

    // 点击测试连接按钮
    fireEvent.click(screen.getByText("channels.testConnection"));

    await waitFor(() => {
      expect(toast.success).toHaveBeenCalledWith("连接成功 — OK");
    });
  });

  it("test_should_show_toast_on_connection_error", async () => {

    const { testChannelConnection, listChannels } = await import("../invoke");
    vi.mocked(listChannels).mockResolvedValue([
      makeChannel({ id: "ch-1", name: "Channel A" }),
    ]);
    vi.mocked(testChannelConnection).mockRejectedValue("Connection timeout");

    renderWithProviders(<ChannelPage />);

    await waitFor(() => {
      expect(
        screen.getByRole("heading", { name: "Channel A" }),
      ).toBeInTheDocument();
    });

    // 点击测试连接按钮
    fireEvent.click(screen.getByText("channels.testConnection"));

    await waitFor(() => {
      expect(toast.error).toHaveBeenCalledWith(
        "测试失败 — Connection timeout",
      );
    });
  });

  it("test_should_refresh_channels_after_test", async () => {

    const { testChannelConnection, listChannels } = await import("../invoke");
    // 恢复 testChannelConnection 默认实现（test 2 修改为 rejectedValue）
    vi.mocked(testChannelConnection).mockResolvedValue({
      success: true,
      latencyMs: 100,
      message: "OK",
    });
    vi.mocked(listChannels).mockResolvedValue([
      makeChannel({ id: "ch-1", name: "Channel A" }),
    ]);

    renderWithProviders(<ChannelPage />);

    await waitFor(() => {
      expect(
        screen.getByRole("heading", { name: "Channel A" }),
      ).toBeInTheDocument();
    });

    // 测试完成后 fetchData 应被调用 — handler 成功后必调用 fetchData，
    // 同时 toast 被调用证明 handler 完整执行
    fireEvent.click(screen.getByText("channels.testConnection"));

    await waitFor(() => {
      expect(toast.success).toHaveBeenCalledWith(expect.any(String));
      // fetchData 调用了 listChannels：初次加载 + 测试后刷新 = 至少 2 次
      expect(vi.mocked(listChannels)).toHaveBeenCalledTimes(2);
    });
  });

  it("test_should_show_loading_on_button_while_testing", async () => {

    const { testChannelConnection, listChannels } = await import("../invoke");
    vi.mocked(listChannels).mockResolvedValue([
      makeChannel({ id: "ch-1", name: "Channel A" }),
    ]);

    // 用可控 Promise 模拟异步测试连接
    let resolveTest!: (v: {
      success: boolean;
      latencyMs: number;
      message: string;
    }) => void;
    const pendingPromise = new Promise<{
      success: boolean;
      latencyMs: number;
      message: string;
    }>((resolve) => {
      resolveTest = resolve;
    });
    vi.mocked(testChannelConnection).mockReturnValue(pendingPromise);

    renderWithProviders(<ChannelPage />);

    await waitFor(() => {
      expect(
        screen.getByRole("heading", { name: "Channel A" }),
      ).toBeInTheDocument();
    });

    // 点击测试连接按钮
    const testBtn = screen
      .getByText("channels.testConnection")
      .closest("button")!;
    fireEvent.click(testBtn);

    // 测试进行中：按钮应显示 "测试中..." 且被禁用
    await waitFor(() => {
      expect(screen.getByText("测试中...")).toBeInTheDocument();
      expect(testBtn).toBeDisabled();
    });

    // 完成测试连接
    resolveTest({ success: true, latencyMs: 100, message: "OK" });

    // 按钮应恢复正常
    await waitFor(() => {
      expect(screen.getByText("channels.testConnection")).toBeInTheDocument();
      expect(testBtn).not.toBeDisabled();
    });
  });

  it("test_should_show_inline_result_card_after_test", async () => {

    const { listChannels } = await import("../invoke");
    vi.mocked(listChannels).mockResolvedValue([
      makeChannel({ id: "ch-1", name: "Channel A" }),
    ]);

    renderWithProviders(<ChannelPage />);

    await waitFor(() => {
      expect(
        screen.getByRole("heading", { name: "Channel A" }),
      ).toBeInTheDocument();
    });

    // 点击测试连接按钮
    fireEvent.click(screen.getByText("channels.testConnection"));

    // 测试完成后，应显示内联结果卡片（包含延迟和状态信息）
    await waitFor(() => {
      expect(screen.getByText("✅ 连接成功")).toBeInTheDocument();
      // 100ms 出现两次：卡片标题栏 + 延迟行
      expect(screen.getAllByText("100ms").length).toBeGreaterThanOrEqual(2);
      expect(screen.getByText("OK")).toBeInTheDocument();
    });
  });

  it("test_should_show_success_card_with_green_border", async () => {

    const { listChannels } = await import("../invoke");
    vi.mocked(listChannels).mockResolvedValue([
      makeChannel({ id: "ch-1", name: "Channel A" }),
    ]);

    renderWithProviders(<ChannelPage />);

    await waitFor(() => {
      expect(
        screen.getByRole("heading", { name: "Channel A" }),
      ).toBeInTheDocument();
    });

    fireEvent.click(screen.getByText("channels.testConnection"));

    // 成功卡片应使用绿色样式
    await waitFor(() => {
      const successLabel = screen.getByText("✅ 连接成功");
      expect(successLabel).toBeInTheDocument();
      // 查找包含绿色样式类的卡片容器
      const card = successLabel.closest("div[class*='border-emerald']");
      expect(card).not.toBeNull();
    });
  });

  it("test_should_show_error_card_with_red_border", async () => {

    const { testChannelConnection, listChannels } = await import("../invoke");
    vi.mocked(listChannels).mockResolvedValue([
      makeChannel({ id: "ch-1", name: "Channel A" }),
    ]);
    vi.mocked(testChannelConnection).mockRejectedValue("Connection refused");

    renderWithProviders(<ChannelPage />);

    await waitFor(() => {
      expect(
        screen.getByRole("heading", { name: "Channel A" }),
      ).toBeInTheDocument();
    });

    fireEvent.click(screen.getByText("channels.testConnection"));

    // 失败卡片应使用红色样式并显示错误信息
    await waitFor(() => {
      const errorLabel = screen.getByText("❌ 连接失败");
      expect(errorLabel).toBeInTheDocument();
      const card = errorLabel.closest("div[class*='border-red']");
      expect(card).not.toBeNull();
      expect(screen.getByText("Connection refused")).toBeInTheDocument();
    });
  });
});

// ── resolveBindingDisplay 回归测试（Issue #9 Task 2）──────────────────────────

describe("resolveBindingDisplay — upstream_name fallback", () => {
  const UNKNOWN = "channels.unknown";

  it("test_should_prefer_client_name_when_model_resolves", () => {
    const models: Model[] = [
      {
        id: "m-1",
        providerId: "p-1",
        clientName: "GPT-4o",
        priceInput: 2.5,
        priceOutput: 10.0,
        currency: "USD",
        contextWindow: 128000,
        channelCount: 1,
        createdAt: "2024-01-01T00:00:00Z",
      },
    ];
    const r = resolveBindingDisplay(
      {
        modelId: "m-1",
        upstreamName: "gpt-4o-2024-08-06",
        priceInput: 5.0,
        priceOutput: 15.0,
        currency: "USD",
      },
      models,
      UNKNOWN,
    );
    expect(r.displayName).toBe("GPT-4o");
    // 模型已解析 → 使用模型自身的 pricing，而不是 join 表的 pricing
    expect(r.displayCurrency).toBe("USD");
    expect(r.displayInput).toBe("2.50");
    expect(r.displayOutput).toBe("10.00");
  });

  it("test_should_fall_back_to_upstream_name_when_model_unknown", () => {
    const r = resolveBindingDisplay(
      {
        modelId: "missing",
        upstreamName: "claude-sonnet-4-20250514",
        priceInput: 3.0,
        priceOutput: 15.0,
        currency: "USD",
      },
      [],
      UNKNOWN,
    );
    // 关键回归点：模型未解析时，显示 upstream_name 而非 "unknown"
    expect(r.displayName).toBe("claude-sonnet-4-20250514");
    expect(r.displayName).not.toBe(UNKNOWN);
    // 价格应回退到 join 表中的值
    expect(r.displayInput).toBe("3.00");
    expect(r.displayOutput).toBe("15.00");
  });

  it("test_should_use_unknown_label_when_model_and_upstream_both_missing", () => {
    const r = resolveBindingDisplay(
      {
        modelId: "missing",
        upstreamName: "",
        priceInput: 1.0,
        priceOutput: 2.0,
        currency: "CNY",
      },
      [],
      UNKNOWN,
    );
    expect(r.displayName).toBe(UNKNOWN);
    expect(r.displayCurrency).toBe("CNY");
    expect(r.displayInput).toBe("1.00");
    expect(r.displayOutput).toBe("2.00");
  });

  it("test_should_prefer_client_name_over_upstream_name_when_both_exist", () => {
    const models: Model[] = [
      {
        id: "m-2",
        providerId: "p-1",
        clientName: "Sonnet 4",
        priceInput: 3.0,
        priceOutput: 15.0,
        currency: "USD",
        contextWindow: 200000,
        channelCount: 0,
        createdAt: "2024-01-01T00:00:00Z",
      },
    ];
    const r = resolveBindingDisplay(
      {
        modelId: "m-2",
        upstreamName: "claude-sonnet-4-20250514",
        priceInput: 6.0,
        priceOutput: 30.0,
        currency: "USD",
      },
      models,
      UNKNOWN,
    );
    expect(r.displayName).toBe("Sonnet 4");
  });
});
