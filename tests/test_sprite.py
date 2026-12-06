# -*- coding: utf-8 -*-
"""Diod 도트 매트릭스 엔진 (diodelib.sprite) 단위 · 보안 불변식 · TkView 통합 테스트."""
import ast
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
if ROOT not in sys.path:
    sys.path.insert(0, ROOT)

from diodelib import confirm, speak, sprite  # noqa: E402

SPRITE_PY = os.path.join(ROOT, "diodelib", "sprite.py")
BANNED_NAMES = re.compile(r"fake|bypass|skip|silent|quiet|headless|unattended|assume|force|auto|noconfirm|yes", re.I)


class RecorderCanvas(object):
    """draw_tk_canvas 와 TkView 의 Canvas 호출을 기록하는 최소 테스트용 캔버스."""

    def __init__(self, master=None, **kw):
        self.master = master
        self.options = dict(kw)
        self.ops = []
        self.items = []
        self._next_id = 1

    def grid(self, **kw):
        self.ops.append(("grid", kw))

    def cget(self, key):
        return self.options[key]

    def delete(self, tag):
        self.ops.append(("delete", tag))
        if tag == "diod":
            self.items = [it for it in self.items if tag not in it[2].get("tags", ())]
        elif tag == "all":
            self.items = []

    def create_rectangle(self, x1, y1, x2, y2, **kw):
        item_id = self._next_id
        self._next_id += 1
        self.ops.append(("create_rectangle", x1, y1, x2, y2, dict(kw)))
        self.items.append((item_id, (x1, y1, x2, y2), dict(kw)))
        return item_id

    def find_withtag(self, tag):
        return tuple(it[0] for it in self.items if tag in it[2].get("tags", ()))


class StubWidget(object):
    """최소 Tk 위젯 흉내 - grid / pack / configure / text 조회만 지원한다."""

    def __init__(self, kind, master=None, **kw):
        self.kind = kind
        self.master = master
        self.options = dict(kw)
        self._text = ""
        self._children = []
        if master is not None and hasattr(master, "_children"):
            master._children.append(self)

    def grid(self, **kw):
        return None

    def pack(self, **kw):
        return None

    def pack_forget(self):
        return None

    def bind(self, *args, **kw):
        return None

    def bind_all(self, *args, **kw):
        return None

    def columnconfigure(self, *args, **kw):
        return None

    def rowconfigure(self, *args, **kw):
        return None

    def configure(self, **kw):
        self.options.update(kw)

    def cget(self, key):
        return self.options.get(key, "")

    def tag_configure(self, *args, **kw):
        return None

    def tag_add(self, *args, **kw):
        return None

    def tag_remove(self, *args, **kw):
        return None

    def insert(self, index, text, *tags):
        self._text += text

    def delete(self, *args):
        self._text = ""

    def get(self, *args):
        return self._text

    def yview(self, *args):
        return None

    def set(self, *args):
        return None

    def yview_moveto(self, *args):
        return None

    def edit_modified(self, *args):
        return False

    def edit_reset(self):
        return None

    def focus_set(self):
        return None

    def focus_force(self):
        return None

    def winfo_reqwidth(self):
        return 640

    def winfo_reqheight(self):
        return 360

    def winfo_screenwidth(self):
        return 1920

    def winfo_screenheight(self):
        return 1080


class StubRoot(StubWidget):
    def __init__(self):
        super().__init__("Tk")
        self.report_callback_exception = None

    def title(self, *args):
        return None

    def protocol(self, *args):
        return None

    def update(self):
        return None

    def update_idletasks(self):
        return None

    def geometry(self, *args):
        return None

    def minsize(self, *args):
        return None

    def attributes(self, *args):
        return None

    def lift(self):
        return None

    def after(self, ms, func):
        return "job"

    def after_cancel(self, job):
        return None

    def destroy(self):
        return None


class StubFont(object):
    def __init__(self, **kw):
        self.kw = kw

    def actual(self, key):
        return "Consolas"

    def metrics(self, key):
        return 16


class StubFontMod(object):
    def Font(self, **kw):
        return StubFont(**kw)

    def families(self, root=None):
        return ("Consolas",)


class StubTk(object):
    class TclError(Exception):
        pass

    def __init__(self, with_canvas=True):
        self.font = StubFontMod()
        self.root = None
        self.canvases = []
        if with_canvas:
            self.Canvas = self._make_canvas

    def _make_canvas(self, master=None, **kw):
        canvas = RecorderCanvas(master, **kw)
        self.canvases.append(canvas)
        return canvas

    def Tk(self):
        self.root = StubRoot()
        return self.root

    def Frame(self, master=None, **kw):
        return StubWidget("Frame", master, **kw)

    def Label(self, master=None, **kw):
        return StubWidget("Label", master, **kw)

    def Button(self, master=None, **kw):
        return StubWidget("Button", master, **kw)

    def Text(self, master=None, **kw):
        return StubWidget("Text", master, **kw)

    def Scrollbar(self, master=None, **kw):
        return StubWidget("Scrollbar", master, **kw)

    def Listbox(self, master=None, **kw):
        return StubWidget("Listbox", master, **kw)


