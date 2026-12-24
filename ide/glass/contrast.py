#!/usr/bin/python3
"""Offline estimates for opaque editor text over a translucent editor background."""

import json
from pathlib import Path

import numpy as np
from PIL import Image, ImageFilter


ALPHA = 0.60
TINT = {'Paper':'#faf8ef','Midnight':'#06100d'}
BLUR_PX = 24
SAMPLE_STRIDE = 4
WALLPAPERS = ('01-Tidal-Lines.png', '02-Volcanic-Haze.png',
              '03-Ephemeris.png', '04-Ginkgo.png')
# Keep the warm/cool accents distinct rather than converging on black or white.
PALETTES = {
    'Paper': {
        '#202e29': '#101b16', '#4e5b51': '#2b362e', '#933b25': '#62200f',
        '#305834': '#19391f', '#774a10': '#4c2e00', '#264e70': '#153654',
        '#714567': '#4b2640', '#215956': '#063936', '#9b321f': '#621431',
    },
    'Midnight': {
        '#eeeada': '#fff9e8', '#a9bbaa': '#edf3ee', '#f3a184': '#ffede0',
        '#a5d59e': '#e6f7c7', '#efc181': '#ffefad', '#99c9ed': '#d9f5ff',
        '#e2afd5': '#ffeaff', '#82d3c4': '#cbf9ec', '#ff998f': '#ffeaf1',
    },
}


def rgb(color):
    return np.array(list(bytes.fromhex(color[1:]))) / 255


def luminance(color):
    return srgb_luminance(rgb(color))


def srgb_luminance(channels):
    linear = np.where(channels <= 0.04045, channels / 12.92,
                      ((channels + 0.055) / 1.055) ** 2.4)
    return linear @ [0.2126, 0.7152, 0.0722]


def background_luminance(tint, wallpaper, alpha):
    return srgb_luminance(alpha * rgb(tint) + (1 - alpha) * wallpaper / 255)


def ratio(text, background):
    return (np.maximum(text, background) + 0.05) / (np.minimum(text, background) + 0.05)


def summarize(colors, background):
    minimum, p05 = [], []
    for color in colors:
        contrast = ratio(luminance(color), background)
        minimum.append(contrast.min())
        p05.append(np.percentile(contrast, 5))
    return {'min': round(float(min(minimum)), 3), 'p05': round(float(min(p05)), 3)}


def main():
    theme_dir = Path(__file__).resolve().parent.parent / 'themes'
    wallpaper_dir = Path.home() / 'Pictures' / 'Field-Notes'
    samples = {}
    for filename in WALLPAPERS:
        with Image.open(wallpaper_dir / filename) as image:
            blurred = image.convert('RGB').filter(ImageFilter.GaussianBlur(BLUR_PX))
            samples[filename] = np.array(blurred)[::SAMPLE_STRIDE, ::SAMPLE_STRIDE].copy()

    themes = {}
    for name, palette in PALETTES.items():
        theme = json.loads((theme_dir / f'field-notes-{name.lower()}.json').read_text())
        tint = theme['colors']['editor.background']
        colors = {theme['colors']['editor.foreground'],
                  *theme['semanticTokenColors'].values(),
                  *(rule['settings']['foreground'] for rule in theme['tokenColors'])}
        if colors != palette.keys():
            raise ValueError(f'{name}: foregrounds changed; review the candidate palette')
        solid = summarize(colors, np.array([luminance(tint)]))
        wallpapers = {}
        for filename, wallpaper in samples.items():
            background = background_luminance(tint, wallpaper, ALPHA)
            wallpapers[filename] = {
                'solid_original': solid,
                'glass_original': summarize(colors, background),
                'glass_candidate': summarize(palette.values(), background_luminance(TINT[name], wallpaper, ALPHA)),
            }
        themes[name] = {'editor_background': tint, 'glass_tint': TINT[name], 'palette': palette, 'wallpapers': wallpapers}

    print(json.dumps({
        'alpha': ALPHA, 'wallpaper_blur_radius_px': BLUR_PX, 'sample_stride_px': SAMPLE_STRIDE,
        'method': ('Offline wallpaper-only estimate: sRGB blend, then WCAG luminance ratio. '
                   'For each metric take the worst foreground; p05 is spatial per foreground. '
                   'No compositor capture, scaling/cropping, selections, or other surfaces.'),
        'themes': themes,
    }, indent=2))


if __name__ == '__main__':
    main()
