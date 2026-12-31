"""Conservative classification of official quota announcements."""
import hashlib
import re
from urllib.parse import urlparse

HOSTS = {"openai": {"openai.com", "www.openai.com", "developers.openai.com", "help.openai.com", "status.openai.com", "community.openai.com"},
         "anthropic": {"anthropic.com", "www.anthropic.com", "support.anthropic.com", "support.claude.com", "status.claude.com"}}

def classify(provider, url, title, body):
    parsed = urlparse(url)
    if parsed.scheme != "https" or parsed.hostname not in HOSTS.get(provider, set()) or parsed.username:
        return "unverified"
    text = (title + " " + body).lower()
    product = r"\bcodex\b" if provider == "openai" else r"\bclaude(?: code)?\b"
    if not re.search(product, text) or not re.search(r"\b(reset|resets|resetting|refresh|refreshed)\b", text):
        return "unrelated"
    if re.search(r"\b(rumou?r|might|could|unconfirmed|not planning|no plans)\b", text):
        return "rumor"
    if re.search(r"\b(weekly|daily|five.hour|5.hour|regular)\b", text) and not re.search(r"\b(extraordinary|one.time|global|promotional|additional)\b", text):
        return "ordinary"
    if not re.search(r"\b(quota|usage limits?|rate limits?|allowance)\b", text):
        return "review"
    if not re.search(r"\b(extraordinary|one.time|global|promotional|additional|everyone|all users)\b", text):
        return "review"
    if re.search(r"\b(will reset|will be reset|will refresh|scheduled for)\b", text):
        return "announced"
    if re.search(r"\b(have reset|has reset|was reset|were reset|have been reset|has been reset)\b", text):
        return "applied"
    return "review"

def event_key(provider, url, title):
    value = f"{provider}\n{url.split('#')[0]}\n{' '.join(title.lower().split())}"
    return hashlib.sha256(value.encode()).hexdigest()
