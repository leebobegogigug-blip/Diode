import { escHtml, WsAttachTracker } from "./b64.js";
import {
  findLeaf,
  listLeaves,
  makeLeaf,
  nextLeafId,
  removeNode,
  setSplitRatio,
  splitNode,
} from "./mux_tree.js";
import { PtyPaneController } from "./pty_pane.js";
import { renderDiodePane } from "./diode_pane.js";
import { renderOverviewPane } from "./overview_pane.js";
import { TmuxKeymap } from "./keymap.js";

export function syncModalInert(appEl, modal) {
  if (appEl) appEl.inert = Boolean(modal);
}

export function closeModalState(state, { renderModal, focusActivePane }) {
  if (state.modal === "stopped") return false;
  state.modal = null;
  renderModal();
  focusActivePane();
  return true;
}

export function splitDiodeInWindow(w, newId, { renderWorkspace, renderStatusBar }) {
  if (!w || w.idx === 0) return false;
  const newLeaf = makeLeaf(newId, {
    kind: "diode",
    role: "diode",
    title: "DIODE // AIRLOCK",
  });
  w.zoomedId = null;
  w.root = w.root ? splitNode(w.root, w.focusedId, "h", newLeaf, 0.5) : newLeaf;
  w.focusedId = newId;
  renderWorkspace();
  renderStatusBar();
  return true;
}

export function dispatchNavAction(
  id,
  {
    state,
    renderAll,
    renderModal,
    renderTopNav,
    focusActivePane,
    splitFocused,
    splitDiode,
    newWindow,
  }
) {
  if (state.modal === "stopped") return false;
  if (id === "help" || id === "shutdown") {
    state.modal = state.modal === id ? null : id;
    renderModal();
    if (!state.modal) focusActivePane();
    return true;
  }
  state.modal = null;
  if (id === "overview") {
    state.activeWinIdx = 0;
    renderAll();
  } else if (id === "workspace") {
    if (state.activeWinIdx === 0) state.activeWinIdx = 1;
    renderAll();
    focusActivePane();
  } else if (id === "split-v" || id === "split-h") {
    const switched = state.activeWinIdx === 0;
    if (switched) {
      state.activeWinIdx = 1;
      renderAll();
    } else {
      renderModal();
      renderTopNav();
    }
    splitFocused(id === "split-v" ? "h" : "v", "shell");
    focusActivePane();
  } else if (id === "diode") {
    const switched = state.activeWinIdx === 0;
    if (switched) {
      state.activeWinIdx = 1;
      renderAll();
    } else {
      renderModal();
      renderTopNav();
    }
    splitDiode();
    focusActivePane();
  } else if (id === "new-win") {
    newWindow();
    focusActivePane();
  }
  return true;
}

