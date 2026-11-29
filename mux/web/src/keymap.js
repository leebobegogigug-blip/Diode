export class TmuxKeymap {
  constructor(actions) {
    this.actions = actions;
    this.prefixArmed = false;
    this.timer = null;
  }

  armPrefix() {
    this.prefixArmed = true;
    if (this.timer) clearTimeout(this.timer);
    this.timer = setTimeout(() => {
      this.prefixArmed = false;
      this.actions.onPrefixChange(false);
    }, 2500);
    this.actions.onPrefixChange(true);
  }

  disarmPrefix() {
    this.prefixArmed = false;
    if (this.timer) {
      clearTimeout(this.timer);
      this.timer = null;
    }
    this.actions.onPrefixChange(false);
  }

  handleKeyDown(ev, activePtyCtrl = null) {
    if (ev.type !== "keydown") return false;

    if (this.actions.isModalOpen()) {
      ev.preventDefault();
      ev.stopPropagation();
      if (
        ev.key === "Escape" ||
        ev.key === "?" ||
        ev.key === "q" ||
        ev.key === "n" ||
        ev.key === "N"
      ) {
        this.actions.closeModal();
      } else if (ev.key === "y" || ev.key === "Y") {
        this.actions.confirmModalIfShutdown();
      }
      return true;
    }

    // Ctrl+B (or Ctrl+KeyB under Korean Hangul IME) triggers tmux prefix
    const isKeyB =
      (typeof ev.key === "string" && ev.key.toLowerCase() === "b") ||
      ev.code === "KeyB";
    if (ev.ctrlKey && !ev.altKey && !ev.metaKey && isKeyB) {
      ev.preventDefault();
      ev.stopPropagation();
      if (this.prefixArmed) {
        // Ctrl+B Ctrl+B sends literal 0x02 to active PTY
        this.disarmPrefix();
        if (activePtyCtrl) {
          activePtyCtrl.sendRawBytes(new Uint8Array([2]));
        }
        return true;
      }
      this.armPrefix();
      return true;
    }

    if (!this.prefixArmed) {
      return false;
    }

    // Ignore bare modifier presses while prefix is armed
    if (["Shift", "Control", "Alt", "Meta"].includes(ev.key)) {
      return true;
    }

    ev.preventDefault();
    ev.stopPropagation();
    const k = ev.key;
    this.disarmPrefix();

    if (k === "%") {
      this.actions.splitFocused("h", "shell");
    } else if (k === '"') {
      this.actions.splitFocused("v", "shell");
    } else if (k === "d" || k === "D") {
      this.actions.splitDiode();
    } else if (k === "o" || k === "ArrowRight" || k === "ArrowDown") {
      this.actions.cycleFocus(1);
    } else if (k === "ArrowLeft" || k === "ArrowUp") {
      this.actions.cycleFocus(-1);
    } else if (k === "z" || k === "Z") {
      this.actions.toggleZoom();
    } else if (k === "c" || k === "C") {
      this.actions.newWindow();
    } else if (k === "n") {
      this.actions.stepWindow(1);
    } else if (k === "p") {
      this.actions.stepWindow(-1);
    } else if (k >= "0" && k <= "9") {
      this.actions.selectWindow(parseInt(k, 10));
    } else if (k === "x") {
      this.actions.closeFocusedPane();
    } else if (k === "Q") {
      this.actions.openShutdownModal();
    } else if (k === "?") {
      this.actions.openHelpModal();
    }
    return true;
  }
}
