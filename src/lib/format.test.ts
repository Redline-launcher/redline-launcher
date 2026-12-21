import { describe, expect, it } from "vitest";
import { formatBytes, formatDateTime, formatDuration, formatRelative } from "./format";

describe("formatBytes", () => {
  it("formats bytes with sensible units", () => {
    expect(formatBytes(0)).toBe("0 B");
    expect(formatBytes(512)).toBe("512 B");
    expect(formatBytes(1536)).toBe("1.5 KB");
    expect(formatBytes(524288000)).toBe("500 MB");
    expect(formatBytes(1099511627776)).toBe("1 TB");
    expect(formatBytes(10 * 1024 * 1024)).toBe("10 MB");
    expect(formatBytes(-5)).toBe("0 B");
  });
});

describe("formatDuration", () => {
  it("formats seconds as minutes and hours", () => {
    expect(formatDuration(0)).toBe("<1m");
    expect(formatDuration(30)).toBe("<1m");
    expect(formatDuration(59)).toBe("<1m");
    expect(formatDuration(60)).toBe("1m");
    expect(formatDuration(2700)).toBe("45m");
    expect(formatDuration(3600)).toBe("1h 00m");
    expect(formatDuration(43500)).toBe("12h 05m");
  });
});

describe("formatRelative", () => {
  it("returns Never for null", () => {
    expect(formatRelative(null)).toBe("Never");
  });

  it("describes recent timestamps relative to today", () => {
    const now = Math.floor(Date.now() / 1000);
    expect(formatRelative(now)).toBe("Today");

    const yesterday = new Date();
    yesterday.setDate(yesterday.getDate() - 1);
    yesterday.setHours(12, 0, 0, 0);
    expect(formatRelative(Math.floor(yesterday.getTime() / 1000))).toBe("Yesterday");

    const three = new Date();
    three.setDate(three.getDate() - 3);
    three.setHours(12, 0, 0, 0);
    expect(formatRelative(Math.floor(three.getTime() / 1000))).toBe("3 days ago");

    const old = new Date(2020, 0, 15, 12, 0, 0);
    expect(formatRelative(Math.floor(old.getTime() / 1000))).toBe(old.toLocaleDateString());
  });
});

describe("formatDateTime", () => {
  it("formats a unix timestamp with the locale", () => {
    const d = new Date(2026, 0, 2, 15, 4, 5);
    expect(formatDateTime(Math.floor(d.getTime() / 1000))).toBe(d.toLocaleString());
  });
});
