// Source-pilot-only adapter. Studio owns its project, Worker and history.
import init, {host_mount,host_sync,host_error,host_accepted,host_unmount} from '/pilot-generated.js';
import {mountSleeveBridge} from '/host-sleeve-bridge.mjs';

export async function installStudioSleeve({entry, snapshot, commit, language, onUnavailable}) {
  await init();
  const dialog=document.createElement('dialog');dialog.className='leptos-sleeve-dialog';
  dialog.setAttribute('aria-labelledby','host-sleeve-title');
  const label=document.createElement('p');label.textContent='Editor sperimentale Leptos';
  const panel=document.createElement('div');
  const cancel=document.createElement('button');cancel.type='button';cancel.textContent='Annulla';
  dialog.append(label,panel,cancel);document.body.append(dialog);
  let bridge, listener, unavailableClose=false;
  function close() {if(dialog.open) { dialog.close();cleanup(); }}
  function cleanup() {
    bridge?.dispose();bridge=undefined;listener=undefined;
    delete window.__hostSleeveSubmit;
    if(unavailableClose) {unavailableClose=false;onUnavailable();} else entry.focus();
  }
  dialog.addEventListener('close',()=>{if(!dialog.open && bridge)cleanup();});
  cancel.addEventListener('click',close);
  dialog.addEventListener('cancel',event=>{event.preventDefault();close();});
  const intercept=event=>{
    // Other Studio languages retain the original localized editor.
    if(language()!=='it')return;
    event.stopImmediatePropagation();event.preventDefault();
    if(dialog.open)return;
    try {
      host_mount(panel);
      const host={snapshot,subscribe(fn){listener=fn;return ()=>{listener=undefined;};},
        async commit(value,expected,signal) {
          const result=await commit(value,expected,signal);
          if(result.unavailable && dialog.open) { unavailableClose=true;close(); }
          return result;
        }};
      bridge=mountSleeveBridge(host,{
        render:(state,ui)=>host_sync(JSON.stringify(state),ui.busy),
        error:message=>{host_error(message);queueMicrotask(()=>{if(dialog.open)dialog.querySelector('#host-sleeve-error')?.focus();});},
        accepted:()=>{host_accepted();close();},dispose:()=>host_unmount(),
      });
      window.__hostSleeveSubmit=value=>{void bridge.commit(value);};
      dialog.querySelector('form').addEventListener('invalid',event=>{
        const details=event.target.closest('details');if(details)details.open=true;
      },true);
      dialog.showModal();
      const initialFocus=document.activeElement;
      requestAnimationFrame(()=>{if(dialog.open && document.activeElement===initialFocus) dialog.querySelector('[name=length_mm]')?.focus();});
    } catch(error) {
      bridge?.dispose();bridge=undefined;host_unmount();delete window.__hostSleeveSubmit;
      // Let the existing editor handle the same click after a failed mount.
      const notice=document.createElement('p');notice.className='dialog-error';
      notice.textContent='Editor sperimentale non disponibile; resta attivo l’editor standard.';entry.after(notice);
      entry.removeEventListener('click',intercept,true);entry.click();
    }
  };
  entry.addEventListener('click',intercept,true);
  return {notify(){if(dialog.open && language()!=='it')close();else listener?.(snapshot());}};
}
