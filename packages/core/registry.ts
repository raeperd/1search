import { Effect, Schema } from "effect";
import { type ExtensionAPI, Result, isWebURL } from "./protocol";

export function createRegistry() {
  const providers: Array<Parameters<ExtensionAPI["registerSearchProvider"]>[0]> = [];
  const registerSearchProvider: ExtensionAPI["registerSearchProvider"] = (provider) => {
    if (
      !/^[a-z0-9-]{1,60}$/.test(provider.id) ||
      providers.some((item) => item.id === provider.id)
    ) {
      throw new Error("Provider IDs must be unique lowercase slugs");
    }
    if (providers.length >= 20) throw new Error("At most 20 providers can be registered");
    providers.unshift(provider);
  };
  const search = Effect.fn(function* (query: string) {
    if (!query.trim()) return { results: [], warnings: [] };
    const replies = yield* Effect.forEach(
      providers,
      (provider) =>
        Effect.tryPromise({
          try: async (signal) => provider.search(query, { signal }),
          catch: () => new ProviderError({ message: `${provider.id} failed` }),
        }).pipe(
          Effect.flatMap(
            Schema.decodeUnknownEffect(Schema.Array(Result).check(Schema.isMaxLength(50))),
          ),
          Effect.flatMap((results) => {
            if (
              results.some((result) => !isWebURL(result.url) || result.id.length > 100) ||
              new Set(results.map((r) => r.id)).size !== results.length
            ) {
              return Effect.fail(
                new ProviderError({ message: `${provider.id} returned invalid results` }),
              );
            }
            return Effect.succeed({
              results: results.map((r) => ({ ...r, id: `${provider.id}:${r.id}` })),
              warnings: Array<string>(),
            });
          }),
          Effect.timeout(1500),
          Effect.catch(() =>
            Effect.succeed({ results: [], warnings: [`${provider.id} failed or timed out`] }),
          ),
        ),
      { concurrency: "unbounded" },
    );
    return {
      results: replies.flatMap((r) => r.results).slice(0, 50),
      warnings: replies.flatMap((r) => r.warnings),
    };
  });
  return { registerSearchProvider, search };
}

class ProviderError extends Schema.TaggedError<ProviderError>()("ProviderError", {
  message: Schema.String,
}) {}
