import { build } from "esbuild";

await build({
  entryPoints: {
    main: "packages/desktop/main.ts",
    preload: "packages/desktop/preload.cts",
    "extension-host": "packages/desktop/extension-host.ts",
  },
  bundle: true,
  platform: "node",
  target: "node24",
  format: "cjs",
  outdir: "dist/desktop",
  outExtension: { ".js": ".cjs" },
  external: ["electron"],
  sourcemap: true,
});