if (typeof window !== "undefined" && typeof document !== "undefined") {
(function () {
  const params = new URLSearchParams(window.location.search);
  // Strip ?token= from URL bar immediately while preserving test query flags
  if (params.has("token")) {
    const clean = new URLSearchParams(window.location.search);
    clean.delete("token");
    const q = clean.toString();
    window.history.replaceState({}, "", window.location.pathname + (q ? "?" + q : ""));
  }
  if (params.get("vp") === "375") {
    document.body.classList.add("vp-375");
  }

  const initScenario = ["live", "forward", "confirm", "blocked"].includes(
    params.get("scenario")
  )
    ? params.get("scenario")
    : "live";
  const initStep = Math.max(0, Math.min(4, parseInt(params.get("step") || "3", 10) || 0));

  let nodeSeq = 10;
  let winSeq = 2;

  const state = {
    ws: null,
    connected: false,
    initializedFromSnapshot: false,
    prefixArmed: false,
    modal: params.get("help") === "1" ? "help" : null,
    lastError: null,
    panesMeta: {},
    ptyCtrls: new Map(),
    pendingSplitTarget: null,
    telemetry: null,
    diodeUi: {
      mode: initScenario,
      step: initStep,
      tick: 2,
    },
    windows: [
      {
        idx: 0,
        name: "overview",
        root: makeLeaf("ov-root", { kind: "overview", role: "overview", title: "00:overview" }),
        focusedId: "ov-root",
        zoomedId: null,
      },
      {
        idx: 1,
        name: "claude×diode",
        root: null,
        focusedId: null,
        zoomedId: null,
      },
    ],
    activeWinIdx: params.get("win") === "overview" ? 0 : 1,
  };

  function wsSend(obj) {
    if (state.ws && state.ws.readyState === WebSocket.OPEN) {
      state.ws.send(JSON.stringify(obj));
    }
  }

  const attachTracker = new WsAttachTracker((paneId) =>
    wsSend({ type: "attach", pane_id: paneId })
  );

  function buildInitialAirlockTree(panesList) {
    const claudePane = panesList.find((p) => p.role === "claude") || panesList[0];
    const workerPane =
      panesList.find((p) => p.role === "opencode" && p !== claudePane) ||
      panesList.find((p) => p !== claudePane);

    const leftLeaf = claudePane
      ? makeLeaf("leaf-" + claudePane.id, {
          kind: "pty",
          paneId: claudePane.id,
          role: claudePane.role,
          title: claudePane.title,
        })
      : makeLeaf("leaf-claude-wait", {
          kind: "pty",
          paneId: "placeholder-claude",
          role: "claude",
          title: "claude-room",
        });

    const diodeLeaf = makeLeaf("leaf-diode-main", {
      kind: "diode",
      role: "diode",
      title: "DIODE // AIRLOCK",
    });

    let tree = splitNode(leftLeaf, leftLeaf.id, "h", diodeLeaf, 0.53);
    if (workerPane) {
      const wLeaf = makeLeaf("leaf-" + workerPane.id, {
        kind: "pty",
        paneId: workerPane.id,
        role: workerPane.role,
        title: workerPane.title,
      });
      tree = splitNode(tree, diodeLeaf.id, "v", wLeaf, 0.60);
    }
    return { tree, focus: leftLeaf.id };
  }

  // Initialize default placeholder layout immediately so first paint is instant
  const initTree = buildInitialAirlockTree([
    { id: "placeholder-claude", role: "claude", title: "claude-room" },
    { id: "placeholder-worker", role: "opencode", title: "opencode-worker" },
  ]);
  state.windows[1].root = initTree.tree;
  state.windows[1].focusedId = initTree.focus;

  function activeWin() {
    return (
      state.windows.find((w) => w.idx === state.activeWinIdx) || state.windows[0]
    );
  }

  function disposePaneClientState(paneId) {
    attachTracker.forget(paneId);
    const ctrl = state.ptyCtrls.get(paneId);
    if (ctrl) {
      ctrl.dispose();
      state.ptyCtrls.delete(paneId);
    }
    delete state.panesMeta[paneId];
  }

  function removeLeafEverywhereByPaneId(paneId) {
    for (const w of state.windows) {
      if (w.idx === 0 || !w.root) continue;
      const leaves = listLeaves(w.root).filter((l) => l.paneId === paneId);
      for (const lf of leaves) {
        w.root = removeNode(w.root, lf.id);
        if (w.zoomedId === lf.id) w.zoomedId = null;
        if (w.focusedId === lf.id) {
          w.focusedId = w.root ? nextLeafId(w.root, null, 1) : null;
        }
      }
    }
  }

  function ensurePtyCtrl(paneId) {
    if (state.ptyCtrls.has(paneId)) {
      attachTracker.requestAttach(paneId);
      return state.ptyCtrls.get(paneId);
    }
    const ctrl = new PtyPaneController({
      paneId,
      onInputB64: (id, data_b64) => wsSend({ type: "input", pane_id: id, data_b64 }),
      onResize: (id, cols, rows) => wsSend({ type: "resize", pane_id: id, cols, rows }),
      onFocus: () => {
        const w = activeWin();
        const leaf = listLeaves(w.root).find((l) => l.paneId === paneId);
        if (leaf && w.focusedId !== leaf.id) {
          w.focusedId = leaf.id;
          syncFocusStyles();
        }
      },
      interceptKey: (ev, c) => keymap.handleKeyDown(ev, c),
    });
    state.ptyCtrls.set(paneId, ctrl);
    attachTracker.requestAttach(paneId);
    return ctrl;
  }

  const keymap = new TmuxKeymap({
    isModalOpen: () => Boolean(state.modal),
    closeModal: () => {
      closeModalState(state, { renderModal, focusActivePane });
    },
    confirmModalIfShutdown: () => {
      if (state.modal === "shutdown") {
        wsSend({ type: "shutdown" });
        state.modal = "stopped";
        renderModal();
        return true;
      }
      return false;
    },
    onPrefixChange: (armed) => {
      state.prefixArmed = armed;
      renderStatusBar();
    },
    splitFocused: (dir, role = "shell") => {
      const w = activeWin();
      if (w.idx === 0) return;
      state.pendingSplitTarget = { winIdx: w.idx, targetLeafId: w.focusedId, dir };
      wsSend({ type: "spawn", role, cwd: null, cols: 80, rows: 24 });
    },
    splitDiode: () => {
      splitDiodeInWindow(activeWin(), "leaf-diode-" + ++nodeSeq, {
        renderWorkspace,
        renderStatusBar,
      });
    },
    cycleFocus: (delta) => {
      const w = activeWin();
      const next = nextLeafId(w.root, w.focusedId, delta);
      if (next) {
        w.focusedId = next;
        syncFocusStyles();
        focusActivePane();
      }
    },
    toggleZoom: () => {
      const w = activeWin();
      if (!w.root) return;
      w.zoomedId = w.zoomedId === w.focusedId ? null : w.focusedId;
      renderWorkspace();
      renderStatusBar();
    },
    newWindow: () => {
      const idx = winSeq++;
      state.windows.push({
        idx,
        name: "shell-" + idx,
        root: null,
        focusedId: null,
        zoomedId: null,
      });
      state.activeWinIdx = idx;
      state.pendingSplitTarget = { winIdx: idx, targetLeafId: null, dir: "h" };
      wsSend({ type: "spawn", role: "shell", cwd: null, cols: 90, rows: 28 });
      renderAll();
    },
    stepWindow: (delta) => {
      const curPos = state.windows.findIndex((w) => w.idx === state.activeWinIdx);
      const nextPos = (curPos + delta + state.windows.length) % state.windows.length;
      state.activeWinIdx = state.windows[nextPos].idx;
      renderAll();
    },
    selectWindow: (idx) => {
      if (state.windows.some((w) => w.idx === idx)) {
        state.activeWinIdx = idx;
        renderAll();
      }
    },
    closeFocusedPane: () => {
      const w = activeWin();
      if (w.idx === 0 || !w.root) return;
      const leaf = findLeaf(w.root, w.focusedId);
      if (!leaf) return;
      if (leaf.kind === "pty" && leaf.paneId) {
        wsSend({ type: "kill", pane_id: leaf.paneId });
        disposePaneClientState(leaf.paneId);
      }
      const nextRoot = removeNode(w.root, leaf.id);
      w.root = nextRoot;
      w.zoomedId = null;
      if (!nextRoot) {
        w.focusedId = null;
        if (w.idx !== 1 && state.windows.length > 2) {
          state.windows = state.windows.filter((x) => x.idx !== w.idx);
          state.activeWinIdx = 1;
        }
      } else {
        w.focusedId = nextLeafId(w.root, null, 1);
      }
      renderAll();
    },
    openShutdownModal: () => {
      state.modal = "shutdown";
      renderModal();
    },
    openHelpModal: () => {
      state.modal = "help";
      renderModal();
    },
  });

  window.addEventListener("keydown", (ev) => {
    const w = activeWin();
    const focused = findLeaf(w.root, w.focusedId);
    if (keymap.handleKeyDown(ev, null)) return;

    // Direct single-key shortcuts when DIODE pane is focused
    if (focused && focused.kind === "diode" && !ev.ctrlKey && !ev.altKey && !ev.metaKey) {
      if (ev.key === "l" || ev.key === "L") state.diodeUi.mode = "live";
      else if (ev.key === "1") state.diodeUi.mode = "forward";
      else if (ev.key === "2") state.diodeUi.mode = "confirm";
      else if (ev.key === "3") state.diodeUi.mode = "blocked";
      else if (ev.key === "?") {
        state.modal = "help";
        renderModal();
        return;
      } else return;
      refreshDiodeContainersOnly();
      renderStatusBar();
    } else if (ev.key === "?" && focused && focused.kind === "overview") {
      state.modal = "help";
      renderModal();
    }
  });

  function syncFocusStyles() {
    const w = activeWin();
    document.querySelectorAll(".mux-pane").forEach((el) => {
      el.classList.toggle("focused", el.dataset.leafId === w.focusedId);
    });
  }

  function focusActivePane() {
    const w = activeWin();
    const leaf = findLeaf(w.root, w.focusedId);
    if (leaf && leaf.kind === "pty" && leaf.paneId) {
      const ctrl = state.ptyCtrls.get(leaf.paneId);
      if (ctrl) ctrl.focus();
    }
  }

  function makeOverviewCallbacks() {
    return {
      panesMap: state.panesMeta,
      telemetry: state.telemetry,
      onJumpPane: (paneId) => {
        for (const w of state.windows) {
          if (w.idx === 0) continue;
          const found = listLeaves(w.root).find((l) => l.paneId === paneId);
          if (found) {
            state.activeWinIdx = w.idx;
            w.focusedId = found.id;
            renderAll();
            return;
          }
        }
      },
      onRespawn: (paneId) => wsSend({ type: "respawn", pane_id: paneId }),
      onSpawnRole: (role) => {
        state.activeWinIdx = 1;
        const w = state.windows.find((x) => x.idx === 1);
        state.pendingSplitTarget = {
          winIdx: 1,
          targetLeafId: w ? w.focusedId : null,
          dir: "h",
        };
        wsSend({ type: "spawn", role, cwd: null, cols: 80, rows: 24 });
        renderAll();
      },
    };
  }

  function makeDiodeCallbacks() {
    return {
      onSetMode: (m) => {
        state.diodeUi.mode = m;
        refreshDiodeContainersOnly();
        renderStatusBar();
      },
      onSetStep: (s) => {
        state.diodeUi.step = s;
        refreshDiodeContainersOnly();
      },
    };
  }

  function renderNodeDom(node, winObj, leafOrder) {
    if (!node) return document.createElement("div");
    if (node.type === "split") {
      const wrap = document.createElement("div");
      wrap.className = `mux-split dir-${node.dir}`;
      const slotA = document.createElement("div");
      slotA.className = "mux-slot";
      slotA.style.flex = `${node.ratio} 1 0%`;
      const divider = document.createElement("div");
      divider.className = `mux-divider dir-${node.dir}`;
      const slotB = document.createElement("div");
      slotB.className = "mux-slot";
      slotB.style.flex = `${1 - node.ratio} 1 0%`;

      divider.addEventListener("mousedown", (e) => {
        e.preventDefault();
        divider.classList.add("dragging");
        const rect = wrap.getBoundingClientRect();
        const onMove = (me) => {
          const r =
            node.dir === "h"
              ? (me.clientX - rect.left) / Math.max(1, rect.width)
              : (me.clientY - rect.top) / Math.max(1, rect.height);
          winObj.root = setSplitRatio(winObj.root, node.splitId, r);
          slotA.style.flex = `${Math.max(0.15, Math.min(0.85, r))} 1 0%`;
          slotB.style.flex = `${1 - Math.max(0.15, Math.min(0.85, r))} 1 0%`;
          state.ptyCtrls.forEach((c) => c.fitSoon());
        };
        const onUp = () => {
          divider.classList.remove("dragging");
          window.removeEventListener("mousemove", onMove);
          window.removeEventListener("mouseup", onUp);
          state.ptyCtrls.forEach((c) => c.fitSoon());
        };
        window.addEventListener("mousemove", onMove);
        window.addEventListener("mouseup", onUp);
      });

      slotA.appendChild(renderNodeDom(node.a, winObj, leafOrder));
      slotB.appendChild(renderNodeDom(node.b, winObj, leafOrder));
      wrap.appendChild(slotA);
      wrap.appendChild(divider);
      wrap.appendChild(slotB);
      return wrap;
    }

    const idxNum = leafOrder.indexOf(node.id) + 1;
    const meta = (node.paneId && state.panesMeta[node.paneId]) || null;
    const role = String((meta && meta.role) || node.role || "shell");
    const paneEl = document.createElement("section");
    paneEl.className = "mux-pane" + (winObj.focusedId === node.id ? " focused" : "");
    paneEl.dataset.leafId = node.id;
    paneEl.dataset.role = role;
    paneEl.addEventListener("mousedown", () => {
      if (winObj.focusedId !== node.id) {
        winObj.focusedId = node.id;
        syncFocusStyles();
      }
    });

    const hdr = document.createElement("header");
    hdr.className = "pane-bar";
    const titleStr = (meta && meta.title) || node.title || role;
    const cwdStr = meta && meta.cwd ? ` · ${meta.cwd}` : "";
    const exitCodeStr = escHtml(meta && meta.exit_code != null ? meta.exit_code : 0);
    const isExited = node.kind === "pty" && meta && meta.running === false;
    const stateLabel =
      node.kind === "pty"
        ? isExited
          ? `exit(${exitCodeStr})`
          : "pty live"
        : node.kind === "diode"
        ? "airlock"
        : "catalogue";

    hdr.innerHTML = `
      <div class="pane-bar-left">
        <span class="pane-idx">${String(idxNum).padStart(2, "0")} / ${escHtml(role.toLowerCase())}</span>
        <span class="pane-title">${escHtml(titleStr)}</span>
        <span class="pane-cwd">${escHtml(cwdStr)}</span>
      </div>
      <div class="pane-bar-right">
        <span class="pane-state ${isExited ? "warn" : ""}">${stateLabel}</span>
        ${
          winObj.idx !== 0
            ? `<button class="tbtn" data-pbtn="vsplit" title="좌우 분할 (^B %)">split v</button>
               <button class="tbtn" data-pbtn="hsplit" title="상하 분할 (^B &quot;)">split h</button>
               <button class="tbtn ${winObj.zoomedId === node.id ? "active" : ""}" data-pbtn="zoom" title="패인 줌 (^B z)">zoom</button>
               <button class="tbtn danger" data-pbtn="close" title="패인 닫기 (^B x)">close</button>`
            : ""
        }
      </div>
    `;

    hdr.querySelectorAll("[data-pbtn]").forEach((btn) => {
      btn.addEventListener("click", (e) => {
        e.stopPropagation();
        btn.blur();
        winObj.focusedId = node.id;
        const act = btn.dataset.pbtn;
        if (act === "vsplit") keymap.actions.splitFocused("h", "shell");
        else if (act === "hsplit") keymap.actions.splitFocused("v", "shell");
        else if (act === "zoom") keymap.actions.toggleZoom();
        else if (act === "close") keymap.actions.closeFocusedPane();
        focusActivePane();
      });
    });

    const body = document.createElement("div");
    body.className = "pane-body";

    if (node.kind === "pty") {
      const mount = document.createElement("div");
      mount.className = "xterm-mount";
      body.appendChild(mount);
      if (state.initializedFromSnapshot || params.get("nows") === "1") {
        requestAnimationFrame(() => {
          const ctrl = ensurePtyCtrl(node.paneId);
          ctrl.mount(mount);
          if (winObj.focusedId === node.id && !state.modal) {
            ctrl.focus();
          }
        });
      } else {
        mount.innerHTML =
          '<div style="padding:15px;color:var(--color-graphite)">pty connecting...</div>';
      }
      if (meta && meta.running === false) {
        const strip = document.createElement("div");
        strip.className = "pty-exit-strip";
        strip.innerHTML = `<span>프로세스 종료됨 (exit ${exitCodeStr})</span>
          <button class="te-btn-invert">respawn</button>`;
        strip.querySelector("button").addEventListener("click", () => {
          wsSend({ type: "respawn", pane_id: node.paneId });
        });
        body.appendChild(strip);
      }
    } else if (node.kind === "diode") {
      body.dataset.diodeContainer = "1";
      renderDiodePane(
        body,
        {
          mode: state.diodeUi.mode,
          step: state.diodeUi.step,
          tick: state.diodeUi.tick,
          telemetry: state.telemetry,
        },
        makeDiodeCallbacks()
      );
    } else if (node.kind === "overview") {
      body.dataset.overviewContainer = "1";
      renderOverviewPane(body, makeOverviewCallbacks());
    }

    paneEl.appendChild(hdr);
    paneEl.appendChild(body);
    return paneEl;
  }

  const NAV_ICONS = {
    overview: `<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1" stroke-linecap="butt" stroke-linejoin="miter" aria-hidden="true"><rect x="2" y="3" width="4" height="14"/><rect x="8" y="3" width="4" height="14"/><rect x="14" y="3" width="4" height="14"/></svg>`,
    workspace: `<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1" stroke-linecap="butt" stroke-linejoin="miter" aria-hidden="true"><rect x="2" y="3" width="16" height="14"/><line x1="10" y1="3" x2="10" y2="17"/><line x1="10" y1="10" x2="18" y2="10"/></svg>`,
    splitV: `<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1" stroke-linecap="butt" stroke-linejoin="miter" aria-hidden="true"><rect x="2" y="3" width="16" height="14"/><line x1="10" y1="3" x2="10" y2="17"/></svg>`,
    splitH: `<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1" stroke-linecap="butt" stroke-linejoin="miter" aria-hidden="true"><rect x="2" y="3" width="16" height="14"/><line x1="2" y1="10" x2="18" y2="10"/></svg>`,
    diode: `<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1" stroke-linecap="butt" stroke-linejoin="miter" aria-hidden="true"><line x1="2" y1="10" x2="7" y2="10"/><polygon points="7,5 13,10 7,15"/><line x1="13" y1="5" x2="13" y2="15"/><line x1="13" y1="10" x2="18" y2="10"/></svg>`,
    newWin: `<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1" stroke-linecap="butt" stroke-linejoin="miter" aria-hidden="true"><rect x="3" y="3" width="14" height="14"/><line x1="10" y1="6" x2="10" y2="14"/><line x1="6" y1="10" x2="14" y2="10"/></svg>`,
    help: `<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1" stroke-linecap="butt" stroke-linejoin="miter" aria-hidden="true"><rect x="3" y="3" width="14" height="14"/><polyline points="8,8 8,7 12,7 12,10 10,10 10,12"/><line x1="10" y1="13.5" x2="10" y2="14.5"/></svg>`,
    shutdown: `<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1" stroke-linecap="butt" stroke-linejoin="miter" aria-hidden="true"><polygon points="10,3 18,17 2,17"/><line x1="10" y1="8" x2="10" y2="13"/><line x1="10" y1="14.5" x2="10" y2="15.5"/></svg>`,
  };

  function renderTopNav() {
    const nav = document.getElementById("te-nav");
    if (!nav) return;
    const isStopped = state.modal === "stopped";
    const items = [
      { id: "overview", label: "overview", icon: NAV_ICONS.overview, active: state.activeWinIdx === 0 && !state.modal },
      { id: "workspace", label: "workspace", icon: NAV_ICONS.workspace, active: state.activeWinIdx !== 0 && !state.modal },
      { id: "split-v", label: "split v", icon: NAV_ICONS.splitV, active: false },
      { id: "split-h", label: "split h", icon: NAV_ICONS.splitH, active: false },
      { id: "diode", label: "diode", icon: NAV_ICONS.diode, active: false },
      { id: "new-win", label: "new win", icon: NAV_ICONS.newWin, active: false },
      { id: "help", label: "help", icon: NAV_ICONS.help, active: state.modal === "help" },
      { id: "shutdown", label: "shutdown", icon: NAV_ICONS.shutdown, active: state.modal === "shutdown", danger: true },
    ];
    nav.innerHTML = `
      <div class="te-nav-brand">
        <span class="te-wordmark">diode — mux</span>
        <span class="te-wordmark-meta">airlock · 127.0.0.1</span>
      </div>
      <nav class="te-nav-items" aria-label="instrument sections">
        ${items
          .map(
            (it) =>
              `<button class="te-nav-item ${it.active ? "active" : ""} ${it.danger ? "te-nav-danger" : ""}" data-nav="${it.id}" ${
                isStopped ? "disabled" : ""
              }>${it.icon}<span class="te-nav-lbl">${it.label}</span></button>`
          )
          .join("")}
      </nav>
    `;

    nav.querySelectorAll("[data-nav]").forEach((btn) => {
      btn.addEventListener("click", () => {
        btn.blur();
        dispatchNavAction(btn.dataset.nav, {
          state,
          renderAll,
          renderModal,
          renderTopNav,
          focusActivePane,
          splitFocused: keymap.actions.splitFocused,
          splitDiode: keymap.actions.splitDiode,
          newWindow: keymap.actions.newWindow,
        });
      });
    });
  }

  function renderWorkspace() {
    const stage = document.getElementById("mux-stage");
    stage.innerHTML = "";
    const w = activeWin();
    if (!w.root) {
      const empty = document.createElement("div");
      empty.style.padding = "22px";
      empty.style.color = "var(--color-graphite)";
      empty.innerHTML = `활성 패인이 없습니다. <button class="te-btn" id="empty-spawn">+ 새 로컬 셸 패인 열기</button>`;
      stage.appendChild(empty);
      const btn = document.getElementById("empty-spawn");
      if (btn) {
        btn.addEventListener("click", () => {
          state.pendingSplitTarget = { winIdx: w.idx, targetLeafId: null, dir: "h" };
          wsSend({ type: "spawn", role: "shell", cwd: null, cols: 90, rows: 28 });
        });
      }
      return;
    }
    const leaves = listLeaves(w.root).map((l) => l.id);
    const targetNode =
      w.zoomedId && findLeaf(w.root, w.zoomedId)
        ? findLeaf(w.root, w.zoomedId)
        : w.root;
    stage.appendChild(renderNodeDom(targetNode, w, leaves));
  }

  function refreshDiodeContainersOnly() {
    document.querySelectorAll("[data-diode-container='1']").forEach((el) => {
      renderDiodePane(
        el,
        {
          mode: state.diodeUi.mode,
          step: state.diodeUi.step,
          tick: state.diodeUi.tick,
          telemetry: state.telemetry,
        },
        makeDiodeCallbacks()
      );
    });
  }

  function refreshLiveDynamicPanes() {
    refreshDiodeContainersOnly();
    document.querySelectorAll("[data-overview-container='1']").forEach((el) => {
      const prevScroll = el.firstElementChild ? el.firstElementChild.scrollTop || 0 : 0;
      renderOverviewPane(el, makeOverviewCallbacks());
      if (el.firstElementChild) {
        el.firstElementChild.scrollTop = prevScroll;
      }
    });
  }

  function renderStatusBar() {
    const bar = document.getElementById("tmux-bar");
    const dio = (state.telemetry && state.telemetry.diode) || {};
    const wrk = (state.telemetry && state.telemetry.worker) || {};
    const d = dio.data || {};
    const q = d.queue || { confirm: 0, outbox: 0, inbox: 0 };
    const belt = dio.ok ? String(d.seatbelt || "on").toLowerCase() : "sim";
    const roomTxt =
      dio.ok && d.room ? d.room.profile.toLowerCase() : state.diodeUi.mode.toLowerCase();

    const tabsHtml = state.windows
      .map((w) => {
        const isAct = w.idx === state.activeWinIdx;
        const zMark = w.zoomedId ? " [z]" : "";
        return `<button class="tmux-tab ${isAct ? "active" : ""}" data-win="${w.idx}">${w.idx}:${escHtml(
          w.name
        )}${zMark}</button>`;
      })
      .join("");

    bar.innerHTML = `
      <div class="tmux-left">
        ${tabsHtml}
        <button class="tmux-tab" id="btn-new-win" title="새 셸 윈도우 (^B c)">+</button>
      </div>
      <div class="tmux-right">
        ${
          state.lastError
            ? `<span class="tmux-seg amber">err:${escHtml(state.lastError)}</span>`
            : ""
        }
        <span class="tmux-seg ${state.prefixArmed ? "prefix-armed" : ""}">${
          state.prefixArmed ? "^b:prefix" : "^b:tmux"
        }</span>
        <span class="tmux-seg ${state.connected ? "" : "amber"}">${
      state.connected ? "ws:live" : "ws:init"
    }</span>
        <span class="tmux-seg">room:${escHtml(roomTxt)}</span>
        <span class="tmux-seg">belt:${escHtml(belt)}</span>
        <span class="tmux-seg ${q.confirm > 0 ? "amber" : ""}">vth:${String(q.confirm).padStart(
      2,
      "0"
    )}</span>
        <span class="tmux-seg">wrk:${wrk.online ? "online" : "standby"}</span>
        <button class="tmux-seg te-action-link" id="btn-help">?:help</button>
        <button class="tmux-seg te-action-link amber" id="btn-quit">shutdown</button>
      </div>
    `;

    bar.querySelectorAll("[data-win]").forEach((b) => {
      b.addEventListener("click", () => {
        b.blur();
        if (state.modal === "stopped") return;
        state.activeWinIdx = parseInt(b.dataset.win, 10);
        renderAll();
        focusActivePane();
      });
    });
    const btnNewWin = document.getElementById("btn-new-win");
    btnNewWin.addEventListener("click", () => {
      btnNewWin.blur();
      if (state.modal === "stopped") return;
      keymap.actions.newWindow();
      focusActivePane();
    });
    const btnHelp = document.getElementById("btn-help");
    btnHelp.addEventListener("click", () => {
      btnHelp.blur();
      if (state.modal === "stopped") return;
      state.modal = "help";
      renderModal();
    });
    const btnQuit = document.getElementById("btn-quit");
    btnQuit.addEventListener("click", () => {
      btnQuit.blur();
      if (state.modal === "stopped") return;
      state.modal = "shutdown";
      renderModal();
    });
  }

  function renderModal() {
    renderTopNav();
    syncModalInert(document.getElementById("mux-app"), state.modal);
    const host = document.getElementById("modal-host");
    if (!state.modal) {
      host.innerHTML = "";
      return;
    }
    if (state.modal === "help") {
      host.innerHTML = `
        <div class="term-modal-backdrop" id="modal-bg">
          <div class="term-modal">
            <div class="te-modal-title">keybindings &amp; airlock guide</div>
            <div class="te-key-grid">
              <div class="te-key-k">ctrl+b %</div><div class="te-key-v">현재 패인을 좌우 분할 (새 로컬 셸 PTY)</div>
              <div class="te-key-k">ctrl+b "</div><div class="te-key-v">현재 패인을 상하 분할 (새 로컬 셸 PTY)</div>
              <div class="te-key-k">ctrl+b d</div><div class="te-key-v">현재 패인 옆에 diode airlock 데이터시트 추가</div>
              <div class="te-key-k">ctrl+b arrows / o</div><div class="te-key-v">패인 간 포커스 이동</div>
              <div class="te-key-k">ctrl+b z</div><div class="te-key-v">현재 패인 전체화면 zoom 토글</div>
              <div class="te-key-k">ctrl+b c / 0..9</div><div class="te-key-v">새 윈도우 생성 · 하단 탭 전환 (0 = overview)</div>
              <div class="te-key-k">ctrl+b x</div><div class="te-key-v">포커스된 패인 종료 및 닫기</div>
              <div class="te-key-k">ctrl+b q</div><div class="te-key-v">diode-mux 서버 및 모든 자식 PTY 완전 종료</div>
              <div class="te-key-k">ctrl+b ctrl+b</div><div class="te-key-v">실제 터미널(PTY)로 ctrl+b 문자 전달</div>
              <div class="te-key-k">[diode] l / 1 / 2 / 3</div><div class="te-key-v">실시간 연동 · 봉인왕복 · Vth 대기 · 차단 시연</div>
            </div>
            <div style="display:flex;justify-content:flex-end">
              <button class="te-btn-invert" id="modal-close">close (esc)</button>
            </div>
          </div>
        </div>
      `;
      document.getElementById("modal-close").addEventListener("click", () => {
        closeModalState(state, { renderModal, focusActivePane });
      });
      document.getElementById("modal-bg").addEventListener("click", (e) => {
        if (e.target.id === "modal-bg") {
          closeModalState(state, { renderModal, focusActivePane });
        }
      });
    } else if (state.modal === "shutdown") {
      host.innerHTML = `
        <div class="term-modal-backdrop">
          <div class="te-shutdown-modal" role="dialog" aria-modal="true" aria-label="confirm server shutdown">
            <div class="te-shutdown-head">
              <svg width="48" height="48" viewBox="0 0 48 48" fill="none" stroke="#000000" stroke-width="1.5" stroke-linecap="butt" stroke-linejoin="miter" style="flex:0 0 48px" aria-hidden="true">
                <polygon points="24,4 46,43 2,43"/>
                <line x1="20" y1="20" x2="20" y2="33"/>
                <line x1="23" y1="18" x2="23" y2="33"/>
                <line x1="26" y1="19" x2="26" y2="33"/>
                <line x1="29" y1="22" x2="29" y2="34"/>
                <rect x="19" y="29" width="11" height="8"/>
              </svg>
              <div>
                <div class="te-modal-title">confirm server shutdown (^b q)</div>
                <p style="margin-top:8px">실행 중인 모든 PTY 세션(Claude / opencode / Shell)과 diode-mux 백그라운드 서버를 완전히 종료할까요?</p>
                <p style="margin-top:6px">단순히 브라우저 창만 닫으면 세션은 유지되어 재실행 시 복원됩니다.</p>
              </div>
            </div>
            <div class="te-shutdown-actions">
              <button class="te-btn-text" id="sd-cancel">cancel (n)</button>
              <button class="te-btn-solid" id="sd-yes">shutdown all (y)</button>
            </div>
          </div>
        </div>
      `;
      document.getElementById("sd-cancel").addEventListener("click", () => {
        closeModalState(state, { renderModal, focusActivePane });
      });
      document.getElementById("sd-yes").addEventListener("click", () => {
        wsSend({ type: "shutdown" });
        state.modal = "stopped";
        renderModal();
      });
    } else if (state.modal === "stopped") {
      host.innerHTML = `
        <div class="term-modal-backdrop">
          <div class="term-modal amber-edge">
            <div class="te-modal-title" style="color:var(--color-amber)">diode-mux stopped</div>
            <p style="color:var(--color-graphite)">서버와 모든 PTY 자식 프로세스가 정상 종료되었습니다. 이제 이 창을 닫으셔도 됩니다.</p>
          </div>
        </div>
      `;
    }
  }

  function renderAll() {
    renderTopNav();
    renderWorkspace();
    renderStatusBar();
    renderModal();
  }

  let resolveReady;
  const muxReadyPromise = new Promise((res) => {
    resolveReady = res;
    setTimeout(res, 700);
  });
  window.__muxReady = muxReadyPromise;

  function connectWs() {
    if (params.get("nows") === "1") {
      resolveReady();
      return;
    }
    const proto = window.location.protocol === "https:" ? "wss:" : "ws:";
    const ws = new WebSocket(`${proto}//${window.location.host}/ws`);
    state.ws = ws;

    ws.onopen = () => {
      state.connected = true;
      state.lastError = null;
      attachTracker.onWsOpen();
      renderStatusBar();
      wsSend({ type: "hello" });
    };

    ws.onmessage = (ev) => {
      let msg;
      try {
        msg = JSON.parse(ev.data);
      } catch (_) {
        return;
      }
      if (msg.type === "snapshot") {
        const liveIds = [];
        state.panesMeta = {};
        for (const p of msg.panes || []) {
          state.panesMeta[p.id] = p;
          liveIds.push(p.id);
        }
        state.telemetry = msg.telemetry || state.telemetry;
        // Bind initial airlock tree ONLY on first snapshot so custom splits survive respawn/reconnect!
        if (!state.initializedFromSnapshot) {
          state.initializedFromSnapshot = true;
          const w1 = state.windows.find((w) => w.idx === 1);
          if (w1 && (msg.panes || []).length > 0) {
            const built = buildInitialAirlockTree(msg.panes);
            w1.root = built.tree;
            w1.focusedId = built.focus;
          }
        }
        attachTracker.onSnapshot(liveIds);
        renderAll();
        setTimeout(() => resolveReady(), 180);
      } else if (msg.type === "output") {
        const ctrl = ensurePtyCtrl(msg.pane_id);
        ctrl.writeB64(msg.data_b64);
      } else if (msg.type === "exit") {
        if (state.panesMeta[msg.pane_id]) {
          state.panesMeta[msg.pane_id].running = false;
          state.panesMeta[msg.pane_id].exit_code = msg.code;
          renderWorkspace();
          refreshLiveDynamicPanes();
        }
      } else if (msg.type === "pane_added" && msg.pane) {
        const p = msg.pane;
        state.panesMeta[p.id] = p;
        if (state.pendingSplitTarget) {
          const { winIdx, targetLeafId, dir } = state.pendingSplitTarget;
          state.pendingSplitTarget = null;
          const targetWin = state.windows.find((w) => w.idx === winIdx);
          if (targetWin) {
            const leaf = makeLeaf("leaf-" + p.id + "-" + ++nodeSeq, {
              kind: "pty",
              paneId: p.id,
              role: p.role,
              title: p.title,
            });
            targetWin.zoomedId = null;
            if (!targetWin.root || !targetLeafId) {
              targetWin.root = leaf;
            } else {
              targetWin.root = splitNode(targetWin.root, targetLeafId, dir, leaf, 0.5);
            }
            targetWin.focusedId = leaf.id;
            renderAll();
          }
        } else {
          refreshLiveDynamicPanes();
        }
      } else if (msg.type === "pane_removed" && msg.pane_id) {
        disposePaneClientState(msg.pane_id);
        removeLeafEverywhereByPaneId(msg.pane_id);
        renderAll();
      } else if (msg.type === "error" && msg.message) {
        state.lastError = String(msg.message).slice(0, 48);
        state.pendingSplitTarget = null;
        renderStatusBar();
      } else if (msg.type === "telemetry") {
        state.telemetry = msg.data;
        refreshLiveDynamicPanes();
        renderStatusBar();
      }
    };

    ws.onclose = () => {
      state.connected = false;
      attachTracker.onWsClose();
      renderStatusBar();
      if (state.modal !== "stopped") {
        setTimeout(connectWs, 1800);
      }
    };
  }

  // Render immediately and start live WebSocket before module load settles
  renderAll();
  connectWs();
  if (params.get("wait_paint") === "1") {
    const gateImg = document.createElement("img");
    gateImg.src = "/healthz?hold=680";
    gateImg.style.display = "none";
    document.body.appendChild(gateImg);
  }
  if (params.get("nosse") !== "1" && params.get("noanim") !== "1") {
    setInterval(() => {
      state.diodeUi.tick = (state.diodeUi.tick + 1) % 24;
      if (state.diodeUi.mode === "forward" && !params.has("step") && state.diodeUi.tick % 4 === 0) {
        state.diodeUi.step = (state.diodeUi.step + 1) % 5;
      }
      refreshDiodeContainersOnly();
    }, 450);
  }
})();
}
