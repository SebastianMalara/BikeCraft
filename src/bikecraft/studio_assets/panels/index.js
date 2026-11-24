import {accessories} from "./accessories.js";
import {loads} from "./loads.js";
import {rider} from "./rider.js";
import {project} from "./project.js";
import {wheels} from "./wheels.js";
import {brakes} from "./brakes.js";
import {drivetrain} from "./drivetrain.js";
import {saddle} from "./saddle.js";
import {seatpost} from "./seatpost.js";
import {fork} from "./fork.js";
import {headset} from "./headset.js";
import {stem} from "./stem.js";
import {primary} from "./primary.js";
import {handlebar} from "./handlebar.js";

export {primary};

// Each delivery adds one import and one entry here. A definition replaces its
// temporary route by public palette ID, without changing the dock or saved layouts.
const definitions = new Map([
  primary,
  handlebar,
  wheels,
  brakes,
  drivetrain,
  saddle,
  seatpost,
  fork,
  headset,
  stem,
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
    slot("fork", "fork"),
    slot("headset", "headset", {caption: "strip.headset"}),
    slot("stem", "stem"),
    slot("cockpit", "cockpit"), slot("seating", "saddle"),
    slot("seatpost", "seatpost", {caption: "strip.seatpost"}),
  ]},
  {copy: "strip.runningGear", panels: [
    slot("wheels", "wheel"),
    slot("drivetrain", "drivetrain", {caption: "panel.drivetrain"}),
    slot("brakes", "brakes"),
  ]},
  {copy: "strip.equipmentProject", panels: [
    slot("accessories", "bottle", {caption: "drawingLayers.group.accessories"}),
    slot("mass", "mass", {caption: "strip.loads"}), slot("rider", "rider"), slot("project", "file", {caption: "panel.project"}),
  ]},
];
export const panels = panelGroups.flatMap(group => group.panels);
