Broidy for Linux

Run it from this folder:

    ./broidy

To have it among your applications, put it where programs are looked for
and tell the desktop about it:

    install -Dm755 broidy ~/.local/bin/broidy
    install -Dm644 broidy.png ~/.local/share/icons/hicolor/256x256/apps/broidy.png
    install -Dm644 broidy.desktop ~/.local/share/applications/broidy.desktop

and, for it to be offered among the programs a design, a machine's file
(PES, DST, JEF…) or a picture is opened with, tell the desktop of the
machines' kinds of file:

    install -Dm644 broidy-mime.xml ~/.local/share/mime/packages/broidy.xml
    update-mime-database ~/.local/share/mime
    update-desktop-database ~/.local/share/applications

(~/.local/bin has to be in your PATH, as it is on most systems.)

It needs what a desktop has already: X11 or Wayland, fontconfig, and a
graphics driver with Vulkan or OpenGL.

Broidy is open source under the MIT License. What it includes from other
projects, and under what licenses, is in the licenses folder.
https://github.com/monteirohat/broidy
