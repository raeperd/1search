// @ts-check
import tailwindcss from "@tailwindcss/vite";
import { defineConfig } from "astro/config";

// Served by Vercel at https://www.1search.app.
export default defineConfig({
  site: "https://www.1search.app",
  vite: { plugins: [tailwindcss()] },
});
