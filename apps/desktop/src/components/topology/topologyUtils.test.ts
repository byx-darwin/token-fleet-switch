import { describe, it, expect } from "vitest";
import { maskBaseUrl, getHealthColor, selectPrimaryChannel } from "./topologyUtils";
import type { Channel } from "../../invoke";

function makeChannel(overrides: Partial<Channel>): Channel {
  return {
    id: "ch-1",
    name: "test-channel",
    apiKeyRef: "key-1",
    baseUrl: "https://api.example.com",
    protocol: "AnthropicMessages",
    protocols: "anthropic",
    billingType: "Metered",
    priority: 1,
    enabled: true,
    healthStatus: "Healthy",
    cooldownUntil: null,
    consecutiveFailures: 0,
    monthlyQuota: null,
    quotaPolicy: "FallbackToMetered",
    createdAt: "2026-01-01T00:00:00Z",
    ...overrides,
  };
}

describe("maskBaseUrl", () => {
  it("should show only scheme and host", () => {
    expect(maskBaseUrl("https://api.example.com/v1/messages")).toBe("https://api.example.com");
  });

  it("should handle URL with query string", () => {
    expect(maskBaseUrl("https://api.example.com/path?key=value")).toBe("https://api.example.com");
  });

  it("should handle URL with port", () => {
    expect(maskBaseUrl("http://localhost:8080/api/v1")).toBe("http://localhost:8080");
  });

  it("should return original string for invalid URL", () => {
    expect(maskBaseUrl("not-a-url")).toBe("not-a-url");
  });
});

describe("getHealthColor", () => {
  it("should return green for Healthy + enabled", () => {
    expect(getHealthColor(makeChannel({ healthStatus: "Healthy", enabled: true }))).toBe("green");
  });

  it("should return red for Unavailable", () => {
    expect(getHealthColor(makeChannel({ healthStatus: "Unavailable" }))).toBe("red");
  });

  it("should return red for disabled channel", () => {
    expect(getHealthColor(makeChannel({ enabled: false }))).toBe("red");
  });

  it("should return yellow for Degraded status", () => {
    expect(getHealthColor(makeChannel({ healthStatus: "Degraded" }))).toBe("yellow");
  });

  it("should return yellow for Cooldown status", () => {
    expect(getHealthColor(makeChannel({ healthStatus: "Cooldown" }))).toBe("yellow");
  });

  it("should return yellow for channel with cooldown", () => {
    expect(getHealthColor(makeChannel({ cooldownUntil: "2026-12-31T00:00:00Z" }))).toBe("yellow");
  });
});

describe("selectPrimaryChannel", () => {
  it("should return the enabled+Healthy channel with lowest priority", () => {
    const channels = [
      makeChannel({ priority: 2, enabled: true, healthStatus: "Healthy" }),
      makeChannel({ priority: 1, enabled: true, healthStatus: "Healthy" }),
      makeChannel({ priority: 3, enabled: true, healthStatus: "Healthy" }),
    ];
    const primary = selectPrimaryChannel(channels);
    expect(primary?.priority).toBe(1);
  });

  it("should skip disabled channels", () => {
    const channels = [
      makeChannel({ id: "1", priority: 1, enabled: false, healthStatus: "Healthy" }),
      makeChannel({ id: "2", priority: 2, enabled: true, healthStatus: "Healthy" }),
    ];
    const primary = selectPrimaryChannel(channels);
    expect(primary?.id).toBe("2");
  });

  it("should skip Unavailable channels", () => {
    const channels = [
      makeChannel({ id: "1", priority: 1, healthStatus: "Unavailable" }),
      makeChannel({ id: "2", priority: 2, healthStatus: "Healthy" }),
    ];
    const primary = selectPrimaryChannel(channels);
    expect(primary?.id).toBe("2");
  });

  it("should return null when no channels", () => {
    expect(selectPrimaryChannel([])).toBeNull();
  });

  it("should return null when all channels are unhealthy", () => {
    const channels = [
      makeChannel({ enabled: false }),
      makeChannel({ healthStatus: "Unavailable" }),
    ];
    expect(selectPrimaryChannel(channels)).toBeNull();
  });
});
