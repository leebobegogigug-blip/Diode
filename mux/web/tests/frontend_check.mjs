import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const WEB_ROOT = path.resolve(__dirname, "..");

async function test_b64_to_uint8array_roundtrip() {
  const { utf8ToB64, b64ToBytes } = await import("../src/b64.js");
  const sample = "\x1b[38;2;34;211;238m가명봉인 PH_0041 ══▶│ SHA-256 √\x1b[0m\r\n";
  const expected = new TextEncoder().encode(sample);
  const encoded = utf8ToB64(sample);
  const decoded = b64ToBytes(encoded);
  assert.equal(decoded instanceof Uint8Array, true);
  assert.equal(decoded.length, expected.length);
  for (let i = 0; i < expected.length; i++) {
    assert.equal(decoded[i], expected[i]);
  }
  console.log("PASS: test_b64_to_uint8array_roundtrip");
}

async function test_mux_tree_split_focus_zoom_and_remove() {
  const {
    makeLeaf,
    splitNode,
    listLeafIds,
    nextLeafId,
    removeNode,
    setSplitRatio,
  } = await import("../src/mux_tree.js");

  let root = makeLeaf("n1", { kind: "pty", paneId: "p01", role: "claude" });
  root = splitNode(
    root,
    "n1",
    "h",
    makeLeaf("n2", { kind: "diode" }),
    0.54
  );
  root = splitNode(
    root,
    "n2",
    "v",
    makeLeaf("n3", { kind: "pty", paneId: "p02", role: "opencode" }),
    0.54
  );

  assert.deepEqual(listLeafIds(root), ["n1", "n2", "n3"]);
  assert.equal(nextLeafId(root, "n1", 1), "n2");
  assert.equal(nextLeafId(root, "n3", 1), "n1");
  assert.equal(nextLeafId(root, "n1", -1), "n3");

  // Ratio clamping 0.15..=0.85
  const clamped = setSplitRatio(root, root.splitId, 0.99);
  assert.equal(clamped.ratio, 0.85);

  const afterRemove = removeNode(clamped, "n2");
  assert.deepEqual(listLeafIds(afterRemove), ["n1", "n3"]);
  console.log("PASS: test_mux_tree_split_focus_zoom_and_remove");
}

async function test_pty_controller_reattaches_existing_element_on_remount() {
  const { PtyPaneController } = await import("../src/pty_pane.js");

  // Simulate xterm.js 5.5 behavior: open() creates this.element once and no-ops on subsequent calls
  class FakeXterm {
    constructor() {
      this.element = null;
      this.cols = 80;
      this.rows = 24;
    }
    loadAddon() {}
    attachCustomKeyEventHandler() {}
    onData() {}
    write() {}
    focus() {}
    open(container) {
      if (this.element) {
        // Real xterm.js early-returns without appending when already opened!
        return;
      }
      this.element = { tag: "div.xterm" };
      container.children.push(this.element);
    }
  }

  function fakeContainer() {
    return {
      children: [],
      clientWidth: 400,
      clientHeight: 300,
      set innerHTML(_v) {
        this.children = [];
      },
      appendChild(el) {
        this.children.push(el);
      },
      addEventListener() {},
    };
  }

  const prevTerm = globalThis.Terminal;
  globalThis.Terminal = FakeXterm;
  try {
    const ctrl = new PtyPaneController({ paneId: "p01" });
    const c1 = fakeContainer();
    ctrl.mount(c1);
    assert.equal(c1.children.length, 1);

    // Remount into a new container after split/snapshot re-render
    const c2 = fakeContainer();
    ctrl.mount(c2);
    assert.equal(
      c2.children.length,
      1,
      "remounting into a new pane container must re-attach this.term.element"
    );
  } finally {
    globalThis.Terminal = prevTerm;
  }
  console.log("PASS: test_pty_controller_reattaches_existing_element_on_remount");
}

