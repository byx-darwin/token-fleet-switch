import type { Channel } from "../../invoke";

/**
 * Mask a base URL to show only scheme and host, hiding path and query.
 * Returns the original string if parsing fails.
 */
export function maskBaseUrl(url: string): string {
  try {
    const parsed = new URL(url);
    return `${parsed.protocol}//${parsed.host}`;
  } catch {
    return url;
  }
}

/**
 * Determine the health indicator color for a channel.
 * - green: enabled + Healthy
 * - yellow: Degraded or Cooldown status, or has cooldown active
 * - red: Unavailable, or disabled
 */
export function getHealthColor(channel: Channel): "green" | "yellow" | "red" {
  if (!channel.enabled || channel.healthStatus === "Unavailable") {
    return "red";
  }
  if (channel.healthStatus === "Degraded" || channel.healthStatus === "Cooldown" || channel.cooldownUntil) {
    return "yellow";
  }
  return "green";
}

/**
 * Select the primary channel: the enabled + Healthy channel with the lowest priority number.
 * Returns null if no channel qualifies.
 */
export function selectPrimaryChannel(channels: Channel[]): Channel | null {
  const eligible = channels.filter(
    (ch) => ch.enabled && ch.healthStatus === "Healthy",
  );
  if (eligible.length === 0) return null;
  return eligible.reduce((best, ch) => (ch.priority < best.priority ? ch : best));
}
