import { it, expect } from "@effect/vitest";
import { Effect } from "effect";
import { createRegistry } from "./registry";

it.effect("queries a registered provider and namespaces result identity", () =>
  Effect.gen(function* () {
    const registry = createRegistry();
    registry.registerSearchProvider({
      id: "example",
      search: async (query) => [
        { id: "home", title: query, subtitle: "Example", url: "https://example.com/" },
      ],
    });
    const reply = yield* registry.search("hello");
    expect(reply.results).toEqual([
      { id: "example:home", title: "hello", subtitle: "Example", url: "https://example.com/" },
    ]);
    expect(reply.warnings).toEqual([]);
  }),
);

it.effect("keeps valid results when another provider returns an unsafe destination", () =>
  Effect.gen(function* () {
    const registry = createRegistry();
    registry.registerSearchProvider({
      id: "valid",
      search: () => [{ id: "home", title: "Good", subtitle: "", url: "https://example.com/" }],
    });
    registry.registerSearchProvider({
      id: "unsafe",
      search: () => [{ id: "run", title: "Bad", subtitle: "", url: "file:///etc/passwd" }],
    });
    const reply = yield* registry.search("hello");
    expect(reply.results.map((r) => r.title)).toEqual(["Good"]);
    expect(reply.warnings).toEqual(["unsafe failed or timed out"]);
  }),
);

it.effect("isolates thrown provider errors and rejects duplicate result identities", () =>
  Effect.gen(function* () {
    const registry = createRegistry();
    registry.registerSearchProvider({
      id: "throws",
      search: () => {
        throw new Error("private diagnostic");
      },
    });
    registry.registerSearchProvider({
      id: "duplicate",
      search: () => [
        { id: "same", title: "One", subtitle: "", url: "https://example.com/one" },
        { id: "same", title: "Two", subtitle: "", url: "https://example.com/two" },
      ],
    });
    const reply = yield* registry.search("hello");
    expect(reply.results).toEqual([]);
    expect(reply.warnings).toEqual(["duplicate failed or timed out", "throws failed or timed out"]);
  }),
);
