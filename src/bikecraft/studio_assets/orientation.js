export function bindOrientation(prompt) {
  // Recognize mobile browsers even when a mouse is the primary pointer. iPads
  // can advertise a Mac desktop user agent while still exposing touch points.
  const mobile = /Android|iPhone|iPad|iPod/i.test(navigator.userAgent) ||
    (navigator.platform === "MacIntel" && navigator.maxTouchPoints > 1);
  const portrait = matchMedia("(orientation: portrait)");
  const touch = matchMedia("(pointer: coarse)");
  function sync() {
    const blocked = portrait.matches && (mobile || touch.matches);
    if (blocked && !prompt.open) prompt.showModal();
    else if (!blocked && prompt.open) prompt.close();
  }
  prompt.addEventListener("cancel", event => event.preventDefault());
  prompt.addEventListener("keydown", event => {
    if (event.key === "Escape") event.stopPropagation();
  });
  portrait.addEventListener("change", sync);
  touch.addEventListener("change", sync);
  sync();
}
