import { errorMessage, formatBytes, platformName, timeAgo } from "./format";
import { describeAuditKind, permissionSummary } from "./labels";

describe("format helpers", () => {
  it("formats bytes", () => {
    expect(formatBytes(512)).toBe("512 B");
    expect(formatBytes(1536)).toBe("1.5 KB");
    expect(formatBytes(20 * 1024 * 1024)).toBe("20 MB");
  });

  it("describes elapsed time", () => {
    const now = 1_000_000_000_000;
    const seconds = now / 1000;
    expect(timeAgo(seconds - 10, now)).toBe("just now");
    expect(timeAgo(seconds - 600, now)).toBe("10 min ago");
    expect(timeAgo(seconds - 3 * 3600, now)).toBe("3 h ago");
    expect(timeAgo(seconds - 86400, now)).toBe("yesterday");
  });

  it("names platforms and errors", () => {
    expect(platformName("ios")).toBe("iOS");
    expect(errorMessage("plain")).toBe("plain");
    expect(errorMessage(new Error("boom"))).toBe("boom");
    expect(errorMessage(42)).toBe("Something went wrong.");
  });

  it("labels permissions and audit kinds", () => {
    expect(
      permissionSummary({
        viewScreen: true,
        controlInput: false,
        clipboard: true,
        fileTransfer: false,
      }),
    ).toEqual(["See the screen", "Share the clipboard"]);
    expect(describeAuditKind("device_revoked")).toBe("Access removed");
    expect(describeAuditKind("new_kind")).toBe("new_kind");
  });
});
