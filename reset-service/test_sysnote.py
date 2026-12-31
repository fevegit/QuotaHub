import unittest
from sysnote import discover

class DiscoveryTest(unittest.TestCase):
    def test_report_and_rumor(self):
        def feed(title):
            return f'<rss><channel><item><title>{title}</title><link>https://sysnote.net/news/test</link><pubDate>Thu, 31 Dec 2026 05:16:01 +0000</pubDate></item></channel></rss>'.encode()
        from datetime import datetime, timezone
        now = datetime(2026, 12, 31, 6, tzinfo=timezone.utc)
        get = lambda _: b'https://x.com/thsottiaux/status/123'
        self.assertEqual(len(list(discover(feed('Tibo says Codex reset is scheduled'), get, now))), 1)
        self.assertEqual(list(discover(feed('Tibo says Codex reset rumor might spread'), get, now)), [])

if __name__ == '__main__':
    unittest.main()
