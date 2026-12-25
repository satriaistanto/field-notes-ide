# Wallpaper generator

The [finished wallpapers](../desktop/Pictures/Field-Notes/) are ready to use. To draw the four prints and their preview sheet yourself, run this from the repository root:

```bash
python3 tools/field-prints.py
```

Install Pycairo, NumPy and Pillow first. Check the JetBrainsMono Nerd Font path near the end of [the script](field-prints.py). It creates `rendered-prints/` and stops if that folder already exists. It won’t change your desktop wallpaper.
