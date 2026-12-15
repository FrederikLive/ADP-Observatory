(() => {
  "use strict";
  const search = document.getElementById("contract-search");
  const list = document.getElementById("contract-list");
  const empty = document.getElementById("contract-filter-empty");
  if (!search || !list || !empty) return;
  const items = Array.from(list.querySelectorAll(".filterable"));
  function applyFilter() {
    const query = search.value.trim().toLocaleLowerCase();
    let visible = 0;
    for (const item of items) {
      const matches = !query || (item.textContent || "").toLocaleLowerCase().includes(query);
      item.hidden = !matches;
      if (matches) visible++;
    }
    empty.hidden = visible > 0 || items.length === 0;
  }
  search.addEventListener("input", applyFilter);
})();

(() => {
  "use strict";
  const panel = document.getElementById("helpers");
  const status = document.getElementById("helper-copy-status");
  if (!panel || !status) return;
  for (const button of panel.querySelectorAll(".copy-request")) {
    button.addEventListener("click", async () => {
      const prompt = button.closest(".helper-action")?.querySelector(".helper-request");
      if (!prompt) return;
      const request = prompt.textContent || "";
      try {
        if (!navigator.clipboard || !navigator.clipboard.writeText) {
          throw new Error("Clipboard unavailable");
        }
        await navigator.clipboard.writeText(request);
        status.textContent = "Copied request. Paste it into your coding agent; nothing has been executed.";
      } catch {
        // Locally opened reports and restricted browsers may refuse clipboard access.
        const selection = window.getSelection();
        if (selection) {
          const range = document.createRange();
          range.selectNodeContents(prompt);
          selection.removeAllRanges();
          selection.addRange(range);
        }
        status.textContent = "Automatic copy unavailable. Copy the visible request manually.";
      }
    });
  }
})();
