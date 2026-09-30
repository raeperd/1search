# Local extensions

Place JavaScript ES modules with a `.mjs` extension in `~/Library/Application Support/1search/extensions/`. Start with [the GitHub example](../examples/extensions/github.mjs). Restart 1search after adding or changing an extension; files load when the first nonempty query starts the host. `ONESEARCH_USER_DATA` overrides the application-data root for development and tests.

```sh
mkdir -p "$HOME/Library/Application Support/1search/extensions"
cp examples/extensions/github.mjs "$HOME/Library/Application Support/1search/extensions/"
pnpm dev
```

Type `gh effect` to see the example result alongside the bundled web-search fallback. Enter opens the selected HTTP or HTTPS destination in your default browser. Arrow keys change selection; Escape hides the launcher. The existing `!gh`, `!ㄴ`, suffix bangs, and Korean shortcuts remain available.

## Contract

Export a default registration function. It receives an object with `registerSearchProvider({ id, search })`. A provider ID is a unique lowercase slug of up to 60 characters. `search(query, { signal })` returns an array or a promise of results. Each result contains `id`, `title`, `subtitle`, and `url` strings. Result IDs must be unique within that provider and at most 100 characters. Text fields are bounded to 4,096 characters. URLs must use HTTP or HTTPS without embedded credentials.

The contract's TypeScript types are in `packages/core/protocol.ts`. TypeScript extension authors compile their code to `.mjs`; the application does not transpile arbitrary TypeScript files at runtime. Dependencies resolve using ordinary Node module resolution from the extension file.

The host loads up to 19 local files in filename order, with at most 20 providers including bundled bangs. Later registrations appear first, keeping the bundled provider as a fallback. Each provider may return at most 50 results; the combined list is capped at 50. The core renders text results and opens destinations. Custom views, executable action callbacks, package installation, and live reloading are outside this initial contract.

## Lifetime and failures

Extensions run in one Electron utility process with Node access. They are trusted local code with your filesystem and network permissions. Process separation allows termination and recovery; it is not a permission sandbox.

Pass the supplied AbortSignal to cancellable work such as fetch. Queries have a 1.5-second provider budget. The main process terminates an unresponsive host after a 3-second request budget and starts another on the next query. Cancellation rejects late results even when extension code ignores the signal. A host that cannot acknowledge cancellation within 750 milliseconds is also terminated, including when the input is cleared or the launcher is dismissed. Termination allows 500 milliseconds before forcing exit. A crashed or CPU-blocked extension can interrupt the shared host's other providers, but the launcher window remains responsive.

Keep registration short and avoid background resources outside a query. Malformed modules and provider errors produce notices; internal exceptions are not exposed to the renderer. Quit terminates the owned worker. Remove an extension that repeatedly blocks startup or queries before retrying.
