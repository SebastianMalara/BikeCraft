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

export {primary, handlebar};

// Keep the public palette IDs used by session layouts and contextual navigation.
const existing = (name, icon) => ({id: "panel-" + name, copy: "panel." + name, icon});
export const panels = [
  existing("topology", "topology"), primary, existing("tubes", "tubes"),
  existing("wheels", "wheel"), handlebar, existing("seating", "saddle"),
  existing("drivetrain", "drivetrain"), existing("mass", "mass"),
  existing("rider", "rider"), existing("project", "file"),
];

for (const definition of [wheels, brakes, drivetrain, saddle, seatpost, fork, headset, stem]) {
  const index = panels.findIndex(panel => panel.id === definition.id);
  if (index < 0) panels.push(definition);
  else panels[index] = definition;
}
