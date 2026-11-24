import {accessories} from "./accessories.js";
import {loads} from "./loads.js";
import {rider} from "./rider.js";
import {project} from "./project.js";
import {primary} from "./primary.js";
import {handlebar} from "./handlebar.js";

export {primary, handlebar};

// Each delivery adds one import and one entry here. A definition replaces its
// temporary route by public palette ID, without changing the dock or saved layouts.
const definitions = new Map([
  primary,
  handlebar,
  accessories,
  loads,
  rider,
  project,
].map(panel => [panel.id, panel]));

function slot(name, icon, options = {}) {
  const id = "panel-" + name;
  const {route, ...labels} = options;
  const installed = definitions.get(id);
  return {id, icon, copy: "panel." + name, ...labels, ...(installed ?? {route})};
}

export const panelGroups = [
  {copy: "drawingLayers.group.frame", panels: [
    slot("topology", "topology", {caption: "bikeWizard.step.topology"}), slot("geometry", "geometry"),
    slot("tubes", "tubes", {caption: "strip.tubes"}),
    slot("seat-stays", "seat-stays", {copy: "strip.seatStays", hint: null, owner: "panel-tubes", route: "#configure-rear-triangle"}),
    slot("chain-stays", "chain-stays", {copy: "strip.chainStays", hint: null, owner: "panel-tubes", route: "#configure-rear-triangle"}),
  ]},
  {copy: "strip.cockpitSeating", panels: [
    slot("fork", "fork", {copy: "front.fork", hint: null, owner: "panel-cockpit", route: '[data-select-front-end="fork"]'}),
    slot("headset", "headset", {copy: "front.headset", caption: "strip.headset", hint: null, owner: "panel-cockpit", route: '[data-select-front-end="headset"]'}),
    slot("stem", "stem", {copy: "front.stem", hint: null, owner: "panel-cockpit", route: '[data-select-front-end="stem"]'}),
    slot("cockpit", "cockpit"), slot("seating", "saddle"),
    slot("seatpost", "seatpost", {copy: "equipment.post", caption: "strip.seatpost", hint: null, owner: "panel-seating", route: '[data-select-seating="post"]'}),
  ]},
  {copy: "strip.runningGear", panels: [
    slot("wheels", "wheel", {copy: "drawingLayers.group.wheels", hint: "panel.wheelsHint"}),
    slot("drivetrain", "drivetrain"),
    slot("brakes", "brakes", {copy: "brake.panel", hint: null, owner: "panel-wheels", route: "#brake-panel > summary"}),
  ]},
  {copy: "strip.equipmentProject", panels: [
    slot("accessories", "bottle", {caption: "drawingLayers.group.accessories"}),
    slot("mass", "mass", {caption: "strip.loads"}), slot("rider", "rider"), slot("project", "file", {caption: "panel.project"}),
  ]},
];
export const panels = panelGroups.flatMap(group => group.panels);
