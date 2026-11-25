/**
 * One-click topology presets for the Studio frame.
 *
 * The module is pure: it never touches the DOM, the network or the CAD core.
 * A caller reads `topologyPresets(document)`, renders the available entries and
 * applies exactly one `project.geometry` transaction built by
 * `topologyPresetPayload(document, id)`. The payload only carries
 * `changes.topology`; dimensions and components outside the topology are not
 * repeated or replaced by this module.
 *
 * Presets cover the supported frame topologies only. Tandem, bakfiets, beam,
 * power-unit and graph studies are separate study types and are refused as a
 * whole instead of being presented as frame presets.
 */

export const TOPOLOGY_PRESET_LANGUAGES = Object.freeze(['it', 'en']);

export const TOPOLOGY_PRESET_REASONS = Object.freeze({
  unsupportedDocument: 'unsupported-document',
  frameLocked: 'frame-locked',
  seatTubeLess: 'seat-tube-less',
  rearStayHost: 'rear-stay-host',
  accessoryHost: 'accessory-host',
  frameBagOutline: 'frame-bag-outline',
  appearanceMark: 'appearance-mark',
  pumpHost: 'pump-host',
  cableGuideHost: 'cable-guide-host',
  customTube: 'custom-tube',
  unknownPreset: 'unknown-preset',
});

const REASON_KEYS = Object.freeze({
  [TOPOLOGY_PRESET_REASONS.unsupportedDocument]: 'topology.preset.error.unsupportedDocument',
  [TOPOLOGY_PRESET_REASONS.frameLocked]: 'topology.preset.error.frameLocked',
  [TOPOLOGY_PRESET_REASONS.seatTubeLess]: 'topology.preset.error.seatTubeLess',
  [TOPOLOGY_PRESET_REASONS.rearStayHost]: 'topology.preset.error.rearStayHost',
  [TOPOLOGY_PRESET_REASONS.accessoryHost]: 'topology.preset.error.accessoryHost',
  [TOPOLOGY_PRESET_REASONS.frameBagOutline]: 'topology.preset.error.frameBagOutline',
  [TOPOLOGY_PRESET_REASONS.appearanceMark]: 'topology.preset.error.appearanceMark',
  [TOPOLOGY_PRESET_REASONS.pumpHost]: 'topology.preset.error.pumpHost',
  [TOPOLOGY_PRESET_REASONS.cableGuideHost]: 'topology.preset.error.cableGuideHost',
  [TOPOLOGY_PRESET_REASONS.customTube]: 'topology.preset.error.customTube',
  [TOPOLOGY_PRESET_REASONS.unknownPreset]: 'topology.preset.error.unknownPreset',
});

const PRESET_DEFINITIONS = Object.freeze([
  Object.freeze({
    id: 'diamond', order: 10, omits: Object.freeze([]),
    labelKey: 'topology.preset.diamond.label',
    descriptionKey: 'topology.preset.diamond.description',
    applyKey: 'topology.preset.diamond.apply',
  }),
  Object.freeze({
    id: 'step-through', order: 20, omits: Object.freeze(['top_tube']),
    labelKey: 'topology.preset.stepThrough.label',
    descriptionKey: 'topology.preset.stepThrough.description',
    applyKey: 'topology.preset.stepThrough.apply',
  }),
  Object.freeze({
    id: 'mixte', order: 30, omits: Object.freeze(['top_tube']),
    labelKey: 'topology.preset.mixte.label',
    descriptionKey: 'topology.preset.mixte.description',
    applyKey: 'topology.preset.mixte.apply',
  }),
  Object.freeze({
    id: 'branched', order: 40, omits: Object.freeze(['top_tube', 'down_tube']),
    labelKey: 'topology.preset.branched.label',
    descriptionKey: 'topology.preset.branched.description',
    applyKey: 'topology.preset.branched.apply',
  }),
]);

