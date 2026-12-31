# Installing Kolib

For a **Kobo Aura H2O Edition 2**. About ten minutes, no technical knowledge needed.

Kolib only adds files in two places on the reader, `.adds/kolib` and `.adds/nm/kolib`. It does not modify the Kobo
software, and your books are only read.

## 1. Make a copy

Plug the Kobo into the computer, tap "Connect" on its screen, and copy your books to the computer.

## 2. Install NickelMenu

NickelMenu adds a menu to the Kobo, and Kolib is started from it. Skip this step if you already have it, for KOReader for
example.

1. Download `KoboRoot.tgz` from the [NickelMenu releases](https://github.com/pgaskin/NickelMenu/releases/latest). Do not
   open it. If your browser unpacked it into `KoboRoot.tar`, download it again with another browser.
2. Show hidden files. Mac: Cmd + Shift + `.` in the Finder. Windows: View > Show > Hidden items. Linux: Ctrl + H.
3. Put `KoboRoot.tgz` in the `.kobo` folder of the Kobo.
4. Eject the Kobo and unplug it. It installs the menu and restarts.

NickelMenu is a separate project. Its [own page](https://pgaskin.net/NickelMenu/) says which Kobo software it supports.
Kolib was tried with version 4.38.

## 3. Install Kolib

1. Download the latest `kolib-….zip` from the [releases](https://github.com/Gu1llaum-3/kolib/releases) and unzip it.
2. Plug the Kobo in and tap "Connect".
3. Open the unzipped `kolib` folder, then:
   - **Mac**: double-click `install.command`. If macOS refuses to open it, go to System Settings > Privacy & Security and
     choose "Open Anyway". Or open the Terminal, type `sh` and a space, drop `install.command` on the window, and press Enter.
   - **Windows**: double-click `install.bat`. If Windows shows a warning, choose "More info", then "Run anyway".
   - **Linux**: run `sh install.sh` in a terminal.
4. When it says "Kolib is installed", eject the Kobo if that is not done, and unplug it.

### By hand

If you would rather not run a script, with hidden files shown:

1. In the `.adds` folder of the Kobo, create a folder named `kolib`. Copy `kolib` and `kolib.sh` into it.
2. Copy `nickelmenu` into `.adds/nm`, and rename it `kolib`.

Add the files one by one, as above. Never replace the whole `.adds` folder: it also holds NickelMenu and KOReader.

## 4. Start it

Open NickelMenu, then choose Kolib. The first time, it reads your books, and prepares the current ones in the background.

To leave: Menu > Back to the Kobo software.

## Updating

Do step 3 again with the new archive. Your progress, pile and settings are kept.

## Removing

Delete the folder `.adds/kolib` and the file `.adds/nm/kolib`. This also deletes the progress saved by Kolib.

## If something goes wrong

- **Nothing happens when choosing Kolib**: the reader was probably refused. The reason is at the end of
  `.adds/kolib/kolib.log`.
- **The screen is frozen**: hold the power button until the reader turns off, then turn it on. The Kobo software is back.
- **Touch does not respond**: wait. After an install or an update, Kolib closes by itself if it recognises no touch within
  two minutes.
- **Anything else**: [open an issue](https://github.com/Gu1llaum-3/kolib/issues) with the end of `kolib.log`. It can
  contain the file names of your books: remove those you do not want to share.
