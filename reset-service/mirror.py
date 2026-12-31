"""Read a community-maintained mirror as leads, never as official confirmation."""
from html.parser import HTMLParser
import re

TOPIC = "https://community.openai.com/t/1403897.json"

class Links(HTMLParser):
    def __init__(self):
        super().__init__()
        self.in_item = 0
        self.text = []
        self.links = []
        self.results = []

    def handle_starttag(self, tag, attrs):
        if tag == "li":
            if not self.in_item:
                self.text, self.links = [], []
            self.in_item += 1
        if tag == "a" and self.in_item:
            url = dict(attrs).get("href", "")
            if re.fullmatch(r"https://(?:x|twitter)\.com/thsottiaux/status/[0-9]+(?:\?.*)?", url, re.I):
                self.links.append(url.split("?")[0])

    def handle_data(self, data):
        if self.in_item:
            self.text.append(data)

    def handle_endtag(self, tag):
        if tag == "li" and self.in_item:
            self.in_item -= 1
            if not self.in_item:
                text = " ".join(self.text)
                if re.search(r"\breset\b", text, re.I):
                    self.results.extend(self.links)

def candidates(data):
    posts = data.get("post_stream", {}).get("posts", [])
    if not posts or posts[0].get("user_id") != 52052:
        return []
    parser = Links()
    parser.feed(posts[0].get("cooked", ""))
    return list(dict.fromkeys(parser.results))
