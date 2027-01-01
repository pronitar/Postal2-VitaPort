param(
    [Parameter(Mandatory)][string]$VitaSdk,
    [Parameter(Mandatory)][string]$BuildDir,
    [string]$LibVita2dSource
)

$ErrorActionPreference = 'Stop'
$VitaSdk = (Resolve-Path -LiteralPath $VitaSdk).Path
New-Item -ItemType Directory -Force -Path $BuildDir | Out-Null
$BuildDir = (Resolve-Path -LiteralPath $BuildDir).Path
$native = Join-Path $PSScriptRoot '../native'
$platform = Join-Path $native 'platform'
$common = Join-Path $VitaSdk 'share/gcc-arm-vita-eabi/samples/common'
$gcc = Join-Path $VitaSdk 'bin/arm-vita-eabi-gcc'
if ($IsWindows -or $env:OS -eq 'Windows_NT') {
    $gcc += '.exe'
}

$includes = @('-I', $common, '-I', (Join-Path $native 'third-party/libvita2d/include'))
$warnings = @('-Werror=incompatible-pointer-types', '-Werror=implicit-function-declaration')

function Compile-Object([string]$SourcePath, [string]$ObjectName, [string[]]$Flags) {
    & $gcc -O3 -std=gnu11 @Flags -c $SourcePath -o (Join-Path $BuildDir $ObjectName)
    if ($LASTEXITCODE -ne 0) {
        throw "Compilation failed: $SourcePath"
    }
}

$publicFlags = @('-DP2_DEV29=0') + $warnings + $includes
Compile-Object (Join-Path $platform 'scene-5.0.c') 'scene-0.2.0.o' $publicFlags
Compile-Object (Join-Path $platform 'vita2d_texture.c') 'vita2d_texture-0.2.0.o' $publicFlags
Compile-Object (Join-Path $platform 'audio-4.16.c') 'audio-0.2.0.o' $publicFlags
Compile-Object (Join-Path $platform 'utils-4.19.c') 'utils-4.19-0.2.0.o' $publicFlags
Compile-Object (Join-Path $platform 'vita2d-2.5.c') 'vita2d-2.5-0.2.0.o' $publicFlags
Compile-Object (Join-Path $platform 'runtime-console-5.0.c') 'console-0.2.0.o' $publicFlags
Compile-Object (Join-Path $platform 'native-threads-5.18c.c') 'native-threads.o' @('-Wall', '-Werror')

# These support objects retain the original libvita2d and directory build flags.
$supportFlags = @('-DP2_DEV29=1') + $warnings + $includes
foreach ($name in 'directory-5.3b', 'vita2d_draw') {
    Compile-Object (Join-Path $platform "$name.c") "$name.o" $supportFlags
}
Compile-Object (Join-Path $common 'debugScreen.c') 'debugScreen.o' $supportFlags

# The MIT-licensed libvita2d upstream supplies these compiled shaders together
# with their Cg sources. Use the exact dependencies linked into the release.
$shaderRevision = 'a8f15ab09d5233f0a4e4ad0e8f6ade0da888cbed'
$shaderHashes = Import-Csv -LiteralPath (Join-Path $native 'shaders/stock-objects.csv')
foreach ($shader in $shaderHashes) {
    $name = $shader.Name
    $destination = Join-Path $BuildDir $name
    if ($LibVita2dSource) {
        $source = Join-Path $LibVita2dSource "libvita2d/shader/compiled/$name"
        Copy-Item -LiteralPath $source -Destination $destination -Force
    } elseif (!(Test-Path -LiteralPath $destination -PathType Leaf)) {
        $url = "https://raw.githubusercontent.com/xerpi/libvita2d/$shaderRevision/libvita2d/shader/compiled/$name"
        Invoke-WebRequest -UseBasicParsing -Uri $url -OutFile $destination
    }
    if ((Get-FileHash -LiteralPath $destination -Algorithm SHA256).Hash -cne $shader.Sha256) {
        throw "libvita2d shader object differs from the release dependency: $name"
    }
}
