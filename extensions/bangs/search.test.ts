import { describe, expect, it } from "vitest";
import { redirectURLFrom } from "./search";

describe("bang search", () => {
  it("resolves prefix and suffix bangs to the same destination", () => {
    expect(redirectURLFrom("!gh swift")).toBe("https://github.com/search?utf8=%E2%9C%93&q=swift");
    expect(redirectURLFrom("swift !GH")).toBe("https://github.com/search?utf8=%E2%9C%93&q=swift");
  });
  it("preserves Korean overrides and encodes search text", () => {
    expect(redirectURLFrom("!ㄴ 서울 날씨")).toBe(
      "https://search.naver.com/search.naver?query=%EC%84%9C%EC%9A%B8%20%EB%82%A0%EC%94%A8",
    );
    expect(redirectURLFrom("!ㅋㅁ 강남역")).toBe(
      "https://map.kakao.com/?q=%EA%B0%95%EB%82%A8%EC%97%AD",
    );
    expect(redirectURLFrom("!y a/b & c")).toBe(
      "https://www.youtube.com/results?search_query=a/b%20%26%20c",
    );
  });
  it("opens a site's home for a bare bang and ignores blank input", () => {
    expect(redirectURLFrom("!gh")).toBe("https://github.com");
    expect(redirectURLFrom("  ")).toBeNull();
  });
  it("falls back for unknown bangs and treats an interior bang as text", () => {
    expect(redirectURLFrom("!not-a-real-bang hello")).toBe("https://google.com/search?q=hello");
    expect(redirectURLFrom("hello !gh world")).toBe(
      "https://google.com/search?q=hello%20!gh%20world",
    );
  });
});
