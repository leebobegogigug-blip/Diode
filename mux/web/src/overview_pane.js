function esc(s) {
  return String(s ?? "")
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;");
}

export function renderOverviewPane(container, { panesMap, telemetry, onJumpPane, onSpawnRole, onRespawn }) {
  const panes = Object.values(panesMap || {});
  const dio = (telemetry && telemetry.diode) || {};
  const wrk = (telemetry && telemetry.worker) || {};
  const sessions = wrk.sessions || [];

  const paneRows = panes
    .map((p) => {
      const roleCls =
        p.role === "claude" ? "cyan" : p.role === "opencode" ? "amber" : "emerald";
      const stChip = p.running
        ? '<span class="chip emerald">● RUNNING</span>'
        : `<span class="chip crimson">○ EXIT(${p.exit_code ?? 0})</span>`;
      return `<tr>
        <td><b>${esc(p.id)}</b></td>
        <td><span class="chip ${roleCls}">${esc(String(p.role).toUpperCase())}</span></td>
        <td>${esc(p.title)}</td>
        <td>${p.cols}×${p.rows}</td>
        <td>${stChip}</td>
        <td style="color:var(--fg-dim)">${esc(p.cwd)}</td>
        <td>
          <button class="kcap on-cyan" data-jump="${esc(p.id)}">[JUMP ↵]</button>
          ${!p.running ? `<button class="kcap on-amber" data-respawn="${esc(p.id)}">[RESPWN]</button>` : ""}
        </td>
      </tr>`;
    })
    .join("");

  const sessRows = sessions
    .map(
      (s) => `<tr>
        <td>#${esc(s.id)}</td>
        <td><span class="chip ${s.status === "busy" ? "amber" : "emerald"}">${esc(
        s.status.toUpperCase()
      )}</span></td>
        <td>${s.diode_job ? `<span class="chip emerald">${esc(s.diode_job)}</span>` : "LOCAL"}</td>
        <td>${esc(s.agent)}</td>
        <td>${s.tokens_in} / ${s.tokens_out}</td>
        <td>${s.todo_done}/${s.todo_total} ${esc(s.step || "")}</td>
      </tr>`
    )
    .join("");

  container.innerHTML = `
    <div class="overview-tui">
      <div style="display:flex;justify-content:space-between;align-items:center;flex-wrap:wrap;gap:8px;border:1px solid var(--line);padding:6px 8px;background:var(--bg-hdr)">
        <div>
          <span class="chip emerald">00:OVERVIEW</span>
          <b>diode-mux SESSION CHOOSE-TREE</b>
          <span style="color:var(--fg-dim)"> · PTY ${panes.length}개 · DIODE ${
            dio.ok ? "ONLINE" : esc(dio.code || "STANDBY")
          } · WORKER ${wrk.online ? esc(wrk.url || "ONLINE") : "STANDBY"}</span>
        </div>
        <div style="display:flex;gap:6px;flex-wrap:wrap">
          <button class="kcap on-emerald" data-spawn="shell">[+ SHELL PTY]</button>
          <button class="kcap on-amber" data-spawn="opencode">[+ OPENCODE PTY]</button>
          <button class="kcap on-cyan" data-spawn="claude">[+ CLAUDE GATED PTY]</button>
        </div>
      </div>

      <div class="dt-sect-head">┌── <b>01 LIVE PTY MULTIPLEXER PANES</b> ── 클릭 시 해당 패인으로 즉시 이동 ──┐</div>
      <table class="ov-table">
        <thead>
          <tr><th>PANE</th><th>ROLE</th><th>TITLE</th><th>TTY</th><th>STATE</th><th>CWD</th><th>ACTION</th></tr>
        </thead>
        <tbody>
          ${paneRows || '<tr><td colspan="7" style="color:var(--fg-muted)">활성 PTY 패인이 없습니다.</td></tr>'}
        </tbody>
      </table>

      <div class="dt-sect-head">┌── <b>02 DELEGATED OPENCODE WORKER SESSIONS</b> ─────────────────────────┐</div>
      <table class="ov-table">
        <thead>
          <tr><th>SESS</th><th>STATUS</th><th>ORIGIN</th><th>AGENT</th><th>IN / OUT</th><th>PROGRESS</th></tr>
        </thead>
        <tbody>
          ${
            sessRows ||
            '<tr><td colspan="6" style="color:var(--fg-muted)">감지된 내부 opencode 세션이 없습니다 (127.0.0.1 로컬 폴링 대기).</td></tr>'
          }
        </tbody>
      </table>
    </div>
  `;

  container.querySelectorAll("[data-jump]").forEach((b) => {
    b.addEventListener("click", () => onJumpPane(b.dataset.jump));
  });
  container.querySelectorAll("[data-respawn]").forEach((b) => {
    b.addEventListener("click", () => onRespawn(b.dataset.respawn));
  });
  container.querySelectorAll("[data-spawn]").forEach((b) => {
    b.addEventListener("click", () => onSpawnRole(b.dataset.spawn));
  });
}