export const TOPOLOGY_PRESET_IDS = Object.freeze(PRESET_DEFINITIONS.map(preset => preset.id));

/**
 * IT/EN copy for preset labels, hover/focus descriptions and touch access.
 * These keys do not exist in `messages.js` yet; the Studio integrator can either
 * merge them into the central catalog or read them through
 * `topologyPresetMessage`. Both languages are required by the contract test.
 */
export const TOPOLOGY_PRESET_MESSAGES = Object.freeze({
  'topology.preset.group': Object.freeze({it: 'Preset di topologia', en: 'Topology presets'}),
  'topology.preset.touchHint': Object.freeze({
    it: 'Tocca o attiva un preset per applicarlo. La descrizione resta visibile con touch, tastiera e screen reader.',
    en: 'Tap or activate a preset to apply it. The description stays available with touch, keyboard and screen reader.',
  }),
  'topology.preset.applied': Object.freeze({
    it: 'Preset di topologia applicato.',
    en: 'Topology preset applied.',
  }),

  'topology.preset.diamond.label': Object.freeze({it: 'Diamante', en: 'Diamond'}),
  'topology.preset.diamond.description': Object.freeze({
    it: 'Orizzontale e obliquo standard, senza tubi aggiuntivi. Misure e componenti fuori dalla topologia restano invariati.',
    en: 'Standard top and down tubes, no extra members. Dimensions and components outside the topology stay unchanged.',
  }),
  'topology.preset.diamond.apply': Object.freeze({
    it: 'Applica il preset Diamante', en: 'Apply the Diamond preset',
  }),

  'topology.preset.stepThrough.label': Object.freeze({it: 'Step-through', en: 'Step-through'}),
  'topology.preset.stepThrough.description': Object.freeze({
    it: 'Omette l’orizzontale standard e mantiene il piantone materiale. Misure e componenti fuori dalla topologia restano invariati.',
    en: 'Omits the standard top tube and keeps the material seat tube. Dimensions and components outside the topology stay unchanged.',
  }),
  'topology.preset.stepThrough.apply': Object.freeze({
    it: 'Applica il preset Step-through', en: 'Apply the Step-through preset',
  }),

  'topology.preset.mixte.label': Object.freeze({it: 'Mixte', en: 'Mixte'}),
  'topology.preset.mixte.description': Object.freeze({
    it: 'Omette l’orizzontale e aggiunge due longheroni dritti dallo sterzo all’asse posteriore, uno per lato. Misure e componenti fuori dalla topologia restano invariati.',
    en: 'Omits the top tube and adds two straight rails from the head tube to the rear axle, one per side. Dimensions and components outside the topology stay unchanged.',
  }),
  'topology.preset.mixte.apply': Object.freeze({
    it: 'Applica il preset Mixte', en: 'Apply the Mixte preset',
  }),

  'topology.preset.branched.label': Object.freeze({it: 'Ramificato', en: 'Branched'}),
  'topology.preset.branched.description': Object.freeze({
    it: 'Omette orizzontale e obliquo e aggiunge due membri dritti tra scatola movimento, piantone, sterzo e trave principale. Misure e componenti fuori dalla topologia restano invariati.',
    en: 'Omits the top and down tubes and adds two straight members between the bottom bracket, seat tube, head tube and main beam. Dimensions and components outside the topology stay unchanged.',
  }),
  'topology.preset.branched.apply': Object.freeze({
    it: 'Applica il preset Ramificato', en: 'Apply the Branched preset',
  }),

  'topology.preset.error.unsupportedDocument': Object.freeze({
    it: 'I preset di topologia sono disponibili solo per un telaio o per un assieme con telaio.',
    en: 'Topology presets are available only for a frame or an assembly with a frame.',
  }),
  'topology.preset.error.frameLocked': Object.freeze({
    it: 'Sblocca il telaio prima di applicare un preset di topologia.',
    en: 'Unlock the frame before applying a topology preset.',
  }),
  'topology.preset.error.seatTubeLess': Object.freeze({
    it: 'Il telaio non ha un piantone materiale; i preset non ricostruiscono questa topologia.',
    en: 'The frame has no material seat tube; presets do not recreate this topology.',
  }),
  'topology.preset.error.rearStayHost': Object.freeze({
    it: 'Un fodero dichiarato parte da un attacco sul telaio; riassegnalo prima di cambiare topologia.',
    en: 'A declared stay starts from an attachment on the frame; reassign it before changing topology.',
  }),
  'topology.preset.error.accessoryHost': Object.freeze({
    it: 'Un accessorio usa il tubo {tube}, che il preset rimuove. Riposizionalo o rimuovilo prima di applicare il preset.',
    en: 'An accessory uses the {tube} tube, which the preset removes. Reposition or remove it before applying the preset.',
  }),
  'topology.preset.error.frameBagOutline': Object.freeze({
    it: 'La borsa usa un contorno automatico. Salva un contorno personalizzato prima di rimuovere un tubo.',
    en: 'The frame bag uses an automatic outline. Save a custom outline before removing a tube.',
  }),
  'topology.preset.error.appearanceMark': Object.freeze({
    it: 'Una grafica usa il tubo {tube}, che il preset rimuove. Spostala o rimuovila prima di applicare il preset.',
    en: 'A graphic uses the {tube} tube, which the preset removes. Move or remove it before applying the preset.',
  }),
  'topology.preset.error.pumpHost': Object.freeze({
    it: 'La pompa è fissata al tubo {tube}, che il preset rimuove. Spostala o rimuovila prima di applicare il preset.',
    en: 'The pump is fixed to the {tube} tube, which the preset removes. Move or remove it before applying the preset.',
  }),
  'topology.preset.error.cableGuideHost': Object.freeze({
    it: 'Una guida cavo usa il tubo {tube}, che il preset rimuove. Spostala o rimuovila prima di applicare il preset.',
    en: 'A cable guide uses the {tube} tube, which the preset removes. Move or remove it before applying the preset.',
  }),
  'topology.preset.error.customTube': Object.freeze({
    it: 'Il tubo {tube} ha una sezione personalizzata che il preset rimuoverebbe. Ripristina il tubo standard o scegli un altro preset.',
    en: 'The {tube} tube has a custom section that the preset would remove. Restore the standard tube or choose another preset.',
  }),
  'topology.preset.error.unknownPreset': Object.freeze({
    it: 'Preset di topologia sconosciuto: {id}.',
    en: 'Unknown topology preset: {id}.',
  }),
});

