"""Kapi: an original chibi mascot (bust). Emits SVG per expression. viewBox 0 0 200 200."""
OL = "#3A2B45"
SKIN, SKIN_SH = "#FFE7D6", "#F6C7B4"
HAIR, HAIR_D, HAIR_L = "#4353A0", "#2C3770", "#7C90DD"
HOOD, HOOD_D, HOOD_L = "#A8E6CF", "#7CCBB0", "#D4F5E8"
PHONE, PHONE_D, PHONE_L = "#3B8CFF", "#2563C9", "#9CC7FF"
BLUSH = "#FF8FA3"
TEAR = "#8FD3FF"
W = 4.2  # outline width

def P(d, fill, stroke=OL, w=W, extra=""):
    s = f' stroke="{stroke}" stroke-width="{w}" stroke-linejoin="round" stroke-linecap="round"' if stroke else ""
    return f'<path d="{d}" fill="{fill}"{s}{extra}/>'

def L(d, stroke=OL, w=W, extra=""):
    return f'<path d="{d}" fill="none" stroke="{stroke}" stroke-width="{w}" stroke-linecap="round" stroke-linejoin="round"{extra}/>'

def C(cx, cy, r, fill, stroke=None, w=W, extra=""):
    s = f' stroke="{stroke}" stroke-width="{w}"' if stroke else ""
    return f'<circle cx="{cx}" cy="{cy}" r="{r}" fill="{fill}"{s}{extra}/>'

def E(cx, cy, rx, ry, fill, stroke=None, w=W, extra=""):
    s = f' stroke="{stroke}" stroke-width="{w}"' if stroke else ""
    return f'<ellipse cx="{cx}" cy="{cy}" rx="{rx}" ry="{ry}" fill="{fill}"{s}{extra}/>'

DEFS = f'''<defs>
<linearGradient id="kIris" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#7A3416"/><stop offset="0.55" stop-color="#C9651F"/><stop offset="1" stop-color="#FFC15E"/></linearGradient>
<linearGradient id="kHair" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{HAIR_L}"/><stop offset="0.45" stop-color="{HAIR}"/><stop offset="1" stop-color="{HAIR_D}"/></linearGradient>
<linearGradient id="kHood" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{HOOD_L}"/><stop offset="1" stop-color="{HOOD}"/></linearGradient>
<radialGradient id="kCup" cx="0.35" cy="0.3" r="0.8"><stop offset="0" stop-color="{PHONE_L}"/><stop offset="0.5" stop-color="{PHONE}"/><stop offset="1" stop-color="{PHONE_D}"/></radialGradient>
<linearGradient id="kDark" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#4E5794"/><stop offset="1" stop-color="#363D69"/></linearGradient>
<linearGradient id="kSuit" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#3D4C85"/><stop offset="1" stop-color="#2C3766"/></linearGradient>
<linearGradient id="kGame" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#3A3A48"/><stop offset="1" stop-color="#1E1E27"/></linearGradient>
<linearGradient id="kPaj" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#D9CCFA"/><stop offset="1" stop-color="#B7A4EC"/></linearGradient>
<linearGradient id="kRgb" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#38E1FF"/><stop offset="1" stop-color="#FF4FD8"/></linearGradient>
<linearGradient id="kCap" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#C8B6F6"/><stop offset="1" stop-color="#9D86E0"/></linearGradient>
</defs>'''

OUTFIT = "biasa"
OUTFITS = ["biasa", "ngoding", "kerja", "game", "tidur"]

def back_hair():
    return P("M40 100 C34 54 66 26 100 26 C134 26 166 54 160 100 C162 122 158 140 150 150 L50 150 C42 140 38 122 40 100 Z", "url(#kHair)")

BODY = "M40 202 C40 170 62 152 100 150 C138 152 160 170 160 202 Z"
NECK = "M90 136 L90 156 C94 160 106 160 110 156 L110 136 Z"

