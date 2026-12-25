#!/usr/bin/env python3
"""Writes the project's site into target/site: a home page and the privacy policy for each file of site/lang, with no
script, no font and no request to anyone else. `--check` writes nothing and only says what is wrong with the languages.

The home page tells what the app does in a scroll story, with pictures of the window in the page's language. They are
drawn by the app itself into site/shots/<language>/ (app/tests/site_shots.rs, with UPDATE_SITE=1); this script only
places them. The motion is CSS that follows the scroll, so the pages still run nothing.

English is at the root, every other language in a folder of its own. Each text is escaped: none of them is HTML. The
site is served by Cloudflare Pages (.github/workflows/site.yml), which reads `_headers` and gives each folder its own
404.html.
"""

import html
import json
import pathlib
import shutil
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / "target" / "site"
HOME = "https://pm.koval-dev.org/"
CODE = "https://github.com/koval01/pm-light"
FEATURES = 6
QUESTIONS = 4
# The parts of the privacy policy, with the links that stand under each.
PRIVACY = [
    ("p1", []),
    ("p2", ["https://proton.me/legal/privacy"]),
    ("p3", [f"{CODE}/blob/main/docs/NETWORK.md"]),
    ("p4", []),
    ("p5", [f"{CODE}/blob/main/docs/SECURITY.md"]),
    ("p6", []),
    ("p7", []),
    ("p8", [f"{CODE}/issues"]),
]
# The longest title and description a search engine shows whole, with some room.
MOST_TITLE, MOST_DESCRIPTION = 70, 180
# Each picture app/tests/site_shots.rs draws, by name, with its size in pixels.
SHOTS = {
    **dict.fromkeys(
        ["inbox", "reading", "conversation", "dark", "account", "lock", "appearance", "encryption", "tor"], (2360, 1480)
    ),
    "writing": (1520, 1120),
    "search": (1040, 1120),
    "dns": (1080, 1420),
}
# The story, part by part: the key of its words, and its pictures, the first one behind the second.
STORY = [
    ("s1", ["inbox", "reading"]),
    ("s2", ["conversation"]),
    ("s3", ["writing"]),
    ("s4", ["search"]),
    ("s5", ["encryption"]),
    ("s6", ["tor", "dns"]),
    ("s7", ["lock", "account"]),
    ("s8", ["appearance", "dark"]),
]


def languages():
    return {path.stem: json.loads(path.read_text(encoding="utf-8")) for path in sorted((ROOT / "site/lang").glob("*.json"))}


def problems(texts):
    """The site speaks the app's languages, each says everything, and what a search shows is not cut."""
    found = []
    app = {path.name for path in (ROOT / "app/lang").iterdir() if path.is_dir()} | {"en"}
    if set(texts) != app:
        found.append(f"the site speaks {sorted(texts)}, the app {sorted(app)}")
    for code, words in texts.items():
        if list(words) != list(texts["en"]):
            found.append(f"{code}: not the same texts as English, in the same order")
        found += [f"{code}: {key} is empty" for key, text in words.items() if not text.strip()]
        for key, most in (
            ("title", MOST_TITLE),
            ("description", MOST_DESCRIPTION),
            ("ptitle", MOST_TITLE),
            ("pdescription", MOST_DESCRIPTION),
        ):
            if len(words.get(key, "")) > most:
                found.append(f"{code}: {key} has {len(words[key])} characters, at most {most}")
        if "Proton AG" not in words.get("unofficial", ""):
            found.append(f"{code}: does not say that it is not Proton AG's")
        sample = ROOT / "site/sample" / f"{code}.json"
        if not sample.is_file() or list(json.loads(sample.read_text(encoding="utf-8"))) != list(
            json.loads((ROOT / "site/sample/en.json").read_text(encoding="utf-8"))
        ):
            found.append(f"{code}: site/sample/{code}.json is missing or has not the same texts as English")
        found += [f"{code}: no picture {name}" for name in SHOTS if not (ROOT / "site/shots" / code / f"{name}.webp").is_file()]
    return found


def address(code):
    return HOME if code == "en" else f"{HOME}{code}/"


def tag(code):
    return "pt-BR" if code == "pt" else code


# The region Open Graph pairs with each language.
LOCALES = {"en": "en_US", "de": "de_DE", "es": "es_ES", "fr": "fr_FR", "ja": "ja_JP", "pt": "pt_BR", "ru": "ru_RU"}

# What the pages may load: their own style and pictures, and nothing that runs. A header can also forbid framing,
# which a meta tag cannot.
POLICY = "default-src 'none'; img-src 'self'; style-src 'self'; base-uri 'none'; form-action 'none'"


def head(title):
    """The head both kinds of page share: the policy, the language, the style and the icon."""
    return f"""<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="{POLICY}">
<meta name="referrer" content="no-referrer">
<title>{title}</title>
<link rel="icon" href="/logo.svg" type="image/svg+xml">
<link rel="stylesheet" href="/style.css">"""


