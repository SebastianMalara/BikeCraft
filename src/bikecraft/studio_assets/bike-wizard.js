import {bindMessage, number, text} from './i18n.js';
import {bindFrontCargo} from './front-cargo.js';
import {bindStationLaunch} from './station-launch.js';
import {ASSISTED_FIELDS, AVATAR_FIELDS, BODY_FIELDS, bodyFieldset, profileOf, riderOf} from './rider-profile.js';

// Studio bike wizard: use, topology, rider profile, declared posture, review. Every step is resolved by the
// portable wizard contract (version 2) on the local service; the open project is replaced only
// when the user confirms the review. Special uses apply the shared family model;
// tandem and long john then open the family controls.
const RIDER = AVATAR_FIELDS;
let TOPOLOGIES = [];
const POSTURES = ['none', 'aero', 'sport', 'endurance', 'upright'];
const WHEELS = ['406', '451'];
const STEP_KEYS = {use: 'bikeWizard.step.use', topology: 'bikeWizard.step.topology', rider: 'bikeWizard.step.rider',
  posture: 'bikeWizard.step.posture', review: 'bikeWizard.step.review'};

export function bindBikeWizard({entries, dialog, request, current, isDirty, replace, openStudy, cargoPreview}) {
  const get = id => dialog.querySelector('#bike-wizard-' + id);
  const form = get('form');
  const roadSetup = get('road-setup');
  const body = bodyFieldset(get('body-fields'), 'bike-wizard-body-', {prefillContainer: get('body-prefill-box')});
  const station = bindStationLaunch(get('station'),cargoPreview);
  const cargo=bindFrontCargo(get('cargo'),cargoPreview);
  let state, ticket = 0, pending = false, committing = false, original, opener;

  function radio(name, value, labelKey, hintKey, {disabled = false, hintValues} = {}) {
    const label = document.createElement('label');
    label.className = 'wizard-choice';
    const input = document.createElement('input');
    Object.assign(input, {type: 'radio', name, value, disabled});
    const caption = document.createElement('span');
    const title = document.createElement('strong');
    bindMessage(title, labelKey);
    caption.append(title);
    if (hintKey) {
      const hint = document.createElement('small');
      bindMessage(hint, hintKey, hintValues);
      caption.append(hint);
    }
    label.append(input, caption);
    if (disabled) label.classList.add('unavailable');
    return label;
  }
  function checked(name) {
    return form.querySelector(`input[name="${name}"]:checked`)?.value;
  }
  function check(name, value) {
    for (const input of form.querySelectorAll(`input[name="${name}"]`)) input.checked = input.value === value;
  }

  function error(key = '', values) {
    const target = get('error');
    if (key) bindMessage(target, key, values); else target.textContent = '';
    target.hidden = !key;
  }
  function busy(value) {
    pending = value;
    if (value) form.setAttribute('aria-busy', 'true'); else form.removeAttribute('aria-busy');
    for (const el of form.querySelectorAll('input, select, button')) if (el.id !== 'bike-wizard-cancel') el.disabled = value || el.dataset.unavailable === 'true';
    get('cancel').disabled = committing;
    if (!value) {
      const step = state?.draft.step;
      get('back').hidden = !state?.previous_step;
      get('next').hidden = !state || step === 'review';
      get('confirm').hidden = !state || step !== 'review';
    }
  }

  function renderUses() {
    const list = get('uses');
    list.replaceChildren();
    for (const use of state.uses) {
      const family=state.special_frames.families.find(f=>f.id===use);
      list.append(radio('bike-use',use,family?.label_key ?? 'bikeWizard.use.'+use,
        family?.description_key ?? 'bikeWizard.use.'+use+'Hint'));
      if (use === 'road') list.append(roadSetup);
    }
    for (const use of state.unavailable_uses) {
      const family=state.special_frames.families.find(f=>f.id===use);
      const choice = radio('bike-use',use,family?.label_key ?? 'bikeWizard.use.'+use,family?.description_key ?? 'bikeWizard.use.'+use+'Unavailable',{disabled:true});
      choice.querySelector('input').dataset.unavailable = 'true';
      list.append(choice);
    }
  }
  function syncUseDetails() {
    const use = checked('bike-use');
    roadSetup.hidden = use !== 'road';
    get('minivelo').hidden = use !== 'minivelo';
    const layout=state.special_frames.families.find(f=>f.id===use && f.launch_fields);
    station.show(layout, checked('bike-topology')||layout?.default_variant);
    const family=state.special_frames.families.find(f=>f.id===use && f.cargo_presets);
    cargo.show(family, family?.default_variant);
    if(family) get('name').placeholder=text(family.label_key);
    get('special').hidden=true;
  }

  function useLabel(use) {
    return text(state.special_frames.families.find(f => f.id === use)?.label_key ?? 'bikeWizard.use.' + use);
  }

  function renderStep(use) {
    const {steps, draft} = state;
    const step = text('bikeWizard.stepOf', {
      n: steps.indexOf(draft.step) + 1, total: steps.length, name: text(STEP_KEYS[draft.step]),
    });
    get('step').textContent = use ? step + ' · ' + useLabel(use) : step;
  }

  function summaryRows(summary) {
    const rows = [
      ['project.name', summary.name],
      ['bikeWizard.summary.use', useLabel(summary.use)],
      ...(summary.front_cargo ? [] : [['project.initialGeometry', text('preset.' + summary.preset)]]),
      ['panel.topology', text('topology.preset.' + TOPOLOGIES.find(([id]) => id === summary.topology)[1] + '.label')],
      ['wizard.frontBsd', number(summary.front_bsd_mm, 0) + ' mm'],
      ['wizard.rearBsd', number(summary.rear_bsd_mm, 0) + ' mm'],
      ['wizard.reach', number(summary.reach_mm, 1) + ' mm'],
      ['wizard.stack', number(summary.stack_mm, 1) + ' mm'],
      ...(summary.minivelo ? [
        ['metrics.bbHeight', number(summary.minivelo.bb_height_mm, 1) + ' mm'],
        ['bikeWizard.minivelo.clearance', number(summary.minivelo.min_clearance_mm, 1) + ' mm'],
      ] : []),
      ...(summary.longtail ? [
        ['bikeWizard.longtail.members', String(summary.longtail.member_ids.length)],
        ['longtail.metric.clearance', number(summary.longtail.clearance_mm, 1) + ' mm'],
      ] : []),
    ];
    if(summary.tandem) rows.push(['cargo.field.wheelbase_mm',number(summary.tandem.wheelbase_mm,1)+' mm']);
    if (summary.front_cargo) {
      rows.push(['cargo.field.wheelbase_mm', number(summary.front_cargo.wheelbase_mm,1)+' mm']);
    } else if (summary.special_study) {
      rows.push(['bikeWizard.summary.study', text(summary.special_study === 'tandem' ? 'special.tandem.entry' : 'special.bakfiets.entry')]);
    } else {
      const measured = summary.body_measurements;
      const estimatedSet = new Set(measured?.estimated_fields ?? []);
      const groupCode = measured?.reference_group === 'male' ? 'M' : measured?.reference_group === 'female' ? 'F' : '';
      rows.push(['bikeWizard.summary.body', measured
        ? BODY_FIELDS.filter(([key]) => measured[key] != null)
          .map(([key]) => {
            const base = text('riderProfile.field.' + key) + ' ' + number(measured[key], 0) + ' mm';
            return estimatedSet.has(key) && groupCode
              ? base + ' (' + text('riderProfile.badge.estimated', {code: groupCode}) + ')'
              : base;
          }).join(' · ')
          + ' · ' + text('riderProfile.provenance.' + measured.provenance)
        : text('bikeWizard.summary.none')]);
      rows.push(['bikeWizard.summary.posture', summary.posture_preference
        ? text('bikeWizard.posture.' + summary.posture_preference) : text('riderProfile.posture.none')]);
      rows.push(['bikeWizard.summary.avatar', !summary.avatar ? text('bikeWizard.summary.none')
        : summary.avatar_basis === 'example' ? text('riderProfile.avatar.example')
        : summary.avatar_basis === 'profile_estimated'
          ? text('bikeWizard.summary.avatarEstimated', {
            values: RIDER.map(key => text('fit.axis.' + key) + ' ' + number(summary.avatar[key], 0)).join(' · ') + ' mm',
          })
        : RIDER.map(key => text('fit.axis.' + key) + ' ' + number(summary.avatar[key], 0)).join(' · ') + ' mm']);
      rows.push(['bikeWizard.summary.document', text(summary.road_setup === 'equipped'
        ? (summary.rider_saved ? 'bikeWizard.road.withRider' : 'bikeWizard.road.equipped')
        : (summary.rider_saved ? 'bikeWizard.summary.assembly' : 'bikeWizard.summary.frame'))]);
    }
    return rows;
  }

  function render(focus = true) {
    const {draft, summary} = state, answers = draft.answers;
    if (!TOPOLOGIES.length) {
      TOPOLOGIES=state.special_frames.variants.map(v=>[v.id,v.label_key.split('.')[2]]);
      // Each ordinary layout says what it changes in the tubes.
      for(const v of state.special_frames.variants)get('topologies').append(radio('bike-topology',v.id,v.label_key,v.label_key.replace(/\.label$/,'.description')));
    }
    for (const name of Object.keys(STEP_KEYS)) get(name).hidden = draft.step !== name;
    renderStep(summary.use);
    const progress = get('progress');
    progress.replaceChildren(...state.steps.map(step => {
      const item = document.createElement('li');
      bindMessage(item, STEP_KEYS[step]);
      if (step === draft.step) item.setAttribute('aria-current', 'step');
      return item;
    }));
    if (!get('uses').childElementCount) renderUses();
    check('bike-use', answers.use ?? summary.use);
    check('road-setup', answers.road_setup ?? 'equipped');
    check('bike-wheel', answers.wheel_format ?? summary.wheel_format ?? '406');
    get('name').value = answers.name ?? '';
    get('name').placeholder = summary.name;
    syncUseDetails();
    if (['tandem','longtail'].includes(summary.use)) station.show(state.special_frames.families.find(f=>f.id===summary.use),summary.topology,answers[summary.use]??summary[summary.use]?.inputs);
    check('bike-topology', answers.topology ?? summary.topology);
    // For a special frame the layout is the front of the same project: say so only there.
    get('topology-special').hidden = !state.special_frames.families.some(f=>f.id===summary.use);
    bindMessage(get('topology-default'), 'bikeWizard.topologyDefault', {
      use: text(state.special_frames.families.find(f=>f.id===summary.use)?.label_key ?? 'bikeWizard.use.' + summary.use),
      name: text('topology.preset.' + TOPOLOGIES.find(([id]) => id === summary.topology_default)[1] + '.label')});
    for (const key of RIDER) get(key).value = answers[key] ?? '';
    body.write({
      ...Object.fromEntries([...BODY_FIELDS.map(([key]) => key), ...ASSISTED_FIELDS].map(key => [key, answers['body_' + key]])),
      reference_group: answers.body_reference_group ?? null,
      prefill_method: answers.body_prefill_method ?? null,
      estimated_fields: answers.body_estimated_fields ?? null,
    });
    get('provenance').value = answers.body_provenance ?? 'self_measured';
    if (RIDER.some(key => answers[key] != null)) get('avatar').open = true;
    // The open project's profile is offered, never copied implicitly, into the new project.
    const saved = profileOf(riderOf(original));
    get('copy-row').hidden = !(saved.body || saved.posture || saved.avatarBasis === 'entered' || saved.avatarBasis === 'unknown');
    check('bike-posture', answers.posture ?? 'none');
    const list = get('summary');
    list.replaceChildren();
    for (const [key, value] of summaryRows(summary)) {
      const term = document.createElement('dt'), description = document.createElement('dd');
      bindMessage(term, key); description.textContent = value; list.append(term, description);
    }
    get('review-minivelo').hidden = summary.use !== 'minivelo';
    get('review-study').hidden = !summary.special_study;
    if (summary.special_study) bindMessage(get('review-study'), 'bikeWizard.review.' + summary.special_study);
    get('review-posture').hidden = Boolean(summary.special_study || summary.front_cargo || summary.tandem);
    get('copy-status').textContent = '';
    get('discard').hidden = !isDirty();
    busy(false); cargo.sync(); station.sync();
    if (focus) {
      get('body').scrollTop = 0;
      get('step').focus();
    }
  }

  function answers() {
    switch (state.draft.step) {
      case 'use': {
        const use = checked('bike-use');
        const family=state.special_frames.families.find(f=>f.id===use && (f.cargo_presets||f.launch_fields));
        return {use, road_setup: use === 'road' ? checked('road-setup') : null,
          name: get('name').value.trim() || (family ? text(family.label_key) : null), wheel_format: use === 'minivelo' ? checked('bike-wheel') : null,
          front_cargo: get('cargo').hidden ? null : cargo.read(), tandem:use==='tandem'?station.read():null, longtail:use==='longtail'?{...state.draft.answers.longtail,...station.read()}:null};
      }
      // A choice equal to the use's proposal stays a default, so changing the use later updates it
      // and the proposed posture alone does not save a rider (the project stays a frame).
      case 'topology': {
        const topology = checked('bike-topology');
        return {topology: topology === state.summary.topology_default ? null : topology};
      }
      case 'rider': {
        const values = body.read();
        const meta = body.readMeta();
        const given = Object.values(values).some(value => value !== null);
        return {
          ...Object.fromEntries(Object.entries(values).map(([key, value]) => ['body_' + key, value])),
          body_provenance: given ? get('provenance').value : null,
          body_reference_group: given ? meta.reference_group : null,
          body_prefill_method: given ? meta.prefill_method : null,
          body_estimated_fields: given ? meta.estimated_fields : null,
          ...Object.fromEntries(RIDER.map(key => [key, get(key).value === '' ? null : get(key).valueAsNumber])),
        };
      }
      case 'posture': {
        const posture = checked('bike-posture');
        return {posture: posture === 'none' ? null : posture};
      }
      default: return undefined;
    }
  }
  function riderComplete() {
    if (state.draft.step !== 'rider') return true;
    const given = RIDER.filter(key => get(key).value !== '').length;
    if (given === 0 || given === RIDER.length) return true;
    error('bikeWizard.riderIncomplete');
    get('avatar').open = true;
    get(RIDER.find(key => get(key).value === '')).focus();
    return false;
  }

  async function perform(payload, {focus = true} = {}) {
    const mine = ++ticket;
    busy(true); error();
    try {
      const result = await request(payload);
      if (mine !== ticket || !dialog.open) return;
      state = result; get('retry').hidden = true; render(focus);
    } catch (e) {
      if (mine !== ticket || !dialog.open) return;
      error(e.status >= 500 || e instanceof TypeError || e.name === 'TimeoutError' ? 'wizard.unavailable' : 'wizard.invalid');
      if (!state) get('retry').hidden = false;
      get('error').focus();
      if (checked('bike-use') === 'longtail' && e.status === 422) {
        busy(false);
        get('error').focus();
      }
    } finally { if (mine === ticket && dialog.open) busy(false); }
  }
  function cancel() {
    if (committing) return;
    ++ticket; pending = false; dialog.close();
  }
  function open(event) {
    if (pending || committing) return;
    opener = event.currentTarget;
    original = current(); state = undefined;
    station.show(null); cargo.show(null);
    get('uses').replaceChildren();
    for (const name of Object.keys(STEP_KEYS)) get(name).hidden = true;
    get('retry').hidden = true; error(); dialog.showModal();
    perform({action: 'start', version: 2});
  }
  for (const entry of entries) entry.addEventListener('click', open);
  get('cancel').addEventListener('click', cancel);
  get('retry').addEventListener('click', () => { if (!pending) perform({action: 'start', version: 2}); });
  dialog.addEventListener('cancel', event => { event.preventDefault(); cancel(); });
  dialog.addEventListener('close', () => {
    ++ticket; pending = false;
    if (!committing && (document.activeElement === document.body || dialog.contains(document.activeElement))) opener?.focus();
  });
  form.addEventListener('change', event => {
    if (event.target.name === 'bike-use') {
      syncUseDetails();
      renderStep(checked('bike-use'));
    }
  });
  get('copy-profile').addEventListener('click', () => {
    const rider = riderOf(original);
    const saved = profileOf(rider);
    body.write(saved.body);
    get('provenance').value = saved.provenance ?? 'self_measured';
    if (saved.posture) state = {...state, draft: {...state.draft, answers: {...state.draft.answers, posture: saved.posture}}};
    if (rider && (saved.avatarBasis === 'entered' || saved.avatarBasis === 'unknown')) {
      for (const key of RIDER) get(key).value = rider[key];
      get('avatar').open = true;
    }
    bindMessage(get('copy-status'), 'bikeWizard.copied');
  });
  form.addEventListener('invalid', event => {
    for (let group = event.target.closest('details'); group; group = group.parentElement?.closest('details')) group.open = true;
  }, true);
  form.addEventListener('submit', async event => {
    event.preventDefault();
    if (pending || !state || !form.reportValidity() || !riderComplete()) return;
    const currentDraft=state.draft;
    if(currentDraft.step==='use' && !(await station.valid()))return;
    if(currentDraft.step==='use' && !get('cargo').hidden && !(await cargo.valid()))return;
    if(!dialog.open || pending || state.draft!==currentDraft)return;
    perform({action: 'update', draft: state.draft, answers: answers(), move: 'next'});
  });
  get('back').addEventListener('click', () => { if (!pending && state) perform({action: 'update', draft: state.draft, move: 'back'}); });
  get('confirm').addEventListener('click', async () => {
    if (pending || !state || state.draft.step !== 'review') return;
    if (current() !== original) { error('wizard.projectChanged'); get('error').focus(); return; }
    if (isDirty() && !window.confirm(text('bikeWizard.discardConfirm'))) return;
    const mine = ++ticket; committing = true; busy(true); error();
    try {
      const result = await request({action: 'confirm', draft: state.draft});
      if (mine !== ticket || !dialog.open || current() !== original) {
        if (dialog.open) { error('wizard.projectChanged'); get('error').focus(); }
        return;
      }
      await replace(result.document, dialog, () => { error('wizard.invalid'); get('error').focus(); });
      if (!dialog.open) {
        if (result.summary.special_study) openStudy(result.summary.special_study);
        else opener?.focus();
      }
    } catch (e) {
      if (mine === ticket && dialog.open) { error(e.status >= 500 || e instanceof TypeError ? 'wizard.unavailable' : 'wizard.invalid'); get('error').focus(); }
    } finally { committing = false; if (mine === ticket && dialog.open) busy(false); }
  });

  // Static choices are built once; their copy follows the Studio language.
  for (const id of ['equipped', 'frame']) {
    get('road-setups').append(radio('road-setup', id, 'bikeWizard.road.' + id, 'bikeWizard.road.' + id + 'Hint'));
  }
  const postures = get('postures');
  for (const id of POSTURES) postures.append(radio('bike-posture', id, id === 'none' ? 'riderProfile.posture.none' : 'bikeWizard.posture.' + id, 'bikeWizard.posture.' + id + 'Hint'));
  const wheels = get('wheels');
  for (const id of WHEELS) wheels.append(radio('bike-wheel', id, 'bikeWizard.wheel.' + id, null));
  return {dialog};
}
