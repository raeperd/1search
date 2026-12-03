// @ts-check
import tailwindcss from "@tailwindcss/vite";
import { defineConfig } from "astro/config";

// Vercel serves it at https://www.1search.app/ and sets VERCEL in its builds.
// GitHub Pages serves it at https://raeperd.github.io/1search/.
export default defineConfig({
  ...(process.env.VERCEL
    ? { site: "https://www.1search.app" }
    : { site: "https://raeperd.github.io", base: "/1search" }),
  vite: { plugins: [tailwindcss()] },
});
