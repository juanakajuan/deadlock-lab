"""Refresh the bundled artwork with Python 3 and Pillow. Run from the project root."""

from concurrent.futures import ThreadPoolExecutor
from io import BytesIO
from pathlib import Path
from tempfile import TemporaryDirectory
from urllib.error import HTTPError
from urllib.request import Request, urlopen
import json
import sys
from math import cos, sin, pi
from PIL import Image, ImageOps, ImageDraw

ASSETS = Path("assets")
API = "https://api.deadlock-api.com/v1/assets/"
CDN = "https://assets-bucket.deadlock-api.com/assets-api-res/images/"


def fetch(url):
    with urlopen(Request(url, headers={"User-Agent": "DeadlockLab/0.1"}), timeout=30) as response:
        return response.read()


def picture(url):
    return Image.open(BytesIO(fetch(url))).convert("RGBA")


def backdrop():
    image = picture(CDN + "main_menu/bg_city.webp")
    city = ImageOps.fit(image, (1370, 420))
    canvas = ImageOps.colorize(city.convert("L"), "#10100f", "#646059").convert("RGBA")
    draw = ImageDraw.Draw(canvas, "RGBA")
    gold = (196, 172, 124)
    x, y = 1030, 237
    for radius, weight in [(212, 2), (225, 4), (232, 2), (261, 1)]:
        draw.ellipse((x - radius, y - radius, x + radius, y + radius), outline=gold, width=weight)
    for i in range(120):
        theta = i * pi / 60
        def point(radius):
            return x + radius * sin(theta), y + radius * cos(theta)
        draw.line([point(231), point(255 if i % 5 == 0 else 240)], fill=gold, width=2)
        if i % 10 == 0:
            draw.line([point(0), point(212)], fill=gold, width=3)
    canvas = Image.blend(Image.new("RGBA", canvas.size, "#1c1c1c"), canvas, .68)
    fade = Image.new("L", (canvas.width, 1))
    fade.putdata([min(255, int((i / 795)**1.6 * 255)) for i in range(canvas.width)])
    canvas.putalpha(fade.resize(canvas.size))
    canvas.save(ROOT / "city.webp", quality=93)


def hero(data):
    art = data["images"]
    card = picture(art["icon_hero_card_webp"])
    card.save(ROOT / f'{data["id"]}.webp', quality=95)
    small = picture(art["icon_image_small_webp"])
    small.save(ROOT / f'{data["id"]}-small.webp', quality=95)


def item_icon(item):
    for field in ("shop_image_webp", "shop_image", "image_webp", "image"):
        url = item.get(field)
        if not url:
            continue
        if not url.startswith(CDN):
            raise ValueError(f"Unexpected item icon URL for {item['name']}")
        try:
            image = picture(url)
        except HTTPError as error:
            if error.code != 404:
                raise
            continue
        image.thumbnail((200, 200), Image.Resampling.LANCZOS)
        image.save(ROOT / "items" / f"{item['id']}.webp", quality=92)
        return
    raise ValueError(f"No icon for {item['name']}")


def shop_snapshot(items):
    fields = ("type", "id", "name", "cost", "class_name", "item_slot_type", "item_tier",
              "shopable", "disabled", "description", "tooltip_sections", "component_items")
    shop = []
    for item in items:
        if not item.get("shopable"):
            continue
        row = {key: item[key] for key in fields if key in item}
        row["properties"] = {
            key: {k: prop[k] for k in ("value", "prefix", "postfix", "label") if k in prop}
            for key, prop in item["properties"].items() if prop.get("label")
        }
        shop.append(row)
    return json.dumps(shop, ensure_ascii=False, separators=(",", ":"))


def rank_icon(entry):
    tier, subrank, url = entry
    image = picture(url)
    bbox = image.getbbox()
    if bbox:
        image = image.crop(bbox)
    image.thumbnail((128, 128), Image.Resampling.LANCZOS)
    image.save(ROOT / "ranks" / f"{tier * 10 + subrank}.webp", quality=90)


def download_ranks():
    ranks = json.loads(fetch(API + "ranks"))
    metadata = {
        str(r["tier"]): {"name": r["name"], "color": r["color"]}
        for r in ranks
        if r.get("tier", 0) > 0
    }
    (ROOT / "ranks.json").write_text(json.dumps(metadata, indent=2, ensure_ascii=False) + "\n")
    (ROOT / "ranks").mkdir()
    tasks = []
    for r in ranks:
        tier = r.get("tier", 0)
        if tier <= 0:
            continue
        images = r.get("images", {})
        for subrank in range(1, 7):
            url = images.get(f"small_subrank{subrank}_webp") or images.get(f"subrank{subrank}_webp")
            if url:
                tasks.append((tier, subrank, url))
    with ThreadPoolExecutor(max_workers=8) as pool:
        list(pool.map(rank_icon, tasks))


def download_fonts():
    fonts = json.loads(fetch(API + "fonts"))
    for file in [
        "reaver-bold.otf",
        "radiance-regular.otf",
        "radiance-semibold.otf",
        "jost-regular.ttf",
        "jost-medium.ttf",
        "jost-semibold.ttf",
        "jost-bold.ttf",
    ]:
        (ROOT / file).write_bytes(fetch(fonts[file]))


def download():
    items = [i for i in json.loads(fetch(API + "items"))
             if i["type"] == "upgrade" and not i["name"].startswith("upgrade_")]
    upgrades = {i["id"]: {"name": i["name"], "cost": i["cost"], "kind": i["item_slot_type"]}
                for i in items}
    (ROOT / "upgrades.json").write_text(json.dumps(upgrades, indent=2, ensure_ascii=False) + "\n")
    (ROOT / "shop.json").write_text(shop_snapshot(items))
    (ROOT / "items").mkdir()
    roster = [h for h in json.loads(fetch(API + "heroes")) if h["player_selectable"] or not h["in_development"]]
    with ThreadPoolExecutor(max_workers=8) as pool:
        list(pool.map(hero, roster))
        list(pool.map(item_icon, items))
    names = {h["id"]: h["name"] for h in roster}
    (ROOT / "heroes.json").write_text(json.dumps(names, indent=2, ensure_ascii=False) + "\n")
    download_fonts()
    eye = picture(CDN + "main_menu/logo_icon.png")
    eye.thumbnail((144, 144), Image.Resampling.LANCZOS)
    eye.save(ROOT / "eye.png")
    for path, color, name in [
        ("hud/core/team1_icon.png", "#efb561", "amber"),
        ("hud/core/team2_icon.png", "#94c2fb", "sapphire"),
    ]:
        icon = picture(CDN + path)
        icon.thumbnail((144, 144))
        result = Image.new("RGBA", icon.size, color)
        result.putalpha(icon.getchannel("A"))
        result.save(ROOT / f"{name}.png")
    for attr in ["heart", "playerdmg", "kill", "souls"]:
        url = f"https://assets-bucket.deadlock-api.com/assets-api-res/icons/post_game/attributes/icon_{attr}.svg"
        (ROOT / f"{attr}.svg").write_bytes(fetch(url))
    backdrop()
    download_ranks()


if __name__ == "__main__":
    ASSETS.mkdir(exist_ok=True)
    with TemporaryDirectory(dir=ASSETS) as staging:
        ROOT = Path(staging)
        if "--ranks" in sys.argv[1:]:
            download_ranks()
        elif "--fonts" in sys.argv[1:]:
            download_fonts()
        else:
            download()
        for path in ROOT.rglob("*"):
            if path.is_file():
                target = ASSETS / path.relative_to(ROOT)
                target.parent.mkdir(exist_ok=True)
                path.replace(target)
