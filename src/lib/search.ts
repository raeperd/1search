import bangs from "./bangs.json";

const bangsMap = new Map(bangs.map((bang) => [bang.t, bang.u]));

export function redirectURLFrom(input: string): string | null {
  console.log("🔍 Processing search query:", input);

  const query = input.trim();
  if (!query) {
    console.log("❌ Empty query, returning null");
    return null;
  }

  const bangRegex = /^!([a-zA-Z0-9]+)\s+(.+)$/;
  const match = query.match(bangRegex);
  console.log("🎯 Regex match result:", match);

  if (match) {
    const [, bangToken, searchTerm] = match;
    console.log("🏷️ Bang token:", bangToken);
    console.log("🔤 Search term:", searchTerm);

    const bangUrl = bangsMap.get(bangToken);
    console.log("📍 Bang URL template:", bangUrl);

    if (bangUrl) {
      const finalUrl = bangUrl.replace(/\{\{\{s\}\}\}/g, encodeURIComponent(searchTerm));
      console.log("🌐 Generated URL:", finalUrl);
      return finalUrl;
    } else {
      console.log("❌ No bang URL found for token:", bangToken);
      console.log("🔍 Available bang tokens (first 10):", Array.from(bangsMap.keys()).slice(0, 10));
      return null;
    }
  } else {
    console.log("❌ No bang pattern match found in:", query);
    return null;
  }
}
