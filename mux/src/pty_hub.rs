use portable_pty::{native_pty_system, ChildKiller, CommandBuilder, MasterPty, PtySize};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tokio::sync::broadcast;

pub const SCROLLBACK_CAP: usize = 65_536;

pub fn strip_and_detect_initial_conpty_dsr(chunk: &[u8], answered: &mut bool) -> (Vec<u8>, bool) {
    if !*answered {
        if let Some(pos) = chunk.windows(4).position(|w| w == b"\x1b[6n") {
            *answered = true;
            let mut cleaned = Vec::with_capacity(chunk.len().saturating_sub(4));
            cleaned.extend_from_slice(&chunk[..pos]);
            cleaned.extend_from_slice(&chunk[pos + 4..]);
            return (cleaned, true);
        }
    }
    (chunk.to_vec(), false)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PaneRole {
    Claude,
    Opencode,
    Shell,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaneMeta {
    pub id: String,
    pub title: String,
    pub role: PaneRole,
    pub cwd: String,
    pub cols: u16,
    pub rows: u16,
    pub running: bool,
    pub exit_code: Option<i32>,
}

#[derive(Debug, Clone)]
pub struct SpawnSpec {
    pub title: String,
    pub role: PaneRole,
    pub program: String,
    pub args: Vec<String>,
    pub cwd: PathBuf,
    pub env: Vec<(String, String)>,
    pub cols: u16,
    pub rows: u16,
}

#[derive(Debug, Clone)]
pub enum PtyEvent {
    Output { pane_id: String, data: Vec<u8> },
    Exited { pane_id: String, code: i32 },
}

pub struct RingScrollback {
    buf: VecDeque<u8>,
    cap: usize,
}

impl RingScrollback {
    pub fn new(cap: usize) -> Self {
        Self {
            buf: VecDeque::with_capacity(cap),
            cap,
        }
    }

    pub fn push_bytes(&mut self, data: &[u8]) {
        if self.cap == 0 || data.is_empty() {
            return;
        }
        if data.len() >= self.cap {
            self.buf.clear();
            self.buf.extend(&data[data.len() - self.cap..]);
            return;
        }
        let overflow = (self.buf.len() + data.len()).saturating_sub(self.cap);
        if overflow > 0 {
            self.buf.drain(..overflow);
        }
        self.buf.extend(data);
    }

    pub fn to_vec(&self) -> Vec<u8> {
        self.buf.iter().copied().collect()
    }

    pub fn clear(&mut self) {
        self.buf.clear();
    }
}

struct PaneProcess {
    master: Box<dyn MasterPty + Send>,
    writer: Arc<Mutex<Box<dyn Write + Send>>>,
    killer: Mutex<Box<dyn ChildKiller + Send + Sync>>,
}

struct PaneSession {
    spec: SpawnSpec,
    meta: PaneMeta,
    gen_id: u64,
    scrollback: RingScrollback,
    proc_handles: Option<PaneProcess>,
}

pub struct PtyHub {
    next_num: AtomicU64,
    next_gen: AtomicU64,
    sessions: Mutex<BTreeMap<String, PaneSession>>,
    tx: broadcast::Sender<PtyEvent>,
}

impl PtyHub {
    pub fn new() -> Arc<Self> {
        let (tx, _) = broadcast::channel(1024);
        Arc::new(Self {
            next_num: AtomicU64::new(1),
            next_gen: AtomicU64::new(1),
            sessions: Mutex::new(BTreeMap::new()),
            tx,
        })
    }

    pub fn subscribe(&self) -> broadcast::Receiver<PtyEvent> {
        self.tx.subscribe()
    }

    fn emit_exit_once(
        hub: &Arc<Self>,
        pane_id: &str,
        gen_id: u64,
        exit_code: i32,
        exit_emitted: &AtomicBool,
    ) {
        if exit_emitted
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return;
        }
        let mut emit = false;
        {
            let mut guard = hub.sessions.lock().unwrap();
            if let Some(sess) = guard.get_mut(pane_id) {
                if sess.gen_id == gen_id {
                    sess.meta.running = false;
                    sess.meta.exit_code = Some(exit_code);
                    sess.proc_handles = None;
                    emit = true;
                }
            }
        }
        if emit {
            let _ = hub.tx.send(PtyEvent::Exited {
                pane_id: pane_id.to_string(),
                code: exit_code,
            });
        }
    }

    fn spawn_pty_handles(
        pane_id: String,
        gen_id: u64,
        spec: &SpawnSpec,
        cols: u16,
        rows: u16,
        hub: Arc<Self>,
    ) -> Result<PaneProcess, String> {
        let pty_system = native_pty_system();
        let pair = pty_system
            .openpty(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|e| format!("openpty failed: {e}"))?;

        let mut cmd = CommandBuilder::new(&spec.program);
        for a in &spec.args {
            cmd.arg(a);
        }
        cmd.cwd(&spec.cwd);
        cmd.env("TERM", "xterm-256color");
        cmd.env("COLORTERM", "truecolor");
        for (k, v) in &spec.env {
            if spec.role == PaneRole::Claude && k.eq_ignore_ascii_case("OPENCODE_SERVER_PASSWORD") {
                continue;
            }
            cmd.env(k, v);
        }
        // IH-7 / M-A: Never pass opencode server password into Claude pane environment
        if spec.role == PaneRole::Claude {
            cmd.env_remove("OPENCODE_SERVER_PASSWORD");
        }

        let mut child = pair
            .slave
            .spawn_command(cmd)
            .map_err(|e| format!("spawn '{}' failed: {e}", spec.program))?;
        let killer = child.clone_killer();
        // Drop slave in parent immediately so Unix master reader sees EOF on child exit
        drop(pair.slave);

        let mut reader = pair
            .master
            .try_clone_reader()
            .map_err(|e| format!("clone pty reader failed: {e}"))?;
        let raw_writer = pair
            .master
            .take_writer()
            .map_err(|e| format!("take pty writer failed: {e}"))?;
        let writer: Arc<Mutex<Box<dyn Write + Send>>> = Arc::new(Mutex::new(raw_writer));
        let exit_emitted = Arc::new(AtomicBool::new(false));

        #[cfg(windows)]
        {
            // On Windows ConPTY, ConPtySlavePty shares Arc<Inner> with ConPtyMasterPty so dropping
            // pair.slave does not close the output pipe when the child exits. Wait on child.wait()
            // in a dedicated watcher, let trailing output drain briefly, then drop proc_handles
            // (ClosePseudoConsole) to unblock reader.read() and emit Exited once.
            let hub_wait = Arc::clone(&hub);
            let pane_wait = pane_id.clone();
            let emitted_wait = Arc::clone(&exit_emitted);
            std::thread::spawn(move || {
                let code = child
                    .wait()
                    .ok()
                    .map(|st| st.exit_code() as i32)
                    .unwrap_or(-1);
                std::thread::sleep(std::time::Duration::from_millis(120));
                Self::emit_exit_once(&hub_wait, &pane_wait, gen_id, code, &emitted_wait);
            });
        }

        #[cfg(windows)]
        let writer_for_reader = Arc::clone(&writer);

        std::thread::spawn(move || {
            #[cfg(windows)]
            let mut dsr_answered = false;
            let mut chunk = [0u8; 4096];
            loop {
                match reader.read(&mut chunk) {
                    Ok(0) => break,
                    Ok(n) => {
                        #[cfg(windows)]
                        let data = {
                            let (cleaned, need_reply) =
                                strip_and_detect_initial_conpty_dsr(&chunk[..n], &mut dsr_answered);
                            if need_reply {
                                if let Ok(mut w) = writer_for_reader.lock() {
                                    let _ = w.write_all(b"\x1b[1;1R").and_then(|_| w.flush());
                                }
                            }
                            cleaned
                        };
                        #[cfg(not(windows))]
                        let data = chunk[..n].to_vec();

                        if !data.is_empty() {
                            // Hold sessions lock across push_bytes + tx.send so attach() snapshot + subscribe() is linearizable
                            let mut guard = hub.sessions.lock().unwrap();
                            if let Some(sess) = guard.get_mut(&pane_id) {
                                if sess.gen_id == gen_id {
                                    sess.scrollback.push_bytes(&data);
                                    let _ = hub.tx.send(PtyEvent::Output {
                                        pane_id: pane_id.clone(),
                                        data,
                                    });
                                }
                            }
                        }
                    }
                    Err(_) => break,
                }
            }

            #[cfg(not(windows))]
            let exit_code = child
                .wait()
                .ok()
                .map(|st| st.exit_code() as i32)
                .unwrap_or(-1);
            #[cfg(windows)]
            let exit_code = -1;

            Self::emit_exit_once(&hub, &pane_id, gen_id, exit_code, &exit_emitted);
        });

        Ok(PaneProcess {
            master: pair.master,
            writer,
            killer: Mutex::new(killer),
        })
    }

    pub fn spawn(self: &Arc<Self>, mut spec: SpawnSpec) -> Result<PaneMeta, String> {
        let cols = spec.cols.clamp(2, 500);
        let rows = spec.rows.clamp(2, 300);
        spec.cols = cols;
        spec.rows = rows;

        let num = self.next_num.fetch_add(1, Ordering::Relaxed);
        let pane_id = format!("p{num:02}");
        let gen_id = self.next_gen.fetch_add(1, Ordering::Relaxed);

        let handles =
            Self::spawn_pty_handles(pane_id.clone(), gen_id, &spec, cols, rows, Arc::clone(self))?;

        let meta = PaneMeta {
            id: pane_id.clone(),
            title: spec.title.clone(),
            role: spec.role,
            cwd: spec.cwd.to_string_lossy().to_string(),
            cols,
            rows,
            running: true,
            exit_code: None,
        };

        let mut guard = self.sessions.lock().unwrap();
        guard.insert(
            pane_id,
            PaneSession {
                spec,
                meta: meta.clone(),
                gen_id,
                scrollback: RingScrollback::new(SCROLLBACK_CAP),
                proc_handles: Some(handles),
            },
        );
        Ok(meta)
    }

    pub fn attach(
        &self,
        pane_id: &str,
    ) -> Result<(PaneMeta, Vec<u8>, broadcast::Receiver<PtyEvent>), String> {
        let guard = self.sessions.lock().unwrap();
        let sess = guard
            .get(pane_id)
            .ok_or_else(|| format!("unknown pane: {pane_id}"))?;
        let rx = self.tx.subscribe();
        Ok((sess.meta.clone(), sess.scrollback.to_vec(), rx))
    }

    pub fn write_input(&self, pane_id: &str, bytes: &[u8]) -> Result<(), String> {
        let writer = {
            let guard = self.sessions.lock().unwrap();
            let sess = guard
                .get(pane_id)
                .ok_or_else(|| format!("unknown pane: {pane_id}"))?;
            let Some(handles) = sess.proc_handles.as_ref() else {
                return Err("pane is not running".to_string());
            };
            Arc::clone(&handles.writer)
        };
        let mut w = writer
            .lock()
            .map_err(|_| "pty writer mutex poisoned".to_string())?;
        w.write_all(bytes)
            .and_then(|_| w.flush())
            .map_err(|e| format!("pty write failed: {e}"))
    }

    pub fn resize(&self, pane_id: &str, cols: u16, rows: u16) -> Result<(), String> {
        let cols = cols.clamp(2, 500);
        let rows = rows.clamp(2, 300);
        let mut guard = self.sessions.lock().unwrap();
        let sess = guard
            .get_mut(pane_id)
            .ok_or_else(|| format!("unknown pane: {pane_id}"))?;
        sess.meta.cols = cols;
        sess.meta.rows = rows;
        sess.spec.cols = cols;
        sess.spec.rows = rows;
        if let Some(handles) = sess.proc_handles.as_ref() {
            handles
                .master
                .resize(PtySize {
                    rows,
                    cols,
                    pixel_width: 0,
                    pixel_height: 0,
                })
                .map_err(|e| format!("pty resize failed: {e}"))?;
        }
        Ok(())
    }

    pub fn respawn(self: &Arc<Self>, pane_id: &str) -> Result<PaneMeta, String> {
        let (spec, cols, rows) = {
            let mut guard = self.sessions.lock().unwrap();
            let sess = guard
                .get_mut(pane_id)
                .ok_or_else(|| format!("unknown pane: {pane_id}"))?;
            if let Some(handles) = sess.proc_handles.take() {
                if let Ok(mut k) = handles.killer.lock() {
                    let _ = k.kill();
                }
            }
            (sess.spec.clone(), sess.meta.cols, sess.meta.rows)
        };

        let gen_id = self.next_gen.fetch_add(1, Ordering::Relaxed);
        let handles = Self::spawn_pty_handles(
            pane_id.to_string(),
            gen_id,
            &spec,
            cols,
            rows,
            Arc::clone(self),
        )?;

        let mut guard = self.sessions.lock().unwrap();
        let sess = guard
            .get_mut(pane_id)
            .ok_or_else(|| format!("unknown pane: {pane_id}"))?;
        sess.gen_id = gen_id;
        sess.meta.running = true;
        sess.meta.exit_code = None;
        sess.proc_handles = Some(handles);
        Ok(sess.meta.clone())
    }

    pub fn kill(&self, pane_id: &str) -> Result<(), String> {
        let mut guard = self.sessions.lock().unwrap();
        let Some(mut sess) = guard.remove(pane_id) else {
            return Err(format!("unknown pane: {pane_id}"));
        };
        if let Some(handles) = sess.proc_handles.take() {
            if let Ok(mut k) = handles.killer.lock() {
                let _ = k.kill();
            }
        }
        Ok(())
    }

    pub fn list_panes(&self) -> Vec<PaneMeta> {
        let guard = self.sessions.lock().unwrap();
        guard.values().map(|s| s.meta.clone()).collect()
    }

    pub fn shutdown_all(&self) {
        let mut guard = self.sessions.lock().unwrap();
        for sess in guard.values_mut() {
            sess.gen_id = u64::MAX;
            sess.meta.running = false;
            if let Some(handles) = sess.proc_handles.take() {
                if let Ok(mut k) = handles.killer.lock() {
                    let _ = k.kill();
                }
            }
        }
        guard.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn test_py() -> &'static str {
        #[cfg(windows)]
        {
            "python"
        }
        #[cfg(not(windows))]
        {
            "python3"
        }
    }

    #[test]
    fn test_ring_scrollback_preserves_raw_bytes_across_wrap() {
        let mut ring = RingScrollback::new(SCROLLBACK_CAP);
        let pattern = "가나다봉인마스킹_PH_0041\n".as_bytes();
        let mut all = Vec::new();
        while all.len() < 70_000 {
            for chunk in pattern.chunks(5) {
                ring.push_bytes(chunk);
                all.extend_from_slice(chunk);
            }
        }
        let retained = ring.to_vec();
        assert_eq!(retained.len(), SCROLLBACK_CAP);
        assert_eq!(retained.as_slice(), &all[all.len() - SCROLLBACK_CAP..]);
    }

    #[tokio::test]
    async fn test_pty_spawn_io_exit_and_respawn() {
        let hub = PtyHub::new();
        let cwd = std::env::current_dir().unwrap();
        let spec = SpawnSpec {
            title: "py-echo".into(),
            role: PaneRole::Shell,
            program: test_py().into(),
            args: vec![
                "-c".into(),
                "import sys; ln = sys.stdin.readline().strip(); print('ACK:' + ln, flush=True)"
                    .into(),
            ],
            cwd,
            env: vec![],
            cols: 80,
            rows: 24,
        };
        let meta = hub.spawn(spec).unwrap();
        assert!(meta.running);
        let (_, _, mut rx) = hub.attach(&meta.id).unwrap();
        hub.write_input(&meta.id, b"hello\r\n").unwrap();

        let mut out_acc = Vec::new();
        let mut exited = false;
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            if let Ok(Ok(ev)) = tokio::time::timeout(Duration::from_millis(250), rx.recv()).await {
                match ev {
                    PtyEvent::Output { pane_id, data } if pane_id == meta.id => {
                        out_acc.extend_from_slice(&data);
                    }
                    PtyEvent::Exited { pane_id, .. } if pane_id == meta.id => {
                        exited = true;
                        break;
                    }
                    _ => {}
                }
            }
        }
        let text = String::from_utf8_lossy(&out_acc);
        assert!(text.contains("ACK:hello"), "got output: {text}");
        assert!(exited);

        let respawned = hub.respawn(&meta.id).unwrap();
        assert!(respawned.running);
        hub.shutdown_all();
    }

    #[tokio::test]
    async fn test_pty_resize_clamps_zero_and_huge_dimensions() {
        let hub = PtyHub::new();
        let spec = SpawnSpec {
            title: "sleep".into(),
            role: PaneRole::Shell,
            program: test_py().into(),
            args: vec!["-c".into(), "import time; time.sleep(2)".into()],
            cwd: std::env::current_dir().unwrap(),
            env: vec![],
            cols: 80,
            rows: 24,
        };
        let meta = hub.spawn(spec).unwrap();
        hub.resize(&meta.id, 0, 0).unwrap();
        let (m1, _, _) = hub.attach(&meta.id).unwrap();
        assert_eq!((m1.cols, m1.rows), (2, 2));

        hub.resize(&meta.id, 9999, 9999).unwrap();
        let (m2, _, _) = hub.attach(&meta.id).unwrap();
        assert_eq!((m2.cols, m2.rows), (500, 300));
        hub.shutdown_all();
    }

    #[tokio::test]
    async fn test_claude_role_strips_opencode_server_password() {
        let prev_pw = std::env::var_os("OPENCODE_SERVER_PASSWORD");
        std::env::set_var("OPENCODE_SERVER_PASSWORD", "super_secret_pw_999");
        let hub = PtyHub::new();
        let spec = SpawnSpec {
            title: "claude-env-check".into(),
            role: PaneRole::Claude,
            program: test_py().into(),
            args: vec![
                "-c".into(),
                "import os; print('PW=' + os.environ.get('OPENCODE_SERVER_PASSWORD', 'CLEAN'), flush=True)".into(),
            ],
            cwd: std::env::current_dir().unwrap(),
            env: vec![("DIODE_WORKER_URL".into(), "http://127.0.0.1:4096".into())],
            cols: 80,
            rows: 24,
        };
        let meta = hub.spawn(spec).unwrap();
        match prev_pw {
            Some(v) => std::env::set_var("OPENCODE_SERVER_PASSWORD", v),
            None => std::env::remove_var("OPENCODE_SERVER_PASSWORD"),
        }
        let (_, initial, mut rx) = hub.attach(&meta.id).unwrap();
        let mut out_acc = initial;
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            if let Ok(Ok(ev)) = tokio::time::timeout(Duration::from_millis(250), rx.recv()).await {
                match ev {
                    PtyEvent::Output { pane_id, data } if pane_id == meta.id => {
                        out_acc.extend_from_slice(&data);
                    }
                    PtyEvent::Exited { pane_id, .. } if pane_id == meta.id => break,
                    _ => {}
                }
            }
        }
        let text = String::from_utf8_lossy(&out_acc);
        assert!(text.contains("PW=CLEAN"), "expected PW=CLEAN, got: {text}");
        assert!(!text.contains("super_secret_pw_999"));
        hub.shutdown_all();
    }

    #[test]
    fn test_strip_and_detect_initial_conpty_dsr_once_only() {
        let mut answered = false;
        let (c1, need_reply1) =
            super::strip_and_detect_initial_conpty_dsr(b"\x1b[6nPW=CLEAN\r\n", &mut answered);
        assert!(need_reply1);
        assert!(answered);
        assert_eq!(c1, b"PW=CLEAN\r\n");

        // Subsequent chunks with \x1b[6n (e.g. real app query after boot) pass through untouched
        let (c2, need_reply2) =
            super::strip_and_detect_initial_conpty_dsr(b"later\x1b[6n", &mut answered);
        assert!(!need_reply2);
        assert_eq!(c2, b"later\x1b[6n");
    }
}