async function test_keymap_modal_traps_all_keys_and_hangul_ctrl_b() {
  const { TmuxKeymap } = await import("../src/keymap.js");
  let modalOpen = true;
  let prefixState = false;
  let closedCount = 0;

  const km = new TmuxKeymap({
    isModalOpen: () => modalOpen,
    closeModal: () => {
      modalOpen = false;
      closedCount++;
    },
    confirmModalIfShutdown: () => false,
    onPrefixChange: (v) => {
      prefixState = v;
    },
  });

  const mkEv = (key, extra = {}) => ({
    type: "keydown",
    key,
    code: extra.code || "",
    ctrlKey: Boolean(extra.ctrlKey),
    altKey: false,
    metaKey: false,
    preventDefault() {},
    stopPropagation() {},
  });

  // Important #6: typing 'Enter' or 'a' while modal is open MUST return true (trapped!)
  assert.equal(km.handleKeyDown(mkEv("Enter")), true, "Enter must be trapped by open modal");
  assert.equal(km.handleKeyDown(mkEv("a")), true, "Regular keys must be trapped by open modal");
  // Pressing 'n' closes modal
  assert.equal(km.handleKeyDown(mkEv("n")), true);
  assert.equal(closedCount, 1);

  // DJ-6: Korean Hangul IME Ctrl+ㅠ (code: 'KeyB') must arm tmux prefix!
  assert.equal(
    km.handleKeyDown(mkEv("ㅠ", { ctrlKey: true, code: "KeyB" })),
    true,
    "Ctrl+KeyB in Korean layout must arm prefix"
  );
  assert.equal(prefixState, true);
  km.disarmPrefix();
  console.log("PASS: test_keymap_modal_traps_all_keys_and_hangul_ctrl_b");
}

async function test_escape_html_and_attach_reconnect_tracker() {
  const { escHtml, WsAttachTracker } = await import("../src/b64.js");
  assert.equal(
    escHtml('<img src=x onerror="alert(1)">&'),
    "&lt;img src=x onerror=&quot;alert(1)&quot;&gt;&amp;"
  );

  // Critical #1: Attach requested before WS open must flush on snapshot/open AND re-send after reconnect
  const sent = [];
  const tracker = new WsAttachTracker((paneId) => sent.push(paneId));
  tracker.requestAttach("p01"); // WS still closed -> queued, not dropped!
  assert.deepEqual(sent, []);

  tracker.onWsOpen();
  tracker.onSnapshot(["p01", "p02"]);
  assert.deepEqual(sent, ["p01", "p02"]);

  // Duplicate request on same connection does not re-send
  tracker.requestAttach("p01");
  assert.deepEqual(sent, ["p01", "p02"]);

  // Reconnect clears per-socket set and re-attaches all known panes!
  tracker.onWsClose();
  tracker.onWsOpen();
  tracker.onSnapshot(["p01", "p02"]);
  assert.deepEqual(sent, ["p01", "p02", "p01", "p02"]);
  console.log("PASS: test_escape_html_and_attach_reconnect_tracker");
}

async function test_diode_pane_tick_preserves_scroll_and_no_flex_squish() {
  const { renderDiodePane } = await import("../src/diode_pane.js");
  const customCss = fs.readFileSync(
    path.join(WEB_ROOT, "styles", "terminal.css"),
    "utf8"
  );
  assert.equal(
    customCss.includes("flex-shrink: 0"),
    true,
    ".diode-tui children must set flex-shrink: 0"
  );

  // Important #5: repeated renderDiodePane on tick must preserve scrollTop
  const fakeChild = { scrollTop: 145 };
  let storedHtml = "";
  const container = {
    firstElementChild: null,
    get innerHTML() {
      return storedHtml;
    },
    set innerHTML(v) {
      storedHtml = v;
      // Simulate browser resetting scrollTop to 0 when innerHTML is replaced
      this.firstElementChild = { scrollTop: 0 };
    },
    querySelectorAll() {
      return [];
    },
  };
  renderDiodePane(
    container,
    { mode: "forward", step: 2, tick: 1, telemetry: null },
    { onSetMode() {}, onSetStep() {} }
  );
  container.firstElementChild = fakeChild;
  renderDiodePane(
    container,
    { mode: "forward", step: 2, tick: 2, telemetry: null },
    { onSetMode() {}, onSetStep() {} }
  );
  assert.equal(
    container.firstElementChild.scrollTop,
    145,
    "renderDiodePane must preserve scrollTop across ticks"
  );
  console.log("PASS: test_diode_pane_tick_preserves_scroll_and_no_flex_squish");
}