class TestSpriteMatrices(unittest.TestCase):
    def test_constants_and_palette_keys(self):
        self.assertEqual((sprite.WIDTH, sprite.HEIGHT), (20, 14))
        self.assertEqual(sprite.STATES, ("armed", "forward", "hold", "blocked"))
        self.assertEqual(
            sprite.CELL_COLORS,
            {"K": "carbon", "D": "hairline", "G": "graphite", "M": "mist", "A": "amber"},
        )
        for ckey in sprite.CELL_COLORS.values():
            self.assertIn(ckey, confirm.PALETTE)
            self.assertIn(ckey, speak.PALETTE)

    def test_frames_shape_colors_and_animation(self):
        self.assertEqual(set(sprite.FRAMES), set(sprite.STATES))
        for st in sprite.STATES:
            frames = sprite.FRAMES[st]
            self.assertEqual(len(frames), 2, st)
            self.assertNotEqual(frames[0], frames[1], st)
            for rows in frames:
                self.assertEqual(len(rows), sprite.HEIGHT, st)
                for row in rows:
                    self.assertIsInstance(row, str, st)
                    self.assertEqual(len(row), sprite.WIDTH, (st, row))
                    self.assertTrue(set(row) <= set(".KDGMA"), (st, row))

    def test_pose_silhouettes_match_design_anatomy(self):
        armed0 = sprite.FRAMES["armed"][0]
        self.assertEqual(armed0[12][2:18], "D" * 16)
        for r in range(3, 10):
            self.assertEqual(armed0[r][12:14], "MM")
        hold0 = sprite.FRAMES["hold"][0]
        self.assertTrue(any("A" in hold0[r][4:16] for r in (0, 1)))
        self.assertEqual(hold0[4][1], "A")
        self.assertEqual(hold0[4][18], "A")
        blocked0 = sprite.FRAMES["blocked"][0]
        for r in range(2, 12):
            self.assertEqual(blocked0[r][15:17], "AA", r)
            self.assertNotIn("A", blocked0[r][:15], r)

    def test_pose_resolvers(self):
        self.assertEqual(sprite.confirm_pose(False, False), "blocked")
        self.assertEqual(sprite.confirm_pose(False, True), "blocked")
        self.assertEqual(sprite.confirm_pose(False, True, "send"), "blocked")
        self.assertEqual(sprite.confirm_pose(True, False), "hold")
        self.assertEqual(sprite.confirm_pose(True, True), "forward")
        self.assertEqual(sprite.confirm_pose(True, False, "send"), "forward")

        self.assertEqual(sprite.speak_pose("block", False, "alert"), "blocked")
        self.assertEqual(sprite.speak_pose("block", True, "ask"), "blocked")
        self.assertEqual(sprite.speak_pose("pass", True, "ok"), "forward")
        self.assertEqual(sprite.speak_pose("none", False, "ask"), "hold")
        self.assertEqual(sprite.speak_pose("none", False, "info"), "armed")
        self.assertEqual(sprite.speak_pose("stale", False, ""), "armed")

    def test_rects_of_merging_and_coverage(self):
        scale = 3
        for st in sprite.STATES:
            for idx in (0, 1):
                rects = sprite.rects_of(st, idx, scale=scale)
                self.assertTrue(rects)
                grid = [["." for _ in range(sprite.WIDTH)] for _ in range(sprite.HEIGHT)]
                prev = None
                for x1, y1, x2, y2, ckey in rects:
                    self.assertIn(ckey, confirm.PALETTE)
                    self.assertEqual(y2 - y1, scale)
                    self.assertEqual(x1 % scale, 0)
                    self.assertEqual(x2 % scale, 0)
                    self.assertEqual(y1 % scale, 0)
                    self.assertLess(x1, x2)
                    self.assertLessEqual(x2, sprite.WIDTH * scale)
                    self.assertLessEqual(y2, sprite.HEIGHT * scale)
                    if prev is not None and prev[1] == y1 and prev[4] == ckey:
                        self.assertNotEqual(prev[2], x1, (st, idx, prev, (x1, y1)))
                    prev = (x1, y1, x2, y2, ckey)
                    row = y1 // scale
                    ch = next(k for k, v in sprite.CELL_COLORS.items() if v == ckey)
                    for col in range(x1 // scale, x2 // scale):
                        self.assertEqual(grid[row][col], ".")
                        grid[row][col] = ch
                self.assertEqual(tuple("".join(r) for r in grid), sprite.FRAMES[st][idx])

    def test_rects_of_invalid_fallbacks_and_scale_validation(self):
        want_armed = sprite.rects_of("armed", 0, scale=2)
        for bad_state in ("unknown", "", None, 123, ["armed"]):
            self.assertEqual(sprite.rects_of(bad_state, 0, scale=2), want_armed)
            self.assertEqual(sprite.rects_of(bad_state, 1, scale=2), want_armed)
            self.assertEqual(sprite.rects_of(bad_state, -5, scale=2), want_armed)
        for bad_frame in (-5, -1, 1.9, None, "1", True):
            self.assertEqual(sprite.rects_of("armed", bad_frame, scale=2), want_armed)
            self.assertEqual(sprite.rects_of("hold", bad_frame, scale=2), sprite.rects_of("hold", 0, scale=2))
        self.assertEqual(sprite.rects_of("forward", 2, scale=2), sprite.rects_of("forward", 0, scale=2))
        self.assertEqual(sprite.rects_of("forward", 3, scale=2), sprite.rects_of("forward", 1, scale=2))
        for bad_scale in (0, -1, -3, 1.5, False):
            with self.assertRaises(ValueError):
                sprite.rects_of("armed", 0, scale=bad_scale)

    def test_draw_tk_canvas_records_delete_and_rectangles(self):
        canvas = RecorderCanvas()
        pose = sprite.draw_tk_canvas(canvas, confirm.PALETTE, "blocked", frame=1, scale=3)
        self.assertEqual(pose, "blocked")
        self.assertEqual(canvas.ops[0], ("delete", "diod"))
        expected = sprite.rects_of("blocked", 1, scale=3)
        rect_ops = canvas.ops[1:]
        self.assertEqual(len(rect_ops), len(expected))
        for op, (x1, y1, x2, y2, ckey) in zip(rect_ops, expected):
            self.assertEqual(op[0], "create_rectangle")
            self.assertEqual(op[1:5], (x1, y1, x2, y2))
            self.assertEqual(op[5]["fill"], confirm.PALETTE[ckey])
            self.assertEqual(op[5]["outline"], "")
            self.assertIn("diod", op[5]["tags"])
        canvas.ops.clear()
        self.assertEqual(sprite.draw_tk_canvas(canvas, speak.PALETTE, "bogus", frame=-2, scale=3), "armed")
        self.assertEqual(canvas.ops[0], ("delete", "diod"))
        canvas.ops.clear()
        with self.assertRaises(ValueError):
            sprite.draw_tk_canvas(canvas, confirm.PALETTE, "armed", frame=0, scale=0)
        self.assertEqual(canvas.ops, [])


class TestSpriteSecurityInvariants(unittest.TestCase):
    def test_importing_sprite_and_speak_never_loads_tkinter(self):
        code = (
            "import sys; sys.path.insert(0, %r); "
            "import diodelib.sprite, diodelib.speak; "
            "loaded = [n for n in sys.modules if n.split('.')[0] in ('tkinter', '_tkinter')]; "
            "print('|'.join(loaded))" % ROOT
        )
        p = subprocess.run(
            [sys.executable, "-I", "-c", code],
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            env=dict(os.environ, PYTHONDONTWRITEBYTECODE="1"),
            timeout=30,
        )
        self.assertEqual((p.returncode, p.stdout.decode().strip()), (0, ""), p.stderr.decode())

    def test_sprite_ast_syntax_names_colors_and_unicode(self):
        with open(SPRITE_PY, "r", encoding="utf-8") as f:
            src = f.read()
        tree = ast.parse(src, filename=SPRITE_PY, feature_version=(3, 8))
        self.assertEqual(re.findall(r"#[0-9A-Fa-f]{6}\b", src), [])
        names = {n for n in dir(sprite) if not n.startswith("__")}
        for node in ast.walk(tree):
            if isinstance(node, (ast.Import, ast.ImportFrom)):
                self.fail("sprite.py must remain dependency-free")
            if isinstance(node, (ast.FunctionDef, ast.ClassDef)):
                names.add(node.name)
            if isinstance(node, ast.arg):
                names.add(node.arg)
            if isinstance(node, ast.Name) and isinstance(node.ctx, ast.Store):
                names.add(node.id)
            if isinstance(node, ast.Call) and isinstance(node.func, ast.Name):
                self.assertNotIn(node.func.id, ("open", "print", "eval", "exec", "compile", "__import__"))
        self.assertEqual([n for n in names if BANNED_NAMES.search(n)], [])
        for path in (SPRITE_PY, os.path.abspath(__file__)):
            with open(path, "r", encoding="utf-8") as f:
                for ch in f.read():
                    self.assertFalse(0x1F000 <= ord(ch) <= 0x1FAFF or ch in "\u2713\u26a0\u2605", "U+%04X" % ord(ch))


class TestHeadlessTkViewMascot(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="diode-sprite-")
        self.addCleanup(shutil.rmtree, self.tmp, True)

    def _confirm_request(self, checks_ok=True, transport="room"):
        payload = {
            "format": 1,
            "direction": "out",
            "job": "J-0007",
            "kind": "report",
            "transport": transport,
            "text": "PH_K7Q2 check\n",
            "attachments": [],
            "checks": {"ok": checks_ok, "hits": [] if checks_ok else [{"check": "D2", "count": 1, "where": ["ask"]}]},
            "model": "m",
            "effort": "high",
            "month": {"pct": 10, "estimated": False},
            "effort_env_override": False,
            "timeout_s": 60,
        }
        return confirm.parse_request(json.dumps(payload).encode("utf-8"))

    def test_confirm_tkview_mounts_mascot_and_updates_poses(self):
        tk = StubTk()
        t = [1000.0]
        view = confirm.TkView(tk, clock=lambda: t[0])
        sess = confirm.ConfirmSession(self._confirm_request(checks_ok=True, transport="clipboard"), clipboard=lambda s: None)
        view.open(sess)
        mascot = view.widgets["mascot"]
        self.assertEqual(mascot.cget("takefocus"), 0)
        self.assertEqual(mascot.cget("width"), sprite.WIDTH * 3)
        self.assertEqual(mascot.cget("height"), sprite.HEIGHT * 3)
        self.assertEqual(mascot.cget("bg"), confirm.PALETTE["black"])
        self.assertEqual(mascot.cget("highlightbackground"), confirm.PALETTE["hairline"])
        self.assertIn(mascot.cget("highlightcolor"), confirm.PALETTE.values())
        self.assertIn(mascot.cget("selectbackground"), confirm.PALETTE.values())
        self.assertIn(mascot.cget("selectforeground"), confirm.PALETTE.values())
        self.assertEqual(view._mascot_pose, "hold")
        self.assertEqual(view._mascot_frame, 0)
        self.assertTrue(mascot.find_withtag("diod"))

        t[0] += 1.0
        view.pump()
        self.assertEqual((view._mascot_pose, view._mascot_frame), ("hold", 1))

        t[0] += 1.5
        view.pump()
        self.assertEqual((view._mascot_pose, view._mascot_frame), ("forward", 0))
        self.assertTrue(mascot.find_withtag("diod"))

        sess.press_send(t[0])
        view._render(sess.snapshot(t[0]))
        self.assertEqual(view._mascot_pose, "forward")

        tk_bad = StubTk()
        view_bad = confirm.TkView(tk_bad, clock=lambda: 1000.0)
        view_bad.open(confirm.ConfirmSession(self._confirm_request(checks_ok=False)))
        self.assertEqual(view_bad._mascot_pose, "blocked")
        self.assertTrue(view_bad.widgets["mascot"].find_withtag("diod"))

        tk_nocanvas = StubTk(with_canvas=False)
        view_nc = confirm.TkView(tk_nocanvas, clock=lambda: 1000.0)
        view_nc.open(confirm.ConfirmSession(self._confirm_request(checks_ok=True)))
        self.assertNotIn("mascot", view_nc.widgets)

    def test_speak_tkview_mounts_mascot_and_updates_poses(self):
        with open(os.path.join(self.tmp, "dictionary.json"), "w", encoding="utf-8") as f:
            json.dump({"format": 1, "words": ["가람소재", "KitWordAlpha"]}, f, ensure_ascii=False)
        tk = StubTk()
        t = [1000.0]
        view = speak.TkView(tk, clock=lambda: t[0])
        with mock.patch.object(speak.judge, "extract_spans", return_value=[]):
            sess = speak.SpeakSession(self.tmp, clipboard_put=lambda s: None, clipboard_get=lambda: "", clock=lambda: t[0])
            view.open(sess)
            mascot = view.widgets["mascot"]
            self.assertEqual(mascot.cget("takefocus"), 0)
            self.assertEqual(view._mascot_pose, "armed")
            self.assertTrue(mascot.find_withtag("diod"))

            sess.set_input("가람소재 의 KitWordAlpha 질문")
            sess.seal()
            view._render(sess.snapshot())
            self.assertEqual(view._mascot_pose, "forward")

            sess.set_input("가람소재 온도 350")
            sess.seal()
            view._render(sess.snapshot())
            self.assertEqual(view._mascot_pose, "blocked")

            sess.clear()
            sess.set_input("가람소재")
            sess.seal()
            sess.set_input("")
            sess.request_close()
            view._render(sess.snapshot())
            self.assertEqual(view._mascot_pose, "hold")


if __name__ == "__main__":
    unittest.main()