def hoodie(fill, rim, patch_bg, patch_fg, glyph):
    out = [P(BODY, fill)]
    out.append(P("M62 160 C70 150 84 146 100 146 C116 146 130 150 138 160 C126 170 114 174 100 174 C86 174 74 170 62 160 Z", rim))
    out.append(P(NECK, SKIN_SH))
    out.append(L("M88 170 L85 192", "#FFFFFF", 4) + L("M112 170 L115 192", "#FFFFFF", 4))
    out.append(C(85, 194, 3.4, "#FFFFFF", OL, 2.2) + C(115, 194, 3.4, "#FFFFFF", OL, 2.2))
    out.append(P("M128 178 h18 a4 4 0 0 1 4 4 v12 a4 4 0 0 1 -4 4 h-18 a4 4 0 0 1 -4 -4 v-12 a4 4 0 0 1 4 -4 Z", patch_bg, OL, 2.6))
    if glyph == "code":
        out.append(L("M134 184 l-4 4 l4 4", patch_fg, 2) + L("M142 184 l4 4 l-4 4", patch_fg, 2) + L("M139.5 183 l-3 10", patch_fg, 2))
    elif glyph == "braces":
        out.append(L("M134 182 q-3 0 -3 3 v2 q0 1.5 -2 1.5 q2 0 2 1.5 v2 q0 3 3 3", patch_fg, 2) + L("M142 182 q3 0 3 3 v2 q0 1.5 2 1.5 q-2 0 -2 1.5 v2 q0 3 -3 3", patch_fg, 2))
    return "".join(out)

def blazer():
    out = [P(BODY, "url(#kSuit)")]
    out.append(P("M80 150 L100 196 L120 150 Z", "#FFFFFF", OL, 3))      # shirt
    out.append(P(NECK, SKIN_SH))
    out.append(P("M84 150 L74 168 L97 163 Z", "#FFFFFF", OL, 2.8) + P("M116 150 L126 168 L103 163 Z", "#FFFFFF", OL, 2.8))  # collar
    out.append(P("M95.5 161 h9 l-1.5 6 h-6 Z", "#3FB28F", OL, 2.2) + P("M97 167 h6 l3 22 l-6 7 l-6 -7 Z", "#5CCBA6", OL, 2.4))  # tie
    out.append(P("M80 150 L66 172 L78 176 L72 186 L100 200 L90 176 Z", "#26305A", OL, 2.8))   # lapels
    out.append(P("M120 150 L134 172 L122 176 L128 186 L100 200 L110 176 Z", "#26305A", OL, 2.8))
    out.append(C(128, 176, 3.6, "#F28C28", OL, 2))                    # pin
    out.append(P("M140 188 h12 l-3 -5 l-3 3 l-3 -3 Z", "#FFFFFF", OL, 1.8))   # pocket square
    return "".join(out)

def jacket():
    out = [P(BODY, "url(#kGame)")]
    out.append(L("M48 186 C54 170 66 160 80 156", "#38E1FF", 4) + L("M152 186 C146 170 134 160 120 156", "#FF4FD8", 4))
    out.append(P(NECK, SKIN_SH))
    out.append(P("M74 148 C80 142 90 140 100 140 C110 140 120 142 126 148 L122 166 C114 170 106 171 100 171 C94 171 86 170 78 166 Z", "#2A2A36", OL, 3))  # high collar
    out.append(P("M86 148 C92 152 108 152 114 148 L112 160 C106 163 94 163 88 160 Z", SKIN_SH, None))
    out.append(L("M100 164 L100 202", "#C9CED8", 3) + P("M97 172 h6 v8 h-6 Z", "#C9CED8", OL, 1.8))   # zip
    out.append(P("M124 182 h24 a5 5 0 0 1 5 5 v8 a5 5 0 0 1 -5 5 h-24 a5 5 0 0 1 -5 -5 v-8 a5 5 0 0 1 5 -5 Z", "#15151C", OL, 2.4))  # pad patch
    out.append(L("M130 191 h7 M133.5 187.5 v7", "#38E1FF", 2.2) + C(143, 189, 1.8, "#FF4FD8") + C(147, 192.5, 1.8, "#FFD35C"))
    return "".join(out)

