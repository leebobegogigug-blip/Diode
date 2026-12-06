export const DIOD_WIDTH = 20;
export const DIOD_HEIGHT = 14;

export const DIOD_COLORS = {
  K: "#0f0e12",
  D: "#26252b",
  G: "#b2b2b2",
  M: "#f6f8f7",
  A: "#f0a800",
};

export const DIOD_FRAMES = {
  "armed": [
    [
      "....................",
      "....................",
      "....................",
      "....GGGGGGGGMMGG....",
      "...GDDDDDDDDMMDDG...",
      "...GDMDDDMDDMMDDG...",
      ".GGGDMDDDMDDMMDDGGG.",
      "...GDDDDDDDDMMDDG...",
      "...GKKKKKKKKMMKKG...",
      "....GGGGGGGGMMGG....",
      "....GG.GG..GG.GG....",
      "....GG.GG..GG.GG....",
      "..DDDDDDDDDDDDDDDD..",
      "...................."
    ],
    [
      "....................",
      "....................",
      "....................",
      "....GGGGGGGGMMGG....",
      "...GDDDDDDDDMMDDG...",
      "...GDDDDDDDDMMDDG...",
      "MGGGDKDDDKDDMMDDGGG.",
      "...GDDDDDDDDMMDDG...",
      "...GKKKKKKKKMMKKG...",
      "....GGGGGGGGMMGG....",
      "....GG.GG..GG.GG....",
      "....GG.GG..GG.GG....",
      "..DDDDDDDDDDDDDDDD..",
      "...................."
    ]
  ],
  "forward": [
    [
      "....................",
      "....................",
      "....................",
      "....GGGGGGGGMMGG....",
      "...GDDDDDDDDMMDDG...",
      "...GDMDDDMDDMMDDGM..",
      "MGGGDMDDDMDDMMDDGMM.",
      "...GDDDDDDDDMMDDGM..",
      "...GKKKKKKKKMMKKG...",
      "....GGGGGGGGMMGG....",
      "....GG.GG..GG.GG....",
      "....GG.....GG.......",
      "..DDDDDDDDDDDDDDDD..",
      "...................."
    ],
    [
      "....................",
      "....................",
      "....................",
      "....GGGGGGGGMMGG....",
      "...GDDDDDDDDMMDDG...",
      "...GDMDDDMDDMMDDG.M.",
      ".MGGDMDDDMDDMMDDGGMM",
      "...GDDDDDDDDMMDDG.M.",
      "...GKKKKKKKKMMKKG...",
      "....GGGGGGGGMMGG....",
      "....GG.GG..GG.GG....",
      ".......GG.....GG....",
      "..DDDDDDDDDDDDDDDD..",
      "...................."
    ]
  ],
  "hold": [
    [
      "....AAAAAAAAAAAA....",
      "....AA........AA....",
      "....................",
      "....GGGGGGGGAAGG....",
      ".A.GDDDDDDDDAADDG.A.",
      ".G.GDADDDADDAADDG.G.",
      ".GGGDADDDADDAADDGGG.",
      "...GDDDDDDDDAADDG...",
      "...GKKKKKKKKAAKKG...",
      "....GGGGGGGGAAGG....",
      "....GG.GG..GG.GG....",
      "....GG.GG..GG.GG....",
      "..DDDDDDDDDDDDDDDD..",
      "...................."
    ],
    [
      "....AA........AA....",
      "....AAAAAAAAAAAA....",
      "....................",
      "....GGGGGGGGAAGG....",
      ".A.GDDDDDDDDAADDG.A.",
      ".G.GDADDDADDAADDG.G.",
      ".GGGDADDDADDAADDGGG.",
      "...GDDDDDDDDAADDG...",
      "...GKKKKKKKKAAKKG...",
      "....GGGGGGGGAAGG....",
      "....GG.GG..GG.GG....",
      "....GG.GG..GG.GG....",
      "..DDDDDDDDDDDDDDDD..",
      "...................."
    ]
  ],
  "blocked": [
    [
      "....................",
      "....................",
      "...............AA...",
      "...GGGGGGGGMMG.AA...",
      "..GDDDDDDDDMMDGAA..A",
      "..GDMDDDMDDMMDGAA.A.",
      "GGGDMDDDMDDMMDGAAAAA",
      "..GDDDDDDDDMMDGAA.A.",
      "..GKKKKKKKKMMKGAA..A",
      "...GGGGGGGGMMG.AA...",
      "...GG.GG.GG.GG.AA...",
      "...GG.GG.GG.GG.AA...",
      "..DDDDDDDDDDDDDDDD..",
      "...................."
    ],
    [
      "....................",
      "....................",
      "...............AA.A.",
      "...GGGGGGGGMMG.AA..A",
      "..GDDDDDDDDMMDGAA...",
      "..GDMDDDMDDMMDGAA.A.",
      "GGGDMDDDMDDMMDGAA...",
      "..GDDDDDDDDMMDGAA.A.",
      "..GKKKKKKKKMMKGAA...",
      "...GGGGGGGGMMG.AA..A",
      "...GG.GG.GG.GG.AA.A.",
      "...GG.GG.GG.GG.AA...",
      "..DDDDDDDDDDDDDDDD..",
      "...................."
    ]
  ]
};

export function resolveDiodState(vm, mode) {
  if (mode === "blocked" || (vm && (vm.blocked || vm.stateTone === "block"))) {
    return "blocked";
  }
  if (mode === "confirm" || (vm && (vm.confirm > 0 || vm.stateTone === "amber"))) {
    return "hold";
  }
  if (
    mode === "forward" ||
    (vm &&
      (vm.outbox > 0 ||
        vm.inbox > 0 ||
        vm.workingCount > 0 ||
        (Array.isArray(vm.sessions) &&
          vm.sessions.some((s) => s && s.status === "busy" && s.diode_job))))
  ) {
    return "forward";
  }
  return "armed";
}

export function renderDiodSvg(state, tick = 0) {
  const safeState =
    typeof state === "string" && Object.prototype.hasOwnProperty.call(DIOD_FRAMES, state)
      ? state
      : "armed";
  const numericTick =
    typeof tick === "boolean" || typeof tick === "symbol" ? 0 : Number(tick);
  const frameIdx = (Number.isFinite(numericTick) ? Math.abs(Math.trunc(numericTick)) : 0) % 2;
  const rows = DIOD_FRAMES[safeState][frameIdx];
  const rects = [];

  for (let y = 0; y < DIOD_HEIGHT; y++) {
    const row = rows[y];
    let x = 0;
    while (x < DIOD_WIDTH) {
      const ch = row[x];
      if (ch === ".") {
        x += 1;
        continue;
      }
      let runEnd = x + 1;
      while (runEnd < DIOD_WIDTH && row[runEnd] === ch) {
        runEnd += 1;
      }
      const fill = DIOD_COLORS[ch];
      if (fill) {
        rects.push(`<rect x="${x}" y="${y}" width="${runEnd - x}" height="1" fill="${fill}"/>`);
      }
      x = runEnd;
    }
  }

  return `<svg class="diod-svg" width="80" height="56" viewBox="0 0 20 14" shape-rendering="crispEdges" role="img" aria-label="Diod pixel sprite: ${safeState}">${rects.join("")}</svg>`;
}
