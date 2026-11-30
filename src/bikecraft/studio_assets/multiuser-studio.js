import {copy, errorKey} from "./multiuser-text.js";

export function connectWorkspace({api, language, currentProfile, applyProfile, leave}) {
  const local = key => copy(language(), key);
  const channel = typeof BroadcastChannel === "function" ? new BroadcastChannel("bikecraft-account") : null;
  const account = document.createElement("a");
  account.href = "/account";
  account.id = "studio-account";
  const partsLabels = [
    ["inspector.libraryHelp", "partsHelp"], ["library.intro", "partsIntro"],
  ].map(([original, key]) => {
    const node = document.querySelector(`[data-l10n="${original}"]`);
    node.removeAttribute("data-l10n");
    return [node, key];
  });
  function refreshLabels() {
    account.textContent = local("account");
    for (const [node, key] of partsLabels) node.textContent = local(key);
  }
  refreshLabels();
  account.addEventListener("click", event => { if (!leave()) event.preventDefault(); });
  document.querySelector(".topbar-tools").append(account);
  channel?.addEventListener("message", () => location.replace("/account"));
  addEventListener("pageshow", event => { if (event.persisted) location.reload(); });

  function button(key, action) {
    const control = document.createElement("button");
    control.type = "button";
    control.textContent = local(key);
    control.addEventListener("click", action);
    return control;
  }

  const profile = document.createElement("div");
  profile.className = "actions";
  const status = document.createElement("p");
  status.setAttribute("role", "status");
  function profileAction(key, operation) {
    return button(key, async () => {
      const control = document.activeElement;
      for (const button of profile.querySelectorAll("button")) button.disabled = true;
      status.textContent = "";
      try { status.textContent = local(await operation()); }
      catch (error) { status.textContent = local(errorKey(error.code) || "unavailable"); }
      finally {
        for (const button of profile.querySelectorAll("button")) button.disabled = false;
        control?.focus();
      }
    });
  }
  profile.append(
    profileAction("profileSave", async () => {
      const current = currentProfile();
      if (!current) return "profileEmpty";
      await api("/api/tenant/profile", {update:current});
      return "saved";
    }),
    profileAction("profileLoad", async () => {
      const {profile} = await api("/api/tenant/profile", {});
      if (!profile) return "profileEmpty";
      return await applyProfile(profile) ? "saved" : "invalid";
    }),
    profileAction("profileClear", async () => {
      await api("/api/tenant/profile", {update:null});
      return "saved";
    }),
    status,
  );
  document.querySelector("#rider-profile").after(profile);
  const profileKeys = ["profileSave", "profileLoad", "profileClear"];

  async function sharing(entry, opener) {
    const modal = document.createElement("dialog");
    modal.id = "account-sharing-dialog";
    modal.setAttribute("aria-label", local("share"));
    const heading = document.createElement("h2");
    heading.textContent = local("share") + " · " + entry.name;
    const notice = document.createElement("p");
    notice.textContent = local("shareHistory");
    const list = document.createElement("ul");
    const form = document.createElement("form");
    const fields = document.createElement("fieldset");
    const member = document.createElement("input");
    member.required = true;
    member.maxLength = 32;
    member.autocomplete = "off";
    member.pattern = "[A-Za-z0-9][A-Za-z0-9_.\\-]{2,31}";
    const roles = document.createElement("select");
    for (const role of ["read", "edit", "remove"]) roles.add(new Option(local(role), role));
    const label = document.createElement("label");
    label.append(local("username"), member);
    roles.setAttribute("aria-label", local("grant"));
    const update = document.createElement("button");
    update.textContent = local("grant");
    fields.append(label, roles, update);
    form.append(fields);
    const feedback = document.createElement("p");
    feedback.setAttribute("role", "status");
    const close = button("close", () => modal.close());
    modal.append(heading, notice, list, form, feedback, close);
    modal.addEventListener("close", () => { modal.remove(); opener.focus(); }, {once:true});
    function render(grants) {
      list.replaceChildren(...grants.map(grant => {
        const item = document.createElement("li");
        const edit = document.createElement("button");
        edit.type = "button";
        edit.textContent = grant.username + " · " + local(grant.role);
        edit.addEventListener("click", () => {
          member.value = grant.username;
          roles.value = grant.role;
          roles.focus();
        });
        item.append(edit);
        return item;
      }));
    }
    const route = "/api/archive/sharing";
    const revision = entry.revision;
    render((await api(route, {revision})).grants);
    document.body.append(modal);
    modal.showModal();
    member.focus();
    form.addEventListener("submit", async event => {
      event.preventDefault();
      fields.disabled = true;
      try {
        const {grants} = await api(route, {revision, username:member.value, role:roles.value});
        render(grants);
        feedback.textContent = local("saved");
      } catch (error) { feedback.textContent = error.message; }
      finally { fields.disabled = false; if (modal.open) member.focus(); }
    });
  }

  return {
    local, sharing,
    refreshLanguage() {
      refreshLabels();
      [...profile.querySelectorAll("button")].forEach((control, index) => {
        control.textContent = local(profileKeys[index]);
      });
    },
  };
}

export {copy, errorKey};
