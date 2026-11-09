// A deliberately fake host. All project/history mutations live here, not in Leptos.
import init, {host_mount,host_sync,host_error,host_accepted,host_unmount} from '/pilot-generated.js';
import {mountSleeveBridge} from '/host-sleeve-bridge.mjs';
let project={name:'Host fixture',sleeve:null}, revision=1, locked=false, fail=false, hold=null;
const history=[],listeners=new Set(), calls=[];
const snapshot=()=>({revision:String(revision),ready:!locked,value:structuredClone(project.sleeve)});
const publish=()=>{for(const listener of listeners)listener(snapshot());};
const host={snapshot,subscribe(fn){listeners.add(fn);return ()=>listeners.delete(fn);},
  async commit(value,expected,signal){
    calls.push({value:structuredClone(value),expected});
    if(hold) await new Promise(resolve=>{hold.resolve=resolve;});
    if(signal.aborted || expected!==String(revision))return {ok:false,message:'stale'};
    if(locked)return {ok:false,message:'locked'};
    if(fail || value?.length_mm===300)return {ok:false,message:'Misure non valide.'};
    history.push(structuredClone(project));project.sleeve=structuredClone(value);revision++;publish();
    return {ok:true,revision:String(revision)};
  }};
await init();
host_mount(document.querySelector('#host-panel'));
document.querySelector('#host-sleeve-form').addEventListener('invalid',event=>{
  const details=event.target.closest('details'); if(details)details.open=true;
},true);
const bridge=mountSleeveBridge(host,{
  render:(state,ui)=>host_sync(JSON.stringify(state),ui.busy),
  error:message=>{host_error(message);queueMicrotask(()=>document.querySelector('#host-sleeve-error')?.focus());},
  accepted:()=>host_accepted(),dispose:()=>host_unmount(),
});
window.__hostSleeveSubmit=value=>{void bridge.commit(value);};
// Browser-test controls only; never exposed to normal Studio.
window.fakeSleeveHost={
  state:()=>structuredClone({project,revision,locked,history,calls,listeners:listeners.size}),
  lock:value=>{locked=value;publish();},
  replace:()=>{project={name:'Other fixture',sleeve:null};revision++;publish();},
  fail:value=>{fail=value;},
  hold:()=>{hold={};},
  release:()=>{const pending=hold;hold=null;pending?.resolve?.();},
  dispose:()=>bridge.dispose(),
};
