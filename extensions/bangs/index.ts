import type { ExtensionAPI } from "../../packages/core/protocol";
import { redirectURLFrom } from "./search";

export default function register(api: ExtensionAPI) {
  api.registerSearchProvider({
    id: "bangs",
    search(query) {
      const url = redirectURLFrom(query);
      return url ? [{ id: "search", title: `Search ${query.trim()}`, subtitle: url, url }] : [];
    },
  });
}
