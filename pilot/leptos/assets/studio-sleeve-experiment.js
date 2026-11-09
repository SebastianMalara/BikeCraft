// Opt-in pilot adapter. Studio owns its project, Worker and history.
import init, {host_mount,host_sync,host_error,host_unmount} from '/pilot-generated.js';
import {mountSleeveBridge} from '/host-sleeve-bridge.mjs';
import {bindMessage} from '/i18n.js';

export async function installStudioSleeve({entries, snapshot, commit, onUnavailable}) {
  await init();
  const dialog=document.createElement('dialog');dialog.className='leptos-sleeve-dialog';
  dialog.setAttribute('aria-labelledby','host-sleeve-title');
  const label=document.createElement('p');bindMessage(label,'sleeve.pilot');
  const panel=document.createElement('div');
  const cancel=document.createElement('button');cancel.type='button';bindMessage(cancel,'common.cancel');
  dialog.append(label,panel,cancel);document.body.append(dialog);
  let bridge, listener, unavailableClose=false, restoreFocus, restoreEntry, activeEntry, activeKey;
  function close() {if(dialog.open) { dialog.close();cleanup(); }}
  function cleanup() {
    bridge?.dispose();bridge=undefined;listener=undefined;
    delete window.__hostSleeveSubmit;
    if(unavailableClose) {unavailableClose=false;onUnavailable();}
    else if(activeEntry?.disabled) {
      restoreEntry=activeEntry;
      restoreFocus=activeEntry.closest('details')?.querySelector(':scope > summary');
      restoreFocus?.focus();
    } else activeEntry?.focus();
    activeEntry=undefined;activeKey=undefined;
  }
  dialog.addEventListener('close',()=>{if(!dialog.open && bridge)cleanup();});
  cancel.addEventListener('click',close);
  dialog.addEventListener('cancel',event=>{event.preventDefault();close();});
  const intercept=event=>{
    event.stopImmediatePropagation();event.preventDefault();
    if(dialog.open)return;
    const entry=event.currentTarget;
    const key=entries.find(item=>item.entry===entry)?.key;
    if(!key)return;
    activeEntry=entry;activeKey=key;
    const side=key==='seat_sleeve_lower'?'Lower':'Upper';
    try {
      host_mount(panel);
      const actions=panel.querySelector('.actions');actions.insertBefore(cancel,actions.querySelector('[type=submit]'));
      bindMessage(cancel,'common.cancel');
      const help=panel.querySelector('#host-sleeve-title + p');help.id='host-sleeve-help';
      dialog.setAttribute('aria-describedby',help.id);
      const bindings=[
        ['#host-sleeve-title','sleeve.title'+side],['#host-sleeve-help','sleeve.help'+side],
        ['[name=length_mm]','sleeve.length',true],['[name=wall_mm]','sleeve.wall',true],
        ['details summary','sleeve.position'],['[name=setback_mm]','sleeve.datum'+side,true],
        ['[name=radial_gap_mm]','sleeve.gap',true],['button[type=submit]','sleeve.apply'],
        ['#host-sleeve-remove','sleeve.remove'],
      ];
      for(const [selector,key,parent] of bindings) {
        const node=panel.querySelector(selector);bindMessage(parent ? node.parentElement : node,key);
      }
      const host={snapshot:()=>snapshot(key),subscribe(fn){listener=fn;return ()=>{listener=undefined;};},
        async commit(value,expected,signal) {
          const result=await commit(key,value,expected,signal);
          if(result.unavailable && dialog.open) { unavailableClose=true;close(); }
          return result;
        }};
      bridge=mountSleeveBridge(host,{
        render:(state,ui)=>{
          dialog.setAttribute('aria-busy',String(ui.busy));
          // Move focus before disabling its control. Do this synchronously so a
          // later user focus change is never overridden by a queued callback.
          if(ui.busy && dialog.open) {
            const active=document.activeElement;
            const fields=dialog.querySelector('fieldset');
            const apply=dialog.querySelector('[type=submit]');
            const remove=dialog.querySelector('#host-sleeve-remove');
            if(fields?.contains(active) || active===apply || active===remove) cancel.focus();
          }
          host_sync(JSON.stringify(state),ui.busy);
        },
        error:message=>{host_error(message);queueMicrotask(()=>{if(dialog.open)dialog.querySelector('#host-sleeve-error')?.focus();});},
        accepted:()=>close(),dispose:()=>host_unmount(),
      });
      window.__hostSleeveSubmit=value=>{host_error('');void bridge.commit(value);};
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
      bindMessage(notice,'sleeve.pilotUnavailable');entry.after(notice);
      entry.removeEventListener('click',intercept,true);entry.click();
    }
  };
  for(const {entry} of entries)entry.addEventListener('click',intercept,true);
  return {notify(){
    if(restoreFocus && !restoreEntry.disabled) {
      if(document.activeElement===restoreFocus)restoreEntry.focus();
      restoreFocus=undefined;restoreEntry=undefined;
    }
    if(listener)listener(snapshot(activeKey));
  }};
}
