import {bindMessage, number, text} from './i18n.js';

const equipment = {
  front_fender: 'fender.front',
  rear_fender: 'fender.rear',
  rear_rack: 'rack.title',
};
const measures = {
  bb_height_mm: 'metrics.bbHeight',
  rear_wheel_gap_mm: 'useVariant.rearWheelGap',
  rear_clearance_mm: 'useVariant.rearClearance',
  front_fender_gap_mm: 'useVariant.frontGap',
  rear_fender_gap_mm: 'useVariant.rearGap',
  rack_tire_gap_mm: 'useVariant.rackGap',
  rack_fender_gap_mm: 'useVariant.rackFenderGap',
};
const presetLabels = {
  wheel_front: 'useVariant.frontWheelPreset',
  wheel_rear: 'useVariant.rearWheelPreset',
  tire_front: 'useVariant.frontTire',
  tire_rear: 'useVariant.rearTire',
};

export function bindUseVariant({dialog, entries, current, request, archive, apply}) {
  const get = id => dialog.querySelector('#use-variant-' + id);
  const form = dialog.querySelector('form');
  const field = name => form.elements.namedItem(name);
  const target = field('target'), tires = field('gravel_tires'), touring = get('touring');
  const review = get('review'), error = get('error');
  let original, opener, result, tireChoice, ticket = 0, pending = false, applying = false;
  const isCurrent = () => dialog.open && current() === original;

  function showError(id) {
    bindMessage(error, id);
    error.hidden = !id;
    if (id) error.focus();
  }

  function sync() {
    if (pending || applying) form.setAttribute('aria-busy', 'true');
    else form.removeAttribute('aria-busy');
    get('target').disabled = tires.disabled = pending || applying;
    const isTouring = target.value === 'touring';
    touring.hidden = !isTouring;
    touring.disabled = !isTouring || pending || applying;
    get('cancel').disabled = applying;
    get('preview').disabled = pending || applying;
    get('apply').disabled = pending || applying || !result?.changed;
  }

  function clearReview() {
    result = null;
    review.hidden = true;
    showError();
  }

  function row(key, value) {
    const term = document.createElement('dt'), description = document.createElement('dd');
    bindMessage(term, key);
    description.textContent = value;
    return [term, description];
  }

  function render() {
    const {before, after, changed, replaced_presets} = result;
    const missing = text('useVariant.unavailable');
    const mm = n => n === null ? missing : number(n, 1) + ' mm';
    const tire = ({width_mm, height_mm}) => number(width_mm, 1) + ' × ' + number(height_mm, 1) + ' mm';
    const difference = (from, to) => from === to ? from : from + ' → ' + to;
    const rows = ['front', 'rear'].flatMap(side => row('useVariant.' + side + 'Tire',
      difference(tire(before[side + '_tire']), tire(after[side + '_tire']))));
    for (const [part, label] of Object.entries(equipment)) {
      if (target.value === 'touring' || before[part]) {
        rows.push(...row(label, text(before[part] ? 'useVariant.kept' : after[part] ? 'useVariant.added' : 'useVariant.absent')));
      }
    }
    for (const [key, label] of Object.entries(measures)) {
      if (before[key] !== null || after[key] !== null || key === 'rear_wheel_gap_mm') {
        rows.push(...row(label, difference(mm(before[key]), mm(after[key]))));
      }
    }
    get('diff').replaceChildren(...rows);
    get('promote').hidden = !(changed && !original.wheels);
    get('replaced').hidden = !replaced_presets.length;
    bindMessage(get('replaced'), 'useVariant.replaced', {parts: replaced_presets.map(slot => text(presetLabels[slot])).join(', ')});
    get('unchanged').hidden = changed;
    review.hidden = false;
    get('review-title').scrollIntoView({block:'start'});
    get('review-title').focus({preventScroll:true});
  }

  function open(event, entry) {
    original = current();
    if (!original || dialog.open) return;
    opener = entry.returnTo ?? event.currentTarget;
    entry.beforeOpen?.();
    form.reset();
    tireChoice = undefined;
    target.value = 'gravel';
    tires.checked = true;
    for (const part of Object.keys(equipment)) {
      const input = field(part);
      const existing = Boolean(part === 'rear_rack' ? original.rack : original.fenders?.[part.split('_')[0]]);
      input.disabled = existing;
      input.checked = true;
      input.closest('label').querySelector('[data-existing]').hidden = !existing;
    }
    clearReview();
    sync();
    dialog.showModal();
    get('title').focus();
  }

  for (const entry of entries) entry.button.addEventListener('click', event => open(event, entry));
  get('cancel').addEventListener('click', () => dialog.close());
  dialog.addEventListener('cancel', event => { if (applying) event.preventDefault(); });
  dialog.addEventListener('close', () => {
    ++ticket;
    pending = false;
    const active = document.activeElement;
    if (active === document.body || dialog.contains(active)) opener?.focus();
  });
  form.addEventListener('change', event => {
    if (event.target === tires) tireChoice = tires.checked;
    if (event.target.name === 'target') tires.checked = tireChoice ?? target.value === 'gravel';
    clearReview();
    sync();
  });
  form.addEventListener('submit', async event => {
    event.preventDefault();
    if (pending || applying || !isCurrent()) return;
    const mine = ++ticket;
    clearReview();
    const options = {target:target.value, gravel_tires:tires.checked};
    for (const part of Object.keys(equipment)) {
      options[part] = !field(part).matches(':disabled') && field(part).checked;
    }
    pending = true;
    sync();
    try {
      const preview = await request(original, options);
      if (mine !== ticket || !dialog.open) return;
      if (!isCurrent()) return showError('wizard.projectChanged');
      // Controls are locked while this result is computed.
      result = preview;
      render();
    } catch (e) {
      if (mine === ticket && dialog.open) {
        showError(e.details?.[0]?.path === '/payload/options/gravel_tires' ? 'useVariant.rimError' : 'useVariant.previewError');
      }
    } finally {
      if (mine === ticket && dialog.open) { pending = false; sync(); }
    }
  });

  get('apply').addEventListener('click', async () => {
    if (pending || applying || !result?.changed) return;
    if (!isCurrent()) return showError('wizard.projectChanged');
    applying = true;
    showError();
    sync();
    try {
      await archive(original);
    } catch {
      applying = false;
      sync();
      return showError('useVariant.archiveError');
    }
    try {
      if (!isCurrent()) return showError('wizard.projectChanged');
      if (await apply(result.document, original, isCurrent)) dialog.close();
      else showError('useVariant.applyError');
    } finally { applying = false; sync(); }
  });

  return {setReady: ready => {
    const document = current();
    const frame = document?.frame ?? document;
    const ordinary = frame && !frame.special_frame && !frame.geometry?.longtail
      && !frame.geometry?.tandem_variant && !frame.geometry?.front_cargo;
    for (const entry of entries) {
      entry.button.hidden = !ordinary;
      entry.button.disabled = !ready;
    }
  }};
}
