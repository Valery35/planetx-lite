# PlanetX Lite. Copyright (C) 2026 ООО «Информ++».
# SPDX-License-Identifier: Apache-2.0
"""Просмотр в системном WebKitGTK на Linux."""
import sys
import gi

gi.require_version("Gtk", "3.0")
gi.require_version("WebKit2", "4.1")
from gi.repository import Gtk, WebKit2

window = Gtk.Window(title="PlanetX · 360°")
window.set_default_size(720, 560)
window.connect("destroy", Gtk.main_quit)
view = WebKit2.WebView.new_with_context(WebKit2.WebContext.new_ephemeral())
window.add(view)
view.load_html(sys.stdin.buffer.read().decode("utf8"), None)
window.show_all()
Gtk.main()
