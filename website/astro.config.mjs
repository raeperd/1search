// @ts-check
import tailwindcss from "@tailwindcss/vite";
import { defineConfig } from "astro/config";

// Served by GitHub Pages at https://raeperd.github.io/1search/.
export default defineConfig({
  site: "https://raeperd.github.io",
  base: "/1search",
  vite: { plugins: [tailwindcss()] },
});
