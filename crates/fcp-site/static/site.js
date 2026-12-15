// Search and filtering on top of pages that work without this script:
// the controls stay hidden unless it runs.
(() => {
  const root = document.documentElement.dataset.root || "";
  const go = (href) => {
    location.href = root + href;
  };

  // The site rebuilds hourly, and only after data collection succeeds,
  // so a page much older than that means the data has stopped updating.
  const built = Number(document.documentElement.dataset.built);
  const hours = Math.floor((Date.now() / 1000 - built) / 3600);
  const stale = document.querySelector(".stale");
  if (stale && hours >= 3) {
    const age = hours < 48 ? `${hours} hours` : `${Math.floor(hours / 24)} days`;
    stale.textContent = `Last rebuilt ${age} ago, though it should be hourly: this data may be out of date.`;
    stale.hidden = false;
  }

  // The look, kept like the color scheme; the default has no `data-style`.
  const pick = document.querySelector(".style-pick");
  if (pick) {
    const select = pick.querySelector("select");
    select.value = document.documentElement.dataset.style || "";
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

  // An explicit choice is kept in localStorage and set as `data-theme`;
  // without one, the stylesheet follows the system.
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

  // Clicking a column header sorts by it; clicking again reverses.
  // Cells sort by `data-sort` when present, else by their text,
  // as numbers when it reads as one, such as "1,823d".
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
  if (form) {
    fetch(root + "search.json")
      .then((response) => response.json())
      .then((index) => setUpFind(form, index))
      .catch(() => {});
  }

  function setUpFind(form, index) {
    const select = form.elements.team;
    const here = location.pathname.split("/").slice(-2).join("/");
    for (const team of index.teams) {
      select.add(new Option(team.name, team.href, false, team.href === here));
    }
    select.addEventListener("change", () => go(select.value));

    const input = form.elements.person;
    const list = document.getElementById("people");
    const hrefs = new Map();
    for (const person of index.people) {
      hrefs.set(person.login.toLowerCase(), person.href);
      hrefs.set(person.name.toLowerCase(), person.href);
      const option = document.createElement("option");
      option.value = person.login;
      if (person.name !== person.login) option.label = person.name;
      list.append(option);
    }
    const lookup = () => hrefs.get(input.value.trim().replace(/^@/, "").toLowerCase());
    input.addEventListener("input", () => input.setCustomValidity(""));
    // Picking from the suggestions fires `change` with an exact login.
    input.addEventListener("change", () => {
      const href = lookup();
      if (href) go(href);
    });
    form.addEventListener("submit", (event) => {
      event.preventDefault();
      const href = lookup();
      if (href) {
        go(href);
      } else {
        input.setCustomValidity("No one by that login or name has FCP activity.");
        input.reportValidity();
      }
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