function test_dist_bundle_enforces_terminal_anti_goals() {
  const distDir = path.join(WEB_ROOT, "dist");
  const html = fs.readFileSync(path.join(distDir, "index.html"), "utf8");
  const css = fs.readFileSync(path.join(distDir, "app.css"), "utf8");
  const js = fs.readFileSync(path.join(distDir, "app.js"), "utf8");
  const customCss = fs.readFileSync(
    path.join(WEB_ROOT, "styles", "terminal.css"),
    "utf8"
  );

  assert.equal(css.includes("border-radius: 0 !important"), true);
  assert.equal(customCss.includes("backdrop-filter: blur"), false);
  // Ensure no non-zero border-radius exists in our custom terminal.css
  const radii = [...customCss.matchAll(/border-radius\s*:\s*([^;]+);/gi)].map(
    (m) => m[1].trim()
  );
  assert.equal(radii.length > 0, true);
  for (const r of radii) {
    assert.match(r, /^0(px)?(\s*!important)?$/i, `non-zero radius found: ${r}`);
  }

  for (const content of [html, css, js]) {
    assert.equal(content.includes("fonts.googleapis.com"), false);
    assert.equal(content.includes("https://cdn."), false);
  }
  console.log("PASS: test_dist_bundle_enforces_terminal_anti_goals");
}

async function test_te_carbon_dark_tokens_and_anti_goals() {
  const customCss = fs.readFileSync(
    path.join(WEB_ROOT, "styles", "terminal.css"),
    "utf8"
  );
  const indexHtml = fs.readFileSync(path.join(WEB_ROOT, "index.html"), "utf8");
  const ptyJs = fs.readFileSync(
    path.join(WEB_ROOT, "src", "pty_pane.js"),
    "utf8"
  );
  const diodeJs = fs.readFileSync(
    path.join(WEB_ROOT, "src", "diode_pane.js"),
    "utf8"
  );
  const diodeSpriteJs = fs.readFileSync(
    path.join(WEB_ROOT, "src", "diode_sprite.js"),
    "utf8"
  );
  const overviewJs = fs.readFileSync(
    path.join(WEB_ROOT, "src", "overview_pane.js"),
    "utf8"
  );
  const appJs = fs.readFileSync(path.join(WEB_ROOT, "src", "app.js"), "utf8");

  for (const token of [
    "--color-carbon: #0f0e12",
    "--color-ink-black: #000000",
    "--color-canvas-mist: #f6f8f7",
    "--color-graphite: #b2b2b2",
    "--color-hairline: #26252b",
    "--color-amber: #f0a800",
    "--font-weight-thin: 100",
    "--font-weight-light: 300",
    "--text-caption: 13px",
    "--text-heading-lg: 40px",
    "--spacing-15: 15px",
    "--spacing-22: 22px",
    "--spacing-33: 33px",
    "--spacing-66: 66px",
  ]) {
    assert.equal(
      customCss.includes(token),
      true,
      `terminal.css missing TE token: ${token}`
    );
  }

  for (const [label, src] of [
    ["styles/terminal.css", customCss],
    ["src/pty_pane.js", ptyJs],
    ["src/diode_pane.js", diodeJs],
    ["src/diode_sprite.js", diodeSpriteJs],
    ["src/overview_pane.js", overviewJs],
    ["src/app.js", appJs],
  ]) {
    for (const banned of [
      "--crimson",
      "--cyan",
      "--violet",
      "--emerald",
      "#fb7185",
      "#22d3ee",
      "#c084fc",
      "#34d399",
      "linear-gradient",
      "radial-gradient",
      "<b>",
      "</b>",
      "╔",
      "╗",
      "╚",
      "╝",
      "┌──",
      "└──",
    ]) {
      assert.equal(
        src.includes(banned),
        false,
        `${label} contains banned token/markup: ${banned}`
      );
    }
    assert.equal(
      /font-weight\s*:\s*(?:[4-9]\d\d|bold)/i.test(src),
      false,
      `${label} contains font-weight > 300`
    );
  }

  for (const mountTag of [
    '<header class="te-nav" id="te-nav"',
    '<main class="mux-stage" id="mux-stage"',
    '<footer class="tmux-bar" id="tmux-bar"',
  ]) {
    assert.equal(
      indexHtml.includes(mountTag),
      true,
      `index.html missing mount element: ${mountTag}`
    );
  }

  for (const expected of [
    'background: "#000000"',
    'foreground: "#f6f8f7"',
    'cursor: "#f0a800"',
    'red: "#f0a800"',
  ]) {
    assert.equal(
      ptyJs.includes(expected),
      true,
      `pty_pane.js XTERM_THEME missing ${expected}`
    );
  }

  const { renderDiodePane } = await import("../src/diode_pane.js");
  const renderHtml = (mode) => {
    let html = "";
    const container = {
      firstElementChild: null,
      get innerHTML() {
        return html;
      },
      set innerHTML(v) {
        html = v;
        this.firstElementChild = { scrollTop: 0 };
      },
      querySelectorAll() {
        return [];
      },
    };
    renderDiodePane(
      container,
      { mode, step: 2, tick: 1, telemetry: null },
      { onSetMode() {}, onSetStep() {} }
    );
    return html;
  };

  for (const warnMode of ["confirm", "blocked"]) {
    const out = renderHtml(warnMode);
    assert.equal(
      out.includes("te-amber-callout"),
      true,
      `mode=${warnMode} must render .te-amber-callout`
    );
    assert.equal(out.includes("<svg"), true, `mode=${warnMode} must include warning SVG`);
    assert.equal(/<b>|font-weight\s*:\s*700/i.test(out), false);
  }
  const fwdOut = renderHtml("forward");
  assert.equal(
    fwdOut.includes("te-amber-callout"),
    false,
    "mode=forward must not render .te-amber-callout"
  );
  assert.equal(/<b>|font-weight\s*:\s*700/i.test(fwdOut), false);
  assert.equal(/\.pane-bar-right\s*\{[^}]*flex:\s*0\s+0\s+auto/i.test(customCss), true);
  assert.equal(/\.te-key-grid\s*\{[^}]*max-content/i.test(customCss), true);
  assert.equal(/\.ov-actions\s+\.te-btn\s*\{[^}]*--color-canvas-mist/i.test(customCss), true);
  assert.equal(customCss.includes(".mux-slot:has(> .mux-split)"), true);
  assert.equal(/\.te-amber-callout\s*\{[^}]*flex-wrap:\s*wrap/i.test(customCss), true);
  console.log("PASS: test_te_carbon_dark_tokens_and_anti_goals");
}

