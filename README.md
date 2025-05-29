# 1search

A faster alternative to Kagi's bang redirects. This project provides quick access to all of Kagi's bangs without the overhead of going through Kagi's search page first.

## How It Works

1. The project fetches the latest bang definitions from Kagi during build time
2. When you use a bang (e.g., `1w cats`), it directly redirects you to the appropriate service (e.g., Wikipedia's search for "cats")
3. No intermediate redirects = faster searches!

## Development

### Prerequisites

- Node.js (v16 or higher recommended)
- pnpm

### Setup

1. Clone the repository:

```bash
git clone https://github.com/raeperd/1search.git
cd 1search
```

2. Install dependencies:

```bash
pnpm install
```

3. Run the development server:

```bash
pnpm dev
```

The development server will:

- Fetch the latest bangs from Kagi
- Generate the bangs data file in `src/data/bangs.js`
- Start the Astro development server

### Bang Pattern Support

**For Users:** The interface shows and recommends the `1` pattern (e.g., `1g search term`).

**For Developers:** The application supports both `1` and `!` patterns internally for compatibility:
- `1g search term` ✅ 
- `!g search term` ✅ (also works but not shown in UI)

This dual support ensures compatibility with users familiar with traditional DuckDuckGo-style `!` bangs while promoting the cleaner `1` pattern in the interface.

### Build

To build for production:

```bash
pnpm build
```

The build process:

1. Fetches fresh bang definitions from [kagisearch/bangs](https://github.com/kagisearch/bangs)
2. Generates the bangs data file
3. Builds the static site

## Commands

| Command        | Action                                       |
| :------------- | :------------------------------------------- |
| `pnpm install` | Installs dependencies                        |
| `pnpm dev`     | Starts local dev server at `localhost:4321`  |
| `pnpm build`   | Build your production site to `./dist/`      |
| `pnpm preview` | Preview your build locally, before deploying |

## Usage

Add the following URL as a custom search engine in your browser:

## Available Bangs

This implementation includes the following bangs:

- `1g` - Google Search
- `1gi` - Google Images
- `1w` - Wikipedia
- `1yt` - YouTube
- `1gh` - GitHub Search
- `1ghr` - GitHub Repository
- `1r` - Reddit
- `1a` - Amazon
- `1maps` - Google Maps
- `1npm` - npm
- `1so` - Stack Overflow
- `1twitter` or `1x` - Twitter/X
- `1ddg` - DuckDuckGo

## License

MIT

```sh
pnpm create astro@latest -- --template minimal
```

[![Open in StackBlitz](https://developer.stackblitz.com/img/open_in_stackblitz.svg)](https://stackblitz.com/github/withastro/astro/tree/latest/examples/minimal)
[![Open with CodeSandbox](https://assets.codesandbox.io/github/button-edit-lime.svg)](https://codesandbox.io/p/sandbox/github/withastro/astro/tree/latest/examples/minimal)
[![Open in GitHub Codespaces](https://github.com/codespaces/badge.svg)](https://codespaces.new/withastro/astro?devcontainer_path=.devcontainer/minimal/devcontainer.json)

> 🧑‍🚀 **Seasoned astronaut?** Delete this file. Have fun!

## 🚀 Project Structure

Inside of your Astro project, you'll see the following folders and files:

```text
/
├── public/
├── src/
│   └── pages/
│       └── index.astro
└── package.json
```

Astro looks for `.astro` or `.md` files in the `src/pages/` directory. Each page is exposed as a route based on its file name.

There's nothing special about `src/components/`, but that's where we like to put any Astro/React/Vue/Svelte/Preact components.

Any static assets, like images, can be placed in the `public/` directory.

## 🧞 Commands

All commands are run from the root of the project, from a terminal:

| Command                | Action                                           |
| :--------------------- | :----------------------------------------------- |
| `pnpm install`         | Installs dependencies                            |
| `pnpm dev`             | Starts local dev server at `localhost:4321`      |
| `pnpm build`           | Build your production site to `./dist/`          |
| `pnpm preview`         | Preview your build locally, before deploying     |
| `pnpm astro ...`       | Run CLI commands like `astro add`, `astro check` |
| `pnpm astro -- --help` | Get help using the Astro CLI                     |

## 👀 Want to learn more?

Feel free to check [our documentation](https://docs.astro.build) or jump into our [Discord server](https://astro.build/chat).
