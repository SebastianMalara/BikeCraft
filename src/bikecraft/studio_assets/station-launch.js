import {bindMessage} from './i18n.js';
import {mountDiagrams} from './panels/diagram.js';

// Member endpoints and axle centres share the ground pose used by the main drawing.
function draw(svg, result) {
  const tandem=result.family==='tandem';
  const {points:p,members}=result.tandem || result.launch_drawing;
  const g=result.document.geometry;
  const rr=g.rear_bsd/2+g.rear_tire_height, rf=g.front_bsd/2+g.front_tire_height;
  const width=p.front_axle[0]+rf-p.rear_axle[0]+rr;
  const ground=p.rear_axle[2]-rr;
  const top=Math.max(p.head_top[2],p.seat_top[2],p.front_axle[2]+rf,p.rear_axle[2]+rr,
    ...members.flatMap(m=>[m.start[2]+m.diameter_mm/2,m.end[2]+m.diameter_mm/2]));
  const scale=Math.min(276/width,98/(top-ground));
  const x=a=>(306-width*scale)/2+(a[0]-p.rear_axle[0]+rr)*scale;
  const y=a=>119-(a[2]-p.rear_axle[2]+rr)*scale;
  const pos=a=>[x(a),y(a)];
  const circle=(a,r)=>'M'+(x(a)-r)+','+y(a)+'a'+r+','+r+' 0 1 0 '+2*r+',0a'+r+','+r+' 0 1 0 '+(-2*r)+',0Z';
  const tube=(a,b,d)=>{
    const dx=x(b)-x(a),dy=y(b)-y(a),len=Math.hypot(dx,dy);
    if(len<0.05)return circle(a,d*scale/2);
    const u=-dy/len*d*scale/2,v=dx/len*d*scale/2;
    return 'M'+[x(a)+u,y(a)+v]+'l'+[dx,dy]+'l'+[-2*u,-2*v]+'l'+[-dx,-dy]+'Z';
  };
  const [wheels,frame,inset]=svg.querySelectorAll('.diagram-part');
  wheels.classList.add('cargo-wheels');frame.classList.add('cargo-frame');
  wheels.setAttribute('fill-rule','evenodd');
  wheels.setAttribute('d',[[p.rear_axle,rr],[p.front_axle,rf]].map(([a,r])=>circle(a,r*scale)+circle(a,r*scale-2.5)).join(' '));
  const stock=[[p.bb,p.seat_top,g.seat_od],[p.rear_axle,p.seat_top,17],[p.rear_axle,p.bb,22],[p.head_bottom,p.head_top,g.head_od],[p.fork_crown,p.front_axle,25]];
  if(!g.topology.omit_top_tube)stock.push([p.seat_top,p.head_top,32]);
  if(!g.topology.omit_down_tube)stock.push([p.bb,p.head_bottom,38]);
  frame.setAttribute('d',[...stock,...members.map(m=>[m.start,m.end,m.diameter_mm])].map(t=>tube(...t)).join(' '));
  const member=id=>members.find(m=>m.id===id);
  const dimension=(a,b,l)=>['M'+a+'L'+b+' M'+a+'l-2,3 M'+b+'l2,-3',...l];
  const wheel=dimension([x(p.rear_axle),140],[x(p.front_axle),140],[(x(p.rear_axle)+x(p.front_axle))/2,140]);
  let marks;
  if(tandem){
    const cap=member('captain-seat').start,bb=pos(p.bb),st=pos(p.seat_top);
    const mid=(x(cap)+bb[0])/2;
    marks=[dimension([bb[0],110],[x(cap),110],[mid,110]),
      dimension([bb[0]-30,bb[1]],[st[0]-30,st[1]],[(bb[0]+st[0])/2-30,(bb[1]+st[1])/2-5]),
      ['M'+[bb[0]-24,bb[1]]+'H'+bb[0]+'L'+st+' M'+[bb[0]-17,bb[1]]+'q0,-12 12,-16',bb[0]-9,bb[1]-15],
      ['M'+bb+'H'+(x(cap)+13)+'V'+y(cap)+'H'+x(cap)+' M'+[x(cap)+13,y(cap)]+'l8,-10',x(cap)+21,y(cap)-10],wheel];
    inset.setAttribute('d','');
  }else{
    const rail=member('longtail-rail-left'),ax=x(p.rear_axle),ay=y(p.rear_axle);
    const front=x(rail.start),back=x(rail.end),top=y(rail.start)-rail.diameter_mm*scale/2;
    const half=Math.min(15,g.longtail.deck_width_mm*0.035);
    inset.setAttribute('d','M218,'+(15-half)+'h58v'+2*half+'h-58Z');
    marks=[dimension([back,top-12],[front,top-12],[(back+front)/2,top-12]),
      dimension([ax-13,ay],[ax-13,top],[ax-13,(ay+top)/2]),
      dimension([ax,ay+18],[front,ay+18],[(ax+front)/2,ay+18]),
      dimension([283,15-half],[283,15+half],[283,15]),wheel];
  }
  svg.querySelectorAll('.diagram-measure').forEach((m,i)=>{
    const [d,cx,cy]=marks[i];m.firstElementChild.setAttribute('d',d);
    for(const [tag,attrs] of [['circle',{cx,cy}],['text',{x:cx,y:cy}]]){
      for(const [k,v] of Object.entries(attrs))m.querySelector(tag).setAttribute(k,v);
    }
  });
}

