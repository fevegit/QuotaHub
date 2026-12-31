"""Discover reported Codex announcements from the public Sysnote RSS feed."""
import re
import urllib.request
import xml.etree.ElementTree as ET
from datetime import datetime, timezone
from email.utils import parsedate_to_datetime
from urllib.parse import urlparse

FEED = 'https://sysnote.net/rss.xml'

def fetch(url):
    with urllib.request.urlopen(urllib.request.Request(url, headers={'User-Agent': 'QuotaHub-ResetAlerts/1'}), timeout=20) as response:
        data = response.read(2_000_001)
    if len(data) > 2_000_000:
        raise ValueError('Response too large')
    return data

def discover(data, get=fetch, now=None):
    now = now or datetime.now(timezone.utc)
    for item in ET.fromstring(data).findall('.//item'):
        title = item.findtext('title', '')
        link = item.findtext('link', '')
        if not (re.search(r"\btibo\b", title, re.I) and re.search(r"\bcodex\b", title, re.I) and re.search(r"\breset\b", title, re.I)):
            continue
        if not re.search(r'\b(scheduled|announces|announced|promises|will reset|rolled out|has reset)\b', title, re.I) or re.search(r'\b(rumou?r|might|could|not scheduled)\b', title, re.I):
            continue
        p = urlparse(link)
        if p.scheme != 'https' or p.hostname != 'sysnote.net' or not p.path.startswith('/news/'):
            continue
        try:
            published = parsedate_to_datetime(item.findtext('pubDate', ''))
            if not 0 <= (now - published).total_seconds() <= 172800:
                continue
        except (ValueError, TypeError):
            continue
        article = get(link).decode('utf-8', 'replace')
        urls = re.findall(r'https://(?:x|twitter)\.com/thsottiaux/status/\d+', article, re.I)
        if not urls:
            continue
        # A report is a lead. The linked post must be checked before claiming confirmation.
        kind = 'reported applied' if re.search(r'\b(rolled out|applied|has reset)\b', title, re.I) else 'reported announcement; date/time pending'
        yield kind, title, urls[0]
