# 1search

1search is becoming an extensible macOS launcher built with Electron, Svelte, TypeScript, and Effect. This foundation preserves the original bang-search parser and 13,368 search destinations, including custom Korean shortcuts.

Use Node.js 24 and the pnpm version pinned in package.json:

```sh
pnpm install --frozen-lockfile
pnpm check
pnpm test
```

The desktop shell and extension host arrive in the next two stacked PRs. See [the accepted plan](docs/launcher-plan.md) for scope and verification.

Repository-local skills live under `.agents/skills`. The technical guidance is adapted for 1search from [Pidex](https://github.com/raeperd/pidex/tree/ac4e27935b8d1b3d0edefe4f6bc1f28cb8540ca8/.agents/skills); the gh workflows come from the author's shared skills, with gh-stack guidance from [github/gh-stack](https://github.com/github/gh-stack).

`vercel.json` disables automatic deployments for the retired web application. The desktop workspace is built and tested by GitHub Actions.
