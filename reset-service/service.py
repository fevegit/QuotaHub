"""Read official RSS/Atom feeds and deliver reviewed reset candidates via ntfy."""
import argparse
import json
import os
import sqlite3
import time
import urllib.request
import xml.etree.ElementTree as ET
from classifier import classify, event_key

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
        key = event_key(provider, url, title) + ":" + kind
        if db.execute("SELECT 1 FROM sent WHERE id=?", (key,)).fetchone():
            continue
        send(provider, kind, title, url)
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
        request = urllib.request.Request(
            config.get("ntfy_server", "https://ntfy.sh").rstrip("/") + "/" + topic,
            data=(kind + ": " + title + "\n" + url).encode(),
            headers={"Content-Type": "text/plain; charset=utf-8"})
        with urllib.request.urlopen(request, timeout=20) as response:
            response.read()
    while True:
        for feed in config["feeds"]:
            if not feed.get("enabled", False):
                continue
            try:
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
        time.sleep(max(60, config.get("interval_seconds", 300)))

if __name__ == "__main__":
    main()
