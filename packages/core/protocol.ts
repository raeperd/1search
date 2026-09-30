import { Schema } from "effect";

const Text = Schema.String.check(Schema.isMaxLength(4096));
const Id = Schema.String.check(Schema.isMinLength(1), Schema.isMaxLength(200));
export const Result = Schema.Struct({ id: Id, title: Text, subtitle: Text, url: Text });
export type Result = typeof Result.Type;
export const Query = Schema.Struct({ requestId: Schema.Int, text: Text });
export const Selection = Schema.Struct({ requestId: Schema.Int, id: Id });
export const Reply = Schema.Struct({
  requestId: Schema.Int,
  results: Schema.Array(Result).check(Schema.isMaxLength(50)),
  warnings: Schema.Array(Text).check(Schema.isMaxLength(50)),
});
export type Reply = typeof Reply.Type;
export const HostMessage = Schema.Union([
  Schema.Struct({ type: Schema.Literal("query"), query: Query }),
  Schema.Struct({ type: Schema.Literal("cancel"), requestId: Schema.Int }),
]);

export type ExtensionAPI = {
  registerSearchProvider(provider: {
    id: string;
    search(
      query: string,
      context: { signal: AbortSignal },
    ): Promise<ReadonlyArray<Result>> | ReadonlyArray<Result>;
  }): void;
};

export function isWebURL(value: string): boolean {
  try {
    const url = new URL(value);
    return (
      (url.protocol === "https:" || url.protocol === "http:") && !url.username && !url.password
    );
  } catch {
    return false;
  }
}
