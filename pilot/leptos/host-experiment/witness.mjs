import assert from 'node:assert/strict';
import {mountSleeveBridge} from './bridge.mjs';

// Fake host alone owns and mutates the complete project and its history.
let project = {name:'host bike', sleeve:null}, revision = 1, locked = false;
const history = [], listeners = new Set(), calls = [];
let release = null;
const snapshot = () => ({revision:String(revision), ready:!locked, value:structuredClone(project.sleeve)});
const publish = () => {for (const listener of listeners) listener(snapshot());};
const host = {
  snapshot,
  subscribe(listener) {listeners.add(listener);return () => listeners.delete(listener);},
  async commit(value, expected, signal) {
    calls.push([structuredClone(value),expected]);
    if (release) await new Promise(resolve => {release.resolve = resolve;});
    if (signal.aborted) return {ok:false,message:'cancelled'};
    if (expected !== String(revision)) return {ok:false,message:'stale'};
    if (locked) return {ok:false,message:'locked'};
    if (value?.length_mm === 300) return {ok:false,message:'invalid'};
    if (value?.length_mm === 301) throw new Error('worker unavailable');
    history.push(structuredClone(project));project.sleeve=structuredClone(value);++revision;
    publish();
    return {ok:true,revision:String(revision)};
  },
};
const events = [];
const view = {render:(s,ui)=>events.push(['render',s,ui]),error:e=>events.push(['error',e]),
  accepted:()=>events.push(['accepted']),dispose:()=>events.push(['dispose'])};
const bridge=mountSleeveBridge(host,view);
assert.deepEqual(project,{name:'host bike',sleeve:null});
assert.equal(await bridge.commit({length_mm:60}),true);
await Promise.resolve();
assert.equal(project.sleeve.length_mm,60);assert.equal(history.length,1);
assert.equal(await bridge.commit({length_mm:300}),false);
assert.deepEqual(events.at(-2),['error','invalid']);assert.equal(history.length,1);
assert.equal(await bridge.commit({length_mm:301}),false);
assert.deepEqual(events.at(-2),['error','worker unavailable']);assert.equal(history.length,1);
locked=true;++revision;publish();
assert.equal(await bridge.commit({length_mm:70}),false);assert.equal(calls.length,3);
locked=false;++revision;publish();
release={};const stale=bridge.commit({length_mm:80});
project={name:'another project',sleeve:null};++revision;publish();release.resolve();
assert.equal(await stale,false);assert.equal(project.name,'another project');assert.equal(history.length,1);
release={};const lockedPending=bridge.commit({length_mm:90});
locked=true;publish();release.resolve();assert.equal(await lockedPending,false);
assert.equal(project.sleeve,null);assert.equal(history.length,1);
locked=false;++revision;publish();release={};const unmounted=bridge.commit({length_mm:100});
const before=events.length;bridge.dispose();bridge.dispose();release.resolve();
assert.equal(await unmounted,false);assert.deepEqual(events.slice(before),[['dispose']]);
assert.equal(listeners.size,0);assert.equal(await bridge.commit({length_mm:110}),false);
// Host checks cancellation atomically before writing; no write follows teardown.
assert.equal(history.length,1);
console.log('Host bridge witness: snapshot, ready, commit, invalid, lock, stale, teardown; host owns project/history.');
