import { resolveDiodState, renderDiodSvg } from "./diode_sprite.js";

const GATES_DEF = [
  ["D1", "ROOM격리"],
  ["D2", "폐쇄형식"],
  ["D3", "PH_마스킹"],
  ["D4", "SHA256"],
  ["D5", "DPAPI금고"],
  ["D6", "월간예산"],
  ["D7", "64KB청크"],
  ["D8", "Vth승인"],
];

const WARN_TRIANGLE_SVG = `<svg width="20" height="20" viewBox="0 0 20 20" fill="none" stroke="#000000" stroke-width="1" stroke-linecap="butt" stroke-linejoin="miter" aria-hidden="true"><polygon points="10,2 19,18 1,18"/><line x1="10" y1="8" x2="10" y2="13"/><line x1="10" y1="15" x2="10" y2="16"/></svg>`;

const DIOD_LABELS = {
  armed: "ARMED",
  forward: "FWD V>Vth",
  hold: "V<Vth HOLD",
  blocked: "R-BLOCK",
};

export const SIM_SCENARIOS = {
  forward: {
    stateTone: "neutral",
    bannerLeft: "fwd bias: v > vth · 가명 복원 · D7 판정 · SHA-256 봉인 왕복 진행 중",
    bannerRight: "leak 0.00%",
    roomOk: true,
    belt: "ON",
    confirm: 0,
    outbox: 1,
    inbox: 2,
    month: "14%",
    effort: "HIGH",
    claudeOut: "dispatch(J-0007 · PH_0041)",
    claudeIn: "봉인보고 2건 검증완료",
    chamberIn: "U1-U3 pass · PH_0041 복원",
    chamberShield: "reverse bias shield [0.00% raw leak]",
    chamberOut: "사내어 -> PH_0041 · D7(64K) · SHA256",
    workerJob: "DIODE J-0007 · busy",
    workerOut: "propose: MANIFEST.md",
    blocked: false,
    xrayInTag: "U1-U3 PASS",
    xrayOutTag: "SEALED",
    gates: ["OK", "MD/CSV", "MASK", "HASH", "LOCK", "14%", "CLEAN", "PASS"],
    sessions: [
      {
        id: "7a91c0",
        status: "busy",
        agent: "build",
        diode_job: "DIODE J-0007",
        todo_done: 3,
        todo_total: 4,
        step: "pytest tests/ — 봉인 요약 초안(propose) 작성 중",
        perm: null,
      },
    ],
    events: [
      { ts: "23:06:18", warn: false, badge: "J-0007 SEAL", detail: "D7 64KB 청크 통과 · outbox SHA-256 봉인" },
      { ts: "23:06:12", warn: false, badge: "OPENCODE", detail: "[DIODE J-0007] 내부 에이전트 pytest 실행" },
      { ts: "23:06:05", warn: false, badge: "DPAPI VAULT", detail: "PH_0041 -> 내부 문맥 복원 (원문 외부 비노출)" },
    ],
  },
  confirm: {
    stateTone: "amber",
    bannerLeft: "v < vth hold · 사람 승인 창 승인(2건) 및 내부 에이전트 결재(PERM) 대기",
    bannerRight: "gate: hold",
    roomOk: true,
    belt: "ON",
    confirm: 2,
    outbox: 0,
    inbox: 1,
    month: "19%",
    effort: "HIGH",
    claudeOut: "J-0012 승인 대기 (V<Vth)",
    claudeIn: "기존 봉인보고 1건 유지",
    chamberIn: "승인 창 2건 대기 — 정지",
    chamberShield: "gate locked until human vth confirm",
    chamberOut: "대기 — 승인 전 반출 0 바이트",
    workerJob: "DIODE J-0012 · wait",
    workerOut: "PERM 응답 대기 (14s)",
    blocked: false,
    xrayInTag: "Vth HOLD",
    xrayOutTag: "STANDBY",
    gates: ["OK", "MD/CSV", "READY", "READY", "LOCK", "19%", "WAIT", "HOLD(2)"],
    sessions: [
      {
        id: "9c12e4",
        status: "busy",
        agent: "build",
        diode_job: "DIODE J-0012",
        todo_done: 2,
        todo_total: 5,
        step: "통합 검증 스크립트 실행 대기",
        perm: "PERM 대기(14s): bash pytest tests/integration -q (하단 내부 에이전트 패인에서 결재)",
      },
    ],
    events: [
      { ts: "23:06:22", warn: true, badge: "PERM WAIT", detail: "[DIODE J-0012] 내부 opencode 실행 허락 대기" },
      { ts: "23:06:15", warn: true, badge: "Vth HOLD", detail: "D8 승인 창 2건 대기 — 경계 통과 보류" },
    ],
  },
  blocked: {
    stateTone: "block",
    bannerLeft: "reverse bias triggered · 미봉인 사내어 잔류(R1-R6) · 추측(U2) 즉시 차단",
    bannerRight: "0 bytes leaked",
    roomOk: true,
    belt: "ON",
    confirm: 0,
    outbox: 0,
    inbox: 1,
    month: "19%",
    effort: "MEDIUM",
    claudeOut: "거부 응답 (E-02 은닉)",
    claudeIn: "반출 차단 · 유출 0B",
    chamberIn: "U2 사내어 추측 -> 금고동결",
    chamberShield: "reverse bias shield active · drop",
    chamberOut: "R1-R6 미치환 적발 -> 폐기",
    workerJob: "DIODE J-0015 · drop",
    workerOut: "propose 반려됨 (0B)",
    blocked: true,
    xrayInTag: "U2 BLOCKED",
    xrayOutTag: "R1-R6 DROP",
    gates: ["OK", "MD/CSV", "BLOCK", "REJECT", "FROZEN", "19%", "FLAG", "ABORT"],
    sessions: [
      {
        id: "4b88d2",
        status: "idle",
        agent: "build",
        diode_job: "DIODE J-0015",
        todo_done: 1,
        todo_total: 3,
        step: "초안 반려됨(rejected) — 바깥 유출 0 바이트",
        perm: null,
      },
    ],
    events: [
      { ts: "23:06:28", warn: true, badge: "R1-R6 DROP", detail: "J-0015 미치환 사내 패턴 적발 -> 반출 원천 차단" },
      { ts: "23:06:24", warn: true, badge: "U2 FREEZE", detail: "바깥 지시문 사전단어 추측 감지 -> 금고 즉시 잠금" },
    ],
  },
};