export class TopologyPresetError extends Error {
  constructor(code, messageKey, values = {}, presetId = null) {
    super(messageKey);
    this.name = 'TopologyPresetError';
    this.code = code;
    this.messageKey = messageKey;
    this.values = Object.freeze({...values});
    this.presetId = presetId;
  }
}

function isObject(value) {
  return value !== null && typeof value === 'object' && !Array.isArray(value);
}

function list(value) {
  return Array.isArray(value) ? value : [];
}

function firstDefined(document, frame, key) {
  return document[key] !== undefined ? document[key] : frame[key];
}

function frameOf(document) {
  if (!isObject(document)) return null;
  if (document.assembly_version !== undefined) {
    return isObject(document.frame) ? document.frame : null;
  }
  return document;
}

function geometryOf(frame) {
  if (!isObject(frame)) return null;
  return isObject(frame.geometry) ? frame.geometry : frame;
}

function tubeValues(tube) {
  return Object.freeze({tube, tubeKey: 'tube.role.' + tube});
}

function blocker(code, values = {}) {
  return Object.freeze({
    code,
    messageKey: REASON_KEYS[code],
    values: Object.freeze({...values}),
  });
}

function clone(value) {
  return value === null ? null : JSON.parse(JSON.stringify(value));
}

function topologyFor(id) {
  switch (id) {
    case 'diamond':
      return null;
    case 'step-through':
      return {omit_top_tube: true};
    case 'mixte':
      return {
        omit_top_tube: true,
        extra_tubes: [
          {id: 'longherone-destro', start: {tube: 'head_tube', fraction: 0.45},
            end: {tube: 'rear_axle', fraction: 0}, diameter_mm: 16, wall_mm: 0.8},
          {id: 'longherone-sinistro', start: {tube: 'head_tube', fraction: 0.45},
            end: {tube: 'rear_axle', fraction: 1}, diameter_mm: 16, wall_mm: 0.8},
        ],
      };
    case 'branched':
      // Same member order as examples/open-branched-frame-study.json.
      return {
        omit_top_tube: true,
        omit_down_tube: true,
        extra_tubes: [
          {id: 'montante-ramo', start: {tube: 'bb_shell', fraction: 0.5},
            end: {tube: 'trave-principale', fraction: 0.45}, diameter_mm: 25.4, wall_mm: 1},
          {id: 'trave-principale', start: {tube: 'seat_tube', fraction: 0.7},
            end: {tube: 'head_tube', fraction: 0.8}, diameter_mm: 31.8, wall_mm: 1},
        ],
      };
    default:
      return undefined;
  }
}

