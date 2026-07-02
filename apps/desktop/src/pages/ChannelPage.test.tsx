import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { render, screen, fireEvent, waitFor } from "@testing-library/react";
import ChannelPage from "./ChannelPage";

// ── Mocks ─────────────────────────────────────────────────────────────────────

// Mock ../invoke module — every backend function ChannelPage imports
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

// Mock react-i18next — t() returns the key itself
vi.mock("react-i18next", () => ({
  useTranslation: () => ({
    t: (key: string) => key,
  }),
}));

// ── Test data factories ───────────────────────────────────────────────────────

function makeChannel(overrides: Partial<{
  id: string; name: string; healthStatus: string; priority: number;
}> = {}) {
  return {
    id: overrides.id ?? "ch-1",
    name: overrides.name ?? "Channel A",
    apiKeyRef: "",
    baseUrl: "https://api.example.com",
    protocol: "OpenaiChat",
    protocols: "[]",
    billingType: "Metered",
    priority: overrides.priority ?? 1,
    enabled: true,
    healthStatus: overrides.healthStatus ?? "Healthy",
    cooldownUntil: null,
    consecutiveFailures: 0,
    monthlyQuota: null,
    quotaPolicy: "FallbackToMetered",
    createdAt: "2024-01-01T00:00:00Z",
  };
}

function makeModel(overrides: Partial<{
  id: string; clientName: string; providerId: string;
}> = {}) {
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

/** Switch from the default channels tab to the models tab */
function switchToModelsTab(): void {
  const tab = screen.getByRole("button", { name: /channels\.models/ });
  fireEvent.click(tab);
}

/**
 * Find a channel-list button by its name.
 * The button's accessible name includes all text content (protocol, billing,
 * base URL, etc.), so we locate the <p> element with the channel name and
 * walk up to the closest <button>.
 */
function findChannelButton(name: string): HTMLElement {
  const nameEl = screen.getByText(name, { selector: "p" });
  return nameEl.closest("button")!;
}

/** Same as findChannelButton but for model-list buttons */
function findModelButton(name: string): HTMLElement {
  const nameEl = screen.getByText(name, { selector: "p" });
  return nameEl.closest("button")!;
}

// ── Tests ─────────────────────────────────────────────────────────────────────

describe("ChannelPage — default selection (Bug 2 & 3)", () => {
  beforeEach(() => {
    localStorage.clear();
    // Clear window-level cache used by ChannelPage's cacheGet/cacheSet
    delete (window as Record<string, unknown>).tf_providers;
    delete (window as Record<string, unknown>).tf_models;
    delete (window as Record<string, unknown>).tf_channels;
    delete (window as Record<string, unknown>).tf_channelModels;
    vi.clearAllMocks();

    // Suppress console.log/error from ChannelPage's debug logging
    vi.spyOn(console, "log").mockImplementation(() => undefined);
    vi.spyOn(console, "error").mockImplementation(() => undefined);
    vi.spyOn(console, "warn").mockImplementation(() => undefined);
  });

  afterEach(() => {
    vi.restoreAllMocks();
  });

  // ── Bug 2: Channel default selection ──────────────────────────────────────

  it("test_should_select_first_channel_when_no_saved_selection", async () => {
    const { listChannels } = await import("../invoke");
    vi.mocked(listChannels).mockResolvedValue([
      makeChannel({ id: "ch-1", name: "Channel A" }),
      makeChannel({ id: "ch-2", name: "Channel B" }),
    ]);

    render(<ChannelPage />);

    // Detail panel heading should show first channel's name
    await waitFor(() => {
      expect(screen.getByRole("heading", { name: "Channel A" })).toBeInTheDocument();
    });

    // First channel button should have selected styling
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

    render(<ChannelPage />);

    // Detail panel should show saved channel (ch-2), not the first one
    await waitFor(() => {
      expect(screen.getByRole("heading", { name: "Channel B" })).toBeInTheDocument();
    });

    // Second channel button should be selected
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

    render(<ChannelPage />);

    // Saved ID doesn't exist → fallback to first channel
    await waitFor(() => {
      expect(screen.getByRole("heading", { name: "Channel A" })).toBeInTheDocument();
    });

    // First channel should be selected
    const ch1Button = findChannelButton("Channel A");
    expect(ch1Button).toHaveClass("bg-slate-800/60");
  });

  it("test_should_save_channel_to_localStorage_on_click", async () => {
    const { listChannels } = await import("../invoke");
    vi.mocked(listChannels).mockResolvedValue([
      makeChannel({ id: "ch-1", name: "Channel A" }),
      makeChannel({ id: "ch-2", name: "Channel B" }),
    ]);

    render(<ChannelPage />);

    // Wait for data to load and first channel auto-selected
    await waitFor(() => {
      expect(screen.getByRole("heading", { name: "Channel A" })).toBeInTheDocument();
    });

    // Click second channel
    fireEvent.click(findChannelButton("Channel B"));

    // Detail panel should now show Channel B
    await waitFor(() => {
      expect(screen.getByRole("heading", { name: "Channel B" })).toBeInTheDocument();
    });

    // localStorage should persist the new selection
    expect(localStorage.getItem("tf_selectedChannelId")).toBe("ch-2");
  });

  // ── Bug 3: Model default selection ────────────────────────────────────────

  it("test_should_select_first_model_when_no_saved_selection", async () => {
    const { listModels } = await import("../invoke");
    vi.mocked(listModels).mockResolvedValue([
      makeModel({ id: "m-1", clientName: "Model Alpha" }),
      makeModel({ id: "m-2", clientName: "Model Beta" }),
    ]);

    render(<ChannelPage />);
    switchToModelsTab();

    // Model detail panel heading should show first model's name
    await waitFor(() => {
      expect(screen.getByRole("heading", { name: "Model Alpha" })).toBeInTheDocument();
    });
  });

  it("test_should_save_model_to_localStorage_on_click", async () => {
    const { listModels } = await import("../invoke");
    vi.mocked(listModels).mockResolvedValue([
      makeModel({ id: "m-1", clientName: "Model Alpha" }),
      makeModel({ id: "m-2", clientName: "Model Beta" }),
    ]);

    render(<ChannelPage />);
    switchToModelsTab();

    // Wait for data load and first model auto-selected
    await waitFor(() => {
      expect(screen.getByRole("heading", { name: "Model Alpha" })).toBeInTheDocument();
    });

    // Click second model
    fireEvent.click(findModelButton("Model Beta"));

    // localStorage should persist the new selection
    await waitFor(() => {
      expect(localStorage.getItem("tf_selectedModelId")).toBe("m-2");
    });
  });
});
