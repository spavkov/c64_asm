@echo off
rem Starts ONE MEGAHERTZ in the C64 emulator VICE (folder "vice"), a PAL C64 with the softer sound chip (8580).
rem The sound starts quietly: 25 is the volume in percent. M in the demo fades the music out and in.
if not exist "%~dp0vice\bin\x64sc.exe" (
  echo The emulator VICE is not in this folder. Get it from https://vice-emu.sourceforge.io ,
  echo start x64sc, turn the volume down and drag onemhz.d64 onto its window. More in README.md.
  pause
  exit /b 1
)
start "" "%~dp0vice\bin\x64sc.exe" -default -model c64 -sidenginemodel 257 -sidfilters -soundvolume 25 +confirmonexit -autostartprgmode 1 -autostart "%~dp0onemhz.prg"
