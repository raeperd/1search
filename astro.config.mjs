// @ts-check
import { defineConfig } from "astro/config";
import clerk from "@clerk/astro";
import tailwindcss from "@tailwindcss/vite";

import vercel from "@astrojs/vercel";

// https://astro.build/config
export default defineConfig({
  integrations: [clerk()],
  vite: {
    plugins: [tailwindcss()],
  },
  adapter: vercel(),
  prefetch: true,
});
