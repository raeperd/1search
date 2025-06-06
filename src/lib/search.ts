import bangs from "./bangs.json";

// Pre-compiled regex patterns for bang extraction and cleaning - support both / and ! patterns
const BANG_EXTRACT_RE = /(?:\/|!)([\w\u1100-\u11FF\u3130-\u318F\uAC00-\uD7AF]+)/i; // Extract bang command with either / or ! prefix, alphanumeric and Korean characters only
const BANG_CLEAN_RE = /(?:\/|!)[\w\u1100-\u11FF\u3130-\u318F\uAC00-\uD7AF]+\s*/i; // Remove the first bang (/ or !) and following whitespace, alphanumeric and Korean characters only

// Hardcoded bangs to check before BangsMap lookup
const HARDCODED_BANGS = new Map([
  ["y", "https://www.youtube.com/results?search_query={{{s}}}"],
  ["ㅋ", "https://www.coupang.com/np/search?component=&q={{{s}}}"],
  ["ㄴ", "https://search.naver.com/search.naver?query={{{s}}}"],
  ["ㄴㅁ", "https://map.naver.com/p/search/{{{s}}}"],
  ["ㅋㅁ", "https://map.kakao.com/?q={{{s}}}"],
]);

const bangsMap = new Map(bangs.map((bang) => [bang.t, bang.u]));

export function redirectURLFrom(input: string): string | null {
  const query = input.trim();
  if (!query) {
    return null;
  }

  let bangKey: string;
  let remainingQuery: string;

  // 1) Try to extract a bang command
  const bangMatch = BANG_EXTRACT_RE.exec(query);

  if (bangMatch && bangMatch[1]) {
    // A bang was explicitly found
    bangKey = bangMatch[1].toLowerCase();
    // Clean the query by removing the first bang and any trailing space
    remainingQuery = query.replace(BANG_CLEAN_RE, "").trim();
  } else {
    // No bang found, or invalid bang match; default to 'g'
    bangKey = "g";
    remainingQuery = query.trim(); // The entire query is the search term, avoid unnecessary regex replace
  }

  // 2) Check hardcoded bangs first
  const hardcodedBangUrl = HARDCODED_BANGS.get(bangKey);
  if (hardcodedBangUrl) {
    // 3) Encode the search query, fixing URL-encoded slashes inline
    const encodedQuery = encodeURIComponent(remainingQuery).replace(/%2F/g, "/");
    // 4) Interpolate the encoded query into the hardcoded bang's URL template
    return hardcodedBangUrl.replace("{{{s}}}", encodedQuery);
  }

  // 3) Look up the bang configuration in BangsMap (existing logic)
  const selectedBang = bangsMap.get(bangKey);
  if (!selectedBang) {
    // This handles cases where the extracted bang isn't in the map,
    // or if the default 'g' itself is somehow missing.
    return null;
  }

  // 4) Encode the search query, fixing URL-encoded slashes inline
  const encodedQuery = encodeURIComponent(remainingQuery).replace(/%2F/g, "/");

  // 5) Interpolate the encoded query into the bang's URL template
  let searchUrl: string;
  if (bangKey === "g") {
    // Optimize for the default Google search case
    searchUrl = "https://google.com/search?q=" + encodedQuery;
  } else {
    searchUrl = selectedBang.replace("{{{s}}}", encodedQuery);
  }

  return searchUrl;
}
