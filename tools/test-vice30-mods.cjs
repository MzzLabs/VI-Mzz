// Exercise the actual Mods page without starting Tauri or loading a plugin.
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const vm = require("node:vm");
const ui = n => fs.readFileSync(path.join(__dirname, "../ui", n), "utf8");
const html = ui("index.html");
const nodes = new Map(), calls = [];
function element() {
  return {
    children: [], events: {},
    addEventListener(ev, fn) { this.events[ev] = fn; },
    setAttribute(k,v) { this[k] = v; },
    append(...children) { this.children.push(...children); },
    replaceChildren() { this.children.length = 0; },
    focus() {}
  };
}
const $ = k => {
  assert(html.includes('id="' + k + '"'), k);
  if (!nodes.has(k)) nodes.set(k, element());
  return nodes.get(k);
};
const state = {available:true, lmb:true, continued:true, vise:true, kerosene_available:true,
  spotify:true, kerosene:false, local_plugins:[{key:"plugins/Taxi.asi", enabled:false, conflict:false}]};
const ctx = vm.createContext({$, state, t:k=>k, gameRunning:false, escapeHtml:x=>x,
  openModal:async()=>true, launcherError:String,
  window:element(),document:{querySelectorAll:()=>[],body:{dataset:{}},createElement:element},
  invoke:async(cmd,p)=>{calls.push(JSON.stringify([cmd,p])); return state;}
});
vm.runInContext(ui("mods.js")+"\nsyncPlay=async()=>{};modsStatus=state;playOptions={};renderMods();",ctx);
const toggle = ()=>$("mods-local").children[0].children[3].children[0];
(async()=>{
  assert.equal(toggle().disabled, true);
  assert.equal($("mod-kerosene").disabled,false);
  assert.equal($("mod-garage").disabled,true);
  vm.runInContext('playOptions.selected="data-play-1798435016039192400";renderMods()',ctx);
  assert(!toggle().disabled);
  toggle().checked = true;
  await toggle().events.change();
  assert.deepEqual(JSON.parse(calls.shift()),["set_local_plugin",{key:"plugins/Taxi.asi",enabled:true}]);
  $("mods-master").checked = false;
  await $("mods-master").events.change();
  const [cmd, request] = JSON.parse(calls.shift());
  assert.equal(cmd,"set_mods");
  assert(request.disableLocal && !request.spotify && !request.kerosene);
  vm.runInContext('gameRunning=true;renderMods()',ctx);
  assert(toggle().disabled && $("mods-master").disabled);
  console.log("PASS local extension, copy protection, disable all and in-game lock");
})().catch(err=>{console.error(err);process.exitCode=1;});
