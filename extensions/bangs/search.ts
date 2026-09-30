import bangs from "./bangs.json";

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

  const words = query.split(/\s+/);
  let bangKey = "g";
  let searchTerm = query;

  if (words[0]?.startsWith("!")) {
    bangKey = words[0].slice(1).toLowerCase();
    searchTerm = words.slice(1).join(" ");
  } else if (words.length > 1 && words[words.length - 1].startsWith("!")) {
    bangKey = words[words.length - 1].slice(1).toLowerCase();
    searchTerm = words.slice(0, -1).join(" ");
  }

  const bangUrl = bangsMap.get(bangKey) || "https://google.com/search?q={{{s}}}";
  if (!searchTerm.trim()) return bangUrl.slice(0, bangUrl.indexOf("/", "https://".length)); // redirect to domain if no search term
  return bangUrl.replace("{{{s}}}", encodeURIComponent(searchTerm).replace(/%2F/g, "/"));
}
