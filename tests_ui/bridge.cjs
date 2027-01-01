// The bridge check (0.8.9): the window's tests run against a mock of the shell, so a command the
// window calls could be missing, unregistered or given the wrong arguments in the real shell and
// no window test would see it. This reads both sides' source and checks that every command the
// window calls
//   - is a #[tauri::command] in src-tauri/src/main.rs and is in generate_handler![…];
//   - is given only arguments the command takes (the window's camelCase keys are the shell's
//     snake_case parameters), and every argument that is not an Option.
// It also lists the commands the mock in run.cjs answers only with its default.
const fs = require("fs"), path = require("path");
const root = path.join(__dirname, "..");
const read = f => fs.readFileSync(path.join(root, f), "utf8");

// The shell's commands: name → { params: [{ name, optional }] }.
const main = read("src-tauri/src/main.rs");
const cmds = {};
for (const m of main.matchAll(/#\[tauri::command\]\s*(?:pub\s+)?(?:async\s+)?fn\s+(\w+)\s*(?:<[^>]*>)?\(([^)]*)\)/g)) {
  const params = [];
  let depth = 0, cur = "";
  for (const ch of m[2] + ",") {
    if (ch === "<") depth++;
    if (ch === ">") depth--;
    if (ch === "," && depth === 0) { if (cur.trim()) params.push(cur.trim()); cur = ""; } else cur += ch;
  }
  cmds[m[1]] = {
    params: params.map(p => { const [n, ...t] = p.split(":"); return { name: n.trim().replace(/^mut\s+/, ""), type: t.join(":").trim() }; })
      .filter(p => !/^(AppHandle|State<|Window|WebviewWindow|tauri::)/.test(p.type))
      .map(p => ({ name: p.name, optional: p.type.startsWith("Option<") })),
  };
}
const handler = (main.match(/generate_handler!\[([\s\S]*?)\]/) ?? ["", ""])[1].split(",").map(s => s.trim()).filter(Boolean);

// The window's calls: every call / invoke / loadOut with a literal command name, and its
// argument keys (read with balanced braces, so nested objects are one key).
const files = fs.readdirSync(path.join(root, "ui/src")).filter(f => /\.(ts|tsx)$/.test(f));
const calls = [];
for (const f of files) {
  const src = read("ui/src/" + f);
  for (const m of src.matchAll(/\b(call|invoke|loadOut)\s*(?:<[^()]*?>)?\(\s*"([a-z_]+)"/g)) {
    let i = m.index + m[0].length, keys = null;
    while (/\s/.test(src[i])) i++;
    if (src[i] === ",") {
      i++;
      while (/\s/.test(src[i])) i++;
      if (src[i] === "{") {
        keys = [];
        let depth = 0, tok = "", j = i;
        for (; j < src.length; j++) {
          const ch = src[j];
          if ("{([".includes(ch)) { depth++; if (depth === 1) continue; }
          if ("})]".includes(ch)) { depth--; if (depth === 0) { keys.push(tok); break; } }
          if (ch === "," && depth === 1) { keys.push(tok); tok = ""; continue; }
          if (depth >= 1) tok += ch;
        }
        keys = keys.map(t => (t.match(/^\s*([A-Za-z_$][\w$]*)/) ?? [])[1]).filter(Boolean);
      } else keys = ["<not an object>"];
    }
    const line = src.slice(0, m.index).split("\n").length;
    calls.push({ cmd: m[2], keys: keys ?? [], at: `ui/src/${f}:${line}` });
  }
}

const snake = k => k.replace(/[A-Z]/g, c => "_" + c.toLowerCase());
const problems = [];
for (const c of calls) {
  const d = cmds[c.cmd];
  if (!d) { problems.push(`${c.at}: "${c.cmd}" is not a command in the shell`); continue; }
  if (!handler.includes(c.cmd)) problems.push(`${c.at}: "${c.cmd}" is a command but not in generate_handler`);
  const names = d.params.map(p => p.name);
  for (const k of c.keys) if (!names.includes(snake(k))) problems.push(`${c.at}: "${c.cmd}" is given "${k}", which it does not take (it takes ${names.join(", ") || "nothing"})`);
  for (const p of d.params) if (!p.optional && !c.keys.map(snake).includes(p.name)) problems.push(`${c.at}: "${c.cmd}" needs "${p.name}", which is not given`);
}

// The commands the mock in run.cjs gives only its default answer (null) for: listed, not failed,
// since a command whose answer the window ignores (quit, open_url) needs nothing more.
const mock = read("tests_ui/run.cjs");
const bare = [...new Set(calls.map(c => c.cmd))].filter(cmd => !new RegExp(`["'\`]${cmd}["'\`]|\\b${cmd}:`).test(mock));

const used = new Set(calls.map(c => c.cmd));
console.log(`bridge: ${calls.length} calls of ${used.size} commands checked against ${Object.keys(cmds).length} shell commands`);
const unused = handler.filter(h => !used.has(h));
if (unused.length) console.log(`(registered but not called by the window: ${unused.join(", ")})`);
if (bare.length) console.log(`(the mock gives its default answer for: ${bare.join(", ")})`);
if (problems.length) { for (const p of problems) console.log("FAIL " + p); process.exit(1); }
console.log("ok   every command the window calls exists in the shell, is registered, and gets the arguments it takes");
