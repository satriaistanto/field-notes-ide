"""Apply lightweight Hyprland settings once per battery transition, without polling."""
import signal
import subprocess as sp
from pathlib import Path
import gi
gi.require_version('GLibUnix', '2.0')
from gi.repository import Gio, GLib, GLibUnix

level = Path('/sys/class/backlight/intel_backlight/brightness')
cap = round(int(level.with_name('max_brightness').read_text()) * 0.5**4)
light = ['brightnessctl', '-q', '-d', 'intel_backlight', 'set']
lean = 'hl.config({decoration={blur={enabled=false},shadow={enabled=false},inactive_opacity=1.0},animations={enabled=false},misc={mouse_move_enables_dpms=true,key_press_enables_dpms=true}})'
active = False
saved = None


def apply(on_battery):
    global active, saved
    if active == on_battery:
        return
    if on_battery:
        sp.run(['hyprctl', 'eval', lean], check=True, timeout=5)
        active = True
        sp.run(['/usr/bin/python3', '/usr/bin/powerprofilesctl', 'set', 'power-saver'], timeout=8)
        current = int(level.read_text())
        if current > cap:
            saved = current
            sp.run([*light, str(cap)], check=True, timeout=5)
    else:
        active = False
        # Don't undo manual brightness adjustments.
        if saved is not None and int(level.read_text()) == cap:
            sp.run([*light, str(saved)], timeout=5)
        saved = None
        sp.run(['hyprctl', 'reload'], timeout=5)
    print('Battery desktop:', active, flush=True)


def update(proxy, *args):
    state = proxy.get_cached_property('OnBattery')
    if state is not None:
        apply(state.unpack())


if __name__ == '__main__':
    loop = GLib.MainLoop()
    GLibUnix.signal_add(GLib.PRIORITY_DEFAULT, signal.SIGTERM, lambda *_: loop.quit())
    proxy = Gio.DBusProxy.new_for_bus_sync(Gio.BusType.SYSTEM, 0, None, 'org.freedesktop.UPower',
                                          '/org/freedesktop/UPower', 'org.freedesktop.UPower', None)
    proxy.connect('g-properties-changed', update)
    try:
        update(proxy)
        loop.run()
    finally:
        apply(False)
