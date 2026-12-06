# -*- coding: utf-8 -*-
"""Diod 픽셀 마스코트 (20x14) 도트 매트릭스 엔진 (표준 라이브러리 외 의존성 없음 · Python 3.8+).

tkinter 를 직접 import 하지 않고, 호출자가 넘긴 팔레트와 Canvas 로만 그린다.
"""

WIDTH = 20
HEIGHT = 14
STATES = ("armed", "forward", "hold", "blocked")
CELL_COLORS = {
    "K": "carbon",
    "D": "hairline",
    "G": "graphite",
    "M": "mist",
    "A": "amber",
}

FRAMES = {
    "armed": (
        (
            "....................",
            "....................",
            "....................",
            "....GGGGGGGGMMGG....",
            "...GDDDDDDDDMMDDG...",
            "...GDMDDDMDDMMDDG...",
            ".GGGDMDDDMDDMMDDGGG.",
            "...GDDDDDDDDMMDDG...",
            "...GKKKKKKKKMMKKG...",
            "....GGGGGGGGMMGG....",
            "....GG.GG..GG.GG....",
            "....GG.GG..GG.GG....",
            "..DDDDDDDDDDDDDDDD..",
            "....................",
        ),
        (
            "....................",
            "....................",
            "....................",
            "....GGGGGGGGMMGG....",
            "...GDDDDDDDDMMDDG...",
            "...GDDDDDDDDMMDDG...",
            "MGGGDKDDDKDDMMDDGGG.",
            "...GDDDDDDDDMMDDG...",
            "...GKKKKKKKKMMKKG...",
            "....GGGGGGGGMMGG....",
            "....GG.GG..GG.GG....",
            "....GG.GG..GG.GG....",
            "..DDDDDDDDDDDDDDDD..",
            "....................",
        ),
    ),
    "forward": (
        (
            "....................",
            "....................",
            "....................",
            "....GGGGGGGGMMGG....",
            "...GDDDDDDDDMMDDG...",
            "...GDMDDDMDDMMDDGM..",
            "MGGGDMDDDMDDMMDDGMM.",
            "...GDDDDDDDDMMDDGM..",
            "...GKKKKKKKKMMKKG...",
            "....GGGGGGGGMMGG....",
            "....GG.GG..GG.GG....",
            "....GG.....GG.......",
            "..DDDDDDDDDDDDDDDD..",
            "....................",
        ),
        (
            "....................",
            "....................",
            "....................",
            "....GGGGGGGGMMGG....",
            "...GDDDDDDDDMMDDG...",
            "...GDMDDDMDDMMDDG.M.",
            ".MGGDMDDDMDDMMDDGGMM",
            "...GDDDDDDDDMMDDG.M.",
            "...GKKKKKKKKMMKKG...",
            "....GGGGGGGGMMGG....",
            "....GG.GG..GG.GG....",
            ".......GG.....GG....",
            "..DDDDDDDDDDDDDDDD..",
            "....................",
        ),
    ),
    "hold": (
        (
            "....AAAAAAAAAAAA....",
            "....AA........AA....",
            "....................",
            "....GGGGGGGGAAGG....",
            ".A.GDDDDDDDDAADDG.A.",
            ".G.GDADDDADDAADDG.G.",
            ".GGGDADDDADDAADDGGG.",
            "...GDDDDDDDDAADDG...",
            "...GKKKKKKKKAAKKG...",
            "....GGGGGGGGAAGG....",
            "....GG.GG..GG.GG....",
            "....GG.GG..GG.GG....",
            "..DDDDDDDDDDDDDDDD..",
            "....................",
        ),
        (
            "....AA........AA....",
            "....AAAAAAAAAAAA....",
            "....................",
            "....GGGGGGGGAAGG....",
            ".A.GDDDDDDDDAADDG.A.",
            ".G.GDADDDADDAADDG.G.",
            ".GGGDADDDADDAADDGGG.",
            "...GDDDDDDDDAADDG...",
            "...GKKKKKKKKAAKKG...",
            "....GGGGGGGGAAGG....",
            "....GG.GG..GG.GG....",
            "....GG.GG..GG.GG....",
            "..DDDDDDDDDDDDDDDD..",
            "....................",
        ),
    ),
    "blocked": (
        (
            "....................",
            "....................",
            "...............AA...",
            "...GGGGGGGGMMG.AA...",
            "..GDDDDDDDDMMDGAA..A",
            "..GDMDDDMDDMMDGAA.A.",
            "GGGDMDDDMDDMMDGAAAAA",
            "..GDDDDDDDDMMDGAA.A.",
            "..GKKKKKKKKMMKGAA..A",
            "...GGGGGGGGMMG.AA...",
            "...GG.GG.GG.GG.AA...",
            "...GG.GG.GG.GG.AA...",
            "..DDDDDDDDDDDDDDDD..",
            "....................",
        ),
        (
            "....................",
            "....................",
            "...............AA.A.",
            "...GGGGGGGGMMG.AA..A",
            "..GDDDDDDDDMMDGAA...",
            "..GDMDDDMDDMMDGAA.A.",
            "GGGDMDDDMDDMMDGAA...",
            "..GDDDDDDDDMMDGAA.A.",
            "..GKKKKKKKKMMKGAA...",
            "...GGGGGGGGMMG.AA..A",
            "...GG.GG.GG.GG.AA.A.",
            "...GG.GG.GG.GG.AA...",
            "..DDDDDDDDDDDDDDDD..",
            "....................",
        ),
    ),
}


