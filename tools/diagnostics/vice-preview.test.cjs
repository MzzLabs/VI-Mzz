// node --test tools/diagnostics/vice-preview.test.cjs
const fs = require("node:fs");
const path = require("node:path");
const vm = require("node:vm");
const test = require("node:test");
const assert = require("node:assert/strict");
const read = f => fs.readFileSync(path.join(__dirname, "../../ui", f), "utf8");
const html = read("index.html");
const js = read("app.js");
const nodes = new Map([...html.matchAll(/id="(vice-[^"]+)"/g)].map(([,id])=>[id, {}]));
const $ = id => { assert.ok(nodes.has(id), id); return nodes.get(id); };
const ctx = vm.createContext({ $, document: { documentElement: {lang:"fr"} } });
vm.runInContext(js.slice(js.indexOf("function showVicePreview("), js.indexOf("function updateCommand(")), ctx);
test("Previous values and requested multiplier stay separate", () => {
  ctx.showVicePreview({engine:"MZZvice 2.2",stable:true,adaptive:false,fg:"2x",monitor:"\\\\.\\DISPLAY2",
    last:{fg:"3x",pool:3977,workers:8}});
  assert.equal($("vice-engine").hidden,true);
  assert.match($("vice-next").textContent,/Écran 2.*FG ×2/);
  assert.match($("vice-last").textContent,/FG ×3.*8 threads.*3977 Mio/);
});
test("Adaptive modes isolate controls and never reuse stale values", () => {
  for(const mode of ["reference","materials","memory","adaptive"]){
    $("vice-stream").value=mode;
    ctx.showVicePreview({engine:"MZZvice 2.3",stable:true,adaptive:true,fg:"off",last:null});
    assert.equal($("vice-engine").hidden,false);
    assert.equal($("vice-pool").disabled,["reference","materials"].includes(mode));
    assert.equal($("vice-buffer").disabled,["reference","memory"].includes(mode));
    assert.doesNotMatch($("vice-last").textContent,/3977/);
  }
  ctx.showVicePreview({stable:false});
  assert.equal($("vice-controls").hidden,true);
  ctx.showVicePreview(null);
  assert.equal($("vice-panel").hidden,true);
});
test("Every Vice label has an English translation", () => {
  const translations=read("i18n.js");
  for (const [,key] of html.matchAll(/data-i18n="(vice\.[^"]+)"/g)) {
    assert.ok(translations.includes("'" + key + "':"), key);
  }
});