def pajamas():
    out = [P(BODY, "url(#kPaj)")]
    for x, y in ((56, 182), (138, 172), (70, 196), (150, 194), (118, 196)):
        out.append(star(x, y, 4.2, "#FFE38A"))
    out.append(P("M146 184 a6 6 0 1 0 6 8 a5 5 0 1 1 -6 -8 Z", "#FFE38A", None))
    out.append(P(NECK, SKIN_SH))
    out.append(L("M100 168 L100 202", "#9E8BD8", 2.6))
    out.append(C(104, 180, 2.6, "#FFFFFF", OL, 1.6) + C(104, 194, 2.6, "#FFFFFF", OL, 1.6))
    out.append(P("M100 156 C92 168 74 170 68 160 C72 154 84 150 96 152 Z", "#FFFFFF", OL, 2.8))   # round collar
    out.append(P("M100 156 C108 168 126 170 132 160 C128 154 116 150 104 152 Z", "#FFFFFF", OL, 2.8))
    return "".join(out)

def star(x, y, r, col):
    import math
    pts = []
    for i in range(10):
        a = -math.pi / 2 + i * math.pi / 5
        rr = r if i % 2 == 0 else r * 0.45
        pts.append(f"{x + rr*math.cos(a):.1f} {y + rr*math.sin(a):.1f}")
    return f'<path d="M{" L".join(pts)} Z" fill="{col}"/>'

def back():
    out = [back_hair()]
    if OUTFIT == "ngoding":
        out.append(hoodie("url(#kDark)", "#2B3156", "#A8E6CF", "#2E3A5C", "braces"))
    elif OUTFIT == "kerja":
        out.append(blazer())
    elif OUTFIT == "game":
        out.append(jacket())
    elif OUTFIT == "tidur":
        out.append(pajamas())
    else:
        out.append(hoodie("url(#kHood)", HOOD_D, "#2E3A5C", HOOD_L, "code"))
    return "".join(out)

def face():
    return P("M46 94 C46 56 70 38 100 38 C130 38 154 56 154 94 C154 124 130 148 100 148 C70 148 46 124 46 94 Z", SKIN)

def blush(k=1.0):
    o = 0.5 * k
    s = E(66, 120, 11, 6, BLUSH, extra=f' opacity="{o:.2f}"') + E(134, 120, 11, 6, BLUSH, extra=f' opacity="{o:.2f}"')
    for x in (60, 66, 72):
        s += L(f"M{x} 117 l-2 5", "#F06A86", 1.6, f' opacity="{0.8*k:.2f}"')
    for x in (130, 136, 142):
        s += L(f"M{x} 117 l-2 5", "#F06A86", 1.6, f' opacity="{0.8*k:.2f}"')
    return s

def eye_open(cx, cy, look=0.0, small=False):
    s = ""
    if small:  # surprised: white eye, small iris
        s += E(cx, cy, 11.5, 14, "#FFFFFF", OL, 3)
        s += C(cx + look * 3, cy + 1, 6, "url(#kIris)") + C(cx + look * 3, cy + 1, 3, "#2A1208") + C(cx + look * 3 - 2, cy - 2, 1.8, "#FFFFFF")
        return s
    ix = cx + look * 3.5
    s += E(ix, cy + 1, 11.5, 15, "url(#kIris)", OL, 2.4)
    s += E(ix, cy + 3, 6.2, 8.5, "#3A160A")
    s += E(ix, cy + 9, 7, 3.2, "#FFD27A", extra=' opacity="0.75"')
    s += C(ix - 4, cy - 5, 4.6, "#FFFFFF") + C(ix + 4.5, cy + 7, 2.1, "#FFFFFF")
    # thick upper lash with an outer flick
    if cx < 100:
        s += P(f"M{cx-15} {cy-6} C{cx-10} {cy-17} {cx+8} {cy-18} {cx+14} {cy-9} L{cx+12} {cy-6} C{cx+5} {cy-13} {cx-8} {cy-13} {cx-13} {cy-3} Z", OL, OL, 1.6)
        s += L(f"M{cx-15} {cy-6} l-4 -3", OL, 3)
    else:
        s += P(f"M{cx+15} {cy-6} C{cx+10} {cy-17} {cx-8} {cy-18} {cx-14} {cy-9} L{cx-12} {cy-6} C{cx-5} {cy-13} {cx+8} {cy-13} {cx+13} {cy-3} Z", OL, OL, 1.6)
        s += L(f"M{cx+15} {cy-6} l4 -3", OL, 3)
    s += L(f"M{cx-5} {cy+17} Q{cx} {cy+18.5} {cx+5} {cy+17}", OL, 2)
    return s

