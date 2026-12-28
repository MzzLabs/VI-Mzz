// No Tauri window or renderer required.
const vm = require("node:vm");
const fs = require("node:fs");
const path = require("node:path");
const assert = require("node:assert/strict");
const read = f => fs.readFileSync(path.join(__dirname, "../ui", f), "utf8");
const app = read("app.js"), html = read("index.html");
const nodes = {};
const $ = id => {
  assert(html.includes('id="' + id + '"'), id);
  return nodes[id] ??= {};
};
const stream = $("vice-stream");
stream.options = ["adaptive","legacy23","no_views","reference"].map(value => ({value, textContent:value}));
const context = { $,document:{documentElement:{lang:"fr"}} };
vm.runInNewContext(app.slice(app.indexOf("function showVicePreview"), app.indexOf("function updateCommand")), context);
const draw = context.showVicePreview;
const view = {
  adaptive:true, stable:true, rc1:true, hash:"1234567890abcdef", engine:"MZZvice 2.3 RC1",
  monitor:"\\\\.\\DISPLAY2", pool:4250, fg:"2x", scale:"ultra quality", model:"K", reflex:"boost"
};
stream.value = "adaptive";
stream.selectedOptions = [stream.options[0]];
draw(view);
assert.match($("vice-next").textContent, /MZZvice 2.3 RC1 · Écran 2 · ultra quality · K · FG ×2/);
assert.match($("vice-next").textContent, /4250 Mio · DLL 1234567890/);
assert.match($("vice-last").textContent, /Aucun relevé/);
draw({...view,last:{fg:"2x",observed_fg:"off",pool:3977,base:3977,asked:4250,reason:"headroom_or_limit"}});
assert.match($("vice-last").textContent,/Départ FG ×2 · Dernière image FG off/);
assert.match($("vice-last").textContent,/3977 → 3977 Mio · Demandé 4250 Mio · marge mémoire ou limite/);
stream.options.push({value:"dispatcher"},{value:"rc1_control"});
draw({...view,rc1:false,rc2:true,engine:"MZZvice 2.3 RC2"});
assert.match($("vice-next").textContent, /MZZvice 2.3 RC2 · Écran 2 · ultra quality · K · FG ×2/);
assert(stream.options.every(o=>!o.hidden));
draw(view);
assert(stream.options.slice(-2).every(o=>o.hidden));
stream.value = "reference";
draw({...view,rc1:false,adaptive:false,engine:"MZZvice 2.2",pool:null});
assert($("vice-engine").hidden && $("vice-pool").disabled && stream.options[1].hidden);
assert.doesNotMatch($("vice-next").textContent,/4250|RC1/);
draw(null);
assert($("vice-panel").hidden);
console.log("PASS RC1 preview, session vs requested, fallback and previous version");
