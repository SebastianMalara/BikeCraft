import {bindMessage} from "./i18n.js";

// The download URL is pinned by the host to one verified artifact. Browsers
// disclose download requests to the page, not the contents of Downloads.
const requested = new Set();

function bindNativeProject(native, helpContainer) {
  const open = document.createElement("button");
  open.type = "button";
  open.id = native.id + "-solidcraft-web";
  bindMessage(open, "build.solidcraftWeb.open");
  native.after(open);

  const help = document.createElement("p");
  help.id = open.id + "-help";
  bindMessage(help, "build.solidcraftWeb.help");
  if (helpContainer === native.parentElement) helpContainer.append(help);
  else native.parentElement.after(help);
  open.setAttribute("aria-describedby", help.id);

  function sync() {
    open.hidden = help.hidden = native.hidden || !native.hasAttribute("href") || native.origin !== location.origin;
  }
  sync();
  new MutationObserver(sync).observe(native, {attributes: true, attributeFilter: ["href", "hidden"]});

  native.addEventListener("click", event => {
    if (event.defaultPrevented || !native.hasAttribute("href") || native.origin !== location.origin) return;
    requested.add(native.href);
    try {
      sessionStorage.setItem("bikecraft.solidcraftDownload:" + native.pathname, "1");
    } catch { /* Keep tracking this page when session storage is unavailable. */ }
  });
  open.addEventListener("click", () => {
    const url = native.href;
    if (!native.hasAttribute("href") || native.origin !== location.origin) return;
    let alreadyRequested = requested.has(url);
    try {
      alreadyRequested ||= sessionStorage.getItem("bikecraft.solidcraftDownload:" + native.pathname) === "1";
    } catch { /* The in-memory record is sufficient for this page. */ }
    if (!alreadyRequested) native.click();
    window.open("https://app.solidcraft.io/", "_blank", "noopener,noreferrer");
  });
}

bindNativeProject(document.getElementById("native"), document.getElementById("downloads"));
bindNativeProject(document.getElementById("beam-study-native"), document.getElementById("beam-study-downloads"));
