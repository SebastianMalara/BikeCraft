import {primary} from "./primary.js";
import {handlebar} from "./handlebar.js";

export {primary, handlebar};

// Keep the public palette IDs used by session layouts and contextual navigation.
const existing = (name, icon) => ({id: "panel-" + name, copy: "panel." + name, icon});
export const panels = [
  existing("topology", "topology"), primary, existing("tubes", "tubes"),
  existing("wheels", "wheel"), handlebar, existing("seating", "saddle"),
  existing("drivetrain", "drivetrain"), existing("mass", "mass"),
  existing("rider", "rider"), existing("project", "file"),
];


import {topology} from "./topology.js";
import {tubes} from "./tubes.js";
import {seatStays} from "./seat-stays.js";
import {chainStays} from "./chain-stays.js";
Object.assign(panels.find(panel => panel.id === topology.id), topology);
Object.assign(panels.find(panel => panel.id === tubes.id), tubes);
panels.splice(panels.findIndex(panel => panel.id === tubes.id) + 1, 0, seatStays, chainStays);
