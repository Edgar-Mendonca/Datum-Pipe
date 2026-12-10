import { defineConfig } from "vite";
import solid from "vite-plugin-solid";
// @ts-ignore: node's types are not installed; vite runs this file in node.
import { readFileSync } from "node:fs";

// What's new (0.7.15): the change log's newest section, built into the window so the update card
// shows this version's notes before any check for updates (as Datum Plot's does).
const log: string = readFileSync(new URL("../CHANGELOG.md", import.meta.url), "utf8");
const top = log.split(/\n(?=## )/).find(s => s.startsWith("## ")) ?? "";
const head = top.split("\n")[0].replace(/^## /, "");
const notes = { version: head.split(" ")[0], body: top.split("\n").slice(1).join("\n").trim() };

export default defineConfig({
  plugins: [solid()],
  base: "./",
  define: { __NOTES__: JSON.stringify(notes) },
  build: { outDir: "dist", emptyOutDir: true, target: "es2022", chunkSizeWarningLimit: 900 },
});
