import type { TrendPoint } from "../invoke";

/** A single bar in the 24-hour cost chart (Beijing time, UTC+8). */
export interface HourlyChartPoint {
  /** Display label, e.g. `"08:00"`. */
  hour: string;
  /** Cost for this hour slot. */
  cost: number;
}

const BEIJING_OFFSET_MS = 8 * 60 * 60 * 1000;

/**
 * Returns the Beijing-time date string (`"YYYY-MM-DD"`) for a UTC
 * ISO-8601 timestamp.
 */
function beijingDateKey(ts: string): string {
  const utcMs = new Date(ts).getTime();
  const bjDate = new Date(utcMs + BEIJING_OFFSET_MS);
  return bjDate.toISOString().slice(0, 10);
}

/**
 * Builds a 24-element array of hourly cost data.
 *
 * `selectedDays` mirrors the time-range selector in `CostPage`:
 *
 * | selectedDays | Behavior                                          |
 * |-------------|---------------------------------------------------|
 * | `1` ("today")     | latest calendar day (today)               |
 * | `2` ("yesterday") | second-latest calendar day (yesterday)    |
 * | `≥3`              | average hourly cost across all days in the range |
 *
 * When the target day has no data, it falls back to the latest
 * available day.
 */
export function buildHourlyChartData(
  trend: TrendPoint[] | null | undefined,
  selectedDays?: number,
): HourlyChartPoint[] {
  const points = trend ?? [];
  const days = selectedDays ?? 1;

  if (points.length === 0) {
    return emptyChart();
  }

  // 1. Collect unique Beijing calendar dates, sorted newest-first.
  const sortedDates = [...new Set(points.map((p) => beijingDateKey(p.ts)))].sort().reverse();

  // 2. Pick the target date range.
  //    days=1 → latest day only
  //    days=2 → yesterday (second-latest), fall back to latest
  //    days≥3 → average across ALL days
  if (days === 1) {
    return bucketByBjHour(points, [sortedDates[0]!]);
  }

  if (days === 2) {
    const target = sortedDates.length > 1 ? sortedDates[1]! : sortedDates[0]!;
    return bucketByBjHour(points, [target]);
  }

  // days ≥ 3: average across all distinct calendar days
  const byHourTotals = new Map<number, number>();
  for (const p of points) {
    const utcH = new Date(p.ts).getUTCHours();
    const bjH = (utcH + 8) % 24;
    byHourTotals.set(bjH, (byHourTotals.get(bjH) ?? 0) + Number(p.cost));
  }
  const dayCount = sortedDates.length;
  return Array.from({ length: 24 }, (_, h) => ({
    hour: `${h.toString().padStart(2, "0")}:00`,
    cost: dayCount > 0 ? (byHourTotals.get(h) ?? 0) / dayCount : 0,
  }));
}

/** Returns 24 zero-cost slots. */
function emptyChart(): HourlyChartPoint[] {
  return Array.from({ length: 24 }, (_, h) => ({
    hour: `${h.toString().padStart(2, "0")}:00`,
    cost: 0,
  }));
}

/** Filters `points` to the given Beijing-time `dates`, buckets by Beijing hour. */
function bucketByBjHour(
  points: TrendPoint[],
  dates: string[],
): HourlyChartPoint[] {
  const byHour = new Map<number, number>();
  const dateSet = new Set(dates);
  for (const p of points) {
    if (!dateSet.has(beijingDateKey(p.ts))) continue;
    const utcH = new Date(p.ts).getUTCHours();
    const bjH = (utcH + 8) % 24;
    byHour.set(bjH, (byHour.get(bjH) ?? 0) + Number(p.cost));
  }
  return Array.from({ length: 24 }, (_, h) => ({
    hour: `${h.toString().padStart(2, "0")}:00`,
    cost: byHour.get(h) ?? 0,
  }));
}
