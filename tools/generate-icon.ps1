$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

$outputDirectory = Join-Path $PSScriptRoot '..\assets'
[System.IO.Directory]::CreateDirectory($outputDirectory) | Out-Null
$outputPath = Join-Path $outputDirectory 'nextstep.ico'
$sizes = @(16, 24, 32, 48, 64, 128, 256)
$images = @()

function Fill-Polygon($Graphics, $Color, $Coordinates) {
    $brush = [System.Drawing.SolidBrush]::new([System.Drawing.ColorTranslator]::FromHtml($Color))
    try {
        $points = @(
            for ($i = 0; $i -lt $Coordinates.Count; $i += 2) {
                [System.Drawing.PointF]::new($Coordinates[$i], $Coordinates[$i + 1])
            }
        )
        $Graphics.FillPolygon($brush, [System.Drawing.PointF[]]$points)
    } finally {
        $brush.Dispose()
    }
}

foreach ($size in $sizes) {
    $bitmap = [System.Drawing.Bitmap]::new($size, $size)
    $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
    $stream = [System.IO.MemoryStream]::new()
    try {
        $graphics.Clear([System.Drawing.Color]::Transparent)
        $graphics.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
        $graphics.ScaleTransform($size / 256.0, $size / 256.0)
        Fill-Polygon $graphics '#717985' @(32,64, 72,24, 232,24, 192,64)
        Fill-Polygon $graphics '#252a32' @(192,64, 232,24, 232,184, 192,224)
        Fill-Polygon $graphics '#101419' @(32,64, 192,64, 192,224, 32,224)
        Fill-Polygon $graphics '#f0f4f8' @(56,90, 80,90, 144,150, 144,90, 168,90, 168,178, 144,178, 80,118, 80,178, 56,178)
        Fill-Polygon $graphics '#69c5ca' @(56,194, 84,194, 84,204, 56,204)
        Fill-Polygon $graphics '#efc56c' @(96,194, 124,194, 124,204, 96,204)
        Fill-Polygon $graphics '#d87c95' @(136,194, 164,194, 164,204, 136,204)
        $bitmap.Save($stream, [System.Drawing.Imaging.ImageFormat]::Png)
        $images += ,$stream.ToArray()
    } finally {
        $stream.Dispose()
        $graphics.Dispose()
        $bitmap.Dispose()
    }
}

$file = [System.IO.File]::Create($outputPath)
$writer = [System.IO.BinaryWriter]::new($file)
try {
    $writer.Write([uint16]0)
    $writer.Write([uint16]1)
    $writer.Write([uint16]$sizes.Count)
    $offset = 6 + 16 * $sizes.Count
    for ($i = 0; $i -lt $sizes.Count; $i++) {
        $dimension = if ($sizes[$i] -eq 256) { 0 } else { $sizes[$i] }
        $writer.Write([byte]$dimension)
        $writer.Write([byte]$dimension)
        $writer.Write([byte]0)
        $writer.Write([byte]0)
        $writer.Write([uint16]1)
        $writer.Write([uint16]32)
        $writer.Write([uint32]$images[$i].Length)
        $writer.Write([uint32]$offset)
        $offset += $images[$i].Length
    }
    foreach ($image in $images) {
        $writer.Write([byte[]]$image)
    }
} finally {
    $writer.Dispose()
}

Write-Output "Generated $outputPath (7 icon sizes)"
