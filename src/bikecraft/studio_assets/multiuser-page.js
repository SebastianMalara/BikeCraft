import {copy, locale, request} from "./multiuser-text.js";

const get = id => document.getElementById(id);
const language = get("account-language");
const dialog = get("credential-dialog");
const value = get("credential-value");
const channel = typeof BroadcastChannel === "function" ? new BroadcastChannel("bikecraft-account") : null;
let account, users = [];

function translate() {
  document.documentElement.lang = language.value;
  document.title = "BikeCraft Studio · " + copy(language.value, "account");
  for (const element of document.querySelectorAll("[data-copy]")) {
    element.textContent = copy(language.value, element.dataset.copy);
  }
  renderUsers();
}

function message(key, error = false) {
  get("account-status").textContent = error || !key ? "" : copy(language.value, key);
  const alert = get("account-error");
  alert.hidden = !error;
  alert.textContent = error ? copy(language.value, key) : "";
  if (error) alert.focus();
}

async function action(work) {
  if (get("account-status").getAttribute("aria-busy") === "true") return;
  get("account-status").setAttribute("aria-busy", "true");
  message("");
  try { await work(); }
  catch (error) { message(error.copy || "unavailable", true); }
  finally { get("account-status").removeAttribute("aria-busy"); }
}

function credential() {
  return Array.from(crypto.getRandomValues(new Uint8Array(32)), number => number.toString(16).padStart(2, "0")).join("");
}

function showCredential(code) {
  value.value = code;
  dialog.showModal();
  value.select();
}

dialog.addEventListener("close", () => { value.value = ""; });

async function post(operation, body = {}) {
  return request("/api/account/" + operation, body, account?.username);
}

function leave(target) {
  channel?.postMessage("changed");
  location.replace(target);
}

function renderUsers() {
  get("account-users").replaceChildren(...users.map(user => {
    const row = document.createElement("li"), name = document.createElement("strong");
    name.textContent = user.username + (user.admin ? " · " + copy(language.value, "admin") : "");
    row.append(name);
    const enabled = document.createElement("button");
    enabled.type = "button";
    enabled.textContent = copy(language.value, user.enabled ? "disable" : "enable");
    enabled.setAttribute("aria-label", enabled.textContent + " " + user.username);
    enabled.disabled = user.username === account?.username;
    enabled.addEventListener("click", () => action(async () => {
      await post("enable", {username:user.username, enabled:!user.enabled});
      await refreshUsers();
      const replacement = [...get("account-users").querySelectorAll("button")]
        .find(button => button.getAttribute("aria-label") === copy(language.value, user.enabled ? "enable" : "disable") + " " + user.username);
      replacement?.focus();
      message("saved");
    }));
    const reset = document.createElement("button");
    reset.type = "button";
    reset.textContent = copy(language.value, "issueReset");
    reset.setAttribute("aria-label", reset.textContent + " " + user.username);
    reset.disabled = !user.enabled;
    reset.addEventListener("click", () => action(async () => {
      const code = credential();
      await post("issue-reset", {username:user.username, code});
      showCredential(code);
    }));
    row.append(enabled, reset);
    return row;
  }));
}

async function refreshUsers() {
  if (account?.admin) {
    ({users} = await post("users"));
    renderUsers();
  }
}

for (const form of document.querySelectorAll("[data-action]")) {
  form.addEventListener("submit", event => {
    event.preventDefault();
    action(async () => {
      const operation = form.dataset.action;
      const body = Object.fromEntries(new FormData(form));
      await post(operation, body);
      form.reset();
      if (operation === "login") leave("/");
      else if (operation === "logout" || operation === "password") leave("/account");
      else {
        if (operation === "reset") {
          form.closest("details").open = false;
          get("signed-out").querySelector("[name=username]").focus();
        }
        await refreshUsers();
        message("saved");
      }
    });
  });
}
get("token-generate").addEventListener("click", () => action(async () => {
  const token = credential();
  await post("token", {token});
  showCredential(token);
}));
get("token-revoke").addEventListener("click", () => action(async () => {
  await post("token", {token:null});
  message("saved");
}));

language.value = locale();
language.addEventListener("change", () => {
  try {
    localStorage.setItem("bikecraft:account-language", language.value);
    const key = "bikecraft:preferences:v1";
    localStorage.setItem(key, JSON.stringify({...JSON.parse(localStorage.getItem(key) || "{}"), ui_language:language.value}));
  } catch {}
  translate();
  message("");
});
translate();
if (location.hash === "#privacy") get("account-privacy").open = true;
addEventListener("pageshow", event => { if (event.persisted) location.reload(); });
channel?.addEventListener("message", () => location.reload());
action(async () => {
  try { account = await request("/api/account"); }
  catch (error) { if (error.status !== 401) throw error; }
  get("signed-out").hidden = Boolean(account);
  get("signed-in").hidden = !account;
  get("account-admin").hidden = !account?.admin;
  if (account) {
    get("account-identity").textContent = account.username;
    await refreshUsers();
  }
});
