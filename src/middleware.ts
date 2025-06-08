import { clerkMiddleware, createRouteMatcher } from "@clerk/astro/server";

const isProtectedRoute = createRouteMatcher(["/api(.*)"]);

export const onRequest = clerkMiddleware((auth, context) => {
  const { redirectToSignIn, userId } = auth();

  if (import.meta.env.DEV) {
    const sessionToken = context.cookies.get("__session")?.value;
    console.log(`session_token:\n${sessionToken}`);
  }

  if (!userId && isProtectedRoute(context.request)) {
    if (context.request.headers.get("Authorization")?.startsWith("Bearer ")) {
      return new Response("Unauthorized", { status: 401 });
    }
    return redirectToSignIn();
  }
});
