import unittest
from classifier import classify, revision_key
from service import process
import sqlite3

class Lifecycle(unittest.TestCase):
    def test_revisions(self):
        for provider, product, url in [('openai','Codex','https://openai.com/a'),('anthropic','Claude','https://www.anthropic.com/a')]:
            title = product + ' global usage limits will reset'
            self.assertEqual(classify(provider,url,title,''),'announced')
            keys = [revision_key(provider,url,'announced',title,b)[0] for b in ['', '2030-01-01T12:00:00Z', '2030-01-01T13:00:00Z']]
            self.assertEqual(len(set(keys)),3)
            self.assertEqual(keys[1],revision_key(provider,url,'announced',title,'2030-01-01T13:00:00+01:00')[0])
            db=sqlite3.connect(':memory:');db.execute('create table sent(id text primary key)');out=[]
            for body in ['', '2030-01-01T12:00:00Z', '2030-01-01T12:00:00Z', '2030-01-01T13:00:00Z']:
                rss=f'<rss><item><title>{title}</title><link>{url}</link><description>{body}</description></item></rss>'.encode()
                process(provider,rss,db,lambda *a:out.append(a))
            self.assertEqual(len(out),3)
            applied=product+' global usage limits have been reset'
            self.assertEqual(classify(provider,url,applied,''),'applied')
            self.assertEqual(classify(provider,url,product+' weekly usage limits reset',''),'ordinary')