def _resolve(state, frame):
    """잘못된 상태나 프레임 번호가 와도 안전하게 기본 포즈로 내린다."""
    if not isinstance(state, str) or state not in FRAMES:
        return "armed", 0
    if isinstance(frame, int) and not isinstance(frame, bool) and frame >= 0:
        return state, frame % 2
    return state, 0


def confirm_pose(check_ok, send_enabled, decision=None):
    """승인 창의 검사 · 지연 · 승인 상태를 Diod 포즈 이름으로 바꾼다."""
    if not check_ok:
        return "blocked"
    if send_enabled or decision == "send":
        return "forward"
    return "hold"


def speak_pose(check_kind, copy_enabled, level=""):
    """말 봉인 창의 검사 · 복사 가능 · 닫기 확인 상태를 Diod 포즈 이름으로 바꾼다."""
    if check_kind == "block":
        return "blocked"
    if copy_enabled:
        return "forward"
    if level == "ask":
        return "hold"
    return "armed"


def rects_of(state, frame=0, scale=3):
    """비어 있지 않은 도트를 가로로 묶은 (x1, y1, x2, y2, color_key) 튜플 목록을 만든다."""
    if isinstance(scale, bool) or not isinstance(scale, int) or scale < 1:
        raise ValueError("scale must be a positive integer")
    pose, idx = _resolve(state, frame)
    rows = FRAMES[pose][idx]
    out = []
    for y, row in enumerate(rows):
        x = 0
        while x < WIDTH:
            ch = row[x]
            if ch == ".":
                x += 1
                continue
            run_end = x + 1
            while run_end < WIDTH and row[run_end] == ch:
                run_end += 1
            out.append((x * scale, y * scale, run_end * scale, (y + 1) * scale, CELL_COLORS[ch]))
            x = run_end
    return out


def draw_tk_canvas(canvas, palette, state, frame=0, scale=3):
    """주어진 tk.Canvas 에 Diod 를 그리고 실제로 그린 포즈 이름을 돌려준다."""
    pose, idx = _resolve(state, frame)
    rects = rects_of(pose, idx, scale=scale)
    canvas.delete("diod")
    for x1, y1, x2, y2, ckey in rects:
        canvas.create_rectangle(x1, y1, x2, y2, fill=palette[ckey], outline="", tags=("diod",))
    return pose