function unsupportedDocument(document) {
  if (!isObject(document)) return true;
  if (document.kind !== undefined && !['frame', 'assembly'].includes(document.kind)) return true;
  if (document.graph_version !== undefined) return true;
  const frame = frameOf(document);
  const geometry = geometryOf(frame);
  if (!isObject(geometry)) return true;
  if (document.assembly_version !== undefined && !isObject(document.frame?.geometry)) return true;
  return !('reach' in geometry && 'stack' in geometry);
}

function baseBlockers(document, frame, geometry) {
  const blockers = [];
  const constraints = isObject(frame.constraints) ? frame.constraints
    : isObject(document.constraints) ? document.constraints : {};
  if (constraints.frame_locked === true) blockers.push(blocker(TOPOLOGY_PRESET_REASONS.frameLocked));
  if (geometry.topology?.omit_seat_tube === true) {
    blockers.push(blocker(TOPOLOGY_PRESET_REASONS.seatTubeLess));
  }
  const stays = geometry.rear_triangle?.stays;
  if (isObject(stays) && Object.values(stays).some(stay => isObject(stay) && stay.start_host)) {
    blockers.push(blocker(TOPOLOGY_PRESET_REASONS.rearStayHost));
  }
  return blockers;
}

function resourceBlockers(document, frame, geometry, omits) {
  if (!omits.length) return [];
  const omitted = new Set(omits);
  const blockers = [];
  const accessories = list(firstDefined(document, frame, 'accessories'));
  const accessory = accessories.find(mount => omitted.has(isObject(mount) ? (mount.tube ?? 'down_tube') : 'down_tube'));
  if (accessory) blockers.push(blocker(TOPOLOGY_PRESET_REASONS.accessoryHost,
    tubeValues(accessory.tube ?? 'down_tube')));

  const cargo = firstDefined(document, frame, 'cargo');
  if (isObject(cargo) && isObject(cargo.frame_bag) && cargo.frame_bag.outline_mm == null) {
    blockers.push(blocker(TOPOLOGY_PRESET_REASONS.frameBagOutline));
  }

  const appearance = firstDefined(document, frame, 'appearance');
  const mark = list(appearance?.marks).find(entry => isObject(entry) && omitted.has(entry.tube));
  if (mark) blockers.push(blocker(TOPOLOGY_PRESET_REASONS.appearanceMark, tubeValues(mark.tube)));

  const pump = firstDefined(document, frame, 'pump');
  if (isObject(pump) && omitted.has(pump.tube ?? 'top_tube')) {
    blockers.push(blocker(TOPOLOGY_PRESET_REASONS.pumpHost, tubeValues(pump.tube ?? 'top_tube')));
  }

  const guides = list(firstDefined(document, frame, 'cables')?.guides);
  const guide = guides.find(entry => isObject(entry) && omitted.has(entry.tube ?? 'down_tube'));
  if (guide) blockers.push(blocker(TOPOLOGY_PRESET_REASONS.cableGuideHost,
    tubeValues(guide.tube ?? 'down_tube')));

  const overrides = isObject(geometry.tube_overrides) ? geometry.tube_overrides : {};
  const override = omits.find(tube => Object.hasOwn(overrides, tube));
  if (override) blockers.push(blocker(TOPOLOGY_PRESET_REASONS.customTube, tubeValues(override)));

  return blockers;
}

