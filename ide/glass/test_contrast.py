from colorsys import rgb_to_hls
import json
from pathlib import Path
import subprocess
import sys
import unittest

import numpy as np


class ContrastTest(unittest.TestCase):
    def test_composite_before_linearizing_and_keep_text_opaque(self):
        from contrast import background_luminance, luminance, ratio

        wallpaper = np.array([[[0, 0, 0], [255, 255, 255]]], dtype=np.uint8)
        background = background_luminance('#ffffff', wallpaper, 0.60)
        np.testing.assert_allclose(background, [[0.3185467781, 1.0]])
        np.testing.assert_allclose(ratio(luminance('#000000'), background),
                                   [[7.370935562, 21.0]])
        np.testing.assert_allclose(ratio(luminance('#ffffff'), background),
                                   [[2.849027756, 1.0]])

    def test_cli_assesses_the_real_themes_and_four_local_wallpapers(self):
        from contrast import luminance, rgb

        folder = Path(__file__).resolve().parent
        result = subprocess.run([sys.executable, '-B', 'contrast.py'], cwd=folder,
                                capture_output=True, text=True, check=True)
        data = json.loads(result.stdout)
        self.assertEqual(data['alpha'], 0.60)
        self.assertEqual(set(data['themes']), {'Paper', 'Midnight'})
        for name, theme in data['themes'].items():
            source = json.loads((folder.parent / 'themes' /
                                 f'field-notes-{name.lower()}.json').read_text())
            colors = {source['colors']['editor.foreground'],
                      *source['semanticTokenColors'].values(),
                      *(rule['settings']['foreground'] for rule in source['tokenColors'])}
            self.assertEqual(set(theme['palette']), colors)
            self.assertEqual(len(set(theme['palette'].values())), len(colors))
            neutral = {source['colors']['editor.foreground'],
                       source['semanticTokenColors']['comment']}
            hues = []
            for original, proposed in theme['palette'].items():
                self.assertRegex(proposed, r'^#[0-9a-f]{6}$')
                if name == 'Paper':
                    self.assertLess(luminance(proposed), luminance(original))
                else:
                    self.assertGreater(luminance(proposed), luminance(original))
                if original not in neutral:
                    hues.append(rgb_to_hls(*rgb(proposed))[0] * 360)
            hues.sort()
            for left, right in zip(hues, hues[1:] + [hues[0] + 360]):
                self.assertGreaterEqual(right - left, 15)
            self.assertEqual(set(theme['wallpapers']),
                             {'01-Tidal-Lines.png', '02-Volcanic-Haze.png',
                              '03-Ephemeris.png', '04-Ginkgo.png'})
            for stats in theme['wallpapers'].values():
                self.assertIn('solid_original', stats)
                for metric in ('min', 'p05'):
                    self.assertGreater(stats['glass_candidate'][metric],
                                       stats['glass_original'][metric])
                # Floor for these wallpapers only, not for arbitrary windows.
                self.assertGreaterEqual(stats['glass_candidate']['min'],
                                        5.0 if name == 'Paper' else 4.5)
                self.assertGreaterEqual(stats['glass_candidate']['p05'],
                                        stats['glass_candidate']['min'])


if __name__ == '__main__':
    unittest.main()
