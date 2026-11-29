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

export const SIM_SCENARIOS = {
  forward: {
    bannerTone: "emerald",
    bannerLeft: "▶ [FWD BIAS: V > Vth] 가명 복원 · D7 판정 · SHA-256 봉인 왕복 진행 중",
    bannerRight: "LEAK: 0.00%",
    roomOk: true,
    belt: "ON",
    confirm: 0,
    outbox: 1,
    inbox: 2,
    month: "14%",
    effort: "HIGH",
    claudeOut: "dispatch(J-0007 · PH_0041)",
    claudeIn: "봉인보고 2건 검증완료",
    chamberIn: "U1-U3 PASS › PH_0041 복원",
    chamberShield: "× REVERSE BIAS SHIELD [0.00% RAW LEAK]",
    chamberOut: "사내어➔PH_0041 › D7(64K) › SHA256",
    workerJob: "[DIODE J-0007] BUSY",
    workerOut: "propose: MANIFEST.md",
    blocked: false,
    xrayInTag: "U1-U3 PASS",
    xrayOutTag: "SEALED √",
    gates: ["OK √", "MD/CSV", "MASK ●", "HASH √", "LOCK ●", "14% √", "CLEAN", "PASS √"],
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
      { ts: "23:06:18", kind: "emerald", badge: "J-0007 SEAL", detail: "D7 64KB 청크 통과 · outbox SHA-256 봉인" },
      { ts: "23:06:12", kind: "amber", badge: "OPENCODE", detail: "[DIODE J-0007] 내부 에이전트 pytest 실행" },
      { ts: "23:06:05", kind: "violet", badge: "DPAPI VAULT", detail: "PH_0041 ➔ 내부 문맥 복원 (원문 외부 비노출)" },
    ],
  },
  confirm: {
    bannerTone: "amber",
    bannerLeft: "‼ [V < Vth HOLD] 사람 승인 창 승인(2건) 및 내부 에이전트 결재(PERM) 대기",
    bannerRight: "GATE: HOLD",
    roomOk: true,
    belt: "ON",
    confirm: 2,
    outbox: 0,
    inbox: 1,
    month: "19%",
    effort: "HIGH",
    claudeOut: "J-0012 승인 대기 (V<Vth)",
    claudeIn: "기존 봉인보고 1건 유지",
    chamberIn: "‼ 승인 창 2건 대기 — 정지",
    chamberShield: "× GATE LOCKED UNTIL HUMAN Vth CONFIRM",
    chamberOut: "대기 — 승인 전 반출 0 바이트",
    workerJob: "[DIODE J-0012] WAIT",
    workerOut: "PERM 응답 대기 (14s)",
    blocked: false,
    xrayInTag: "Vth HOLD",
    xrayOutTag: "STANDBY",
    gates: ["OK √", "MD/CSV", "READY", "READY", "LOCK ●", "19% √", "WAIT", "HOLD(2)"],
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
      { ts: "23:06:22", kind: "amber", badge: "PERM WAIT", detail: "[DIODE J-0012] 내부 opencode 실행 허락 대기" },
      { ts: "23:06:15", kind: "amber", badge: "Vth HOLD", detail: "D8 승인 창 2건 대기 — 경계 통과 보류" },
    ],
  },
  blocked: {
    bannerTone: "crimson",
    bannerLeft: "× [REVERSE BIAS TRIGGERED] 미봉인 사내어 잔류(R1-R6) · 추측(U2) 즉시 차단!",
    bannerRight: "0 BYTES LEAKED",
    roomOk: true,
    belt: "ON",
    confirm: 0,
    outbox: 0,
    inbox: 1,
    month: "19%",
    effort: "MEDIUM",
    claudeOut: "거부 응답 (E-02 은닉)",
    claudeIn: "반출 차단 · 유출 0B",
    chamberIn: "× U2 사내어 추측 ➔ 금고동결",
    chamberShield: "⚡ CRIMSON SHIELD ACTIVE · DROP!",
    chamberOut: "× R1-R6 미치환 적발 ➔ 폐기",
    workerJob: "[DIODE J-0015] DROP",
    workerOut: "propose 반려됨 (0B)",
    blocked: true,
    xrayInTag: "U2 BLOCKED!",
    xrayOutTag: "R1-R6 DROP!",
    gates: ["OK √", "MD/CSV", "BLOCK!", "REJECT", "FROZEN", "19% √", "FLAG!", "ABORT"],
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
      { ts: "23:06:28", kind: "crimson", badge: "R1-R6 DROP", detail: "J-0015 미치환 사내 패턴 적발 ➔ 반출 원천 차단" },
      { ts: "23:06:24", kind: "crimson", badge: "U2 FREEZE", detail: "바깥 지시문 사전단어 추측 감지 ➔ 금고 즉시 잠금" },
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
  const width = 12;
  if (blocked) {
    return "══╳══╳══╳══";
  }
  if (!active) {
    return "───────────";
  }
  const pos = dir > 0 ? tick % width : (width - 1 - (tick % width));
  let out = "";
  for (let i = 0; i < width; i++) {
    out += i === pos ? "▰" : i === (pos - dir + width) % width ? "▱" : "═";
  }
  return out;
}

