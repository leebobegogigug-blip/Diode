import { b64ToBytes, utf8ToB64 } from "./b64.js";

const XTERM_THEME = {
  background: "#080a0d",
  foreground: "#e2e8f0",
  cursor: "#22d3ee",
  cursorAccent: "#080a0d",
  selectionBackground: "rgba(34, 211, 238, 0.26)",
  black: "#0b0f15",
  red: "#fb7185",
  green: "#34d399",
  yellow: "#fbbf24",
  blue: "#38bdf8",
  magenta: "#c084fc",
  cyan: "#22d3ee",
  white: "#cbd5e1",
  brightBlack: "#55657a",
  brightRed: "#fda4af",
  brightGreen: "#6ee7b7",
  brightYellow: "#fde68a",
  brightBlue: "#7dd3fc",
  brightMagenta: "#e9d5ff",
  brightCyan: "#67e8f9",
  brightWhite: "#f8fafc",
};

export class PtyPaneController {
  constructor({ paneId, onInputB64, onResize, onFocus, interceptKey }) {
    this.paneId = paneId;
    this.onInputB64 = onInputB64;
    this.onResize = onResize;
    this.onFocus = onFocus;
    this.interceptKey = interceptKey;
    this.term = null;
    this.fitAddon = null;
    this.mountEl = null;
    this.resizeObs = null;
    this.pendingBytes = [];
    this.lastCols = 0;
    this.lastRows = 0;
  }

  mount(container) {
    if (this.mountEl === container && this.term) {
      this.fitSoon();
      return;
    }
    this.mountEl = container;
    container.innerHTML = "";

    const TermCtor = globalThis.Terminal;
    const FitCtor = globalThis.FitAddon && globalThis.FitAddon.FitAddon;
    if (!TermCtor) {
      const fallback = document.createElement("pre");
      fallback.style.padding = "8px";
      fallback.textContent = "[xterm engine unavailable]";
      container.appendChild(fallback);
      return;
    }

    if (!this.term) {
      this.term = new TermCtor({
        cursorBlink: true,
        cursorStyle: "block",
        fontFamily:
          '"JetBrains Mono", "Cascadia Mono", "Consolas", "SF Mono", "D2Coding", Menlo, monospace',
        fontSize: 12.5,
        lineHeight: 1.22,
        scrollback: 3000,
        convertEol: false,
        theme: XTERM_THEME,
      });
      if (FitCtor) {
        this.fitAddon = new FitCtor();
        this.term.loadAddon(this.fitAddon);
      }
      if (this.interceptKey) {
        this.term.attachCustomKeyEventHandler((ev) => !this.interceptKey(ev, this));
      }
      this.term.onData((str) => {
        if (this.onInputB64) {
          this.onInputB64(this.paneId, utf8ToB64(str));
        }
      });
    }

    if (this.term.element) {
      container.appendChild(this.term.element);
    } else {
      this.term.open(container);
    }
    container.addEventListener("mousedown", () => {
      if (this.onFocus) this.onFocus();
    });

    if (this.pendingBytes.length > 0) {
      for (const chunk of this.pendingBytes) {
        this.term.write(chunk);
      }
      this.pendingBytes = [];
    }

    if (this.resizeObs) {
      this.resizeObs.disconnect();
    }
    if (typeof ResizeObserver !== "undefined") {
      this.resizeObs = new ResizeObserver(() => this.fitSoon());
      this.resizeObs.observe(container);
    }
    this.fitSoon();
  }

  fitSoon() {
    if (!this.term || !this.fitAddon || !this.mountEl) return;
    if (this.mountEl.clientWidth < 24 || this.mountEl.clientHeight < 24) return;
    try {
      this.fitAddon.fit();
      const cols = Math.max(2, Math.min(500, this.term.cols || 80));
      const rows = Math.max(2, Math.min(300, this.term.rows || 24));
      if (cols !== this.lastCols || rows !== this.lastRows) {
        this.lastCols = cols;
        this.lastRows = rows;
        if (this.onResize) {
          this.onResize(this.paneId, cols, rows);
        }
      }
    } catch (_) {}
  }

  writeB64(b64) {
    const bytes = b64ToBytes(b64);
    if (!bytes.length) return;
    if (this.term && this.term.element) {
      this.term.write(bytes);
    } else {
      this.pendingBytes.push(bytes);
    }
  }

  sendRawBytes(bytes) {
    if (this.onInputB64) {
      let s = "";
      for (let i = 0; i < bytes.length; i++) s += String.fromCharCode(bytes[i]);
      this.onInputB64(this.paneId, btoa(s));
    }
  }

  focus() {
    if (this.term) {
      try {
        this.term.focus();
      } catch (_) {}
    }
  }

  dispose() {
    if (this.resizeObs) {
      this.resizeObs.disconnect();
      this.resizeObs = null;
    }
    if (this.term) {
      try {
        this.term.dispose();
      } catch (_) {}
      this.term = null;
    }
  }
}