async function test_app_nav_modal_focus_and_help_mobile_css() {
  const {
    closeModalState,
    syncModalInert,
    dispatchNavAction,
    splitDiodeInWindow,
  } = await import("../src/app.js");
  const { makeLeaf } = await import("../src/mux_tree.js");

  for (const openModal of ["help", "shutdown"]) {
    const st = { modal: openModal };
    let renderCalls = 0;
    let focusCalls = 0;
    const closed = closeModalState(st, {
      renderModal: () => {
        renderCalls += 1;
      },
      focusActivePane: () => {
        focusCalls += 1;
      },
    });
    assert.equal(closed, true);
    assert.equal(st.modal, null);
    assert.equal(renderCalls, 1);
    assert.equal(focusCalls, 1);
  }

  {
    const st = { modal: "stopped" };
    let renderCalls = 0;
    let focusCalls = 0;
    const closed = closeModalState(st, {
      renderModal: () => {
        renderCalls += 1;
      },
      focusActivePane: () => {
        focusCalls += 1;
      },
    });
    assert.equal(closed, false);
    assert.equal(st.modal, "stopped");
    assert.equal(renderCalls, 0);
    assert.equal(focusCalls, 0);
  }

  const fakeAppEl = { inert: false };
  syncModalInert(fakeAppEl, "help");
  assert.equal(fakeAppEl.inert, true);
  syncModalInert(fakeAppEl, null);
  assert.equal(fakeAppEl.inert, false);

  for (const [navId, expectedKind] of [
    ["split-v", "h"],
    ["split-h", "v"],
    ["diode", "diode"],
  ]) {
    const st = { activeWinIdx: 0, modal: "help" };
    const calls = [];
    const ok = dispatchNavAction(navId, {
      state: st,
      renderAll: () => calls.push("renderAll"),
      renderModal: () => calls.push("renderModal"),
      renderTopNav: () => calls.push("renderTopNav"),
      focusActivePane: () => calls.push("focusActivePane"),
      splitFocused: (dir, role) => calls.push(`splitFocused:${dir}:${role}`),
      splitDiode: () => calls.push("splitDiode"),
      newWindow: () => calls.push("newWindow"),
    });
    assert.equal(ok, true);
    assert.equal(st.activeWinIdx, 1);
    assert.equal(st.modal, null);
    assert.equal(calls.filter((c) => c === "renderAll").length, 1);
    assert.equal(calls.includes("focusActivePane"), true);
    if (expectedKind === "diode") {
      assert.equal(calls.includes("splitDiode"), true);
    } else {
      assert.equal(calls.includes(`splitFocused:${expectedKind}:shell`), true);
    }
  }

  {
    const st = { activeWinIdx: 1, modal: "stopped" };
    let touched = false;
    const ok = dispatchNavAction("overview", {
      state: st,
      renderAll: () => {
        touched = true;
      },
      renderModal: () => {
        touched = true;
      },
      renderTopNav: () => {
        touched = true;
      },
      focusActivePane: () => {
        touched = true;
      },
      splitFocused: () => {
        touched = true;
      },
      splitDiode: () => {
        touched = true;
      },
      newWindow: () => {
        touched = true;
      },
    });
    assert.equal(ok, false);
    assert.equal(touched, false);
  }

  {
    const win = {
      idx: 1,
      name: "main",
      root: makeLeaf("leaf-a", { kind: "pty", paneId: "p01", role: "claude" }),
      focusedId: "leaf-a",
      zoomedId: "leaf-a",
    };
    let wsCalls = 0;
    let barCalls = 0;
    const ok = splitDiodeInWindow(win, "leaf-diode-99", {
      renderWorkspace: () => {
        wsCalls += 1;
      },
      renderStatusBar: () => {
        barCalls += 1;
      },
    });
    assert.equal(ok, true);
    assert.equal(win.zoomedId, null);
    assert.equal(win.focusedId, "leaf-diode-99");
    assert.equal(win.root.type, "split");
    assert.equal(wsCalls, 1);
    assert.equal(barCalls, 1);
  }

  const appJsSrc = fs.readFileSync(path.join(WEB_ROOT, "src/app.js"), "utf8");
  const statusBarIdx = appJsSrc.indexOf("function renderStatusBar()");
  const renderModalIdx = appJsSrc.indexOf("function renderModal()");
  assert.equal(statusBarIdx >= 0 && renderModalIdx > statusBarIdx, true);
  const statusBarSlice = appJsSrc.slice(statusBarIdx, renderModalIdx);
  for (const id of ["[data-win]", "btn-new-win", "btn-help", "btn-quit"]) {
    assert.equal(statusBarSlice.includes(id), true, `renderStatusBar missing ${id}`);
  }
  const blurCount = (statusBarSlice.match(/\.blur\(\)/g) || []).length;
  assert.equal(blurCount >= 4, true, `renderStatusBar must blur all 4 footer button handlers (got ${blurCount})`);

  const customCss = fs.readFileSync(path.join(WEB_ROOT, "styles/terminal.css"), "utf8");
  assert.equal(
    /\.term-modal-backdrop\s*\{[^}]*overflow-y:\s*auto/i.test(customCss),
    true,
    ".term-modal-backdrop must allow overflow-y: auto"
  );
  assert.equal(
    /\.term-modal\s*\{[^}]*margin:\s*auto/i.test(customCss),
    true,
    ".term-modal must use margin: auto"
  );
  const vp375Start = customCss.indexOf("body.vp-375 {");
  const mediaStart = customCss.indexOf("@media (max-width: 720px)");
  assert.equal(vp375Start >= 0 && mediaStart > vp375Start, true);
  const vp375Slice = customCss.slice(vp375Start, mediaStart);
  const mediaSlice = customCss.slice(mediaStart);
  for (const [label, slice] of [
    ["body.vp-375", vp375Slice],
    ["@media (max-width: 720px)", mediaSlice],
  ]) {
    assert.equal(
      /\.term-modal\s*\{[^}]*padding:\s*var\(--spacing-15\)/i.test(slice),
      true,
      `${label} must set .term-modal padding: var(--spacing-15)`
    );
    assert.equal(
      /\.te-key-grid\s*\{[^}]*grid-template-columns:\s*1fr/i.test(slice),
      true,
      `${label} must stack .te-key-grid to 1fr`
    );
  }
  console.log("PASS: test_app_nav_modal_focus_and_help_mobile_css");
}

