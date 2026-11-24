import {topology} from "./topology.js";
import {tubes} from "./tubes.js";
import {seatStays} from "./seat-stays.js";
import {chainStays} from "./chain-stays.js";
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

export const panelGroups = [
  {copy: "drawingLayers.group.frame", panels: [
    {...topology, caption: "bikeWizard.step.topology"}, primary,
    {...tubes, caption: "strip.tubes"},
    seatStays,
    chainStays,
  ]},
  {copy: "strip.cockpitSeating", panels: [
    fork,
    {...headset, caption: "strip.headset"},
    stem,
    handlebar, saddle,
    {...seatpost, caption: "strip.seatpost"},
  ]},
  {copy: "strip.runningGear", panels: [
    wheels,
    {...drivetrain, caption: "panel.drivetrain"},
    brakes,
  ]},
  {copy: "strip.equipmentProject", panels: [
    {...accessories, caption: "drawingLayers.group.accessories"},
    {...loads, caption: "strip.loads"}, rider, {...project, caption: "panel.project"},
  ]},
];
export const panels = panelGroups.flatMap(group => group.panels);
