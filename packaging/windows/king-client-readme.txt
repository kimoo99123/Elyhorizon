King Client

The Windows installer includes the Electron launcher, the native Minecraft 26.3 game package,
Horizon resource preparer, and Java 25 preparation toolchain. The JDK license and notices are
included under `runtime`.

The first launch downloads Minecraft 26.3 files and assets from Mojang, then prepares them for the
native client. This may take several minutes. The resulting game files and saves stay in the
launcher's user-data directory. Microsoft sessions are sent through a private stdin pipe and are
not placed in process arguments or written to disk by the launcher.

The installer already contains the matching native client, so it can start without a prior release
upload. Future native updates are available from the King Client releases:
https://github.com/kiadkiad676767-lgtm/KingClient/releases

Offline profiles work only with offline-mode servers. The launcher includes the King Client module
menu and wardrobe UI changes for Minecraft 26.3.
