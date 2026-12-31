import datetime
import email.header
import unittest
from service import mobile_message

class MobileTests(unittest.TestCase):
    def test_pending_and_confirmed(self):
        body, headers = mobile_message("openai", "announced", "Reset scheduled", "https://openai.com/")
        self.assertIn("Fecha pendiente".encode(), body)
        self.assertIn("Codex", str(email.header.make_header(email.header.decode_header(headers["Title"]))))
        self.assertIn("view,", headers["X-Actions"])
        _, headers = mobile_message("anthropic", "announced", "Reset 2030-07-01T12:00:00+00:00", "https://www.anthropic.com/", "Europe/Madrid")
        self.assertIn("confirmado", str(email.header.make_header(email.header.decode_header(headers["Title"]))))

if __name__ == "__main__":
    unittest.main()
