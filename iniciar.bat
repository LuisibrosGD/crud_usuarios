@echo off
rem Inicia el CRUD de usuarios. Se puede abrir con doble clic.

rem Consola en UTF-8 para ver bien acentos y bordes de las tablas.
chcp 65001 > nul

rem Ubicarse en la carpeta de este archivo (usa el usuarios.db de aqui).
cd /d "%~dp0"

rem Por si cargo no esta en el PATH de esta ventana.
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"

rem -q oculta los mensajes de compilacion de cargo.
cargo run -q
if errorlevel 1 (
    echo.
    echo Ocurrio un error al compilar o ejecutar el programa.
    pause
)
