export function bytesToB64(bytes) {
  if (typeof Buffer !== "undefined") {
    return Buffer.from(bytes).toString("base64");
  }
  let bin = "";
  const chunk = 0x8000;
  for (let i = 0; i < bytes.length; i += chunk) {
    bin += String.fromCharCode.apply(null, bytes.subarray(i, i + chunk));
  }
  return btoa(bin);
}

export function utf8ToB64(str) {
  return bytesToB64(new TextEncoder().encode(str));
}

export function b64ToBytes(b64) {
  if (!b64) return new Uint8Array(0);
  if (typeof Buffer !== "undefined") {
    const buf = Buffer.from(b64, "base64");
    return new Uint8Array(buf.buffer, buf.byteOffset, buf.byteLength);
  }
  const bin = atob(b64);
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) {
    out[i] = bin.charCodeAt(i);
  }
  return out;
}

export function escHtml(s) {
  return String(s ?? "")
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#39;");
}

export class WsAttachTracker {
  constructor(sendAttach) {
    this.sendAttach = sendAttach;
    this.wsOpen = false;
    this.snapshotReady = false;
    this.desired = new Set();
    this.sentOnSocket = new Set();
  }

  onWsOpen() {
    this.wsOpen = true;
    this.snapshotReady = false;
    this.sentOnSocket.clear();
  }

  onWsClose() {
    this.wsOpen = false;
    this.snapshotReady = false;
    this.sentOnSocket.clear();
  }

  requestAttach(paneId) {
    if (!paneId) return;
    this.desired.add(paneId);
    if (this.wsOpen && this.snapshotReady && !this.sentOnSocket.has(paneId)) {
      this.sentOnSocket.add(paneId);
      this.sendAttach(paneId);
    }
  }

  onSnapshot(livePaneIds) {
    this.snapshotReady = true;
    const liveSet = new Set(livePaneIds || []);
    for (const id of liveSet) {
      this.desired.add(id);
    }
    for (const id of Array.from(this.desired)) {
      if (!liveSet.has(id)) {
        this.desired.delete(id);
        this.sentOnSocket.delete(id);
        continue;
      }
      if (this.wsOpen && !this.sentOnSocket.has(id)) {
        this.sentOnSocket.add(id);
        this.sendAttach(id);
      }
    }
  }

  forget(paneId) {
    this.desired.delete(paneId);
    this.sentOnSocket.delete(paneId);
  }
}
