import json, unittest, hashlib
from pathlib import Path

class Isolation(unittest.TestCase):
 def test_only_main_is_modified(self):
  import os
  src=Path('/usr/share/vscodium/resources/app');dst=Path(os.environ['GLASS_ROOT'])/'resources/app'
  self.assertTrue((dst/'out/mainImpl.js').is_file(), 'missing Glass build')
  for f in ['product.json','package.json']+['out/'+k for k in json.loads((src/'product.json').read_text())['checksums']]:
   self.assertEqual((src/f).read_bytes(),(dst/f).read_bytes(),f)
  s=(dst/'out/mainImpl.js').read_text();self.assertIn('field-notes-local-field-notes-glass',s)
  for flag in ['sandbox:!0','webSecurity:!1','nodeIntegration:!0','--no-sandbox','disable-web-security']:
   self.assertEqual(s.count(flag),(src/'out/mainImpl.js').read_text().count(flag))
 def test_theme_pairs(self):
  import os
  f=Path(os.environ['GLASS_EXT'])/'field-notes-local.field-notes-glass-1.0.0'
  self.assertTrue((f/'package.json').exists(),'missing Glass extension')
  d=json.loads((f/'package.json').read_text())['contributes'];self.assertEqual(len(d['themes']),2)
  for item in d['themes']:
   data=json.loads((f/item['path']).read_text());self.assertTrue(item['label'].endswith(' Glass'));self.assertTrue(data['semanticHighlighting'])
   self.assertTrue(all(len(s)==7 for s in data['semanticTokenColors'].values()))
if __name__=='__main__':unittest.main()