def eyes_closed(kind):
    s = ""
    for cx in (76, 124):
        cy = 102
        if kind == "soft":   # relaxed, curved down
            s += L(f"M{cx-12} {cy} Q{cx} {cy+8} {cx+12} {cy}", OL, 4.2)
            s += L(f"M{cx + (-12 if cx < 100 else 12)} {cy} l{-4 if cx < 100 else 4} -2", OL, 3)
        elif kind == "happy":  # ^ ^
            s += L(f"M{cx-12} {cy+4} Q{cx} {cy-10} {cx+12} {cy+4}", OL, 4.6)
        elif kind == "squeeze":  # > <
            d = 1 if cx < 100 else -1
            s += L(f"M{cx-11*d} {cy-8} L{cx+9*d} {cy} L{cx-11*d} {cy+8}", OL, 4.4)
    return s

def mouth(kind):
    if kind == "smile":
        return L("M93 127 Q100 133 107 127", OL, 3.2)
    if kind == "o":
        return E(100, 130, 4.2, 5, "#7A2A35", OL, 2.6)
    if kind == "open":  # big happy D
        return P("M89 124 Q100 124 111 124 Q110 140 100 140 Q90 140 89 124 Z", "#8A2A3A", OL, 3) + P("M93 135 Q100 131 107 135 Q104 139 100 139 Q96 139 93 135 Z", "#FF8FA3", None)
    if kind == "wavy":
        return L("M90 129 q3 -4 6 0 t6 0 t6 0", OL, 3)
    if kind == "flat":
        return L("M94 129 L106 129", OL, 3.2)
    if kind == "cry":
        return P("M88 132 Q94 122 100 126 Q106 122 112 132 Q100 142 88 132 Z", "#8A2A3A", OL, 3) + P("M93 135 Q100 132 107 135 Q100 140 93 135 Z", "#FF8FA3", None)
    return ""

def front_hair():
    out = []
    # bangs and side locks
    d = ("M38 108 C30 52 66 22 100 22 C134 22 170 52 162 108 "
         "C162 124 160 136 156 146 C150 130 148 112 146 100 "      # right side lock
         "Q144 88 138 80 Q136 94 128 100 Q126 84 118 72 Q114 88 104 92 "
         "Q102 78 96 70 Q90 86 80 90 Q80 78 74 70 Q68 88 58 96 "
         "Q58 86 56 80 Q52 96 54 104 "
         "C52 116 50 132 44 146 C40 136 38 124 38 108 Z")
    out.append(P(d, "url(#kHair)"))
    # inner shading strands
    out.append(L("M100 30 Q96 50 98 66", HAIR_D, 2.2, ' opacity="0.8"') + L("M78 38 Q70 56 72 70", HAIR_D, 2.2, ' opacity="0.8"') + L("M124 36 Q132 54 128 70", HAIR_D, 2.2, ' opacity="0.8"'))
    # shine band
    out.append(P("M62 50 Q70 42 80 40 Q76 46 74 52 Q68 50 62 50 Z", "#FFFFFF", None, extra=' opacity="0.55"'))
    out.append(P("M90 36 Q100 33 110 35 Q106 41 104 46 Q98 42 90 36 Z", "#FFFFFF", None, extra=' opacity="0.45"'))
    out.append(P("M122 40 Q132 44 138 52 Q132 52 126 54 Q126 46 122 40 Z", "#FFFFFF", None, extra=' opacity="0.45"'))
    # cowlick
    out.append(P("M98 24 C92 8 106 -2 118 6 C108 4 104 12 106 24 Z", "url(#kHair)"))
    return "".join(out)

def feather():
    # hornbill tail feather hair clip: white with a dark band, orange clip
    return ("<g transform=\"rotate(32 144 64)\">"
            + P("M144 64 C134 50 136 30 144 20 C152 30 154 50 144 64 Z", "#FFFFFF", OL, 3)
            + P("M137.6 34 C140 31 148 31 150.4 34 C151 30 149 24 144 20 C139 24 137 30 137.6 34 Z", "#2D2A33", None)
            + L("M144 62 L144 24", "#D9D3DC", 1.6)
            + P("M138 60 h12 a3 3 0 0 1 3 3 v4 a3 3 0 0 1 -3 3 h-12 a3 3 0 0 1 -3 -3 v-4 a3 3 0 0 1 3 -3 Z", "#F28C28", OL, 2.6)
            + "</g>")

