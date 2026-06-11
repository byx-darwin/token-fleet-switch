import { describe, it, expect } from "vitest";
import { buildHourlyChartData } from "./chartUtils";

describe("buildHourlyChartData", () => {
  it("returns 24 zero-cost slots for empty trend data", () => {
    const result = buildHourlyChartData([]);
    expect(result).toHaveLength(24);
    expect(result.every((p) => p.cost === 0)).toBe(true);
  });

  it("returns 24 zero-cost slots when trend is null/undefined", () => {
    expect(buildHourlyChartData(null as never)).toHaveLength(24);
    expect(buildHourlyChartData(undefined as never)).toHaveLength(24);
  });

  it("maps a single UTC hour point to the correct Beijing hour slot", () => {
    // 2026-06-10T02:00:00Z = 2026-06-10T10:00:00+08 (Beijing h=10)
    const result = buildHourlyChartData([
      { ts: "2026-06-10T02:00:00Z", cost: 1.5, tokens: 100 },
    ]);
    expect(result[10]?.cost).toBe(1.5);
    for (let h = 0; h < 24; h++) {
      if (h !== 10) expect(result[h]?.cost).toBe(0);
    }
  });

  it("sums multiple points within the same Beijing hour", () => {
    const result = buildHourlyChartData([
      { ts: "2026-06-10T02:15:00Z", cost: 1.0, tokens: 100 },
      { ts: "2026-06-10T02:45:00Z", cost: 2.5, tokens: 250 },
    ]);
    expect(result[10]?.cost).toBe(3.5);
  });

  it("pads hour labels with leading zeros", () => {
    const result = buildHourlyChartData([]);
    expect(result[0]?.hour).toBe("00:00");
    expect(result[9]?.hour).toBe("09:00");
    expect(result[23]?.hour).toBe("23:00");
  });

  // ── days=1 ("today") → latest day ───────────────────────────────

  it("days=1 picks the latest day", () => {
    const result = buildHourlyChartData(
      [
        { ts: "2026-06-09T20:00:00Z", cost: 2.0, tokens: 200 }, // June 10 BJ
        { ts: "2026-06-09T10:00:00Z", cost: 5.0, tokens: 500 }, // June 9  BJ
      ],
      1,
    );
    expect(result[4]?.cost).toBe(2.0);  // latest day
    expect(result[18]?.cost).toBe(0);   // older day excluded
  });

  // ── days=2 ("yesterday") → second-latest day ────────────────────

  it("days=2 picks the second-latest day (yesterday)", () => {
    const result = buildHourlyChartData(
      [
        { ts: "2026-06-09T20:00:00Z", cost: 1.0, tokens: 100 }, // June 10 BJ
        { ts: "2026-06-08T20:00:00Z", cost: 3.0, tokens: 300 }, // June 9  BJ
        { ts: "2026-06-07T20:00:00Z", cost: 9.0, tokens: 900 }, // June 8  BJ
      ],
      2,
    );
    expect(result[4]?.cost).toBe(3.0); // June 9 BJ (yesterday)
  });

  it("days=2 falls back to latest when only one day exists", () => {
    const result = buildHourlyChartData(
      [
        { ts: "2026-06-09T20:00:00Z", cost: 7.0, tokens: 700 },
        { ts: "2026-06-09T22:00:00Z", cost: 2.0, tokens: 200 },
      ],
      2,
    );
    expect(result[4]?.cost).toBe(7.0);
    expect(result[6]?.cost).toBe(2.0);
  });

  // ── days≥3 → average across all days ────────────────────────────

  it("days=3 averages across all 3 days", () => {
    // 3 distinct BJ days, each with one point at h=4 costing $3.0
    const result = buildHourlyChartData(
      [
        { ts: "2026-06-09T20:00:00Z", cost: 3.0, tokens: 100 }, // June 10 BJ
        { ts: "2026-06-08T20:00:00Z", cost: 3.0, tokens: 100 }, // June 9  BJ
        { ts: "2026-06-07T20:00:00Z", cost: 3.0, tokens: 100 }, // June 8  BJ
      ],
      3,
    );
    // average = (3+3+3)/3 = 3.0
    expect(result[4]?.cost).toBeCloseTo(3.0, 6);
  });

  it("days=7 averages across all days", () => {
    // 2 days: June 10 h=4=$2.0, June 9 h=4=$6.0 → avg=$4.0
    const result = buildHourlyChartData(
      [
        { ts: "2026-06-09T20:00:00Z", cost: 2.0, tokens: 100 }, // June 10 BJ h=4
        { ts: "2026-06-08T20:00:00Z", cost: 6.0, tokens: 100 }, // June 9  BJ h=4
      ],
      7,
    );
    expect(result[4]?.cost).toBeCloseTo(4.0, 6);
  });

  it("average handles single-day data correctly in multi-day mode", () => {
    const result = buildHourlyChartData(
      [{ ts: "2026-06-09T20:00:00Z", cost: 5.0, tokens: 100 }],
      30,
    );
    expect(result[4]?.cost).toBeCloseTo(5.0, 6);
  });

  // ── default (no selectedDays) → latest day ──────────────────────

  it("no selectedDays defaults to latest day", () => {
    const result = buildHourlyChartData([
      { ts: "2026-06-09T20:00:00Z", cost: 4.0, tokens: 400 },
      { ts: "2026-06-09T10:00:00Z", cost: 8.0, tokens: 800 },
    ]);
    expect(result[4]?.cost).toBe(4.0);
  });
});
