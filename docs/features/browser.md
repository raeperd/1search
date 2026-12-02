# Open in Browser

When the text you type looks like a web address, 1search shows one row, **Open in Browser**, with
the full address underneath. Enter opens it in your default browser.

| You type | It opens |
| --- | --- |
| `https://…` or `http://…` | the address as typed |
| `github.com`, `github.com/user/repo` | `https://` plus what you typed |
| `localhost`, `localhost:3000/path` | `http://` plus what you typed |

Text with a space, or a single word without a dot, is not an address and shows nothing. A bare
domain must end its host in letters, so `1.5` stays a number.

The feature is the bundled extension `app/extensions/browser/init.lua`.
