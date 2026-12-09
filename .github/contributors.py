# SPDX-License-Identifier: MIT
# Draw docs/contributors.svg from the GitHub contributors API.
import base64
import json
import os
import urllib.request
from xml.sax.saxutils import escape

REPO = os.environ["GITHUB_REPOSITORY"]
CARD, PER_ROW, AV = 132, 6, 56
FONT = "font-family=\"'JetBrains Mono','IBM Plex Mono',ui-monospace,Menlo,Consolas,monospace\""


def get(url, accept="application/vnd.github+json"):
	req = urllib.request.Request(url, headers={"Accept": accept, "User-Agent": "freya-contributors"})
	if os.environ.get("GITHUB_TOKEN") and "api.github.com" in url:
		req.add_header("Authorization", "Bearer " + os.environ["GITHUB_TOKEN"])
	with urllib.request.urlopen(req) as r:
		return r.read(), r.headers.get_content_type()


def avatar(url):
	# camo strips external images from an SVG, so the avatar is inlined
	raw, mime = get(url + "&s=112", "image/*")
	return f"data:{mime};base64,{base64.b64encode(raw).decode()}"


def card(i, u, top):
	x = (i % PER_ROW) * CARD + CARD / 2
	y = (i // PER_ROW) * 150 + 20
	share = u["contributions"] / top
	return (f'<a href="{escape(u["html_url"])}"><clipPath id="c{i}"><circle cx="{x}" cy="{y + AV / 2}" r="{AV / 2}"/></clipPath>'
		f'<image href="{avatar(u["avatar_url"])}" x="{x - AV / 2}" y="{y}" width="{AV}" height="{AV}" clip-path="url(#c{i})"/>'
		f'<circle cx="{x}" cy="{y + AV / 2}" r="{AV / 2}" fill="none" stroke="#000" stroke-opacity=".15"/>'
		f'<text x="{x}" y="{y + AV + 22}" font-size="12.5" font-weight="700" text-anchor="middle" {FONT}>{escape(u["login"])}</text>'
		f'<text x="{x}" y="{y + AV + 40}" font-size="11" fill="#555" text-anchor="middle" {FONT}>{u["contributions"]} commits</text>'
		f'<rect x="{x - 40}" y="{y + AV + 50}" width="80" height="3" rx="1.5" fill="#000" fill-opacity=".1"/>'
		f'<rect x="{x - 40}" y="{y + AV + 50}" width="{80 * share:.1f}" height="3" rx="1.5" fill="#000"/></a>')


users = [u for u in json.loads(get(f"https://api.github.com/repos/{REPO}/contributors?per_page=100")[0]) if u["type"] == "User"]
top = max(u["contributions"] for u in users)
w = min(len(users), PER_ROW) * CARD
h = ((len(users) - 1) // PER_ROW + 1) * 150
body = "".join(card(i, u, top) for i, u in enumerate(users))
svg = (f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">'
	f'<rect width="{w}" height="{h}" fill="#fff"/>{body}</svg>')
open("docs/contributors.svg", "w", encoding="utf-8", newline="\n").write(svg)
