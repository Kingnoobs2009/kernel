"""Local-clock lighting for the original YAIBA summit, with no network or location."""
from functools import lru_cache
from pathlib import Path
import re
import time

# The original sunset is also the palette key for the other lighting presets.
# Sky, sun, halo, lake, glints, clouds, distant ridge, summit, forest, lanterns.
_BASE = """292850 6f5089 ef827d ffbf93 513165
fffad0 ff9157 ff8e58 ff6f56 ffb098 433361 ffdaa3 ffc19e
835583 ffd1bc cc7b8c 654878 413664 332c57 212142 151832 191a37 ffb878""".split()
_PRESETS = {
    "morning": (102, 46, """433e78 937ec0 f6afb0 ffd6ab 655888
fffde9 ffd19e ffcfa4 f9ac99 ffd8bd 686899 ffe5c4 ffdadb
987fa5 ffe9dc e7a2ad 7a709c 545784 424572 292e53 181d3b 202543 edbe9f"""),
    "noon": (56, 34, """195695 429ad5 92d9ed e1f9f3 5388bb
ffffff fff9cf fffad7 dff7f9 89e4eb 235182 ceffff ffffff
5786ad ffffff b4d5ed 396c91 275575 184660 15314b 101e38 162943 7ca3bb"""),
    "afternoon": (78, 42, """414a85 8e99c2 f9c78e ffe1aa 82617b
fffde5 ffe196 ffc666 ffb660 ffd18f 615278 fff0bb ffeecc
98849d fff1d7 e2aa8b 7b6f87 555375 3e3a5c 272842 181a34 20213c f7c483"""),
    "sunset": (111, 63, " ".join(_BASE)),
    "night": (60, 33, """090e2c 19275e 4358a3 788cca 313e71
ffffff c0daff 9cc8ff 3457c1 779ddc 1b2351 d7ebff 7e88b6
384880 bcd4ff 668aca 2b386a 202b53 1c234b 101837 0a1028 0c122a ffc573"""),
}


def phase(hour=None):
    if hour is None:
        hour = time.localtime().tm_hour
    for start, name in ((20, "night"), (17, "sunset"), (15, "afternoon"),
                        (11, "noon"), (5, "morning")):
        if hour >= start:
            return name
    return "night"


@lru_cache(maxsize=1)
def _template():
    return (Path(__file__).parent / "assets" / "summit.svg").read_text()


@lru_cache(maxsize=5)
def scene(name):
    y, radius, colors = _PRESETS[name]
    if name == "sunset":
        return _template()
    palette = dict(zip(_BASE, colors.split(), strict=True))
    text = re.sub(r"#([0-9a-f]{6})", lambda m: "#" + palette.get(m[1], m[1]), _template())
    text = text.replace('cx="406" cy="111"', f'cx="406" cy="{y}"')
    text = text.replace('r="63" fill="url(#sun)"', f'r="{radius}" fill="url(#sun)"')
    stars = {"night": 1, "morning": .23}.get(name, 0)
    text = text.replace('id="stars"', f'id="stars" opacity="{stars}"')
    if name == "night":
        text = text.replace('id="birds"', 'id="birds" opacity="0"')
        text = text.replace('r="177" fill="url(#halo)"', 'r="100" fill="url(#halo)"')
        text = text.replace('id="clouds"', 'id="clouds" opacity=".24"')
    return text
