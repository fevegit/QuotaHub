import datetime
import email.header
import unittest
from service import mobile_message

class MobileTests(unittest.TestCase):
    def test_pending_and_confirmed(self):
        body, headers = mobile_message("openai", "announced", "Reset scheduled", "https://openai.com/")
        self.assertIn("Fecha pendiente".encode(), body)
        heading = str(email.header.make_header(email.header.decode_header(headers["Title"])))
        self.assertEqual("Codex · Possible reset", heading)
        self.assertIn("view,", headers["X-Actions"])
        _, headers = mobile_message("anthropic", "announced", "Reset 2030-07-01T12:00:00+00:00", "https://www.anthropic.com/", "Europe/Madrid")
        heading = str(email.header.make_header(email.header.decode_header(headers["Title"])))
        self.assertEqual("Claude · Possible reset", heading)

    def test_public_application_is_distinct_from_announcement(self):
        _, headers = mobile_message("openai", "applied", "Reset restored", "https://openai.com/")
        self.assertEqual("Codex · Reset applied", str(email.header.make_header(email.header.decode_header(headers["Title"]))))
        _, headers = mobile_message("anthropic", "applied", "Reset restored", "https://www.anthropic.com/")
        self.assertEqual("Claude · Reset applied", str(email.header.make_header(email.header.decode_header(headers["Title"]))))

    def test_message_is_compact_and_keeps_source_as_action(self):
        body, headers = mobile_message("anthropic", "announced", "Reset scheduled", "https://www.anthropic.com/")
        self.assertEqual(len(body.splitlines()), 2)
        self.assertNotIn(b"https://", body)
        self.assertIn("claude.png", headers["X-Icon"])

if __name__ == "__main__":
    unittest.main()
