import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const distDir = path.join(__dirname, "dist");
fs.mkdirSync(distDir, { recursive: true });

// 1. Concatenate upstream xterm.css + strict zero-radius terminal.css
const xtermCss = fs.readFileSync(
  path.join(__dirname, "node_modules/@xterm/xterm/css/xterm.css"),
  "utf8"
);
const termCss = fs.readFileSync(
  path.join(__dirname, "styles/terminal.css"),
  "utf8"
);
fs.writeFileSync(path.join(distDir, "app.css"), `${xtermCss}\n${termCss}`, "utf8");

// 2. Bundle upstream minified UMD @xterm/xterm + @xterm/addon-fit + local modules in topological order
const xtermUmd = fs
  .readFileSync(path.join(__dirname, "node_modules/@xterm/xterm/lib/xterm.js"), "utf8")
  .replace(/\/\/# sourceMappingURL=.*$/gm, "");
const fitUmd = fs
  .readFileSync(
    path.join(__dirname, "node_modules/@xterm/addon-fit/lib/addon-fit.js"),
    "utf8"
  )
  .replace(/\/\/# sourceMappingURL=.*$/gm, "");

const moduleOrder = [
  "src/b64.js",
  "src/mux_tree.js",
  "src/pty_pane.js",
  "src/diode_sprite.js",
  "src/diode_pane.js",
  "src/overview_pane.js",
  "src/keymap.js",
  "src/app.js",
];

function stripEsmSyntax(code) {
  return code
    .replace(/^\s*import\s+[\s\S]*?from\s+["'][^"']+["'];?\s*$/gm, "")
    .replace(/^\s*export\s+(class|function|const|let|var)\s+/gm, "$1 ");
}

const appBody = moduleOrder
  .map((rel) => {
    const src = fs.readFileSync(path.join(__dirname, rel), "utf8");
    return `/* ── ${rel} ── */\n` + stripEsmSyntax(src);
  })
  .join("\n\n");

const finalJs = `${xtermUmd}\n;\n${fitUmd}\n;\n(function(){\n"use strict";\n${appBody}\n})();\nif (window.__muxReady) { await window.__muxReady; }\n`;
fs.writeFileSync(path.join(distDir, "app.js"), finalJs, "utf8");

// 3. Copy index.html
fs.copyFileSync(path.join(__dirname, "index.html"), path.join(distDir, "index.html"));

console.log(
  `Built web/dist: app.js (${(finalJs.length / 1024).toFixed(1)} KB), app.css (${(
    (xtermCss.length + termCss.length) /
    1024
  ).toFixed(1)} KB)`
);