def brand(code):
    """The top of every page: the name, which leads home, and the code."""
    return f"""<header>
<a class="brand" href="{address(code)}"><img src="/logo.svg" alt="" width="32" height="32">PM <span>Light</span></a>
<a href="{CODE}">GitHub</a>
</header>"""


def foot(code, texts, place=""):
    """`place` is the page in the language's folder that the languages lead to."""
    words = {key: html.escape(text) for key, text in texts[code].items()}
    nav = "\n".join(
        f'<a href="{address(other)}{place}" lang="{tag(other)}" hreflang="{tag(other)}"'
        + (' aria-current="page"' if other == code else "")
        + f'>{html.escape(texts[other]["name"])}</a>'
        for other in texts
    )
    return f"""<footer>
<nav aria-label="{words["languages"]}">
{nav}
</nav>
<p>{words["unofficial"]} {words["trademark"]}</p>
<p>© 2026 Yaroslav Koval. <a href="{CODE}/blob/main/LICENSE">AGPL-3.0</a> · <a href="{address(code)}privacy/">{words["privacy"]}</a></p>
</footer>"""


def picture(code, words, name, eager=False):
    width, height = SHOTS[name]
    shape = "tall" if height > width else "wide"
    loading = 'fetchpriority="high"' if eager else 'loading="lazy"'
    return (
        f'<img class="{shape}" src="/shots/{code}/{name}.webp" width="{width}" height="{height}" {loading} '
        f'decoding="async" alt="{words["a" + name]}">'
    )


def story(code, words):
    """The parts of the story, each its words beside its pictures, one side and then the other."""
    return "\n".join(
        f'<section class="scene"><div class="words"><h3>{words[key]}</h3><p>{words[key + "t"]}</p></div>'
        f'<div class="pictures pictures-{len(names)}">{"".join(picture(code, words, name) for name in names)}</div></section>'
        for key, names in STORY
    )


def page(code, texts):
    words = {key: html.escape(text) for key, text in texts[code].items()}
    alternates = "\n".join(
        f'<link rel="alternate" hreflang="{tag(other)}" href="{address(other)}">' for other in texts
    )
    features = "\n".join(
        f'<div class="card"><h3>{words[f"f{n}"]}</h3><p>{words[f"f{n}t"]}</p></div>' for n in range(1, FEATURES + 1)
    )
    questions = "\n".join(
        f'<dt>{words[f"q{n}"]}</dt><dd>{words[f"a{n}"]}</dd>' for n in range(1, QUESTIONS + 1)
    )
    locales = "\n".join(
        f'<meta property="og:locale:alternate" content="{LOCALES[other]}">' for other in texts if other != code
    )
    about = json.dumps(
        {
            "@context": "https://schema.org",
            "@type": "SoftwareApplication",
            "name": "PM Light",
            "description": texts[code]["description"],
            "url": address(code),
            "inLanguage": tag(code),
            "applicationCategory": "CommunicationApplication",
            "operatingSystem": "macOS, Windows 10, Windows 11, Linux",
            "license": "https://www.gnu.org/licenses/agpl-3.0.html",
            "downloadUrl": f"{CODE}/releases",
            "isAccessibleForFree": True,
            "offers": {"@type": "Offer", "price": "0", "priceCurrency": "EUR"},
            "author": {"@type": "Person", "name": "Yaroslav Koval", "url": "https://github.com/koval01"},
        },
        ensure_ascii=False,
    ).replace("<", "\\u003c")
    return f"""<!DOCTYPE html>
<html lang="{tag(code)}">
<head>
{head(words["title"])}
<meta name="description" content="{words["description"]}">
<link rel="canonical" href="{address(code)}">
{alternates}
<link rel="alternate" hreflang="x-default" href="{HOME}">
<meta property="og:type" content="website">
<meta property="og:site_name" content="PM Light">
<meta property="og:locale" content="{LOCALES[code]}">
{locales}
<meta property="og:title" content="{words["title"]}">
<meta property="og:description" content="{words["description"]}">
<meta property="og:url" content="{address(code)}">
<meta property="og:image" content="{HOME}preview.png">
<meta property="og:image:width" content="1280">
<meta property="og:image:height" content="640">
<meta property="og:image:alt" content="{words["shot"]}">
<meta name="twitter:card" content="summary_large_image">
<script type="application/ld+json">{about}</script>
</head>
<body>
{brand(code)}
<main>
<h1>{words["tagline"]}</h1>
<p class="lead">{words["lead"]}</p>
<p class="unofficial">{words["unofficial"]}</p>
<div class="buttons"><a class="button strong" href="{CODE}/releases">{words["download"]}</a><a class="button" href="{CODE}">{words["source"]}</a></div>
<div class="hero">{picture(code, words, "reading", eager=True)}</div>
<h2>{words["story"]}</h2>
<div class="story">
{story(code, words)}
</div>
<h2>{words["features"]}</h2>
<div class="grid">
{features}
</div>
<h2>{words["get"]}</h2>
<p>{words["gett"]}</p>
<p>{words["unsigned"]}</p>
<p><a class="button strong" href="{CODE}/releases">{words["download"]}</a> <a class="button" href="{CODE}#downloads">README</a></p>
<p><a href="{CODE}#code-signing-policy">{words["signing"]}</a></p>
<h2>{words["faq"]}</h2>
<dl>
{questions}
</dl>
</main>
{foot(code, texts)}
</body>
</html>
"""