/** Destinations for an undoable frame type replacement, including from special families. */
export function topologyChoices() {
  return PRESET_DEFINITIONS.map(definition => ({...definition, topology:topologyFor(definition.id)}));
}

/**
 * Describe presets applicable through a topology-only geometry edit.
 *
 * Every entry has stable `id`, `order`, `labelKey`, `descriptionKey`,
 * `applyKey`, `touchHintKey`, `available` and `blockers`. Blockers are explicit
 * and carry a `code`, a localized `messageKey` and interpolation `values`.
 * A blocked preset is still listed so the UI can explain why it is unavailable.
 */
export function topologyPresets(document) {
  if (unsupportedDocument(document)) {
    const reason = blocker(TOPOLOGY_PRESET_REASONS.unsupportedDocument);
    return PRESET_DEFINITIONS.map(definition => Object.freeze({
      ...definition,
      touchHintKey: 'topology.preset.touchHint',
      available: false,
      blockers: Object.freeze([reason]),
      topology: clone(topologyFor(definition.id)),
    }));
  }
  const frame = frameOf(document);
  const geometry = geometryOf(frame);
  const base = baseBlockers(document, frame, geometry);
  return PRESET_DEFINITIONS.map(definition => {
    const blockers = base.length ? base.slice()
      : resourceBlockers(document, frame, geometry, definition.omits);
    return Object.freeze({
      ...definition,
      touchHintKey: 'topology.preset.touchHint',
      available: blockers.length === 0,
      blockers: Object.freeze(blockers),
      topology: clone(topologyFor(definition.id)),
    });
  });
}

/**
 * Build the single `project.geometry` transaction for one preset.
 *
 * The returned object carries only `changes.topology`. It never repeats frame
 * dimensions or component fields, and it is meant to be passed once to the
 * existing `commitProjectEdit` helper so undo covers the whole preset.
 */
export function topologyPresetPayload(document, presetId) {
  const preset = topologyPresets(document).find(entry => entry.id === presetId);
  if (!preset) {
    throw new TopologyPresetError(
      TOPOLOGY_PRESET_REASONS.unknownPreset,
      REASON_KEYS[TOPOLOGY_PRESET_REASONS.unknownPreset],
      {id: String(presetId)}, presetId);
  }
  if (!preset.available) {
    const reason = preset.blockers[0];
    throw new TopologyPresetError(reason.code, reason.messageKey, reason.values, presetId);
  }
  return {
    operation: 'project.geometry',
    changes: {topology: clone(preset.topology)},
  };
}

/** Return one preset/error message in Italian or English. */
export function topologyPresetMessage(key, language = 'it', values = {}) {
  const entry = TOPOLOGY_PRESET_MESSAGES[key];
  if (!entry) throw new Error('Unknown topology preset message: ' + key);
  const pattern = entry[language] ?? entry.en;
  if (pattern === undefined) throw new Error('Unknown topology preset language: ' + language);
  return pattern.replace(/\{([a-zA-Z]+)\}/g, (_, name) => String(values[name] ?? ''));
}