function esc(s) {
  return String(s ?? "")
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;");
}

function pulseRail(tick, dir, active, blocked) {
  const width = 14;
  if (blocked) {
    return "---x---x---x--";
  }
  if (!active) {
    return "--------------";
  }
  const pos = dir > 0 ? tick % width : width - 1 - (tick % width);
  const arrow = dir > 0 ? ">" : "<";
  let out = "";
  for (let i = 0; i < width; i++) {
    out += i === pos ? arrow : "-";
  }
  return out;
}

export function buildViewModel(mode, step, telemetry) {
  if (mode !== "live") {
    return SIM_SCENARIOS[mode] || SIM_SCENARIOS.forward;
  }
  const dio = (telemetry && telemetry.diode) || {};
  const wrk = (telemetry && telemetry.worker) || {};
  if (!dio.ok || !dio.data) {
    const code = dio.code || "E-01";
    return {
      stateTone: "neutral",
      bannerLeft: `live standby (${code}) · [1][2][3] 키로 봉인·Vth·차단 회로를 시연할 수 있습니다`,
      bannerRight: wrk.online ? "wrk:online" : "wrk:standby",
      roomOk: false,
      belt: "STANDBY",
      confirm: 0,
      outbox: 0,
      inbox: 0,
      workingCount: 0,
      month: "--",
      effort: "AUTO",
      claudeOut: "실시간 연결 대기",
      claudeIn: "수신 대기 (0건)",
      chamberIn: "Diode 연결 시 U1-U3·복원 표시",
      chamberShield: "reverse bias shield [armed]",
      chamberOut: "Diode 연결 시 마스킹·D7·봉인 표시",
      workerJob: wrk.online ? `${wrk.name} online` : "내부 에이전트 대기",
      workerOut: wrk.url || "127.0.0.1:4096",
      blocked: false,
      xrayInTag: "STANDBY",
      xrayOutTag: "ARMED",
      gates: ["WAIT", "ARMED", "ARMED", "ARMED", "ARMED", "--", "ARMED", "ARMED"],
      sessions: wrk.sessions || [],
      events: (telemetry && telemetry.events) || [],
    };
  }

  const d = dio.data;
  const q = d.queue || { confirm: 0, outbox: 0, inbox: 0 };
  const working = (d.jobs || []).filter((j) => j.state === "working");
  const rejected = (d.jobs || []).filter((j) => j.state === "rejected");
  const roomOk = Boolean(d.room && d.room.is_room && d.room.profile === "ok");
  const belt = String(d.seatbelt || "unknown").toUpperCase();
  const month = d.month ? `${d.month.estimated ? "~" : ""}${d.month.pct}%` : "--";
  const effort = d.last ? String(d.last.effort).toUpperCase() : "AUTO";

  return {
    stateTone: q.confirm > 0 ? "amber" : roomOk ? "neutral" : "block",
    bannerLeft:
      q.confirm > 0
        ? `vth hold · 승인 창 사람 승인 대기 (${q.confirm}건)`
        : working.length > 0
        ? `fwd active · 내부 에이전트 위임 실행 중 (${working[0].job})`
        : `fwd ready · room:${d.room.profile.toLowerCase()} · belt:${belt.toLowerCase()} · rtt:${dio.rtt_ms || 0}ms`,
    bannerRight: "0.00% leak",
    roomOk,
    belt,
    confirm: q.confirm,
    outbox: q.outbox,
    inbox: q.inbox,
    workingCount: working.length,
    month,
    effort,
    claudeOut: working.length ? `dispatch(${working[0].job})` : "PH_xxxx 지시대기",
    claudeIn: `봉인수신 ${q.inbox}건`,
    chamberIn: q.confirm > 0 ? `Vth 대기 ${q.confirm}건` : "U1-U3 · 금고복원 정상",
    chamberShield: "reverse bias shield [0.00% raw leak]",
    chamberOut: q.outbox > 0 ? `봉인묶음 ${q.outbox}건` : "마스킹 · D7 · SHA256 무결",
    workerJob: working.length ? `DIODE ${working[0].job}` : wrk.online ? "worker ready" : "worker off",
    workerOut: rejected.length ? `반려 ${rejected.length}건 차단` : "MD/CSV 폐쇄형식",
    blocked: false,
    xrayInTag: q.confirm > 0 ? "Vth HOLD" : "U1-U3 PASS",
    xrayOutTag: "D7·SHA256",
    gates: [
      roomOk ? "OK" : "ERR",
      "MD/CSV",
      "MASK",
      "SHA256",
      "LOCK",
      month,
      "64KB",
      q.confirm > 0 ? `WAIT(${q.confirm})` : belt,
    ],
    sessions: wrk.sessions || [],
    events: (telemetry && telemetry.events) || [],
  };
}