function blockBar(done, total, len = 8) {
  const pct = total > 0 ? Math.max(0, Math.min(1, done / total)) : 0;
  const filled = Math.round(pct * len);
  return "■".repeat(filled) + "□".repeat(Math.max(0, len - filled));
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
      bannerTone: "violet",
      bannerLeft: `● [LIVE STANDBY · ${code}] 상단 [1][2][3] 키로 봉인·마스킹·차단 회로를 시연할 수 있습니다`,
      bannerRight: wrk.online ? "WRK:ONLINE" : "WRK:STANDBY",
      roomOk: false,
      belt: "STANDBY",
      confirm: 0,
      outbox: 0,
      inbox: 0,
      month: "—",
      effort: "AUTO",
      claudeOut: "실시간 연결 대기",
      claudeIn: "수신 대기 (0건)",
      chamberIn: "Diode 연결 시 U1-U3·복원 표시",
      chamberShield: "× REVERSE BIAS SHIELD [ARMED]",
      chamberOut: "Diode 연결 시 마스킹·D7·봉인 표시",
      workerJob: wrk.online ? `${wrk.name} ONLINE` : "내부 에이전트 대기",
      workerOut: wrk.url || "127.0.0.1:4096",
      blocked: false,
      xrayInTag: "STANDBY",
      xrayOutTag: "ARMED",
      gates: ["WAIT", "ARMED", "ARMED", "ARMED", "ARMED", "—", "ARMED", "ARMED"],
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
  const month = d.month ? `${d.month.estimated ? "~" : ""}${d.month.pct}%` : "—";
  const effort = d.last ? String(d.last.effort).toUpperCase() : "AUTO";

  return {
    bannerTone: q.confirm > 0 ? "amber" : roomOk ? "emerald" : "crimson",
    bannerLeft:
      q.confirm > 0
        ? `‼ [Vth HOLD] 승인 창 사람 승인 대기 (${q.confirm}건)`
        : working.length > 0
        ? `▶ [FWD ACTIVE] 내부 에이전트 위임 실행 중 (${working[0].job})`
        : `● [FWD READY] ROOM:${d.room.profile.toUpperCase()} · BELT:${belt} · RTT:${dio.rtt_ms || 0}ms`,
    bannerRight: "0.00% LEAK",
    roomOk,
    belt,
    confirm: q.confirm,
    outbox: q.outbox,
    inbox: q.inbox,
    month,
    effort,
    claudeOut: working.length ? `dispatch(${working[0].job})` : "PH_xxxx 지시대기",
    claudeIn: `봉인수신 ${q.inbox}건`,
    chamberIn: q.confirm > 0 ? `‼ Vth 대기 ${q.confirm}건` : "U1-U3 · 금고복원 정상",
    chamberShield: "× REVERSE BIAS SHIELD [0.00% RAW LEAK]",
    chamberOut: q.outbox > 0 ? `봉인묶음 ${q.outbox}건` : "마스킹 · D7 · SHA256 무결",
    workerJob: working.length ? `[DIODE ${working[0].job}]` : wrk.online ? "WORKER READY" : "WORKER OFF",
    workerOut: rejected.length ? `반려 ${rejected.length}건 차단` : "MD/CSV 폐쇄형식",
    blocked: false,
    xrayInTag: q.confirm > 0 ? "Vth HOLD" : "U1-U3 PASS",
    xrayOutTag: "D7·SHA256",
    gates: [
      roomOk ? "OK √" : "ERR ×",
      "MD/CSV",
      "MASK ●",
      "SHA256",
      "LOCK ●",
      month,
      "64KB √",
      q.confirm > 0 ? `WAIT(${q.confirm})` : belt,
    ],
    sessions: wrk.sessions || [],
    events: (telemetry && telemetry.events) || [],
  };
}