def privacy(code, texts):
    """The privacy policy, which says of the app what docs/NETWORK.md and docs/SECURITY.md say."""
    words = {key: html.escape(text) for key, text in texts[code].items()}
    alternates = "\n".join(
        f'<link rel="alternate" hreflang="{tag(other)}" href="{address(other)}privacy/">' for other in texts
    )
    parts = "\n".join(
        f'<h2>{words[key]}</h2>\n<p>{words[key + "t"]}</p>'
        + "".join(f'\n<p><a href="{link}">{link.removeprefix("https://")}</a></p>' for link in links)
        for key, links in PRIVACY
    )
    return f"""<!DOCTYPE html>
<html lang="{tag(code)}">
<head>
{head(words["ptitle"])}
<meta name="description" content="{words["pdescription"]}">
<link rel="canonical" href="{address(code)}privacy/">
{alternates}
<link rel="alternate" hreflang="x-default" href="{HOME}privacy/">
</head>
<body>
{brand(code)}
<main class="policy">
<h1>{words["ptitle"]}</h1>
<p class="lead">{words["plead"]}</p>
<p class="unofficial">{words["unofficial"]}</p>
{parts}
</main>
{foot(code, texts, "privacy/")}
</body>
</html>
"""


def lost(code, texts):
    """A page that does not exist, in the language of the folder it was asked for. Kept out of search."""
    words = {key: html.escape(text) for key, text in texts[code].items()}
    return f"""<!DOCTYPE html>
<html lang="{tag(code)}">
<head>
{head(words["lost"])}
<meta name="robots" content="noindex">
</head>
<body>
{brand(code)}
<main>
<h1>{words["lost"]}</h1>
<p><a class="button strong" href="{address(code)}">{words["home"]}</a></p>
</main>
{foot(code, texts)}
</body>
</html>
"""


def robots():
    return f"User-agent: *\nAllow: /\n\nSitemap: {HOME}sitemap.xml\n"


def headers():
    """Cloudflare Pages' `_headers`: the policy, with framing forbidden, for every page, and the project's own
    *.pages.dev address kept out of search, so that only the domain is found."""
    return f"""/*
  Content-Security-Policy: {POLICY}; frame-ancestors 'none'
  X-Content-Type-Options: nosniff
  Referrer-Policy: no-referrer
  Permissions-Policy: camera=(), microphone=(), geolocation=()
  Cross-Origin-Opener-Policy: same-origin

https://:project.pages.dev/*
  X-Robots-Tag: noindex
"""


def sitemap(texts):
    entries = ""
    for place in ("", "privacy/"):
        links = "".join(
            f'<xhtml:link rel="alternate" hreflang="{tag(code)}" href="{address(code)}{place}"/>' for code in texts
        )
        entries += "".join(f"<url><loc>{address(code)}{place}</loc>{links}</url>\n" for code in texts)
    return (
        '<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" '
        f'xmlns:xhtml="http://www.w3.org/1999/xhtml">\n{entries}</urlset>\n'
    )


def main():
    texts = languages()
    found = problems(texts)
    if found:
        sys.exit("\n".join(found))
    if "--check" in sys.argv[1:]:
        return
    shutil.rmtree(OUT, ignore_errors=True)
    for code in texts:
        folder = OUT if code == "en" else OUT / code
        (folder / "privacy").mkdir(parents=True, exist_ok=True)
        (folder / "privacy/index.html").write_text(privacy(code, texts), encoding="utf-8")
        (folder / "index.html").write_text(page(code, texts), encoding="utf-8")
        (folder / "404.html").write_text(lost(code, texts), encoding="utf-8")
    (OUT / "sitemap.xml").write_text(sitemap(texts), encoding="utf-8")
    (OUT / "robots.txt").write_text(robots(), encoding="utf-8")
    (OUT / "_headers").write_text(headers(), encoding="utf-8")
    for source, name in (
        ("site/style.css", "style.css"),
        ("app/ui/logo/source/logo.svg", "logo.svg"),
        ("docs/social/preview.png", "preview.png"),
    ):
        shutil.copy(ROOT / source, OUT / name)
    shutil.copytree(ROOT / "site/shots", OUT / "shots")
    print(f"{len(texts)} languages in {OUT}")


if __name__ == "__main__":
    main()
