import bangs from "./bangs.json";

// Pre-compiled regex patterns for bang extraction and cleaning - support both / and ! patterns
const BANG_EXTRACT_RE = /(?:\/|!)([\w\u1100-\u11FF\u3130-\u318F\uAC00-\uD7AF]+)/i;
const BANG_CLEAN_RE = /(?:\/|!)[\w\u1100-\u11FF\u3130-\u318F\uAC00-\uD7AF]+\s*/i;

const bangsMap = new Map<string, string>([
  ...bangs.map((bang): [string, string] => [bang.t, bang.u]),
  ["y", "https://www.youtube.com/results?search_query={{{s}}}"],
  ["ㅋ", "https://www.coupang.com/np/search?component=&q={{{s}}}"],
  ["ㄴ", "https://search.naver.com/search.naver?query={{{s}}}"],
  ["ㄴㅁ", "https://map.naver.com/p/search/{{{s}}}"],
  ["ㅋㅁ", "https://map.kakao.com/?q={{{s}}}"],
]);

export function redirectURLFrom(input: string): string | null {
  const query = input.trim();
  if (!query) {
    return null;
  }

  let bangKey: string;
  let remainingQuery: string;

  const bangMatch = BANG_EXTRACT_RE.exec(query);
  if (bangMatch && bangMatch[1]) {
    bangKey = bangMatch[1].toLowerCase();
    remainingQuery = query.replace(BANG_CLEAN_RE, "").trim();
  } else {
    bangKey = "g";
    remainingQuery = query.trim();
  }

  const bangUrl = bangsMap.get(bangKey);
  if (!bangUrl) {
    return null;
  }

  const encodedQuery = encodeURIComponent(remainingQuery).replace(/%2F/g, "/");
  return bangUrl.replace("{{{s}}}", encodedQuery);
}
