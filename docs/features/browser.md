# Open in Browser

Type an address such as `example.org/docs` and 1search lists a single **Open in Browser** row whose
subtitle is the complete URL. Press Enter to load it in the default browser.

| Input | URL |
| --- | --- |
| starts with `https://` or `http://` | unchanged |
| a domain, optionally followed by a path: `example.org`, `example.org/docs` | `https://` + input |
| `localhost`, `localhost:8080/api` | `http://` + input |

Input containing a space, or a single word with no dot, is not treated as an address. A domain must
end in letters, so `1.5` is not one.

The extension lives in `app/extensions/browser/init.lua` and ships with the app.