def phones():
    if OUTFIT in ("kerja", "tidur"):
        return ""
    band, cup, hi = PHONE, "url(#kCup)", PHONE_L
    if OUTFIT == "game":
        band, cup, hi = "#2A2A36", "url(#kRgb)", "#8A8AA0"
    s = L("M36 96 C30 34 170 34 164 96", OL, 13) + L("M36 96 C30 34 170 34 164 96", band, 7.5)
    s += L("M52 62 C70 40 90 36 100 36", hi, 2.4, ' opacity="0.8"')
    for x in (24, 152):
        s += P(f"M{x+6} 80 h12 a8 8 0 0 1 8 8 v24 a8 8 0 0 1 -8 8 h-12 a8 8 0 0 1 -8 -8 v-24 a8 8 0 0 1 8 -8 Z", cup)
    s += E(24 + 10, 92, 3, 6, "#FFFFFF", extra=' opacity="0.55"')
    if OUTFIT == "game":
        s += L("M30 116 C34 132 52 140 68 136", OL, 6.5) + L("M30 116 C34 132 52 140 68 136", "#2A2A36", 3)
        s += E(71, 135, 5, 4, "#2A2A36", OL, 2.4) + C(71, 135, 1.6, "#38E1FF")
    return s

def glasses():
    if OUTFIT != "ngoding":
        return ""
    s = ""
    for cx in (76, 124):
        s += P(f"M{cx-17} {cy_g()-12} h34 a6 6 0 0 1 6 6 v14 a10 10 0 0 1 -10 10 h-26 a10 10 0 0 1 -10 -10 v-14 a6 6 0 0 1 6 -6 Z", "#BFE3FF", OL, 3.2, ' fill-opacity="0.22"')
        s += L(f"M{cx-9} {cy_g()-7} l-5 6", "#FFFFFF", 2.2, ' opacity="0.8"')
    s += L(f"M93 {cy_g()-3} Q100 {cy_g()-7} 107 {cy_g()-3}", OL, 3)
    s += L(f"M53 {cy_g()-6} L44 {cy_g()-9}", OL, 3) + L(f"M147 {cy_g()-6} L156 {cy_g()-9}", OL, 3)
    return s

def cy_g():
    return 102

def nightcap():
    if OUTFIT != "tidur":
        return ""
    s = P("M44 66 C46 30 72 12 102 12 C126 12 146 22 158 40 C170 56 178 70 176 90 C170 80 164 72 156 64 C150 62 150 64 156 66 L156 66 C138 56 66 56 44 66 Z", "url(#kCap)")
    s += star(84, 34, 4.5, "#FFE38A") + star(118, 26, 3.6, "#FFE38A") + star(140, 44, 3.2, "#FFE38A")
    s += P("M38 70 C60 54 140 54 162 70 L160 82 C140 68 60 68 40 82 Z", "#FFFFFF", OL, 3.2)
    s += C(176, 92, 9, "#FFFFFF", OL, 3)
    return s

