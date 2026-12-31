"""Read official RSS/Atom feeds and deliver reviewed reset candidates via ntfy."""
import argparse
import datetime
import email.header
import re
from zoneinfo import ZoneInfo, ZoneInfoNotFoundError
import json
import os
import sqlite3
import time
import urllib.request
import xml.etree.ElementTree as ET
from classifier import classify, event_key, revision_key
from mirror import TOPIC, candidates
import sysnote

def mobile_message(provider, kind, title, url, timezone_name=None):
    brand = 'Codex' if provider == 'openai' else 'Claude'
    state = ('Reset aplicado' if 'applied' in kind else 'Horario modificado' if 'changed' in kind else
             'Reset confirmado' if 'announced' in kind and re.search(r'\d{4}-\d{2}-\d{2}T', title) else
             'Anuncio de fuente secundaria' if 'reported' in kind or 'lead' in kind else 'Reset anunciado')
    _, times = revision_key(provider, url, kind, title, '')
    detail = 'Fecha pendiente de confirmación'
    if times:
        instant = datetime.datetime.fromisoformat(times[0])
        try:
            local = instant.astimezone(ZoneInfo(timezone_name)) if timezone_name else instant.astimezone()
        except ZoneInfoNotFoundError:
            local = instant.astimezone()
        detail = local.strftime('%d/%m/%Y · %H:%M')
        minutes = int((instant - datetime.datetime.now(datetime.timezone.utc)).total_seconds() // 60)
        if minutes > 0:
            detail += f'\nTiempo restante {minutes//60} h {minutes%60} min'
    heading = f'{brand} · {state}'
    icon = 'openai' if provider == 'openai' else 'claude'
    headers = {'Content-Type': 'text/plain; charset=utf-8',
               'Title': email.header.Header(heading, 'utf-8').encode(),
               'X-Icon': 'https://raw.githubusercontent.com/fevegit/QuotaHub/e03827e38b0c74acefc7f8d0fddd6ac46d8a8806/res/reset-' + icon + '.png'}
    if url.startswith('https://'):
        headers['X-Actions'] = 'view, Ver anuncio, ' + url
        headers['X-Click'] = url
    # Keep the original message and ISO timestamp for the Windows client.
    body = f'{title.removeprefix(kind + chr(58)).strip()}\n{detail}\n{url}'
    return body.encode(), headers

def entries(data):
    root = ET.fromstring(data)
    for item in root.iter():
        if item.tag.split("}")[-1] not in ("item", "entry"):
            continue
        fields = {}
        for child in item:
            name = child.tag.split("}")[-1]
            if name == "link":
                if child.get("rel", "alternate") == "alternate":
                    fields["link"] = child.get("href") or child.text or ""
            else:
                fields[name] = "".join(child.itertext())
        yield fields

def process(provider, data, db, send):
    for item in entries(data):
        url = item.get("link", "")
        title = item.get("title", "")
        body = item.get("description", "") or item.get("summary", "") or item.get("content", "")
        kind = classify(provider, url, title, body)
        if kind not in ("announced", "applied"):
            continue
        key, times = revision_key(provider, url, kind, title, body)
        if db.execute("SELECT 1 FROM sent WHERE id=?", (key,)).fetchone() or (not times and db.execute("SELECT 1 FROM sent WHERE id=?", (event_key(provider, url, title) + ":" + kind,)).fetchone()):
            continue
        send(provider, kind, title + ((" " + " ".join(times)) if times else ""), url)
        db.execute("INSERT OR IGNORE INTO sent VALUES (?)", (key,))
        db.commit()

def forum_entries(url, trusted_ids):
    # Discourse category topics are only candidates. Verify the first post author.
    import re
    if not re.fullmatch(r"https://community\.openai\.com/c/codex/37\.json", url):
        raise ValueError("Unsupported forum")
    def fetch_json(address):
        with urllib.request.urlopen(address, timeout=20) as response:
            data = response.read(2_000_001)
        if len(data) > 2_000_000:
            raise ValueError("Response too large")
        return json.loads(data)
    listing = fetch_json(url)
    for topic in listing.get("topic_list", {}).get("topics", [])[:20]:
        ident = topic.get("id")
        if not isinstance(ident, int):
            continue
        post = fetch_json(f"https://community.openai.com/t/{ident}.json").get("post_stream", {}).get("posts", [])
        if not post or post[0].get("user_id") not in trusted_ids:
            continue
        title = topic.get("title", "")
        from xml.sax.saxutils import escape
        yield ("<rss><channel><item><title>" + escape(title) + "</title><link>" +
               f"https://community.openai.com/t/{ident}" + "</link><description>" +
               escape(post[0].get("cooked", "")) + "</description></item></channel></rss>").encode()

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("config")
    args = parser.parse_args()
    with open(args.config, encoding="utf-8") as f:
        config = json.load(f)
    db = sqlite3.connect(config.get("database", "reset-alerts.sqlite"))
    db.execute("CREATE TABLE IF NOT EXISTS sent (id TEXT PRIMARY KEY)")
    def send(provider, kind, title, url):
        topic = config["ntfy_topics"].get(provider)
        if not topic:
            raise ValueError("Missing ntfy topic")
        body, headers = mobile_message(provider, kind, title, url, config.get('timezone'))
        request = urllib.request.Request(
            config.get("ntfy_server", "https://ntfy.sh").rstrip("/") + "/" + topic,
            data=body, headers=headers)
        with urllib.request.urlopen(request, timeout=20) as response:
            response.read()
    next_due = {}
    def heartbeat():
        topic = config.get("heartbeat_topic")
        if not topic:
            return
        req = urllib.request.Request(config.get("ntfy_server", "https://ntfy.sh").rstrip("/") + "/" + topic,
                                     data=b"QuotaHub service online")
        try:
            with urllib.request.urlopen(req, timeout=15):
                pass
        except Exception as error:
            print("Heartbeat failed:", type(error).__name__, flush=True)

    while True:
        if time.monotonic() >= next_due.get("heartbeat", 0):
            heartbeat()
            next_due["heartbeat"] = time.monotonic() + 300
        for index, feed in enumerate(config["feeds"]):
            if time.monotonic() < next_due.get(index, 0):
                continue
            if not feed.get("enabled", False):
                continue
            next_due[index] = time.monotonic() + max(60, feed.get("interval_seconds", config.get("interval_seconds", 300)))
            try:
                if feed.get("kind") == "mirror":
                    if feed["url"] != TOPIC:
                        raise ValueError("Unsupported mirror")
                    with urllib.request.urlopen(TOPIC, timeout=20) as response:
                        raw = response.read(2_000_001)
                    if len(raw) > 2_000_000:
                        raise ValueError("Response too large")
                    urls = candidates(json.loads(raw))
                    initialized = db.execute("SELECT 1 FROM sent WHERE id='mirror:initialized'").fetchone()
                    for url in urls:
                        key = "mirror:" + url
                        if initialized and not db.execute("SELECT 1 FROM sent WHERE id=?", (key,)).fetchone():
                            send("openai", "community lead - verify original", "Codex reset reference", url)
                        db.execute("INSERT OR IGNORE INTO sent VALUES (?)", (key,))
                        db.commit()
                    db.execute("INSERT OR IGNORE INTO sent VALUES ('mirror:initialized')")
                    db.commit()
                    continue
                if feed.get("kind") == "discourse":
                    for data in forum_entries(feed["url"], set(feed.get("trusted_author_ids", []))):
                        process(feed["provider"], data, db, send)
                    continue
                request = urllib.request.Request(feed["url"], headers={"User-Agent": "QuotaHub-ResetAlerts/1"})
                with urllib.request.urlopen(request, timeout=20) as response:
                    data = response.read(2_000_001)
                if len(data) > 2_000_000:
                    raise ValueError("Feed too large")
                process(feed["provider"], data, db, send)
            except Exception as error:
                print("Feed failed:", type(error).__name__, flush=True)
        if time.monotonic() >= next_due.get('sysnote', 0):
            next_due['sysnote'] = time.monotonic() + 300
            try:
                for kind, title, url in sysnote.discover(sysnote.fetch(sysnote.FEED)):
                    import hashlib
                    key = 'mirror:' + url
                    revision = 'sysnote:' + url + ':' + hashlib.sha256((kind + title).encode()).hexdigest()
                    previous = db.execute('SELECT 1 FROM sent WHERE id LIKE ?', ('sysnote:' + url + ':%',)).fetchone()
                    known = db.execute('SELECT 1 FROM sent WHERE id=?', (key,)).fetchone()
                    if not db.execute('SELECT 1 FROM sent WHERE id=?', (revision,)).fetchone():
                        if previous or not known:
                            send('openai', kind, title, url)
                        db.execute('INSERT OR IGNORE INTO sent VALUES (?)', (revision,))
                        db.execute('INSERT OR IGNORE INTO sent VALUES (?)', (key,))
                        db.commit()
            except Exception as error:
                print('Sysnote failed:', type(error).__name__, flush=True)
        time.sleep(60)

if __name__ == "__main__":
    main()
