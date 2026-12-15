// Search and filtering on top of pages that work without this script:
// the controls stay hidden unless it runs.
(() => {
  const root = document.documentElement.dataset.root || "";
  const go = (href) => {
    location.href = root + href;
  };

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
