@echo off
rem cargo-low.cmd - start cargo at BelowNormal priority so the editor and the
rem terminal stay responsive while all cores are busy.
rem Usage: tools\cargo-low.cmd <cargo arguments...>
setlocal
start "" /wait /b /low cmd /c cargo %*
exit /b %errorlevel%
