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

  const cardsHtml = panes
    .map((p, idx) => {
      const running = p.running !== false;
      const stateTxt = running ? "running" : `exit(${p.exit_code ?? 0})`;
      const roleStr = String(p.role || "shell").toLowerCase();
      return `<article class="te-cat-card">
        <div class="te-cat-viewport ${running ? "" : "warn"}">
          <div style="display:flex;justify-content:space-between;align-items:baseline;gap:15px">
            <span class="te-cat-num">${String(idx + 1).padStart(2, "0")}</span>
            <span class="dt-label">${esc(roleStr)} · ${p.cols}x${p.rows}</span>
          </div>
          <div style="display:flex;justify-content:space-between;align-items:baseline;gap:15px">
            <span style="color:${running ? "var(--color-canvas-mist)" : "var(--color-amber)"}">${stateTxt}</span>
            <span class="dt-label">${esc(p.id)}</span>
          </div>
        </div>
        <div style="color:var(--color-canvas-mist)">${esc(p.title)}</div>
        <div class="dt-label" style="overflow:hidden;text-overflow:ellipsis;white-space:nowrap">${esc(p.cwd)}</div>
        <div style="display:flex;gap:15px">
          <button class="te-action-link" data-jump="${esc(p.id)}">jump to pane</button>
          ${!running ? `<button class="te-action-link amber" data-respawn="${esc(p.id)}">respawn</button>` : ""}
        </div>
      </article>`;
    })
    .join("");

  const sessRows = sessions
    .map(
      (s) => `<tr>
        <td>#${esc(s.id)}</td>
        <td><span class="te-tag ${s.status === "busy" ? "amber" : "solid"}">${esc(
        s.status.toUpperCase()
      )}</span></td>
        <td>${s.diode_job ? `<span class="te-tag">${esc(s.diode_job)}</span>` : "local"}</td>
        <td>${esc(s.agent)}</td>
        <td>${s.tokens_in} / ${s.tokens_out}</td>
        <td>${s.todo_done}/${s.todo_total} ${esc(s.step || "")}</td>
      </tr>`
    )
    .join("");

  container.innerHTML = `
    <div class="overview-tui">
      <div class="ov-shell">
        <div class="ov-hero">
          <div>
            <h1 class="ov-title">session overview</h1>
            <div class="dt-label">pty ${panes.length} · diode ${
              dio.ok ? "online" : esc(dio.code || "standby").toLowerCase()
            } · internal agent ${wrk.online ? esc(wrk.url || "online") : "standby"}</div>
          </div>
          <div class="ov-actions">
            <button class="te-btn" data-spawn="shell">+ shell pty</button>
            <button class="te-btn" data-spawn="opencode">+ opencode pty</button>
            <button class="te-btn" data-spawn="claude">+ claude gated pty</button>
          </div>
        </div>

        <section>
          <h2 class="ov-section-title">01 live pty multiplexer panes</h2>
          ${
            cardsHtml
              ? `<div class="te-grid-3">${cardsHtml}</div>`
              : '<div class="dt-label">활성 PTY 패인이 없습니다.</div>'
          }
        </section>

        <section>
          <h2 class="ov-section-title">02 delegated internal agent sessions</h2>
          <table class="ov-table">
            <thead>
              <tr><th>sess</th><th>status</th><th>origin</th><th>agent</th><th>in / out</th><th>progress</th></tr>
            </thead>
            <tbody>
              ${
                sessRows ||
                '<tr><td colspan="6" style="color:var(--color-graphite)">감지된 내부 opencode 세션이 없습니다 (127.0.0.1 로컬 폴링 대기).</td></tr>'
              }
            </tbody>
          </table>
        </section>
      </div>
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
