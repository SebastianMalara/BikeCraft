import {bindMessage, number, text} from './i18n.js';

export function bindProjectWizard({entry, initialDialog, dialog, request, presets, current, isDirty, replace, download, returnFocus}) {
  const get = id => dialog.querySelector('#wizard-' + id);
  const form = dialog.querySelector('#wizard-form');
  let state, ticket=0, pending=false, committing=false, original;
  const controls = () => [...form.querySelectorAll('input, select, button')].filter(el => el.id !== 'wizard-cancel');
  function error(key='') {
    const target=get('error');
    if (key) bindMessage(target,key); else target.textContent='';
    target.hidden=!key;
  }
  function busy(value) {
    pending=value;
    if (value) form.setAttribute('aria-busy','true'); else form.removeAttribute('aria-busy');
    controls().forEach(el => {el.disabled=value;});
    get('cancel').disabled=committing;
    if (!value) {
      get('back').hidden=!state?.previous_step;
      get('skip').hidden=!state || state.draft.step==='review';
      get('next').hidden=!state || state.draft.step==='review';
      get('confirm').hidden=!state || state.draft.step!=='review';
      get('export').disabled=!state;
    }
  }
  function render(focus=true) {
    const {draft,summary}=state, answers=draft.answers;
    for (const name of ['preset','wheels','geometry','review']) get(name).hidden=draft.step!==name;
    bindMessage(get('step'),'wizard.step.'+draft.step);
    get('name').value=answers.name ?? '';
    get('name').placeholder=summary.name;
    get('preset-choice').replaceChildren(...presets().map(option=>option.cloneNode(true)));
    get('preset-choice').value=answers.preset ?? summary.preset;
    get('wheel-format').value=answers.wheel_format ?? 'preset';
    for (const name of ['reach','stack']) {
      const input=get(name); input.value=answers[name+'_mm'] ?? '';
      input.placeholder=number(summary[name+'_mm'],1);
    }
    const summaryRows=[['project.name',summary.name],['project.initialGeometry',text('preset.'+summary.preset)],
      ['wizard.frontBsd',number(summary.front_bsd_mm,1)+' mm'],['wizard.rearBsd',number(summary.rear_bsd_mm,1)+' mm'],
      ['wizard.reach',number(summary.reach_mm,1)+' mm'],['wizard.stack',number(summary.stack_mm,1)+' mm']];
    const list=get('summary'); list.replaceChildren();
    for (const [key,value] of summaryRows) {
      const term=document.createElement('dt'), description=document.createElement('dd');
      bindMessage(term,key); description.textContent=value; list.append(term,description);
    }
    get('discard').hidden=!isDirty();
    busy(false);
    if (focus) get('step').focus();
  }
  function answers() {
    switch(state.draft.step) {
      case 'preset': return {preset:get('preset-choice').value, name:get('name').value.trim() || null};
      case 'wheels': return {wheel_format:get('wheel-format').value};
      case 'geometry': return Object.fromEntries(['reach','stack'].map(name=>[name+'_mm',get(name).value==='' ? null : get(name).valueAsNumber]));
      default: return undefined;
    }
  }
  async function perform(payload, {focus=true, onSuccess}={}) {
    const mine=++ticket;
    busy(true);error();
    try {
      const result=await request(payload);
      if (mine!==ticket || !dialog.open) return;
      state=result; get('retry').hidden=true; render(focus); onSuccess?.(result);
    } catch (e) {
      if (mine!==ticket || !dialog.open) return;
      error(e.status >= 500 || e instanceof TypeError || e.name==='TimeoutError' ? 'wizard.unavailable' : payload.action==='resume' ? 'wizard.invalidDraft' : 'wizard.invalid');
      if (!state) get('retry').hidden=false;
      get('error').focus();
    } finally {if (mine===ticket && dialog.open) busy(false);}
  }
  function cancel() {
    if (committing) return;
    ++ticket; pending=false; dialog.close();
  }
  entry.addEventListener('click',()=>{
    if (pending) return;
    initialDialog.close(); original=current(); state=undefined;
    get('draft-options').open=false; get('retry').hidden=true; error();dialog.showModal();
    perform({action:'start'});
  });
  get('cancel').addEventListener('click',cancel);
  get('retry').addEventListener('click',()=>{if (!pending) perform({action:'start'});});
  dialog.addEventListener('cancel',event=>{event.preventDefault();cancel();});
  dialog.addEventListener('close',()=>{if (dialog.open) return;++ticket;pending=false;if (!committing && (document.activeElement===document.body || dialog.contains(document.activeElement))) returnFocus();});
  form.addEventListener('submit',event=>{
    event.preventDefault(); if (pending || !state || !form.reportValidity()) return;
    perform({action:'update',draft:state.draft,answers:answers(),move:'next'});
  });
  get('back').addEventListener('click',()=>{if (!pending && state) perform({action:'update',draft:state.draft,move:'back'});});
  get('skip').addEventListener('click',()=>{if (!pending && state) perform({action:'update',draft:state.draft,move:'next'});});
  get('export').addEventListener('click',()=>{
    if (pending || !state || !form.reportValidity()) return;
    perform({action:'update',draft:state.draft,answers:answers(),move:'stay'}, {focus:false,onSuccess:result=>download(JSON.stringify(result.draft,null,2)+'\n','application/json','bikecraft-wizard-draft.json')});
  });
  get('import').addEventListener('change',async event=>{
    const file=event.target.files?.[0];event.target.value='';if (!file || pending) return;
    const mine=++ticket;busy(true);error();
    try {
      if (file.size>512000) throw new Error('size');
      const draft=JSON.parse(await file.text());
      if (mine!==ticket || !dialog.open) return;
      await perform({action:'resume',draft});
    } catch {
      if (mine===ticket && dialog.open) {error('wizard.invalidDraft');get('error').focus();}
    } finally {if (mine===ticket && dialog.open) busy(false);}
  });
  get('confirm').addEventListener('click',async()=>{
    if (pending || !state || state.draft.step!=='review') return;
    if (current()!==original) {error('wizard.projectChanged');get('error').focus();return;}
    if (isDirty() && !window.confirm(text('project.discardConfirm'))) return;
    const mine=++ticket;committing=true;busy(true);error();
    try {
      const result=await request({action:'confirm',draft:state.draft});
      if (mine!==ticket || !dialog.open || current()!==original) {if (dialog.open) {error('wizard.projectChanged');get('error').focus();}return;}
      await replace(result.document,dialog,()=>{error('wizard.invalid');get('error').focus();});
    } catch (e) {if (mine===ticket && dialog.open) {error(e.status>=500 || e instanceof TypeError ? 'wizard.unavailable':'wizard.invalid');get('error').focus();}}
    finally {committing=false;if (mine===ticket && dialog.open) busy(false);}
  });
  return {dialog};
}