def extras(kind):
    s = ""
    if kind == "zzz":
        s += f'<text x="160" y="40" font-family="Segoe UI, Arial, sans-serif" font-weight="800" font-size="22" fill="#FFFFFF" stroke="{OL}" stroke-width="3" paint-order="stroke">z</text>'
        s += f'<text x="176" y="22" font-family="Segoe UI, Arial, sans-serif" font-weight="800" font-size="16" fill="#FFFFFF" stroke="{OL}" stroke-width="3" paint-order="stroke">z</text>'
        s += C(112, 130, 7.5, "#CDEBFF", OL, 2.2, ' opacity="0.95"') + C(109.5, 127.5, 2.2, "#FFFFFF")
    if kind == "question":
        s += f'<text x="164" y="56" font-family="Segoe UI, Arial, sans-serif" font-weight="900" font-size="38" fill="#FFD35C" stroke="{OL}" stroke-width="4" paint-order="stroke">?</text>'
        s += P("M150 94 C146 102 146 108 150 110 C154 108 154 102 150 94 Z", TEAR, OL, 2.2)
    if kind == "tears":
        s += P("M62 108 C60 124 62 140 66 150 L74 150 C72 138 72 122 74 108 Z", TEAR, OL, 2, ' opacity="0.9"')
        s += P("M138 108 C140 124 138 140 134 150 L126 150 C128 138 128 122 126 108 Z", TEAR, OL, 2, ' opacity="0.9"')
        s += P("M36 112 C32 118 32 123 36 125 C40 123 40 118 36 112 Z", TEAR, OL, 2) + P("M166 106 C162 112 162 117 166 119 C170 117 170 112 166 106 Z", TEAR, OL, 2)
        # worried brows drawn over the bangs
        s += L("M64 84 Q72 80 82 84", OL, 3.4) + L("M118 84 Q128 80 136 84", OL, 3.4)
    if kind == "notes":
        s += note(166, 44, 1.0, "#FFD35C") + note(20, 30, 0.75, "#FF9AC1")
    if kind == "notes2":
        s += note(170, 34, 1.0, "#FF9AC1") + note(16, 42, 0.75, "#FFD35C")
    if kind == "spark":
        s += L("M168 50 l10 -8", "#FFD35C", 4) + L("M172 64 l13 -1", "#FFD35C", 4) + L("M160 40 l4 -12", "#FFD35C", 4)
        s += L("M32 50 l-10 -8", "#FFD35C", 4) + L("M28 64 l-13 -1", "#FFD35C", 4) + L("M40 40 l-4 -12", "#FFD35C", 4)
    if kind == "mute":
        s += P("M160 30 h6 l8 -7 v22 l-8 -7 h-6 Z", "#FFFFFF", OL, 2.6) + L("M180 28 l8 8 M188 28 l-8 8", OL, 3)
    return s

def note(x, y, k, col):
    return (f'<g transform="translate({x} {y}) scale({k})">'
            + P("M0 18 C0 13 10 12 10 16 L10 -6 L22 -10 L22 12 C22 17 12 18 12 14", col, OL, 2.6)
            + "</g>")

EXPR = {
    "content":   dict(eyes=("open", 0.0), mouth="smile", fx="", blush=1.0),
    "blink":     dict(eyes=("closed", "soft"), mouth="smile", fx="", blush=1.0),
    "sleep":     dict(eyes=("closed", "soft"), mouth="o", fx="zzz", blush=0.8),
    "confused":  dict(eyes=("open", 0.8), mouth="wavy", fx="question", blush=0.6),
    "cry":       dict(eyes=("closed", "squeeze"), mouth="cry", fx="tears", blush=1.2),
    "happy":     dict(eyes=("closed", "happy"), mouth="open", fx="notes", blush=1.3),
    "sing":      dict(eyes=("closed", "happy"), mouth="o", fx="notes2", blush=1.3),
    "surprised": dict(eyes=("small", 0.0), mouth="o", fx="spark", blush=0.7),
    "muted":     dict(eyes=("closed", "soft"), mouth="flat", fx="mute", blush=0.7),
}

def svg(expr, size=200, bg=None):
    e = EXPR[expr]
    parts = [DEFS]
    if bg:
        parts.append(f'<rect width="200" height="200" fill="{bg}"/>')
    parts.append(back())
    parts.append(face())
    parts.append(blush(e["blush"]))
    parts.append(L("M99 114 l2 1", "#E9A28C", 2.4))
    kind, arg = e["eyes"]
    if kind == "open":
        parts.append(eye_open(76, 100, arg) + eye_open(124, 100, arg))
    elif kind == "small":
        parts.append(eye_open(76, 100, arg, True) + eye_open(124, 100, arg, True))
    else:
        parts.append(eyes_closed(arg))
    parts.append(mouth(e["mouth"]))
    parts.append(front_hair())
    parts.append(phones())
    parts.append(glasses())
    if OUTFIT != "tidur":
        parts.append(feather())
    parts.append(nightcap())
    if expr == "confused":
        parts.append(L("M118 80 Q128 74 138 80", OL, 3.2))
    parts.append(extras(e["fx"]))
    return f'<svg xmlns="http://www.w3.org/2000/svg" width="{size}" height="{size}" viewBox="0 0 200 200">{"".join(parts)}</svg>'

if __name__ == "__main__":
    import sys, os
    out = sys.argv[1] if len(sys.argv) > 1 else "/home/user/chibi/out"
    os.makedirs(out, exist_ok=True)
    for o in OUTFITS:
        OUTFIT = o
        for k in EXPR:
            open(f"{out}/{o}-{k}.svg", "w").write(svg(k))
