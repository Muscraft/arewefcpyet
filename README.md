# Are we FCP yet?

A static dashboard of every rfcbot final comment period (FCP) across rust-lang,
rebuilt from rfcbot's GitHub comments every hour.

Not an official Rust project site.

## Features

- **Overview**: live FCPs, by what each is waiting on:
  sign-offs, concerns, the 10-day clock, or follow-up after it ends.
- **Teams**: who holds what, recent decisions and full history per team,
  including teams the team API no longer lists.
- **Concerns**: every open concern, filterable by team.
- **People**: what each person could act on: sign-offs, concerns, own proposals.
- **FCP pages**: the timeline of one proposal, with sign-offs and concerns.
- **Atom feeds**: `feed.xml` for the whole site, `teams/<label>.xml` per team.
- **Data**: `dataset.json` and the ingest warnings, published with the site.
- **About**: how the data is derived, and its known gaps.
- Sortable tables, team and person search, a staleness banner.
- Rust and crates.io themes, light and dark; pages work without JavaScript.

## How it works

1. `fcp-collect` snapshots FCP issues from GitHub and teams from the team API
   onto the `data` branch, hourly.
2. `fcp-site` rebuilds the dataset from those snapshots and renders the site to GitHub Pages.

```sh
GITHUB_TOKEN=... cargo run -p fcp-collect -- --data data fetch
cargo run -p fcp-site -- --data data --out site --base-url http://localhost:8000/
```

## License

arewefcpyet is primarily distributed under the terms of both the MIT license
and the Apache License (Version 2.0).

See [LICENSE-APACHE](LICENSE-APACHE) and [LICENSE-MIT](LICENSE-MIT) for details.

### Third party content

The site serves Fira Sans, Fira Mono and Alfa Slab One,
licensed under the SIL Open Font License, Version 1.1.
See [OFL.txt](crates/fcp-site/static/fonts/OFL.txt) for details.

Ferris, by Karen Rustad Tölva, is dedicated to the public domain
([rustacean.net](https://rustacean.net/)).

The `data` branch quotes GitHub comments,
which remain their authors' and are not covered by the licenses above.
