import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.dirname(fileURLToPath(import.meta.url));
const source = fs.readFileSync(path.join(root, "../../d3d12-low-latency/crates/victory-gpu/src/host/menu.rs"), "utf8");
const runtime = path.join(root, "../../d3d12-low-latency");
const string = value => JSON.parse(value);
const items = source.split("const ITEMS: &[Item] = &[")[1].split("\n];")[0];
const rows = items.split("\n").filter(line => line.trimStart().startsWith("Item {"));
const schema = rows.map(line => {
  const match = line.match(/Item \{ var: (.+?), label: (".*?"), values: (.+?), live: (true|false) \}/);
  if (!match) throw new Error(line);
  const [, id, label, input, live] = match;
  const key = id.startsWith('"') ? string(id) : string(source.match(new RegExp('const ' + id + ': &str = (".*?");'))[1]);
  const raw = input.startsWith("&[") ? input : source.match(new RegExp('const ' + input + ': .*? = (&\\[.*?\\]);'))[1];
  const values = [...raw.matchAll(/\(("(?:[^"\\]|\\.)*"), ("(?:[^"\\]|\\.)*")\)/g)].map(([, v, l]) => [string(v), string(l)]);
  if (!values.length) throw new Error(raw);
  return { key, label: string(label), values, live: live === "true" };
});
if (!schema.length || new Set(schema.map(row => row.key)).size !== schema.length) throw new Error("Invalid F1 inventory");
fs.writeFileSync(path.join(root, "ui/f1-schema.json"), JSON.stringify(schema, null, 2) + "\n");
console.log(schema.length + " F1 settings");
const bindingRows = source.split("const ROWS: [(&str, &str);")[1].split("\n    ];")[0];
const bindings = [...bindingRows.matchAll(/\(("(?:[^"\\]|\\.)*"|SENSITIVITY), (".*?")\)/g)]
  .map(([, key, label]) => ({ key: key === "SENSITIVITY" ? "Sensitivity" : string(key), label: string(label) }));
const input = fs.readFileSync(path.join(runtime, "crates/victory-hle/src/modules/mnk.rs"), "utf8");
const namedKeys = [...input.split("Some(match name.as_str() {")[1].split("_ => return None")[0].matchAll(/"([A-Z0-9]+)" =>/g)]
  .map(([, name]) => name);
const [, step, min, max] = source.match(/now \+ ([\d.]+) \* step as f32\)\.clamp\(([\d.]+), ([\d.]+)\)/);
if (bindings.length !== Number(bindingRows.match(/^\s*(\d+)/)[1]) || !namedKeys.length) throw new Error("Invalid bindings schema");
fs.writeFileSync(path.join(root, "ui/bindings-schema.json"), JSON.stringify({ bindings, namedKeys, step, min, max }, null, 2) + "\n");
