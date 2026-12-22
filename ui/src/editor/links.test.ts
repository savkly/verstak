import { describe, expect, it } from "vitest";
import { externalUrl } from "./links";

describe("externalUrl", () => {
  it("пропускает только http, https, mailto, tel", () => {
    expect(externalUrl("https://example.com/a")).toBe("https://example.com/a");
    expect(externalUrl("http://example.com/")).toBe("http://example.com/");
    expect(externalUrl("mailto:a@b.ru")).toBe("mailto:a@b.ru");
    expect(externalUrl("tel:+79990000000")).toBe("tel:+79990000000");
  });
  it("остальное игнорирует", () => {
    for (const bad of [
      "javascript:alert(1)",
      "file:///etc/passwd",
      "tauri://x",
      "/relative",
      "#a",
      "",
      null,
    ])
      expect(externalUrl(bad)).toBeNull();
  });
});
