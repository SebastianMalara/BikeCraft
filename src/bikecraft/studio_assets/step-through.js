import {bindMessage} from "./i18n.js";

const bridgeId = "step-through-bridge";
const defaults = {spacing:1.5, head:0, seat:0, upper:50, lower:55, diameter:16, wall:1};

export function bindStepThrough(form, apply) {
  const fields = form.elements;
  const twinFields = form.querySelector("[data-step-through-twin]");
  const bridgeFields = form.querySelector("[data-step-through-bridge]");
  const alert = form.querySelector("[data-step-through-error]");
  let snapshot, topology;

  function update() {
    twinFields.hidden = fields.single.checked;
    bridgeFields.hidden = !fields.bridge.checked;
    for (const name of ["spacing", "head", "seat", "bridge"]) fields[name].disabled = twinFields.hidden;
    for (const name of ["upper", "lower", "diameter", "wall"]) {
      fields[name].disabled = twinFields.hidden || bridgeFields.hidden;
    }
  }

  form.addEventListener("input", event => {
    event.stopPropagation();
    alert.hidden = true;
    update();
  });
  form.addEventListener("submit", async event => {
    event.preventDefault();
    event.stopPropagation();
    const focus = form.contains(document.activeElement) && document.activeElement;
    const extra_tubes = (topology.extra_tubes ?? []).filter(tube => tube.id !== bridgeId);
    if (!fields.single.checked && fields.bridge.checked) {
      if (2 * fields.wall.valueAsNumber >= fields.diameter.valueAsNumber) {
        bindMessage(alert, "topology.invalidWall");
        alert.hidden = false;
        fields.wall.focus();
        return;
      }
      const current = topology.extra_tubes?.find(tube => tube.id === bridgeId);
      const station = (field, original) =>
        original && field.value === field.defaultValue ? original.fraction : field.valueAsNumber / 100;
      extra_tubes.push({
        ...current, id:bridgeId,
        start:{tube:"top_tube", fraction:station(fields.upper, current?.start)},
        end:{tube:"down_tube", fraction:station(fields.lower, current?.end)},
        diameter_mm:fields.diameter.valueAsNumber, wall_mm:fields.wall.valueAsNumber,
      });
    }
    const saved = await apply({
      ...topology, omit_top_tube:fields.single.checked, extra_tubes,
      step_through:{
        spacing_diameters:fields.spacing.valueAsNumber,
        head_offset_mm:fields.head.valueAsNumber, seat_offset_mm:fields.seat.valueAsNumber,
      },
    }, snapshot, error => {
      if (error.message.includes("Step-through joints must lie")) {
        bindMessage(alert, "stepThrough.invalid");
      } else {
        alert.removeAttribute("data-l10n");
        alert.textContent = error.message;
      }
      alert.hidden = false;
      alert.focus();
    });
    if (saved && focus && document.activeElement === document.body) focus.focus();
  });
  alert.tabIndex = -1;

  return {sync(document, ready) {
    if (ready !== undefined) form.querySelector("fieldset").disabled = !ready;
    if (document === snapshot) return;
    snapshot = document;
    const frame = document?.frame ?? document;
    const geometry = frame?.geometry;
    topology = geometry?.topology;
    const ordinary = topology && !frame.special_frame && !geometry.front_cargo &&
      !geometry.tandem_variant && !topology.omit_down_tube && !topology.omit_seat_tube;
    const legacy = topology?.omit_top_tube &&
      !topology.extra_tubes?.some(tube => [tube.start.tube, tube.end.tube].includes("rear_axle"));
    form.hidden = !(ordinary && (topology.step_through || legacy));
    if (form.hidden) return;
    const layout = topology.step_through;
    const bridge = topology.extra_tubes?.find(tube => tube.id === bridgeId);
    fields.single.checked = topology.omit_top_tube;
    fields.bridge.checked = Boolean(bridge);
    const values = {
      spacing:layout?.spacing_diameters, head:layout?.head_offset_mm, seat:layout?.seat_offset_mm,
      upper:bridge && bridge.start.fraction * 100, lower:bridge && bridge.end.fraction * 100,
      diameter:bridge?.diameter_mm, wall:bridge?.wall_mm,
    };
    for (const [name, fallback] of Object.entries(defaults)) {
      const field = fields[name];
      field.defaultValue = field.value = Number((values[name] ?? fallback).toFixed(10));
    }
    alert.hidden = true;
    update();
  }};
}
