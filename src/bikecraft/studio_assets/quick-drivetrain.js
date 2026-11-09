import {bindMessage, decimal, text} from './i18n.js';

const presets = {
  gravel: {rings:[40], cogs:[11,13,15,17,19,21,24,28,32,36,42]},
  mtb: {rings:[32], cogs:[11,13,15,18,21,24,28,32,36,42,50]},
  road: {rings:[50,34], cogs:[11,12,13,14,15,17,19,21,24,28,32]},
};
const $ = id => document.getElementById('quick-drive-'+id);

// Preserve existing chainlines and thicknesses where possible. New rows get
// non-overlapping assumed positions; changed tooth counts clear derived shape.
function rows(teeth, current, thickness, initial) {
  const result=[];
  for (let i=0; i<teeth.length; i++) {
    const previous=current?.[i];
    if (previous) {
      const row={...previous, teeth:teeth[i]};
      if (previous.teeth !== teeth[i]) { row.outer_diameter_mm=null; row.bolt_heads=null; }
      result.push(row);
      continue;
    }
    const candidates=[initial-i*4, ...Array.from({length:150},(_,j)=>j)];
    const position=candidates.find(p=>p>=0 && p<150 && result.every(row=>Math.abs(row.chainline_mm-p)>=(row.thickness_mm+thickness)/2));
    if (position===undefined) throw new Error('no_space');
    result.push({teeth:teeth[i],chainline_mm:position,thickness_mm:thickness,outer_diameter_mm:null,bolt_heads:null});
  }
  return result;
}

export function bindQuickDrivetrain({commit, advanced}) {
  let current, currentDocument, ready=false;
  const ring=$('ring'), cog=$('cog'), preset=$('preset');
  function gear(ringIndex,cogIndex) {
    if (!current) return;
    const front=current.chainrings[ringIndex]?.teeth, rear=current.cassette[cogIndex]?.teeth;
    if (!front || !rear) return;
    bindMessage($('ratio'), 'quickDrive.ratio', () => ({front,rear,ratio:decimal(front/rear,2)}));
    bindMessage($('ring-value'), 'quickDrive.teeth', {count:front});
    bindMessage($('cog-value'), 'quickDrive.teeth', {count:rear});
    ring.setAttribute('aria-valuetext',text('quickDrive.teeth',{count:front}));
    cog.setAttribute('aria-valuetext',text('quickDrive.teeth',{count:rear}));
  }
  function sync() {
    const present=Boolean(current);
    $('add').hidden=present;
    $('controls').hidden=!present;
    $('add').disabled=!ready;
    $('apply').disabled=!ready;
    preset.disabled=!ready;
    $('advanced').disabled=!ready;
    if (!present) return;
    ring.max=String(current.chainrings.length-1); ring.value=String(current.selected_chainring);
    cog.max=String(current.cassette.length-1); cog.value=String(current.selected_cog);
    ring.disabled=!ready || current.chainrings.length===1;
    cog.disabled=!ready || current.cassette.length===1;
    $('single').hidden=current.chainrings.length!==1;
    gear(current.selected_chainring,current.selected_cog);
  }
  function selection() { gear(Number(ring.value),Number(cog.value)); }
  function applyGear(field, value) {
    if (!current || !ready || current[field]===value) return;
    commit({[field]:value}, () => { $('error').hidden=true; }, () => {
      bindMessage($('error'),'quickDrive.failed'); $('error').hidden=false; sync();
    });
  }
  ring.addEventListener('input',selection); cog.addEventListener('input',selection);
  ring.addEventListener('change',()=>applyGear('selected_chainring',Number(ring.value)));
  cog.addEventListener('change',()=>applyGear('selected_cog',Number(cog.value)));
  $('add').addEventListener('click',()=>commit({},()=>{},()=>{ bindMessage($('error'),'quickDrive.failed'); $('error').hidden=false; }));
  $('advanced').addEventListener('click',advanced);
  function preview() {
    const p=presets[preset.value];
    bindMessage($('preview'), 'quickDrive.preview', {rings:p.rings.join(' / '),cogs:p.cogs.join(' / ')});
  }
  preset.addEventListener('change',preview); preview();
  $('apply').addEventListener('click',()=>{
    if (!ready) return;
    try {
      const selected=presets[preset.value];
      const chainrings=rows(selected.rings,current?.chainrings,3,47.5);
      const cassette=rows(selected.cogs,current?.cassette,2,58);
      const changes={chainrings,cassette,selected_chainring:Math.min(current?.selected_chainring??0,chainrings.length-1),
        selected_cog:Math.min(current?.selected_cog??0,cassette.length-1)};
      commit(changes,()=>{$('error').hidden=true;},()=>{bindMessage($('error'),'quickDrive.failed');$('error').hidden=false;});
    } catch {
      bindMessage($('error'),'quickDrive.noSpace'); $('error').hidden=false;
    }
  });
  return {render(document) { if (document!==currentDocument) $('error').hidden=true; currentDocument=document; current=document?.drivetrain; sync(); }, setReady(value) {ready=value;sync();}};
}