async function test_diode_sprite_svg_and_state_mapping() {
  const {
    DIOD_WIDTH,
    DIOD_HEIGHT,
    DIOD_COLORS,
    DIOD_FRAMES,
    resolveDiodState,
    renderDiodSvg,
  } = await import("../src/diode_sprite.js");
  const { renderDiodePane } = await import("../src/diode_pane.js");

  assert.equal(DIOD_WIDTH, 20);
  assert.equal(DIOD_HEIGHT, 14);
  assert.deepEqual(Object.keys(DIOD_COLORS).sort(), ["A", "D", "G", "K", "M"]);
  assert.equal(Object.keys(DIOD_FRAMES).sort().join(","), "armed,blocked,forward,hold");
  for (const st of ["armed", "forward", "hold", "blocked"]) {
    assert.equal(DIOD_FRAMES[st].length, 2, `${st} must have 2 frames`);
    for (let f = 0; f < 2; f++) {
      assert.equal(DIOD_FRAMES[st][f].length, 14, `${st}[${f}] must have 14 rows`);
      for (const row of DIOD_FRAMES[st][f]) {
        assert.equal(row.length, 20, `${st}[${f}] row must have length 20`);
        assert.match(row, /^[.KDGMA]{20}$/, `${st}[${f}] row contains invalid char`);
      }
    }
  }

  assert.equal(resolveDiodState({ blocked: true }, "blocked"), "blocked");
  assert.equal(resolveDiodState(null, "blocked"), "blocked");
  assert.equal(resolveDiodState({ stateTone: "block" }, "live"), "blocked");
  assert.equal(resolveDiodState({ blocked: true, confirm: 2, outbox: 1 }, "confirm"), "blocked");
  assert.equal(resolveDiodState({ blocked: false, confirm: 2 }, "confirm"), "hold");
  assert.equal(resolveDiodState({ blocked: false, confirm: 0, stateTone: "amber" }, "live"), "hold");
  assert.equal(resolveDiodState({ blocked: false, confirm: 0, outbox: 1 }, "forward"), "forward");
  assert.equal(resolveDiodState({ blocked: false, confirm: 0, outbox: 0, inbox: 1 }, "live"), "forward");
  assert.equal(
    resolveDiodState({ blocked: false, confirm: 0, outbox: 0, inbox: 0, workingCount: 1 }, "live"),
    "forward"
  );
  assert.equal(
    resolveDiodState(
      {
        blocked: false,
        confirm: 0,
        outbox: 0,
        inbox: 0,
        workingCount: 0,
        sessions: [{ status: "busy", diode_job: "DIODE J-0007" }],
      },
      "live"
    ),
    "forward"
  );
  assert.equal(
    resolveDiodState(
      {
        blocked: false,
        confirm: 0,
        outbox: 0,
        inbox: 0,
        workingCount: 0,
        workerJob: "busy-worker online",
        sessions: [{ status: "busy", diode_job: null }],
      },
      "live"
    ),
    "armed"
  );
  assert.equal(resolveDiodState({ blocked: false, confirm: 0, outbox: 0, inbox: 0 }, "live"), "armed");
  assert.equal(resolveDiodState(null, "live"), "armed");

  const svgFallback = renderDiodSvg("bogus", -3.7);
  assert.equal(svgFallback.includes('shape-rendering="crispEdges"'), true);
  assert.equal(svgFallback.includes('width="80"'), true);
  assert.equal(svgFallback.includes('height="56"'), true);
  assert.equal(svgFallback.includes('viewBox="0 0 20 14"'), true);
  assert.equal(svgFallback.includes('aria-label="Diod pixel sprite: armed"'), true);
  assert.equal(svgFallback.includes("<rect "), true);
  assert.equal(svgFallback, renderDiodSvg("armed", 1));
  assert.equal(renderDiodSvg(null, null), renderDiodSvg("armed", 0));
  assert.equal(renderDiodSvg(undefined, NaN), renderDiodSvg("armed", 0));
  assert.equal(renderDiodSvg("hold", true), renderDiodSvg("hold", 0));
  assert.equal(renderDiodSvg("armed", Symbol("t")), renderDiodSvg("armed", 0));

  for (const st of ["armed", "forward", "hold", "blocked"]) {
    const s0 = renderDiodSvg(st, 0);
    const s1 = renderDiodSvg(st, 1);
    assert.notEqual(s0, s1, `${st} frame 0 and frame 1 must animate`);
    for (const s of [s0, s1]) {
      assert.equal(/\sr[xy]\s*=/.test(s), false, `${st} SVG must not contain rx/ry`);
      assert.equal(/<b>|<\/b>|gradient|#fb7185|#22d3ee|#c084fc|#34d399/i.test(s), false);
    }
  }

  const renderPane = (mode, tick, initialScroll = 0, telemetry = null) => {
    let html = "";
    const container = {
      firstElementChild: initialScroll ? { scrollTop: initialScroll } : null,
      get innerHTML() {
        return html;
      },
      set innerHTML(v) {
        html = v;
        this.firstElementChild = { scrollTop: 0 };
      },
      querySelectorAll() {
        return [];
      },
    };
    renderDiodePane(
      container,
      { mode, step: 2, tick, telemetry },
      { onSetMode() {}, onSetStep() {} }
    );
    return { html, scrollTop: container.firstElementChild.scrollTop };
  };

  for (const [mode, expectedState, expectedCap, expectAmber] of [
    ["live", "armed", "DIOD · ARMED", false],
    ["forward", "forward", "DIOD · FWD V&gt;Vth", false],
    ["confirm", "hold", "DIOD · V&lt;Vth HOLD", true],
    ["blocked", "blocked", "DIOD · R-BLOCK", true],
  ]) {
    const r0 = renderPane(mode, 0);
    const r1 = renderPane(mode, 1);
    assert.equal(r0.html.includes("diod-stage"), true, `mode=${mode} must render .diod-stage`);
    assert.equal(
      r0.html.includes(`data-diod-state="${expectedState}"`),
      true,
      `mode=${mode} must set data-diod-state="${expectedState}"`
    );
    assert.equal(
      r0.html.includes(expectedCap),
      true,
      `mode=${mode} must render caption ${expectedCap}`
    );
    assert.equal(
      r0.html.includes("diod-stage amber"),
      expectAmber,
      `mode=${mode} amber stage class mismatch`
    );
    assert.notEqual(r0.html, r1.html, `mode=${mode} must update SVG between tick 0 and tick 1`);
  }

  for (const [label, telemetry, expectedState, expectedCap, expectAmber] of [
    [
      "live clean standby/idle",
      {
        diode: {
          ok: true,
          rtt_ms: 4,
          data: {
            room: { is_room: true, profile: "ok" },
            seatbelt: "on",
            queue: { confirm: 0, outbox: 0, inbox: 0 },
            jobs: [],
          },
        },
        worker: { online: true, name: "opencode", sessions: [] },
        events: [],
      },
      "armed",
      "DIOD · ARMED",
      false,
    ],
    [
      "live active delegated working job",
      {
        diode: {
          ok: true,
          rtt_ms: 5,
          data: {
            room: { is_room: true, profile: "ok" },
            seatbelt: "on",
            queue: { confirm: 0, outbox: 0, inbox: 0 },
            jobs: [{ job: "J-0007", state: "working" }],
          },
        },
        worker: { online: true, name: "opencode", sessions: [] },
        events: [],
      },
      "forward",
      "DIOD · FWD V&gt;Vth",
      false,
    ],
    [
      "live !dio.ok with busy-worker name stays armed",
      {
        diode: { ok: false, code: "E-01" },
        worker: { online: true, name: "busy-worker", sessions: [] },
        events: [],
      },
      "armed",
      "DIOD · ARMED",
      false,
    ],
    [
      "live confirm=2 hold",
      {
        diode: {
          ok: true,
          rtt_ms: 5,
          data: {
            room: { is_room: true, profile: "ok" },
            seatbelt: "on",
            queue: { confirm: 2, outbox: 0, inbox: 0 },
            jobs: [],
          },
        },
        worker: { online: true, name: "opencode", sessions: [] },
        events: [],
      },
      "hold",
      "DIOD · V&lt;Vth HOLD",
      true,
    ],
    [
      "live room profile changed -> blocked",
      {
        diode: {
          ok: true,
          rtt_ms: 6,
          data: {
            room: { is_room: true, profile: "changed" },
            seatbelt: "on",
            queue: { confirm: 0, outbox: 0, inbox: 0 },
            jobs: [],
          },
        },
        worker: { online: false, name: "opencode", sessions: [] },
        events: [],
      },
      "blocked",
      "DIOD · R-BLOCK",
      true,
    ],
  ]) {
    const res = renderPane("live", 0, 0, telemetry);
    assert.equal(
      res.html.includes(`data-diod-state="${expectedState}"`),
      true,
      `${label} must render data-diod-state="${expectedState}"`
    );
    assert.equal(
      res.html.includes(expectedCap),
      true,
      `${label} must render caption ${expectedCap}`
    );
    assert.equal(
      res.html.includes("diod-stage amber"),
      expectAmber,
      `${label} amber stage class mismatch`
    );
  }

  const customCss = fs.readFileSync(path.join(WEB_ROOT, "styles", "terminal.css"), "utf8");
  assert.equal(
    /\.diod-svg\s*\{[^}]*height:\s*auto\s*;[^}]*aspect-ratio:\s*20\s*\/\s*14/i.test(customCss),
    true,
    ".diod-svg must use height: auto and aspect-ratio: 20 / 14"
  );

  // Verify scrollTop preservation across repeated tick renders with .diod-stage mounted
  const scrollContainer = {
    firstElementChild: null,
    _html: "",
    get innerHTML() {
      return this._html;
    },
    set innerHTML(v) {
      this._html = v;
      this.firstElementChild = { scrollTop: 0 };
    },
    querySelectorAll() {
      return [];
    },
  };
  renderDiodePane(scrollContainer, { mode: "confirm", step: 1, tick: 0, telemetry: null }, { onSetMode() {}, onSetStep() {} });
  scrollContainer.firstElementChild.scrollTop = 188;
  renderDiodePane(scrollContainer, { mode: "confirm", step: 1, tick: 1, telemetry: null }, { onSetMode() {}, onSetStep() {} });
  assert.equal(scrollContainer.firstElementChild.scrollTop, 188, "scrollTop must persist across .diod-stage tick updates");

  const distJs = fs.readFileSync(path.join(WEB_ROOT, "dist", "app.js"), "utf8");
  assert.equal(distJs.includes("renderDiodSvg"), true, "dist/app.js must bundle renderDiodSvg");
  assert.equal(distJs.includes("resolveDiodState"), true, "dist/app.js must bundle resolveDiodState");

  console.log("PASS: test_diode_sprite_svg_and_state_mapping");
}

await test_b64_to_uint8array_roundtrip();
await test_mux_tree_split_focus_zoom_and_remove();
await test_pty_controller_reattaches_existing_element_on_remount();
await test_keymap_modal_traps_all_keys_and_hangul_ctrl_b();
await test_escape_html_and_attach_reconnect_tracker();
await test_diode_pane_tick_preserves_scroll_and_no_flex_squish();
test_dist_bundle_enforces_terminal_anti_goals();
await test_te_carbon_dark_tokens_and_anti_goals();
await test_app_nav_modal_focus_and_help_mobile_css();
await test_diode_sprite_svg_and_state_mapping();
console.log("ALL FRONTEND TESTS PASSED (10/10)");
