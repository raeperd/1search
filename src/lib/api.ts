import { createORPCClient } from "@orpc/client";
import { oc, type ContractRouterClient } from "@orpc/contract";
import type { JsonifiedClient } from "@orpc/openapi-client";
import { OpenAPILink } from "@orpc/openapi-client/fetch";
import { OpenAPIHandler } from "@orpc/openapi/fetch";
import { implement } from "@orpc/server";
import { CORSPlugin } from "@orpc/server/plugins";
import { z } from "zod/v4";

const contract = oc.router({
  get: {
    bookmarks: oc
      .route({ method: "GET", path: "/users/{userId}/bookmarks" })
      .input(z.object({ userId: z.string().min(1) }))
      .output(z.array(z.object({ id: z.string(), name: z.string(), url: z.string() })))
      .errors({ FORBIDDEN: { message: "You are not allowed to access this resource." } }),
  },
});

const ctx = implement(contract).$context<{ userId: string }>();

const router = ctx.router({
  get: {
    bookmarks: ctx.get.bookmarks.handler(async ({ context, input, errors }) => {
      if (context.userId !== input.userId) {
        throw errors.FORBIDDEN();
      }
      return [
        // TODO: implement this with actual database
        { id: "1", name: "google", url: "https://www.google.com" },
        { id: "2", name: "GitHub", url: "https://github.com" },
        { id: "3", name: "Stack Overflow", url: "https://stackoverflow.com" },
        { id: "4", name: "MDN Web Docs", url: "https://developer.mozilla.org" },
        { id: "5", name: "TypeScript", url: "https://www.typescriptlang.org" },
      ];
    }),
  },
});

export const handler = new OpenAPIHandler(router, {
  plugins: [new CORSPlugin()],
});

const link = new OpenAPILink(contract, {
  url: () => {
    if (typeof window === "undefined") {
      throw new Error("OpenAPILink is not allowed on the server side.");
    }
    return `${window.location.origin}/api`;
  },
});

export const client: JsonifiedClient<ContractRouterClient<typeof contract>> = createORPCClient(link);
