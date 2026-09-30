# 1search

A macOS launcher built with Electron, Svelte, TypeScript, and Effect.

Use Node.js 24 and the pnpm version pinned in package.json:

```sh
pnpm install --frozen-lockfile
pnpm dev
```

Press Control+Alt+Space to toggle the launcher. Escape hides it; the application menu's Quit command exits it. Set `ONESEARCH_SHORTCUT` before starting to select another Electron accelerator. The shell currently displays an empty search state; providers arrive in the next stack layer.

```sh
pnpm check
pnpm test
pnpm test:electron
```

The Electron acceptance test loads built assets from outside the repository, checks input focus and preload isolation, dismisses and reopens the window, and observes a clean exit. Tests use temporary user data. For step-through debugging, run `pnpm build && pnpm exec playwright test --debug`. Failure traces and screenshots live in `test-results/`.

Manual checks still required on the target Mac: physical global shortcut delivery, multiple monitors, fullscreen Spaces, and Korean input composition. Automated tests cover shortcut registration and the app's window/keyboard handlers but do not emulate macOS Spaces or a real IME session.

Effect owns application resources. The renderer uses Svelte state and narrow preload methods. See [the accepted plan](docs/launcher-plan.md) and repository-local skills under `.agents/skills`.

Technical guidance is adapted for 1search from [Pidex](https://github.com/raeperd/pidex/tree/ac4e27935b8d1b3d0edefe4f6bc1f28cb8540ca8/.agents/skills). The gh workflows come from the author's shared skills, with gh-stack guidance from [github/gh-stack](https://github.com/github/gh-stack).

`vercel.json` disables automatic deployments for the retired web application. GitHub Actions builds and tests the desktop workspace. Signing, installers, and automatic updates are outside this setup milestone.
