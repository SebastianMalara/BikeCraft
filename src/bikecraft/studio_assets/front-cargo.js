import {bindMessage} from './i18n.js';
import {mountDiagrams} from './panels/diagram.js';

const fields = ['deck_length_mm', 'deck_height_mm', 'front_bsd', 'head_angle', 'wheelbase_mm'];

// Render silhouettes from the very same solved member ends used by the main drawing.
function draw(svg, result) {
  const {points, members, inputs, seat_stay} = result.front_cargo;
  const g = result.document.geometry;
  const rear = points.rear_axle, front = points.front_axle;
  const rr = g.rear_bsd / 2 + g.rear_tire_height, rf = g.front_bsd / 2 + g.front_tire_height;
  const scale = 280 / (front[0] + rf - rear[0] + rr);
  const x = p => 9 + (p[0] - rear[0] + rr) * scale;
  const y = p => 125 - (p[2] - rear[2] + rr) * scale;
  function ring(p, r, width) {
    const cx=x(p), cy=y(p);
    const circle = t => `M${cx-t},${cy}a${t},${t} 0 1 0 ${2*t},0a${t},${t} 0 1 0 ${-2*t},0z`;
    return circle(r*scale) + circle(r*scale-width);
  }
  function tube(a,b,d) {
    const ax=x(a), ay=y(a), bx=x(b), by=y(b);
    const len=Math.hypot(bx-ax,by-ay);
    if (len < .05) return '';
    const dx=(ay-by)*d*scale/(2*len), dy=(bx-ax)*d*scale/(2*len);
    return `M${ax+dx},${ay+dy} L${bx+dx},${by+dy} ${bx-dx},${by-dy} ${ax-dx},${ay-dy}Z`;
  }
  const [wheels, frame] = svg.querySelectorAll('.diagram-part');
  wheels.classList.add('cargo-wheels');
  frame.classList.add('cargo-frame');
  wheels.setAttribute('fill-rule','evenodd');
  wheels.setAttribute('d',ring(rear,rr,2.6)+ring(front,rf,2.6));
  const standard=[[seat_stay.end_mm,seat_stay.start_mm,seat_stay.diameter_mm],[rear,points.bb,22],[points.bb,points.seat_top,g.seat_od],
    [points.head_top,points.head_bottom,g.head_od],[points.fork_crown,front,25]];
  frame.setAttribute('d',[...standard,...members.map(m=>[m.start,m.end,m.diameter_mm])].map(args=>tube(...args)).join(' '));
  const rail=members.find(m=>m.id==='deck-rail-left'), left=x(rail.start)-15*scale, right=x(rail.end)+15*scale;
  const deckY=y(rail.start)-15*scale, cx=x(front), cy=y(front), rim=g.front_bsd/2*scale;
  const dim=(ax,ay,bx,by)=>`M${ax},${ay}L${bx},${by} M${ax-2},${ay+2}l4,-4 M${bx-2},${by+2}l4,-4`;
  const angle=inputs.head_angle*Math.PI/180, hx=x(points.head_bottom), hy=y(points.head_bottom);
  const marks=[
    [dim(left,deckY-14,right,deckY-14),(left+right)/2,deckY-14],
    [dim(left+10,deckY,left+10,125),left+10,(deckY+125)/2],
    [dim(cx-rim,cy,cx+rim,cy),cx,cy],
    [`M${hx-25},${hy}H${hx}l${-24*Math.cos(angle)},${-24*Math.sin(angle)} M${hx-17},${hy}a17,17 0 0 1 ${17*(1-Math.cos(angle))},${-17*Math.sin(angle)} M${hx-7},${hy-17}L${hx+7},${hy-30}`,hx+7,hy-30],
    [dim(x(rear),140,cx,140),(x(rear)+cx)/2,140],
  ];
  svg.querySelectorAll('.diagram-measure').forEach((mark,i)=>{
    const [d,cx,cy]=marks[i]; mark.firstElementChild.setAttribute('d',d);
    for (const [tag,attrs] of [['circle',{cx,cy}],['text',{x:cx,y:cy}]]) {
      for (const [key,v] of Object.entries(attrs)) mark.querySelector(tag).setAttribute(key,v);
    }
  });
}

export function bindFrontCargo(root, preview) {
  let family, variant, serial=0, latest, pending, active=false;
  const presetLabel=document.createElement('label'), caption=document.createElement('span'), preset=document.createElement('select');
  bindMessage(caption,'cargo.preset'); presetLabel.append(caption,preset);
  const grid=document.createElement('div'); grid.className='input-grid cargo-inputs';
  const status=document.createElement('p');status.setAttribute('role','status');status.hidden=true;
  root.append(presetLabel,grid,status);
  const controls=fields.map((key,i)=>{
    const label=document.createElement('label'), title=document.createElement('span');
    bindMessage(title,'cargo.field.'+key);
    const input=Object.assign(document.createElement('input'),{type:'number',id:root.id+'-'+key,step:'any',readOnly:i===4});
    input.dataset.measureUnit=key==='head_angle'?'°':'mm';
    label.append(title,input); grid.append(label);return input;
  });
  const sync=mountDiagrams([{id:root.id,diagrams:[{mount:'#'+root.id,description:'cargo.diagram',
    guides:'M8 125H297',parts:['',''],fields:controls.map(c=>[c.id,'',0,0])}]}],c=>c.focus(),root);
  const read=()=>Object.fromEntries(fields.slice(0,4).map((k,i)=>[k,controls[i].valueAsNumber]));
  async function update() {
    const ticket=++serial;
    latest=null;controls[4].value='';status.hidden=true;
    if (!active) return;
    if (controls.slice(0,4).some(c=>!c.value || !c.validity.valid)) {
      bindMessage(status,'cargo.invalid');status.hidden=false;return;
    }
    try {
      const result=await preview({family:family.id,variant,configuration:read()});
      if(ticket!==serial)return;
      draw(root.querySelector('svg'),result);
      latest=result;controls[4].value=Number(result.front_cargo.wheelbase_mm.toFixed(1));
    } catch {
      if(ticket===serial){bindMessage(status,'cargo.invalid');status.hidden=false;}
    }
  }
  function write(values) {
    fields.slice(0,4).forEach((k,i)=>{controls[i].value=values[k];});
    pending=update();
  }
  preset.addEventListener('change',()=>write(family.cargo_presets[Number(preset.value)].inputs));
  grid.addEventListener('input',()=>{pending=update();});
  return {
    show(f,v,values) {
      if(!f){active=false;root.hidden=true;controls.forEach(c=>{c.value='';});++serial;return;}
      const fresh=!active||f.id!==family?.id;
      family=f;variant=v;active=true;root.hidden=false;
      if(fresh){
        preset.replaceChildren(...f.cargo_presets.map((p,i)=>{const o=new Option('',i);bindMessage(o,p.label_key);return o;}));
        const bounds=[[450,1050],f.id==='wheel_deck'?[555,720]:[210,390],[349,451],[65,79]];
        bounds.forEach(([min,max],i)=>Object.assign(controls[i],{min,max}));
        write(values??f.cargo_presets[0].inputs);
      } else if(values) write(values);
      sync();
    },
    read, sync,
    async valid(){
      await pending;
      const bad=controls.slice(0,4).find(c=>!c.value || !c.validity.valid);
      if(bad){bad.focus();bad.reportValidity();return false;}
      if(!latest){bindMessage(status,'cargo.invalid');status.hidden=false;controls[1].focus();return false;}
      return true;
    },
  };
}
