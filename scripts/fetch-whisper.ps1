# Builds whisper-cli (Vulkan, linked statically) and downloads its model into vendor\whisper.
# Needs git, the Vulkan SDK, and cmake + ninja + MinGW-w64 (the WinLibs package has all three).
$ErrorActionPreference = 'Stop'
$root = Join-Path $PSScriptRoot '..\vendor\whisper'
$src = Join-Path $root 'src'
$build = Join-Path $root 'build'
$model = Join-Path $root 'models\ggml-large-v3-turbo.bin'
$hash = '1fc70f774d38eb169993ac391eea357ef47c88757ef72ee5943879b7e8e2bc69'

if (-not $env:VULKAN_SDK) { throw 'Install the Vulkan SDK first: winget install KhronosGroup.VulkanSDK' }
$env:PATH = "$(Split-Path (Get-Command cmake).Source);$env:VULKAN_SDK\Bin;$env:PATH"

if (-not (Test-Path (Join-Path $src 'CMakeLists.txt'))) {
    git clone --depth 1 --branch v1.9.6 https://github.com/ggml-org/whisper.cpp $src
    if ($LASTEXITCODE) { throw 'git clone failed' }
}
cmake -S $src -B $build -G Ninja -DCMAKE_BUILD_TYPE=Release -DGGML_VULKAN=1 -DGGML_OPENMP=OFF -DBUILD_SHARED_LIBS=OFF -DWHISPER_BUILD_TESTS=OFF -DCMAKE_EXE_LINKER_FLAGS=-static
if ($LASTEXITCODE) { throw 'cmake failed' }
cmake --build $build --target whisper-cli
if ($LASTEXITCODE) { throw 'build failed' }

if (-not (Test-Path $model)) {
    New-Item -ItemType Directory -Force (Split-Path $model) | Out-Null
    curl.exe -L --fail -o "$model.part" https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-turbo.bin
    if ($LASTEXITCODE) { throw 'download failed' }
    if ((Get-FileHash "$model.part" -Algorithm SHA256).Hash -ne $hash) { throw 'model hash mismatch' }
    Move-Item "$model.part" $model
}
