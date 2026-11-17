import {bindMessage, number} from './i18n.js';
import {LONGTAIL_PRESET} from './longtail-preset.js';
import {DECK_FIELDS, GEOMETRY_FIELDS, TIRE_FIELDS, WHEEL_SIZES} from './longtail.js';

// The existing study and the wizard use the same labels, units and input limits.
export function bindLongtailWizard(root) {
  const inputs = new Map();
  function field(target, key, min, max, optional = false) {
    const label = document.createElement('label'), caption = document.createElement('span');
    bindMessage(caption, 'longtail.field.' + key);
    const input = Object.assign(document.createElement('input'), {type:'number', step:'any', min, max, required:!optional});
    input.id = 'bike-wizard-longtail-' + key;
    label.append(caption, input); target.append(label); inputs.set(key, input);
  }
  const wheels = root.querySelector('[data-longtail-wheels]');
  for (const side of ['front','rear']) {
    const key = side + '_bsd', label = document.createElement('label'), caption = document.createElement('span');
    bindMessage(caption, 'longtail.field.' + key);
    const select = document.createElement('select'); select.id = 'bike-wizard-longtail-' + key;
    for (const size of WHEEL_SIZES) select.add(new Option(number(size,0) + ' mm',size));
    label.append(caption,select); wheels.append(label); inputs.set(key,select);
  }
  for (const [key,min,max] of TIRE_FIELDS) field(wheels,key,min,max);
  for (const [key,min,max] of DECK_FIELDS) field(root.querySelector('[data-longtail-deck]'),key,key==='deck_thickness_mm'?6:min,max);
  for (const [key,min,max] of GEOMETRY_FIELDS) field(root.querySelector('[data-longtail-geometry]'),key,min,max);
  field(root.querySelector('[data-longtail-load]'),'load_height_mm',0,1500,true);
  field(root.querySelector('[data-longtail-load]'),'load_width_mm',50,700,true);
  const defaults = {...LONGTAIL_PRESET.document.geometry, ...LONGTAIL_PRESET.configuration};
  for (const [key,input] of inputs) input.value = defaults[key] ?? '';
  return {
    reset() { for (const [key,input] of inputs) input.value = defaults[key] ?? ''; },
    write(values) { for (const [key,input] of inputs) input.value = values?.[key] ?? ''; },
    read() { return Object.fromEntries([...inputs].filter(([,input])=>input.value!=='').map(([key,input])=>[key,Number(input.value)])); },
    setVisible(visible) { root.hidden = !visible; for (const input of inputs.values()) input.required = visible && !input.id.includes('load_'); },
    focusError(message) {
      const key = /long.john|ahead of the bottom bracket/i.test(message) ? 'deck_front_from_axle_mm'
        : /clearance|thickness/i.test(message) ? (/thickness/i.test(message) ? 'deck_thickness_mm' : 'deck_top_from_axle_mm') : null;
      if (key) inputs.get(key).focus();
    },
  };
}
