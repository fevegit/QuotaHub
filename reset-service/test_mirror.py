import unittest
from mirror import candidates

class MirrorTest(unittest.TestCase):
    def test_only_linked_reset_from_expected_mirror(self):
        post = {"user_id": 52052, "cooked": '<li>Reset tomorrow <a href="https://x.com/thsottiaux/status/123">source</a></li><li>Reset <a href="https://x.com/fake/status/456">other</a></li>'}
        self.assertEqual(candidates({"post_stream":{"posts":[post]}}), ["https://x.com/thsottiaux/status/123"])
        post["user_id"] = 1
        self.assertEqual(candidates({"post_stream":{"posts":[post]}}), [])

if __name__ == "__main__":
    unittest.main()
