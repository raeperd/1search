export default function register(api) {
  api.registerSearchProvider({
    id: "github",
    search(query) {
      if (!query.startsWith("gh ")) return [];
      const term = query.slice(3).trim();
      if (!term) return [];
      return [
        {
          id: "repositories",
          title: `Search GitHub for ${term}`,
          subtitle: "GitHub repositories",
          url: `https://github.com/search?type=repositories&q=${encodeURIComponent(term)}`,
        },
      ];
    },
  });
}
