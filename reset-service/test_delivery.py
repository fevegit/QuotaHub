import sqlite3
import unittest
from classifier import classify
from service import process

class DeliveryTests(unittest.TestCase):
    def test_scopes_and_rumors(self):
        url = "https://openai.com/news/example"
        self.assertEqual(classify("openai", url, "Codex global usage limits will reset", ""), "announced")
        self.assertEqual(classify("openai", url, "Codex global usage limits might reset", ""), "rumor")
        self.assertEqual(classify("openai", "https://evil.example/", "Codex global usage limits will reset", ""), "unverified")
        self.assertEqual(classify("openai", url, "Codex weekly usage limits reset", ""), "ordinary")

    def test_retry_after_delivery_failure(self):
        db = sqlite3.connect(":memory:")
        db.execute("CREATE TABLE sent (id TEXT PRIMARY KEY)")
        data = b"<rss><channel><item><title>Codex global usage limits will reset</title><link>https://openai.com/news/example</link></item></channel></rss>"
        def fail(*args):
            raise OSError("offline")
        with self.assertRaises(OSError):
            process("openai", data, db, fail)
        delivered = []
        process("openai", data, db, lambda *args: delivered.append(args))
        process("openai", data, db, lambda *args: delivered.append(args))
        self.assertEqual(len(delivered), 1)
        db.close()

if __name__ == "__main__":
    unittest.main()
