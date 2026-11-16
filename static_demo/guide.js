/* Progressive enhancement for the static user guide.
 *
 * The page is fully readable and navigable without this file. When JavaScript
 * is available it highlights the section currently in view in the index and
 * closes the mobile index after a jump. It does not use storage, cookies,
 * network requests or third-party code. */
(() => {
  "use strict";

  const links = Array.from(document.querySelectorAll('#indice a[href^="#"], .toc-mobile a[href^="#"]'));
  const linksById = new Map();
  for (const link of links) {
    const id = decodeURIComponent(link.hash.slice(1));
    if (!linksById.has(id)) linksById.set(id, []);
    linksById.get(id).push(link);
  }

  const sections = Array.from(document.querySelectorAll("main section[id]"))
    .filter((section) => linksById.has(section.id));
  if (!sections.length) return;

  let frame = 0;

  function update() {
    frame = 0;
    const offset = Math.min(160, window.innerHeight * 0.2);
    let current = sections[0].id;
    for (const section of sections) {
      // Anchor scrolling rounds fractional CSS pixels; include that rounding at the boundary.
      if (section.getBoundingClientRect().top <= offset + 1) current = section.id;
    }
    // At the very bottom the last section is the useful location even when its
    // heading is above the offset, for example after a short final section.
    const bottom = window.innerHeight + window.scrollY >= document.documentElement.scrollHeight - 4;
    if (bottom) current = sections[sections.length - 1].id;

    for (const [id, items] of linksById) {
      for (const link of items) {
        if (id === current) link.setAttribute("aria-current", "location");
        else link.removeAttribute("aria-current");
      }
    }
  }

  function schedule() {
    if (!frame) frame = requestAnimationFrame(update);
  }

  window.addEventListener("scroll", schedule, { passive: true });
  window.addEventListener("resize", schedule);
  window.addEventListener("hashchange", schedule);
  update();

  const mobileIndex = document.querySelector(".toc-mobile");
  if (mobileIndex) {
    mobileIndex.addEventListener("click", (event) => {
      if (event.target.closest("a")) mobileIndex.open = false;
    });
  }
})();
