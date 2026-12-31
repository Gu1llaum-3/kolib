@echo off
rem Installs or updates Kolib on the Kobo plugged into this Windows computer.
rem Only writes to .adds\kolib and .adds\nm\kolib: books, KOReader and the Kobo software are left alone.
setlocal
set "KOBO="
for %%d in (D E F G H I J K L M N O P Q R S T U V W X Y Z) do if exist "%%d:\.kobo\version" set "KOBO=%%d:"
if not defined KOBO (
	echo No Kobo found. Plug it in, tap "Connect" on its screen, then start again.
	goto failed
)
if not exist "%KOBO%\.adds\nm\" (
	echo NickelMenu is missing: it is the menu that starts Kolib.
	echo 1. Download KoboRoot.tgz from https://github.com/pgaskin/NickelMenu/releases/latest
	echo 2. Put it in the hidden .kobo folder of the Kobo, without opening it.
	echo 3. Eject the Kobo, unplug it, and wait for it to restart. Then start this again.
	goto failed
)
if not exist "%~dp0kolib" (
	echo Some files are missing next to this script. Unzip the whole archive first.
	goto failed
)
set "KNOWN="
findstr /r "374$ 378$ 374.$ 378.$" "%KOBO%\.kobo\version" >nul && set "KNOWN=1"
if defined KNOWN goto copy
echo This Kobo is not an Aura H2O Edition 2, the only one Kolib was made for.
echo It will most likely not work. See docs/porting.md in the project.
set "ANSWER="
set /p "ANSWER=Install it anyway, to try? [y/N] "
if /i not "%ANSWER%"=="y" (
	echo Nothing was installed.
	goto failed
)
:copy
if not exist "%KOBO%\.adds\kolib\" mkdir "%KOBO%\.adds\kolib"
copy /y /b "%~dp0kolib" "%KOBO%\.adds\kolib\kolib" >nul || goto badcopy
copy /y /b "%~dp0kolib.sh" "%KOBO%\.adds\kolib\kolib.sh" >nul || goto badcopy
copy /y /b "%~dp0nickelmenu" "%KOBO%\.adds\nm\kolib" >nul || goto badcopy
if not defined KNOWN if not exist "%KOBO%\.adds\kolib\experimental" >"%KOBO%\.adds\kolib\experimental" echo 374 300
echo Kolib is installed. Eject the Kobo, unplug it, then open NickelMenu ^> Kolib.
pause
exit /b 0
:badcopy
echo The copy went wrong. Is the Kobo full?
:failed
pause
exit /b 1