export function renderDiodePane(container, state, callbacks) {
  const { mode, step, tick, telemetry } = state;
  const vm = buildViewModel(mode, step, telemetry);
  const fwdActive = !vm.blocked && vm.confirm === 0;
  const inRail = pulseRail(tick, 1, true, vm.blocked);
  const outRail = pulseRail(tick, -1, fwdActive, vm.blocked);

  const gatesHtml = GATES_DEF.map(([gid, gname], idx) => {
    const st = vm.gates[idx] || "ARMED";
    const isErr = /BLOCK|REJECT|FROZEN|ABORT|ERR|FLAG/.test(st);
    const isWarn = /WAIT|HOLD/.test(st);
    const col = isErr
      ? "var(--crimson)"
      : isWarn
      ? "var(--amber)"
      : /MASK|LOCK/.test(st)
      ? "var(--violet)"
      : "var(--emerald)";
    return `<div class="gcell ${isErr ? "blocked" : ""}">
      <span><b>${gid}</b> <span style="color:var(--fg-dim)">${gname}</span></span>
      <span style="color:${col};font-weight:700">${esc(st)}</span>
    </div>`;
  }).join("");

  const sess = (vm.sessions || [])[0];
  const workerHtml = sess
    ? `<div class="worker-box">
        <div style="display:flex;justify-content:space-between;gap:6px;flex-wrap:wrap">
          <span>
            <span class="chip ${sess.status === "busy" ? "amber" : "emerald"}">${
              sess.status === "busy" ? "● BUSY" : "○ IDLE"
            }</span>
            ${sess.diode_job ? `<span class="chip emerald">${esc(sess.diode_job)}</span>` : ""}
            <b>#${esc(sess.id)}</b>
          </span>
          <span style="color:var(--fg-dim)">[${blockBar(
            sess.todo_done,
            sess.todo_total || 4
          )}] ${sess.todo_done || 0}/${sess.todo_total || 0}</span>
        </div>
        ${sess.step ? `<div style="color:var(--fg)">› ${esc(sess.step)}</div>` : ""}
        ${sess.perm ? `<div class="blink-perm">‼ ${esc(sess.perm)}</div>` : ""}
      </div>`
    : `<div class="worker-box" style="color:var(--fg-dim)">○ 내부 에이전트 대기 중 — 하단 PTY 패인 또는 [1][2][3] 시뮬레이터 연동</div>`;

  const evRows = (vm.events || [])
    .slice(0, 4)
    .map((ev) => {
      const c =
        ev.kind === "crimson"
          ? "crimson"
          : ev.kind === "amber"
          ? "amber"
          : ev.kind === "violet"
          ? "violet"
          : "emerald";
      return `<div style="display:flex;gap:6px;align-items:baseline;overflow:hidden;white-space:nowrap;text-overflow:ellipsis">
        <span style="color:var(--fg-muted)">${esc(ev.ts)}</span>
        <span class="chip ${c}">${esc(ev.badge)}</span>
        <span style="overflow:hidden;text-overflow:ellipsis">${esc(ev.detail)}</span>
      </div>`;
    })
    .join("");

  const prevScroll = container.firstElementChild
    ? container.firstElementChild.scrollTop || 0
    : 0;

  container.innerHTML = `
    <div class="diode-tui" data-scenario="${esc(mode)}">
      <div class="dt-keybar">
        <div class="dt-keys">
          <button class="kcap ${mode === "live" ? "on-cyan" : ""}" data-act="mode" data-val="live">[L] LIVE</button>
          <button class="kcap ${mode === "forward" ? "on-emerald" : ""}" data-act="mode" data-val="forward">[1] FWD봉인왕복</button>
          <button class="kcap ${mode === "confirm" ? "on-amber" : ""}" data-act="mode" data-val="confirm">[2] Vth·PERM대기</button>
          <button class="kcap ${mode === "blocked" ? "on-crimson" : ""}" data-act="mode" data-val="blocked">[3] 사내어역류차단</button>
        </div>
        <div class="dt-keys">
          <span style="color:var(--fg-muted)">STG:</span>
          ${[0, 1, 2, 3, 4]
            .map(
              (s) =>
                `<button class="kcap ${step === s ? "on-violet" : ""}" data-act="step" data-val="${s}">S${
                  s + 1
                }</button>`
            )
            .join("")}
        </div>
      </div>

      <div class="dt-banner ${esc(vm.bannerTone)}">
        <span>${esc(vm.bannerLeft)}</span>
        <span>[${esc(vm.bannerRight)}]</span>
      </div>

      <div class="dt-sect-head">┌── <b>01 PN-JUNCTION CIRCUIT</b> ── AL-14 · W-04 사내원문·비밀 0바이트 ─┐</div>
      <div class="circuit-grid">
        <div class="cnode anode">
          <div style="color:var(--cyan);font-weight:700">╔ ANODE: CLAUDE</div>
          <div style="color:var(--fg-dim);font-size:10.5px">OUT: ${esc(vm.claudeOut)}</div>
          <div style="color:var(--emerald);font-size:10.5px">IN : ${esc(vm.claudeIn)}</div>
        </div>
        <div class="cnode chamber ${vm.blocked ? "blocked" : ""}">
          <div style="color:var(--violet);font-weight:700">╠ DIODE AIRLOCK [▶│]</div>
          <div style="font-size:10.5px">① ${esc(vm.chamberIn)}</div>
          <div style="color:var(--crimson);font-weight:700;font-size:10.5px">${esc(vm.chamberShield)}</div>
          <div style="color:var(--emerald);font-size:10.5px">② ${esc(vm.chamberOut)}</div>
        </div>
        <div class="cnode cathode">
          <div style="color:var(--amber);font-weight:700">╗ CATHODE: WORKER</div>
          <div style="font-size:10.5px">${esc(vm.workerJob)}</div>
          <div style="color:var(--fg-dim);font-size:10.5px">${esc(vm.workerOut)}</div>
        </div>
      </div>

      <div class="rail-strip">
        <div class="rail-line">
          <span style="color:var(--cyan)">INBOUND </span>
          <span style="color:${vm.blocked ? "var(--crimson)" : "var(--violet)"}">CLAUDE ${inRail}▶│${inRail}▶ OPENCODE</span>
          <span class="chip ${vm.blocked ? "crimson" : vm.confirm > 0 ? "amber" : "cyan"}">${esc(vm.xrayInTag)}</span>
        </div>
        <div class="rail-line">
          <span style="color:var(--emerald)">OUTBOUND</span>
          <span style="color:${vm.blocked ? "var(--crimson)" : "var(--emerald)"}">CLAUDE ◀${outRail}│◀${outRail} OPENCODE</span>
          <span class="chip ${vm.blocked ? "crimson" : "emerald"}">${esc(vm.xrayOutTag)}</span>
        </div>
      </div>

      <div class="readout-4">
        <div class="rcell"><div class="rcell-lbl">01 CONFIRM Vth</div><div class="rcell-val" style="color:var(--amber)">${String(
          vm.confirm
        ).padStart(2, "0")}</div></div>
        <div class="rcell"><div class="rcell-lbl">02 SEALED OUT</div><div class="rcell-val" style="color:var(--violet)">${String(
          vm.outbox
        ).padStart(2, "0")}</div></div>
        <div class="rcell"><div class="rcell-lbl">03 CLAUDE IN</div><div class="rcell-val" style="color:var(--emerald)">${String(
          vm.inbox
        ).padStart(2, "0")}</div></div>
        <div class="rcell"><div class="rcell-lbl">04 BUDGET/EFF</div><div class="rcell-val" style="color:var(--cyan)">${esc(
          vm.month
        )} <span style="font-size:10px;color:var(--fg-dim)">${esc(vm.effort)}</span></div></div>
      </div>

      <div class="dt-sect-head">├── <b>02 MASK &amp; SEAL X-RAY</b> ── 실제 사전단어 미표시 (구조 개념도) ──────┤</div>
      <div class="xray-table">
        <div class="xray-row">
          <span style="color:var(--cyan)">INBOUND</span>
          <span><span class="chip violet">⟦PH_0041⟧</span> ──DPAPI금고복원──▶ <span class="chip amber">사내식별자#1</span></span>
          <span class="chip ${vm.blocked ? "crimson" : "emerald"}">${vm.blocked ? "U2 LOCK" : "UNSEAL"}</span>
        </div>
        <div class="xray-row">
          <span style="color:var(--emerald)">OUTBOUND</span>
          <span><span class="chip amber">사내식별자#1</span> ──사전마스킹·D7──▶ <span class="chip violet">⟦PH_0041⟧</span></span>
          <span class="chip ${vm.blocked ? "crimson" : "violet"}">${vm.blocked ? "R1 DROP" : "MASKED"}</span>
        </div>
        <div class="xray-row">
          <span style="color:var(--emerald)">MANIFEST</span>
          <span><span class="chip emerald">REPORT.md</span> ──SHA-256봉인──▶ <span class="chip ${
            vm.blocked ? "crimson" : "emerald"
          }">${vm.blocked ? "0B REJECTED" : "sha256:9f84..c21a"}</span></span>
          <span class="chip ${vm.blocked ? "crimson" : "emerald"}">${vm.blocked ? "BLOCKED" : "SEALED √"}</span>
        </div>
      </div>

      <div class="dt-sect-head">├── <b>03 D1-D8 GATES &amp; DELEGATED WORKER</b> ─────────────────────────┤</div>
      <div class="gate-strip">${gatesHtml}</div>
      ${workerHtml}

      <div class="dt-sect-head">└── <b>04 AIRLOCK AUDIT TAIL</b> ───────────────────────────────────────┘</div>
      <div class="audit-box">${
        evRows || '<span style="color:var(--fg-muted)">— 전이 이벤트 수신 대기 —</span>'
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
