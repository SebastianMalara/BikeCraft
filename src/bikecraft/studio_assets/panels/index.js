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
