@echo off
rem Compile Hunyuan3D-2 texture extensions (custom_rasterizer + mesh_processor) for the portable Python.
rem Builds from a short path (E:\hb) to dodge Windows MAX_PATH errors.
setlocal
set "PACK=%~dp0..\Hunyuan3D2_WinPortable"
set "PY=%PACK%\python_standalone\python.exe"
set "TEX=%PACK%\Hunyuan3D-2\hy3dgen\texgen"
set "CUDA_HOME=C:\Program Files\NVIDIA GPU Computing Toolkit\CUDA\v12.9"
set "PATH=%CUDA_HOME%\bin;%PATH%"
set "TORCH_CUDA_ARCH_LIST=12.0"
set DISTUTILS_USE_SDK=1
set "VS=%ProgramFiles(x86)%\Microsoft Visual Studio\2022\BuildTools"
call "%VS%\VC\Auxiliary\Build\vcvars64.bat" >nul || exit /b 1

set "HB=E:\hb"
if exist "%HB%" rmdir /s /q "%HB%"
mkdir "%HB%\tmp"
set "TMP=%HB%\tmp"
set "TEMP=%HB%\tmp"
robocopy "%TEX%\custom_rasterizer" "%HB%\cr" /E /NFL /NDL /NJH /NJS /XD build >nul
robocopy "%TEX%\differentiable_renderer" "%HB%\dr" /E /NFL /NDL /NJH /NJS /XD build >nul

pushd "%HB%\cr"
"%PY%" -sm pip install --no-build-isolation . || exit /b 2
popd
pushd "%HB%\dr"
"%PY%" -sm pip install --no-build-isolation . || exit /b 3
for /r "%HB%\dr\build" %%f in (mesh_processor*.pyd) do copy /y "%%f" "%TEX%\differentiable_renderer\" >nul
popd
echo TEXTURE_DEPS_OK