export function renderDiodePane(container, state, callbacks) {
  const { mode, step, tick, telemetry } = state;
  const vm = buildViewModel(mode, step, telemetry);
  const isWarning = vm.stateTone === "amber" || vm.stateTone === "block";
  const diodState = resolveDiodState(vm, mode);
  const diodLabel = DIOD_LABELS[diodState] || "ARMED";
  const fwdActive = !vm.blocked && vm.confirm === 0;
  const inRail = pulseRail(tick, 1, true, vm.blocked);
  const outRail = pulseRail(tick, -1, fwdActive, vm.blocked);

  const gatesHtml = GATES_DEF.map(([gid, gname], idx) => {
    const st = vm.gates[idx] || "ARMED";
    const isAmber = /BLOCK|REJECT|FROZEN|ABORT|ERR|FLAG|WAIT|HOLD/.test(st);
    return `<div class="gcell ${isAmber ? "amber" : ""}">
      <span class="dt-label">${gid} ${gname}</span>
      <span class="gcell-val ${isAmber ? "amber" : ""}">${esc(st)}</span>
    </div>`;
  }).join("");

  const sess = (vm.sessions || [])[0];
  const workerHtml = sess
    ? `<div class="worker-box">
        <div style="display:flex;justify-content:space-between;gap:15px;flex-wrap:wrap">
          <span>
            <span class="te-tag ${sess.status === "busy" ? "amber" : "solid"}">${
              sess.status === "busy" ? "BUSY" : "IDLE"
            }</span>
            ${sess.diode_job ? `<span class="te-tag">${esc(sess.diode_job)}</span>` : ""}
            <span>#${esc(sess.id)}</span>
          </span>
          <span class="dt-label">${sess.todo_done || 0}/${sess.todo_total || 0} done</span>
        </div>
        ${sess.step ? `<div>${esc(sess.step)}</div>` : ""}
        ${sess.perm ? `<div style="color:var(--color-amber)">${esc(sess.perm)}</div>` : ""}
      </div>`
    : `<div class="worker-box"><span class="dt-label">내부 에이전트 대기 중 — 하단 PTY 패인 또는 [1][2][3] 시뮬레이터 연동</span></div>`;

  const evRows = (vm.events || [])
    .slice(0, 4)
    .map((ev) => {
      const isAmber = Boolean(ev.warn || ev.kind === "amber" || ev.kind === "crimson");
      return `<div class="audit-row">
        <span class="dt-label">${esc(ev.ts)}</span>
        <span class="te-tag ${isAmber ? "amber" : ""}">${esc(ev.badge)}</span>
        <span style="overflow:hidden;text-overflow:ellipsis">${esc(ev.detail)}</span>
      </div>`;
    })
    .join("");

  const prevScroll = container.firstElementChild
    ? container.firstElementChild.scrollTop || 0
    : 0;

  const bannerHtml = isWarning
    ? `<div class="te-amber-callout" role="status">
         <div class="te-amber-left">
           ${WARN_TRIANGLE_SVG}
           <span>${esc(vm.bannerLeft)}</span>
         </div>
         <span class="te-amber-right">${esc(vm.bannerRight)}</span>
       </div>`
    : `<div class="te-status-strip">
         <span>${esc(vm.bannerLeft)}</span>
         <span class="dt-label">${esc(vm.bannerRight)}</span>
       </div>`;

  container.innerHTML = `
    <div class="diode-tui" data-scenario="${esc(mode)}">
      <div class="dt-keybar">
        <div class="dt-keys">
          <button class="te-btn ${mode === "live" ? "active" : ""}" data-act="mode" data-val="live">[L] live</button>
          <button class="te-btn ${mode === "forward" ? "active" : ""}" data-act="mode" data-val="forward">[1] fwd 봉인왕복</button>
          <button class="te-btn ${mode === "confirm" ? "active-amber" : ""}" data-act="mode" data-val="confirm">[2] Vth · PERM 대기</button>
          <button class="te-btn ${mode === "blocked" ? "active-amber" : ""}" data-act="mode" data-val="blocked">[3] 사내어 역류차단</button>
        </div>
        <div class="dt-keys">
          <span class="dt-label">stage</span>
          ${[0, 1, 2, 3, 4]
            .map(
              (s) =>
                `<button class="te-btn ${step === s ? "active" : ""}" data-act="step" data-val="${s}">s${
                  s + 1
                }</button>`
            )
            .join("")}
        </div>
      </div>

      ${bannerHtml}

      <div class="readout-4">
        <div class="rcell">
          <div class="rcell-lbl">01 confirm vth</div>
          <div class="rcell-val ${vm.confirm > 0 ? "amber" : ""}">${String(vm.confirm).padStart(2, "0")}</div>
        </div>
        <div class="rcell">
          <div class="rcell-lbl">02 sealed out</div>
          <div class="rcell-val ${vm.blocked ? "amber" : ""}">${String(vm.outbox).padStart(2, "0")}</div>
        </div>
        <div class="rcell">
          <div class="rcell-lbl">03 claude in</div>
          <div class="rcell-val">${String(vm.inbox).padStart(2, "0")}</div>
        </div>
        <div class="rcell">
          <div class="rcell-lbl">04 budget / effort</div>
          <div class="rcell-val">${esc(vm.month)} <span class="rcell-sub">${esc(vm.effort.toLowerCase())}</span></div>
        </div>
      </div>

      <div class="dt-sect-head">
        <span class="dt-sect-title">01 pn-junction</span>
        <span class="dt-sect-sub">AL-14 · W-04 사내원문·비밀 0바이트</span>
      </div>
      <div class="circuit-grid">
        <div class="cnode">
          <div class="cnode-title">anode / claude</div>
          <div class="cnode-row">out: ${esc(vm.claudeOut)}</div>
          <div class="cnode-row mist">in: ${esc(vm.claudeIn)}</div>
        </div>
        <div class="cnode chamber ${vm.blocked ? "blocked" : ""}">
          <div class="cnode-title">diode airlock</div>
          <div class="diod-stage${isWarning ? " amber" : ""}" data-diod-state="${diodState}">${renderDiodSvg(diodState, tick)}<div class="diod-cap">DIOD · ${esc(diodLabel)}</div></div>
          <div class="cnode-row mist">1. ${esc(vm.chamberIn)}</div>
          <div class="cnode-row ${isWarning ? "amber" : ""}">${esc(vm.chamberShield)}</div>
          <div class="cnode-row mist">2. ${esc(vm.chamberOut)}</div>
        </div>
        <div class="cnode">
          <div class="cnode-title">cathode / internal agent</div>
          <div class="cnode-row mist">${esc(vm.workerJob)}</div>
          <div class="cnode-row">${esc(vm.workerOut)}</div>
        </div>
      </div>

      <div class="rail-strip">
        <div class="rail-line">
          <span class="dt-label">inbound</span>
          <span class="rail-track ${isWarning ? "amber" : ""}">claude ${inRail}|${inRail} internal</span>
          <span class="te-tag ${isWarning ? "amber" : ""}">${esc(vm.xrayInTag)}</span>
        </div>
        <div class="rail-line">
          <span class="dt-label">outbound</span>
          <span class="rail-track ${vm.blocked ? "amber" : ""}">claude |${outRail}| internal</span>
          <span class="te-tag ${vm.blocked ? "amber" : ""}">${esc(vm.xrayOutTag)}</span>
        </div>
      </div>

      <div class="dt-sect-head">
        <span class="dt-sect-title">02 mask &amp; seal x-ray</span>
        <span class="dt-sect-sub">실제 사전단어 미표시 (구조 개념도)</span>
      </div>
      <div class="xray-table">
        <div class="xray-row">
          <span class="dt-label">inbound</span>
          <span><span class="te-tag">PH_0041</span> — DPAPI 금고복원 -> <span class="te-tag">사내식별자#1</span></span>
          <span class="te-tag ${vm.blocked ? "amber" : "solid"}">${vm.blocked ? "U2 LOCK" : "UNSEAL"}</span>
        </div>
        <div class="xray-row">
          <span class="dt-label">outbound</span>
          <span><span class="te-tag">사내식별자#1</span> — 사전마스킹·D7 -> <span class="te-tag">PH_0041</span></span>
          <span class="te-tag ${vm.blocked ? "amber" : ""}">${vm.blocked ? "R1 DROP" : "MASKED"}</span>
        </div>
        <div class="xray-row">
          <span class="dt-label">manifest</span>
          <span><span class="te-tag">REPORT.md</span> — SHA-256 봉인 -> <span class="te-tag ${
            vm.blocked ? "amber" : ""
          }">${vm.blocked ? "0B REJECTED" : "sha256:9f84..c21a"}</span></span>
          <span class="te-tag ${vm.blocked ? "amber" : "solid"}">${vm.blocked ? "BLOCKED" : "SEALED"}</span>
        </div>
      </div>

      <div class="dt-sect-head">
        <span class="dt-sect-title">03 d1–d8 gates &amp; internal agent</span>
      </div>
      <div class="gate-strip">${gatesHtml}</div>
      ${workerHtml}

      <div class="dt-sect-head">
        <span class="dt-sect-title">04 airlock audit</span>
      </div>
      <div class="audit-box">${
        evRows || '<div class="audit-row"><span class="dt-label">전이 이벤트 수신 대기</span></div>'
      }</div>
    </div>
  `;

  if (container.firstElementChild) {
    container.firstElementChild.scrollTop = prevScroll;
  }

  container.querySelectorAll("[data-act='mode']").forEach((btn) => {
    btn.addEventListener("click", (e) => {
      e.stopPropagation();
      callbacks.onSetMode(btn.dataset.val);
    });
  });
  container.querySelectorAll("[data-act='step']").forEach((btn) => {
    btn.addEventListener("click", (e) => {
      e.stopPropagation();
      callbacks.onSetStep(parseInt(btn.dataset.val, 10) || 0);
    });
  });
}
