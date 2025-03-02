export interface Bang {
  t: string;
  u: string;
}

export const bangs: Bang[] = [
  { t: "g", u: "https://www.google.com/search?q={{{s}}}" },
  { t: "gi", u: "https://www.google.com/search?tbm=isch&q={{{s}}}" },
  { t: "w", u: "https://en.wikipedia.org/wiki/Special:Search?search={{{s}}}" },
  { t: "yt", u: "https://www.youtube.com/results?search_query={{{s}}}" },
  { t: "gh", u: "https://github.com/search?q={{{s}}}" },
  { t: "ghr", u: "https://github.com/{{{s}}}" },
  { t: "r", u: "https://www.reddit.com/search?q={{{s}}}" },
  { t: "a", u: "https://www.amazon.com/s?k={{{s}}}" },
  { t: "maps", u: "https://www.google.com/maps?q={{{s}}}" },
  { t: "npm", u: "https://www.npmjs.com/search?q={{{s}}}" },
  { t: "so", u: "https://stackoverflow.com/search?q={{{s}}}" },
  { t: "twitter", u: "https://twitter.com/search?q={{{s}}}" },
  { t: "x", u: "https://twitter.com/search?q={{{s}}}" },
  { t: "ddg", u: "https://duckduckgo.com/?q={{{s}}}" }
]; 