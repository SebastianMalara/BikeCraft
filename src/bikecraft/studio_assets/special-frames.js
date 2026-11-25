import {bindMessage,bindAriaLabel,text} from './i18n.js';

// Both entry points consume project.special_frame.catalog; no family/variant
// templates or capability decisions are duplicated in this UI.
export function bindSpecialFrames({root,current,load,commit,edit,openCargo}) {
  let catalog=null,ready=false,busy=false,loading=false;
  const cards=[];
  const heading=document.createElement('h3');bindMessage(heading,'special.catalog.title');
  const help=document.createElement('p');bindMessage(help,'special.catalog.replace');
  const status=document.createElement('p');status.setAttribute('role','status');
  root.append(heading,help,status);
  function sync(){
    const doc=current(),locked=doc?.constraints?.frame_locked || doc?.constraints?.locked_fields?.length;
    for(const card of cards){
      const reason=!card.family.apply ? card.family.description_key : doc?.assembly_version ? 'special.catalog.assembly' : locked ? 'special.catalog.locked' : null;
      card.open.disabled=!ready||busy||Boolean(doc?.special_frame && doc.special_frame.family!==card.family.id);
      card.apply.disabled=!ready||busy||Boolean(reason);card.select.disabled=!ready||busy||!card.family.apply;
      card.reason.hidden=!reason;if(reason)bindMessage(card.reason,reason);
    }
  }
  function render(){
    for(const family of catalog.families){
      const card=document.createElement('section');card.className='topology-preset';card.dataset.specialFamily=family.id;
      const h=document.createElement('h4');bindMessage(h,family.label_key);
      const select=document.createElement('select');select.dataset.specialVariant=family.id;
      bindAriaLabel(select,family.label_key);
      // Choosing a preset is local UI state, not an ordinary geometry edit.
      for(const event of ['input','change'])select.addEventListener(event,e=>e.stopPropagation());
      for(const id of family.variants){const option=document.createElement('option');option.value=id;bindMessage(option,catalog.variants.find(v=>v.id===id)?.label_key??'special.catalog.studyOnly');select.append(option);}
      select.value=family.default_variant;
      const apply=document.createElement('button');apply.type='button';apply.dataset.specialApply=family.id;bindMessage(apply,(family.cargo_presets||family.launch_fields)?'cargo.configure':'special.catalog.apply');
      const reason=document.createElement('p');reason.id='special-reason-'+family.id;apply.setAttribute('aria-describedby',reason.id);
      const open=document.createElement('button');open.type='button';bindMessage(open,'special.catalog.edit');open.hidden=!family.apply||Boolean(family.launch_fields||family.cargo_presets);
      if(!family.apply){
        select.hidden=true;apply.hidden=true;
        open.hidden=!['beam','power_unit'].includes(family.id);
        bindMessage(open,family.id==='beam'?'beam.open':'special.power.open');
        open.setAttribute('aria-describedby',reason.id);
      }
      open.addEventListener('click',()=>edit(family.id));
      apply.addEventListener('click',async()=>{if(!ready||busy||apply.disabled)return;const snapshot=current(),variant=select.value;
        if(family.cargo_presets||family.launch_fields){
          openCargo(family,variant,(configuration,report)=>commit({family:family.id,variant,configuration,name:text(family.label_key)},snapshot,report));
          return;
        }
        busy=true;sync();try{
        const ok=await commit({family:family.id,variant},snapshot,error=>{status.textContent=error.message;});
        if(ok)bindMessage(status,'special.catalog.applied');
      }finally{busy=false;sync();}});
      card.append(h,select,apply,open,reason);root.append(card);cards.push({family,select,apply,reason,open});
    }
    sync();
  }
  return {sync,setReady(value){ready=value;sync();if(ready&&!catalog&&!loading){loading=true;load().then(data=>{catalog=data;render();}).catch(()=>bindMessage(status,'wizard.unavailable')).finally(()=>{loading=false;});}}};
}
