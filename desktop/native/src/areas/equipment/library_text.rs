//! Studio warning/error and included-preset labels.
use crate::i18n::I18n;
pub fn message(raw: &str, tr: &I18n) -> String {
    let key = match raw {
        "Extracted from project; not independently verified." => "library.evidenceExtracted",
        "Generic unthreaded shell envelope; automatic bore is OD minus 4 mm when omitted. Interface and compatibility are not verified." => "library.bbShell.note",
        "Generic rack load envelope; restraint, capacity and compatibility are not verified." => "library.warning.rackLoad",
        "Generic rim envelope; tire and hub compatibility are not certified." => "library.warning.rim",
        "Added generic rack load position assumptions; review the load placement." => {
            "library.warning.rackLoadDefaults"
        }
        "Generic rack load envelope only; restraint, capacity and compatibility are not verified." => {
            "library.warning.rackLoad"
        }
        "Generic cable housing stop envelope; mounting and compatibility are not verified." => {
            "library.warning.cableStop"
        }
        "Generic cable port envelope; mounting and compatibility are not verified." => "library.warning.cablePort",
        "Rear dropout axle hole is checked only when declared; axle standards and endcaps are not certified." => {
            "library.warning.hubRear"
        }
        "The previous rotor preset binding will be replaced." => "library.warning.rotorBinding",
        "The overlapping wheel or component preset bindings will be replaced." => "library.warning.hubBinding",
        "Generic hub envelope only; axle interface, endcaps and compatibility are not certified." => {
            "library.warning.hub"
        }
        "The overlapping wheel, tire or rim preset bindings will be replaced." => "library.warning.rimBinding",
        "Generic rim envelope only; tire and hub compatibility are not certified." => "library.warning.rim",
        "Generic bottom bracket shell envelope only; thread, interface and compatibility are not verified." => {
            "library.bbShell.warning"
        }
        "Generic cable guide envelope only; mounting and compatibility are not verified." => {
            "library.warning.cableGuide"
        }
        "Generic chainring study dimensions; mounting, bolt pattern and compatibility are not verified." => {
            "library.warning.chainringSet"
        }
        "The existing overlapping drivetrain preset bindings will be replaced." => "library.warning.driveBinding",
        "Generic crank envelope only; spindle interface, mounting and compatibility are not verified." => {
            "library.warning.crankArms"
        }
        "The existing crank or crankset preset binding will be replaced." => "library.warning.crankBinding",
        "Generic caliper envelope only; shape, mounting and compatibility are not verified." => {
            "library.warning.discCaliper"
        }
        "Generic boss envelope with nominal 5 mm bore; thread, mounting and compatibility are not verified." => {
            "library.warning.accessoryBoss"
        }
        "Generic cage based on nominal bottle dimensions; shape, mounting and compatibility are not verified." => {
            "library.warning.bottleCage"
        }
        "The previous bottle or cage preset binding will be replaced." => "library.bottleCage.binding",
        "Generic bottle envelope only; mounting and compatibility are not verified." => "library.warning.bottle",
        "The overlapping wheel or tire preset binding will be replaced." => "library.warning.wheelBinding",
        "Nominal tire envelope only; installed fit and clearance require separate checks." => "library.warning.tire",
        "The existing fork preset binding will be replaced." => "library.warning.forkBinding",
        "Generic suspension fork envelope only; mounting, damping and compatibility are not verified." => {
            "library.warning.suspensionFork"
        }
        "Added generic front derailleur pose assumptions; mounting dimensions require review." => {
            "library.warning.frontDerailleurDefaults"
        }
        "Generic front derailleur cage envelope only; shifting, mounting and compatibility are not verified." => {
            "library.warning.frontDerailleur"
        }
        "The front derailleur cage remains hidden in this project." => "library.warning.frontDerailleurHidden",
        "The front derailleur cage requires multiple chainrings to appear." => "library.warning.frontDerailleurRings",
        "Added generic rear derailleur pose assumptions; mounting dimensions require review." => {
            "library.warning.derailleurDefaults"
        }
        "Generic rear derailleur envelope only; shifting, mounting and compatibility are not verified." => {
            "library.warning.derailleur"
        }
        "Added generic pannier installation assumptions; mounting dimensions require review." => {
            "library.warning.pannierDefaults"
        }
        "Generic pannier envelope only; mounting, load capacity and compatibility are not verified." => {
            "library.warning.pannier"
        }
        "Added generic rim brake installation assumptions; mounting dimensions require review." => {
            "library.warning.rimPadDefaults"
        }
        "Generic rim brake pad envelopes only; mounting and compatibility are not verified." => {
            "library.warning.rimPad"
        }
        "Added generic rack installation assumptions; mounting dimensions require review." => {
            "library.warning.rackDefaults"
        }
        "Generic rack envelope only; mounting, load capacity and compatibility are not verified." => {
            "library.warning.rack"
        }
        "Added generic fender installation assumptions; mounting dimensions require review." => {
            "library.warning.fenderDefaults"
        }
        "Generic fender shell only; mounting and compatibility are not verified." => "library.warning.fender",
        "Added generic pump installation assumptions; mounting dimensions require review." => {
            "library.warning.pumpDefaults"
        }
        "Generic seat sleeve only; assembly, manufacturing and compatibility are not verified." => {
            "library.warning.seatSleeve"
        }
        "Generic stay bridge section only; mounting, manufacturing and compatibility are not verified." => {
            "library.warning.stayBridge"
        }
        "Generic paired dropout plate envelopes only; axle interface, mounting and compatibility are not verified." => {
            "library.warning.rearDropout"
        }
        "Generic frame bag envelope only; mounting and compatibility are not verified." => "library.warning.frameBag",
        "Generic pump envelope only; mounting and compatibility are not verified." => "library.warning.pump",
        "Added generic brake installation assumptions; mounting dimensions require review." => {
            "library.warning.discBrakeDefaults"
        }
        "Generic rotor envelope only; rotor mounting, caliper and frame compatibility are not verified." => {
            "library.warning.discBrake"
        }
        "Promoted frame to assembly with generic wheel assumptions." => "library.warning.0",
        "Added generic front_end assumptions." => "library.warning.1",
        "Added generic seating assumptions." => "library.warning.2",
        "Added generic drivetrain assumptions." => "library.warning.3",
        "Chain pitch is shared by chainrings and cassette; chain compatibility is not verified." => "library.warning.4",
        "Front hub fit is not evaluated without a fork." => "library.warning.5",
        "Front hub fit checks OLD only; fork axle diameter is unknown." => "library.warning.6",
        "Rear hub fit checks OLD only; dropout and axle standards are not evaluated." => "library.warning.7",
        "Configure a drivetrain before applying a chainring set." => "library.error.crankArmsTarget",
        "The chainring count must match the installed drivetrain." => "library.error.chainringCount",
        "Configure a drivetrain before applying crank arms." => "library.error.crankArmsTarget",
        "Rack load must remain within the rack deck. Adjust the load position or dimensions." => {
            "library.error.rackLoadSupport"
        }
        "Configure the selected cable stop before applying a preset." => "library.cableStop.noTarget",
        "Configure the selected cable port before applying a preset." => "library.cablePort.noTarget",
        "Front hub OLD differs from fork hub OLD" => "library.error.hubFrontOld",
        "Front axle diameter differs from fork axle diameter" => "library.error.hubFrontAxle",
        "Rear hub OLD differs from the frame rear OLD" => "library.error.hubRearOld",
        "Rear hub axle diameter exceeds the declared dropout hole." => "library.error.hubRearAxle",
        "Tire BSD differs from rim BSD" => "library.error.tireBsd",
        "Rim internal width must fit within the rim and tire widths" => "library.error.rimWidth",
        "Seat sleeve dimensions are out of bounds" => "sleeve.dimensions",
        "Seat sleeve requires a circular seat tube section" => "sleeve.roundOnly",
        "Seat sleeve must stay on the upper straight segment" => "sleeve.upperFit",
        "Seat sleeve must stay on the lower straight segment" => "sleeve.lowerFit",
        "Seat sleeves overlap on the straight seat tube" => "sleeve.overlap",
        "Configure the selected cable guide before applying a preset." => "library.cableGuide.noTarget",
        "Configure the selected accessory mount before applying a boss preset." => "library.accessoryBoss.noTarget",
        "Configure the selected accessory mount as a cage." => "library.bottleCage.noTarget",
        "Configure aligned cage bosses before applying the preset." => "library.bottleCage.unaligned",
        "Configure the selected accessory mount as a bottle." => "library.bottle.noTarget",
        "Configure the selected seat sleeve before applying a preset." => "library.error.seatSleeve",
        "Configure the selected stay bridge before applying a preset." => "library.error.stayBridge",
        "Configure the rear triangle before applying a dropout plate preset." => "library.error.rearDropout",
        "An open frame requires a custom frame bag outline." => "topology.customBagRequired",
        "Rear derailleur pulley pitch circles overlap or touch at the installed chain pitch." => {
            "library.error.derailleurPulleys"
        }
        "Rack cargo requires a configured rear rack." => "library.error.pannierRack",
        "Remove the existing disc brake before applying a rim brake pad preset." => "library.error.rimPadDisc",
        "Component slot is not a suspension fork" => "library.error.suspensionFork",
        "Fork travel must be positive and compression must be within the declared travel" => {
            "geometry.error.forkCompression"
        }
        "Fork travel exceeds the supported crown-to-axle length at full compression" => "geometry.error.forkTravel",
        "Component slot is not a rim brake" => "library.error.rimPadSlot",
        "Rear rack support needs a nonzero length." => "library.error.rackSupport",
        "front fender stay must meet the shell within its angular span." => "library.error.fenderStay",
        "rear fender stay must meet the shell within its angular span." => "library.error.fenderStay",
        "Pump compression must fit its travel and leave at least 80 mm of length." => "pump.strokeError",
        "Remove the existing rim brake before applying a disc brake preset." => "library.error.discBrakeRim",
        "Component slot is not a disc brake" => "library.error.discBrakeSlot",
        "Component slot is not present" => "library.error.0",
        "Component id cannot change family across revisions" => "library.error.1",
        "Measured tire dimensions require matching measured evidence and reference" => "library.error.2",
        "Component chain pitch differs from the existing drivetrain." => "library.error.3",
        _ => return super::cables::error_text(raw, tr),
    };
    tr.t(key)
}
pub fn name(preset: &serde_json::Value, personal: bool, tr: &I18n) -> String {
    if !personal && preset["revision"] == 1 {
        let key = match preset["id"].as_str().unwrap_or("") {
            "generic-hub-front" => "library.builtin.hubFront",
            "generic-hub-rear" => "library.builtin.hubRear",
            "generic-rim-622" => "library.builtin.rim",
            "generic-tire-622" => "library.builtin.tire",
            "generic-bb-shell" => "library.builtin.bbShell",
            "generic-power-housing" => "library.builtin.powerHousing",
            "generic-battery" => "library.builtin.battery",
            "generic-rack-load" => "library.builtin.rackLoad",
            "generic-cable-stop" => "library.builtin.cableStop",
            "generic-cable-port" => "library.builtin.cablePort",
            "generic-cable-guide" => "library.builtin.cableGuide",
            "generic-chainring-set" => "library.builtin.chainringSet",
            "generic-crank-arms" => "library.builtin.crankArms",
            "generic-disc-caliper" => "library.builtin.discCaliper",
            "generic-accessory-boss" => "library.builtin.accessoryBoss",
            "generic-bottle-cage" => "library.builtin.bottleCage",
            "generic-bottle" => "library.builtin.bottle",
            "generic-seat-sleeve" => "library.builtin.seatSleeve",
            "generic-stay-bridge" => "library.builtin.stayBridge",
            "generic-rear-dropout-plate" => "library.builtin.rearDropout",
            "generic-frame-bag" => "library.builtin.frameBag",
            _ => "",
        };
        if !key.is_empty() {
            return tr.t(key);
        }
    }
    preset["name"].as_str().unwrap_or("").into()
}
