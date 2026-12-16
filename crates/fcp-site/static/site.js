// Pages work without this script; its controls stay hidden unless it runs.
(() => {
  const root = document.documentElement.dataset.root || "";
  const go = (href) => {
    location.href = root + href;
  };

  // Pages rebuild hourly, only after collection succeeds.
  const built = Number(document.documentElement.dataset.built);
  const hours = Math.floor((Date.now() / 1000 - built) / 3600);
  const stale = document.querySelector(".stale");
  if (stale && hours >= 3) {
    const age = hours < 48 ? `${hours} hours` : `${Math.floor(hours / 24)} days`;
    stale.textContent = `Last rebuilt ${age} ago, though it should be hourly: this data may be out of date.`;
    stale.hidden = false;
  }

  const pick = document.querySelector(".style-pick");
  if (pick) {
    const select = pick.querySelector("select");
    select.value = document.documentElement.dataset.style || "";
    if (select.selectedIndex < 0) select.value = "";
    select.addEventListener("change", () => {
      const style = select.value;
      try {
        if (style) localStorage.setItem("style", style);
        else localStorage.removeItem("style");
      } catch {}
      if (style) document.documentElement.dataset.style = style;
      else delete document.documentElement.dataset.style;
    });
    pick.hidden = false;
  }

  const toggle = document.querySelector("button.theme");
  if (toggle) {
    const html = document.documentElement;
    const system = matchMedia("(prefers-color-scheme: dark)");
    const dark = () => (html.dataset.theme || (system.matches ? "dark" : "light")) === "dark";
    const show = () => toggle.setAttribute("aria-pressed", dark());
    toggle.addEventListener("click", () => {
      const next = dark() ? "light" : "dark";
      // Choosing what the system already wants goes back to following it.
      const follow = next === (system.matches ? "dark" : "light");
      try {
        if (follow) localStorage.removeItem("theme");
        else localStorage.setItem("theme", next);
      } catch {}
      if (follow) delete html.dataset.theme;
      else html.dataset.theme = next;
      show();
    });
    system.addEventListener("change", show);
    show();
    toggle.hidden = false;
  }

  // Cells sort by `data-sort` if set, else by text; "1,823d" sorts as a number.
  const sortKey = (cell) => {
    const text = (cell?.dataset.sort ?? cell?.textContent ?? "").trim();
    return text === "—" ? "" : text;
  };
  const asNumber = (s) => (/^-?[\d,]+(\.\d+)?d?$/.test(s) ? Number(s.replace(/[,d]/g, "")) : null);
  for (const table of document.querySelectorAll("table.t")) {
    const body = table.tBodies[0];
    const head = table.tHead?.rows[0];
    if (!body || !head || body.rows.length < 2) continue;
    [...head.cells].forEach((th, i) => {
      if (th.hasAttribute("data-nosort")) return;
      const button = document.createElement("button");
      button.type = "button";
      button.className = "sort";
      button.append(...th.childNodes);
      th.append(button);
      button.addEventListener("click", () => {
        const up = th.getAttribute("aria-sort") !== "ascending";
        for (const cell of head.cells) cell.removeAttribute("aria-sort");
        th.setAttribute("aria-sort", up ? "ascending" : "descending");
        const rows = [...body.rows].sort((a, b) => {
          const x = sortKey(a.cells[i]);
          const y = sortKey(b.cells[i]);
          // Blanks go last either way.
          if (x === "" || y === "") return (x === "") - (y === "");
          const [nx, ny] = [asNumber(x), asNumber(y)];
          const order = nx !== null && ny !== null ? nx - ny : x.localeCompare(y, undefined, { numeric: true });
          return up ? order : -order;
        });
        body.append(...rows);
      });
    });
  }

  const form = document.querySelector("form.find");
  if (form) setUpFind(form);

  function setUpFind(form) {
    const input = form.elements.q;
    const list = form.querySelector('[role="listbox"]');
    const LIMITS = { fcps: 6, people: 3, teams: 3 };
    let index;
    let results = [];
    let active = -1;

    // Fetched on first use, so pages that never search never download it.
    const load = () => {
      index ??= fetch(root + "search.json").then((response) => response.json());
      return index;
    };

    // `4032`, `#4032`, `rfcs#4032`, `rust-lang/rfcs#4032` or a GitHub URL.
    const parseRef = (q) => {
      const url = q.match(/github\.com\/([^/\s]+\/[^/\s]+)\/(?:issues|pull)\/(\d+)/);
      if (url) return { repo: url[1].toLowerCase(), number: url[2] };
      const ref = q.match(/^(?:([\w.-]+(?:\/[\w.-]+)?)#)?#?(\d+)$/);
      if (!ref) return null;
      return { repo: ref[1]?.toLowerCase(), number: ref[2] };
    };
    const refMatches = (fcp, ref) => {
      const [repo, number] = fcp.ref.toLowerCase().split("#");
      if (number !== ref.number) return false;
      if (!ref.repo) return true;
      return ref.repo.includes("/") ? repo === ref.repo : repo.endsWith("/" + ref.repo);
    };

    const search = (data, raw) => {
      const q = raw.trim();
      if (!q) return [];
      const ref = parseRef(q);
      if (ref) {
        const fcps = data.fcps.filter((f) => refMatches(f, ref)).slice(0, LIMITS.fcps);
        if (fcps.length === 0) {
          const what = ref.repo ? `${ref.repo}#${ref.number}` : `#${ref.number}`;
          return [{ kind: "none", text: `No FCP on ${what}` }];
        }
        return fcps.map((f) => ({ kind: "fcps", item: f }));
      }
      const words = q.replace(/^@/, "").toLowerCase().split(/\s+/);
      const has = (...fields) => {
        const text = fields.join(" ").toLowerCase();
        return words.every((w) => text.includes(w));
      };
      const term = words.join(" ");
      const pick = (kind, items, fields, exact = () => false) =>
        items
          .filter((x) => has(...fields(x)))
          .sort((a, b) => exact(b) - exact(a))
          .slice(0, LIMITS[kind])
          .map((item) => ({ kind, item }));
      // Teams and people are few and exact, so they go above the many FCP titles.
      return [
        ...pick(
          "teams",
          data.teams,
          (t) => [t.name, t.href],
          (t) => t.name.toLowerCase() === term || t.href.toLowerCase().endsWith(`/t-${term}.html`),
        ),
        ...pick(
          "people",
          data.people,
          (p) => [p.login, p.name],
          (p) => p.login.toLowerCase() === term || p.name.toLowerCase() === term,
        ),
        ...pick("fcps", data.fcps, (f) => [f.title, f.short]),
      ];
    };

    const HEADINGS = { fcps: "FCPs", people: "People", teams: "Teams" };
    const render = () => {
      list.replaceChildren();
      let kind;
      results.forEach((r, i) => {
        if (r.kind === "none") {
          const li = document.createElement("li");
          li.className = "none";
          li.textContent = r.text;
          list.append(li);
          return;
        }
        if (r.kind !== kind) {
          kind = r.kind;
          const heading = document.createElement("li");
          heading.className = "group";
          heading.setAttribute("role", "presentation");
          heading.textContent = HEADINGS[kind];
          list.append(heading);
        }
        const li = document.createElement("li");
        li.id = "find-result-" + i;
        li.setAttribute("role", "option");
        li.setAttribute("aria-selected", String(i === active));
        const main = document.createElement("span");
        main.className = "main";
        const sub = document.createElement("span");
        sub.className = "sub";
        if (r.kind === "fcps") {
          main.textContent = r.item.title;
          const chip = document.createElement("span");
          chip.className = "chip " + r.item.chip;
          chip.textContent = r.item.status;
          main.append(" ", chip);
          sub.textContent = `${r.item.short} · ${r.item.teams}`;
        } else if (r.kind === "people") {
          main.textContent = r.item.name;
          sub.textContent = r.item.name === r.item.login ? "" : r.item.login;
        } else {
          main.textContent = r.item.name;
        }
        li.append(main, sub);
        li.addEventListener("pointerdown", (event) => event.preventDefault());
        li.addEventListener("click", () => go(r.item.href));
        list.append(li);
      });
      const open = results.length > 0;
      list.hidden = !open;
      input.setAttribute("aria-expanded", String(open));
      const current = document.getElementById("find-result-" + active);
      if (current) {
        input.setAttribute("aria-activedescendant", current.id);
        current.scrollIntoView({ block: "nearest" });
      } else {
        input.removeAttribute("aria-activedescendant");
      }
    };

    const update = async () => {
      const data = await load();
      results = search(data, input.value);
      active = results.findIndex((r) => r.kind !== "none");
      render();
    };
    const close = () => {
      results = [];
      active = -1;
      render();
    };

    input.addEventListener("focus", () => load().catch(() => {}));
    input.addEventListener("input", () => update().catch(() => {}));
    input.addEventListener("blur", close);
    input.addEventListener("keydown", (event) => {
      const choices = results.map((r, i) => (r.kind === "none" ? -1 : i)).filter((i) => i >= 0);
      if (event.key === "ArrowDown" || event.key === "ArrowUp") {
        if (choices.length === 0) return;
        event.preventDefault();
        const at = choices.indexOf(active);
        const step = event.key === "ArrowDown" ? 1 : -1;
        active = choices[(at + step + choices.length) % choices.length];
        render();
      } else if (event.key === "Escape") {
        if (results.length > 0) {
          event.preventDefault();
          close();
        }
      }
    });
    form.addEventListener("submit", (event) => {
      event.preventDefault();
      const chosen = results[active];
      if (chosen && chosen.kind !== "none") go(chosen.item.href);
    });
    form.hidden = false;
  }

  const filters = document.querySelector(".filters");
  const table = document.querySelector("table[data-filterable]");
  if (filters && table) {
    const blockers = filters.querySelector("input[data-blockers]");
    let team = new URLSearchParams(location.hash.slice(1)).get("team") || "";
    // A team with no open concerns has no button; show everything instead.
    if (![...filters.querySelectorAll("button")].some((b) => b.dataset.team === team)) {
      team = "";
    }

    const apply = () => {
      for (const row of table.tBodies[0].rows) {
        const teams = row.dataset.teams.split(" ");
        row.hidden =
          (team !== "" && !teams.includes(team)) ||
          (blockers.checked && !("blocker" in row.dataset));
      }
      for (const button of filters.querySelectorAll("button")) {
        button.classList.toggle("on", button.dataset.team === team);
        button.setAttribute("aria-pressed", button.dataset.team === team);
      }
    };

    for (const button of filters.querySelectorAll("button")) {
      button.addEventListener("click", () => {
        team = button.dataset.team;
        history.replaceState(null, "", team ? "#team=" + team : location.pathname);
        apply();
      });
    }
    blockers.addEventListener("change", apply);
    filters.hidden = false;
    apply();
  }
})();
