import type { APIRoute } from "astro";
import { handler } from "../../lib/api";

export const prerender = false;

export const ALL: APIRoute = async ({ request, locals }) => {
  const { userId } = locals.auth();
  const { response } = await handler.handle(request, {
    prefix: "/api",
    context: {
      userId: userId ?? "", // userId always exists because of clerk middleware
    },
  });
  return response ?? new Response("Not found", { status: 404 });
};
