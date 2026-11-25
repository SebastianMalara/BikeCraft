import {bindMessage, number, text} from "./i18n.js";

// Temporary study: waypoint indices refer to the current saved route order.
export function bindCableSteering({entry, dialog, unavailable, current, request, onCoreError}) {
  const get = id => dialog.querySelector("#cable-steering-" + id);
  const form = get("form"), points = get("points"), error = get("error");
  const status = get("status"), results = get("results"), run = get("run");
  const bottles = get("bottles");
  let ready = false, busy = false, generation = 0, snapshot = null, routes = [];
  const available = doc => (doc?.cables?.routes ?? []).some(route => route.waypoints.some(Array.isArray));
  const fingerprint = doc => JSON.stringify(doc);
  const syncEntry = () => {
    const hasPoints = available(current());
    entry.disabled = !ready || !hasPoints;
    unavailable.hidden = hasPoints;
    if (hasPoints) entry.removeAttribute("aria-describedby");
    else entry.setAttribute("aria-describedby", unavailable.id);
    run.disabled = busy || !ready;
  };
  function clear(message = "") {
    generation++;
    results.hidden = true;
    results.replaceChildren();
    status.textContent = message ? text(message) : "";
    error.hidden = true;
    error.textContent = "";
  }
  function fail(key, target) {
    error.textContent = text(key);
    error.hidden = false;
    (target ?? error).focus();
  }
  function setup() {
    routes = current()?.cables?.routes ?? [];
    points.replaceChildren();
    for (const route of routes) {
      const group = document.createElement("fieldset");
      const legend = document.createElement("legend");
      legend.textContent = text("cables.purpose." + route.purpose) + " · " + route.id;
      group.append(legend);
      route.waypoints.forEach((point, i) => {
        if (Array.isArray(point)) {
          const label = document.createElement("label");
          const check = document.createElement("input");
          check.type = "checkbox";
          check.dataset.route = route.id;
          check.dataset.index = String(i + 1);
          label.append(check, document.createTextNode(" " + text("cableStudy.point", {
            index:number(i + 1, 0), xyz:point.map(value => number(value, 1)).join(", "),
          })));
          group.append(label);
        } else {
          const fixed = document.createElement("p");
          fixed.textContent = text("cableStudy.fixed", {index:number(i + 1, 0), guide:point.guide,
            channel:number(point.channel ?? 1, 0)});
          group.append(fixed);
        }
      });
      points.append(group);
    }
  }
  function bottleRows(clearances) {
    const list = document.createElement("ul");
    for (const [id, row] of Object.entries(clearances)) {
      const item = document.createElement("li");
      item.textContent = text("cableStudy.bottleRow", {
        id, status:text("cableStudy.bottle." + row.status),
        lower:number(row.lower_mm, 2), upper:number(row.upper_mm, 2),
      });
      list.append(item);
    }
    return list;
  }
  function boundsText(key, bounds) {
    return text(key, {min:bounds.min.map(v => number(v, 1)).join(", "),
      max:bounds.max.map(v => number(v, 1)).join(", ")});
  }
  function render(report) {
    results.replaceChildren();
    const spacing = document.createElement("p");
    spacing.textContent = text("cableStudy.actualStep", {step:number(report.step_deg, 2)});
    results.append(spacing);
    for (const route of report.routes) {
      const detail = document.createElement("details");
      const summary = document.createElement("summary");
      summary.textContent = text("cableStudy.summary", {id:route.id,
        feasible:number(route.feasible_pose_count, 0), failed:number(route.failed_pose_count, 0)});
      const checked = route.poses.filter(pose => pose.bottle_clearances);
      const pairs = checked.flatMap(pose => Object.values(pose.bottle_clearances));
      if (pairs.length) {
        summary.textContent += " · " + text("cableStudy.bottleSummary", {
          overlaps:number(pairs.filter(row => row.status === "overlap").length, 0),
          unknown:number(pairs.filter(row => row.status === "indeterminate").length, 0),
        });
      }
      detail.append(summary);
      if (checked.length && !pairs.length) {
        const none = document.createElement("p");
        none.textContent = text("cableStudy.noBottles");
        detail.append(none);
      }
      const bounds = document.createElement("p");
      bounds.textContent = route.sampled_envelope_mm
        ? boundsText("cableStudy.bounds", route.sampled_envelope_mm) : text("cableStudy.noBounds");
      detail.append(bounds);
      if (route.continuous_outer_envelope_mm) {
        const outer = document.createElement("p");
        const envelope = route.continuous_outer_envelope_mm;
        outer.textContent = boundsText("cableStudy.outerBounds", {
          min:envelope.min.map(value => Math.floor(value * 10) / 10),
          max:envelope.max.map(value => Math.ceil(value * 10) / 10),
        });
        detail.append(outer);
      }
      const list = document.createElement("ul");
      for (const pose of route.poses) {
        const row = document.createElement("li");
        const known = ["feasible", "sharp_waypoint", "insufficient_length", "unresolved"].includes(pose.status);
        row.textContent = text("cableStudy.pose", {angle:number(pose.angle_deg, 2),
          status:known ? text("cableStudy.status." + pose.status) : pose.status});
        if (Number.isFinite(pose.length_mm)) row.textContent += " · " + text("cableStudy.length", {value:number(pose.length_mm, 1)});
        if (Number.isFinite(pose.available_radius_mm)) row.textContent += " · " + text("cableStudy.radius", {value:number(pose.available_radius_mm, 1)});
        if (pose.bottle_clearances && Object.keys(pose.bottle_clearances).length) {
          row.append(bottleRows(pose.bottle_clearances));
        }
        list.append(row);
      }
      detail.append(list);
      results.append(detail);
    }
    results.hidden = false;
  }
  entry.addEventListener("click", () => {
    if (entry.disabled) return;
    clear();
    snapshot = fingerprint(current());
    setup();
    get("clearance").open = false;
    dialog.showModal();
    syncEntry();
  });
  get("close").addEventListener("click", () => dialog.close());
  dialog.addEventListener("close", () => {
    if (dialog.open) return;
    clear(); snapshot = null;
    if (!entry.disabled && (document.activeElement === document.body || dialog.contains(document.activeElement))) entry.focus();
  });
  form.addEventListener("input", () => clear("cableStudy.changed"));
  form.addEventListener("submit", async event => {
    event.preventDefault();
    if (busy || !ready) return;
    clear();
    const from = get("from"), to = get("to"), step = get("step");
    if (!form.reportValidity()) return;
    if (from.valueAsNumber >= to.valueAsNumber) return fail("cableStudy.badRange", from);
    const moving = {};
    for (const check of points.querySelectorAll('input[type="checkbox"]:checked')) {
      (moving[check.dataset.route] ??= []).push(Number(check.dataset.index));
    }
    if (!Object.keys(moving).length) return fail("cableStudy.selectPoint", points.querySelector("input"));
    const doc = structuredClone(current());
    snapshot = fingerprint(doc);
    const ticket = ++generation;
    busy = true;
    syncEntry();
    status.textContent = text("cableStudy.running");
    try {
      const report = await request({document:doc, configuration:{moving_waypoints:moving,
        from_deg:from.valueAsNumber, to_deg:to.valueAsNumber, step_deg:step.valueAsNumber,
        ...(bottles.checked && {include_frame_bottles:true})}});
      if (!dialog.open || ticket !== generation || snapshot !== fingerprint(current())) return;
      render(report);
      status.textContent = text("cableStudy.done");
    } catch (failure) {
      if (dialog.open && ticket === generation) {
        const budget = failure.message?.includes("Bottle clearance study exceeds");
        fail(budget ? "cableStudy.bottleBudget" : "cableStudy.failed", budget ? step : undefined);
        onCoreError(failure);
      }
    } finally {
      busy = false;
      syncEntry();
    }
  });
  return {
    setReady(value) { ready = value; syncEntry(); },
    sync(doc) {
      if (dialog.open && snapshot !== fingerprint(doc)) {
        clear("cableStudy.projectChanged");
        snapshot = fingerprint(doc);
        setup();
      }
      syncEntry();
    },
  };
}
