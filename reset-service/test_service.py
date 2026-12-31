import sqlite3
import unittest
from service import process

class TestService(unittest.TestCase):
    def test_delivery_and_dedup(self):
        db = sqlite3.connect(":memory:")
        db.execute("CREATE TABLE sent (id TEXT PRIMARY KEY)")
        data = b"<rss><channel><item><title>Codex</title><link>https://openai.com/news/test</link><description>Global usage limits will reset</description></item></channel></rss>"
        sent = []
        process("openai", data, db, lambda *args: sent.append(args))
        process("openai", data, db, lambda *args: sent.append(args))
        self.assertEqual(len(sent), 1)
        db.close()

if __name__ == "__main__":
    unittest.main()
