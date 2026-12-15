# Are we FCP yet?

A static dashboard of every rfcbot [final comment period] (FCP) across rust-lang,
rebuilt from rfcbot's GitHub comments every hour.

Not an official Rust project site.

[final comment period]: https://rust-lang.zulipchat.com/#narrow/channel/122651-general/topic/FCP.20vs.20FCP.20vs.20FCP/with/639390075

## Features

- **Overview**: live FCPs and what each is waiting on.
- **Teams, Concerns, People**: who holds what, open concerns, what each person could act on.
- **FCP pages**: the timeline of one proposal.
- **How FCPs go**: per-team speed and outcomes, and how they changed over the years.
- **Atom feeds**: for the whole site, each team, and each person.
- **Data**: `dataset.json`, published with the site.
- Rust and crates.io themes, light and dark; works without JavaScript.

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