function mount(root,family,preview){
  const grid=document.createElement('div');grid.className='input-grid cargo-inputs';
  const status=document.createElement('p');status.setAttribute('role','status');status.hidden=true;
  root.append(grid,status);
  const defs=[...family.launch_fields,{key:'wheelbase_mm',label_key:'cargo.field.wheelbase_mm'}];
  const controls=defs.map((f,i)=>{
    const label=document.createElement('label'),caption=document.createElement('span');
    bindMessage(caption,f.label_key);
    const input=Object.assign(document.createElement('input'),{type:'number',step:'any',id:root.id+'-'+f.key,readOnly:i===4});
    if(i<4)Object.assign(input,{min:f.min,max:f.max,value:f.default,required:true});
    label.append(caption,input);grid.append(label);return input;
  });
  const sync=mountDiagrams([{id:root.id,diagrams:[{mount:'#'+root.id,description:family.description_key,parts:['','',''],guides:'M10 119H296',fields:controls.map(c=>[c.id,'',0,0])}]}],c=>c.focus(),root);
  let serial=0,variant,pending,valid=false;
  const read=()=>Object.fromEntries(family.launch_fields.map((f,i)=>[f.key,controls[i].valueAsNumber]));
  function update(){
    const ticket=++serial;
    valid=false;controls[4].value='';status.hidden=true;
    if(controls.some(c=>!c.validity.valid)){
      bindMessage(status,'special.launch.invalid');status.hidden=false;return;
    }
    pending=preview({family:family.id,variant,configuration:read()}).then(result=>{
      if(ticket!==serial)return;
      draw(root.querySelector('svg'),result);
      controls[4].value=Number(result[family.id].wheelbase_mm.toFixed(1));valid=true;
    }).catch(()=>{if(ticket===serial){bindMessage(status,'special.launch.invalid');status.hidden=false;}});
  }
  grid.addEventListener('input',update);
  return {read,sync,show(v,values){variant=v;family.launch_fields.forEach((f,i)=>controls[i].value=values?.[f.key]??f.default);update();sync();},
    async valid(){await pending;if(!valid)(controls.find(c=>!c.validity.valid)||controls[family.id==='longtail'?1:0]).focus();return valid;}};
}

export function bindStationLaunch(root,preview){
  const forms=new Map();let active,variant;
  return {
    show(f,v,values){
      root.hidden=!f;
      if(!f){
        for(const {host} of forms.values()) host.disabled=true;
        active=null;return;
      }
      if(!forms.has(f.id)){
        const host=document.createElement('fieldset');host.id=root.id+'-'+f.id;
        host.className='station-dimensions';root.append(host);
        forms.set(f.id,{host,form:mount(host,f,preview)});
      }
      for(const [id,{host}] of forms){host.hidden=id!==f.id;host.disabled=host.hidden;}
      const next=forms.get(f.id).form;
      if(active!==next||variant!==v||values)next.show(v,values);
      active=next;variant=v;
    },
    sync:()=>active?.sync(),read:()=>active?.read(),valid:()=>active?.valid()??true
  };
}
