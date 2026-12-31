using namespace System.Drawing
using namespace System.Drawing.Drawing2D
using namespace System.Drawing.Imaging
using namespace System.IO

# The artwork uses a 100-unit square. Render each size separately for Windows.
[CmdletBinding()]
param(
    [string]$Output = (Join-Path $PSScriptRoot 'app.ico'),
    [string]$Preview
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing, WindowsBase, PresentationCore

function New-Frame([int]$Size) {
    $canvas = [Windows.Media.DrawingVisual]::new()
    $dc = $canvas.RenderOpen()
    $s = [Math]::Max(256, $Size * 2)
    $dc.PushTransform([Windows.Media.ScaleTransform]::new($s/100.0,$s/100.0))
    function Paint-Path([string]$Color, [string]$Data, [double]$Width=0) {
        $brush = [Windows.Media.BrushConverter]::new().ConvertFromString("#$Color")
        $pen = $null
        if ($Width) {
            $pen = [Windows.Media.Pen]::new($brush,$Width)
            $pen.LineJoin = $pen.StartLineCap = $pen.EndLineCap = 'Round'
            $brush = $null
        }
        $dc.DrawGeometry($brush, $pen, [Windows.Media.Geometry]::Parse($Data))
    }
    function Paint-Dot($x,$y,$r,$color) {
        $dc.DrawEllipse([Windows.Media.BrushConverter]::new().ConvertFromString("#$color"),$null,[Windows.Point]::new($x,$y),$r,$r)
    }
    $ink='142F50'
    $tile=[Windows.Media.LinearGradientBrush]::new([Windows.Media.Color]'#CFF1FF',[Windows.Media.Color]'#6FB5F9',67.0)
    $dc.DrawRoundedRectangle($tile,$null,[Windows.Rect]::new(1,1,98,98),24,24)
    $fine=$Size -ge 36
    $small=$Size -lt 24
    # A sentinel owl with a check mark on its shield-shaped breast.
    Paint-Path $ink 'M13,13 Q28,16 37,23 Q50,18 63,23 Q72,16 87,13 L81,36 C94,68 67,84 50,92 C33,84 6,68 19,36 Z'
    Paint-Path '35669E' 'M20,23 Q34,26 50,41 Q66,26 80,23 L74,35 Q52,42 50,59 Q48,42 26,35 Z'
    Paint-Dot 34 44 16 'FAFEFF'
    Paint-Dot 66 44 16 'FAFEFF'
    Paint-Dot 36 44 9 $ink
    Paint-Dot 64 44 9 $ink
    if (!$small) {
        Paint-Dot 33 41 3 'FFFFFF'
        Paint-Dot 61 41 3 'FFFFFF'
    }
    Paint-Path 'FFC879' 'M44,54 L50,50 L56,54 L50,62 Z'
    Paint-Path 'B2E6FF' 'M39,70 L47,77 L62,64' 6
    if ($fine) {
        Paint-Path '75BCF5' 'M22,58 Q25,65 32,70 M78,58 Q75,65 68,70' 2
        Paint-Path '98D7FF' 'M43,26 L50,31 L57,26' 2
    }
    $dc.Pop()
    $dc.Close()
    $render=[Windows.Media.Imaging.RenderTargetBitmap]::new($s,$s,96,96,[Windows.Media.PixelFormats]::Pbgra32)
    $render.Render($canvas)
    $img=[Bitmap]::new($s,$s,[PixelFormat]::Format32bppPArgb)
    $mem=$img.LockBits([Rectangle]::new(0,0,$s,$s),[ImageLockMode]::WriteOnly,$img.PixelFormat)
    $render.CopyPixels([Windows.Int32Rect]::Empty,$mem.Scan0,$s*$mem.Stride,$mem.Stride)
    $img.UnlockBits($mem)
    $frame=[Bitmap]::new($Size,$Size)
    $g=[Graphics]::FromImage($frame)
    $g.InterpolationMode=[InterpolationMode]::HighQualityBicubic
    $g.PixelOffsetMode=[PixelOffsetMode]::Half
    $g.DrawImage($img,0,0,$Size,$Size)
    $g.Dispose()
    $img.Dispose()
    return $frame
}

# Use 32-bit DIBs with matching AND masks for small images and PNG for large ones.
function Get-Payload([Bitmap]$Frame) {
    $size = $Frame.Width
    $stream = [MemoryStream]::new()
    if ($size -gt 48) {
        $Frame.Save($stream,[ImageFormat]::Png)
    } else {
        $bin = [BinaryWriter]::new($stream)
        foreach ($v in @(40,$size,($size*2),0x00200001,0,($size*$size*4),0,0,0,0)) {
            $bin.Write([int]$v)
        }
        $stride = 4*[int][Math]::Ceiling($size/32)
        $mask = [byte[]]::new($size*$stride)
        for ($row=0;$row -lt $size;$row++) {
            for ($col=0;$col -lt $size;$col++) {
                $c = $Frame.GetPixel($col,$size-1-$row)
                $bin.Write($c.ToArgb())
                if ($c.A -eq 0) {
                    $position = $row*$stride+($col -shr 3)
                    $mask[$position] = $mask[$position] -bor (128 -shr ($col%8))
                }
            }
        }
        $bin.Write($mask)
        $bin.Flush()
        $bin.Dispose()
    }
    $bytes = $stream.ToArray()
    $stream.Dispose()
    return ,$bytes
}

if ($Preview) {
    $previewFrame = New-Frame 512
    $previewFrame.Save($Preview,[ImageFormat]::Png)
    $previewFrame.Dispose()
}
$sizes = 16,20,24,28,32,36,40,42,44,48,56,60,64,70,72,80,96,128,256
$index = [MemoryStream]::new()
$writer = [BinaryWriter]::new($index)
$writer.Write([int]65536)
$writer.Write([uint16]$sizes.Count)
$frames = [MemoryStream]::new()
foreach ($s in $sizes) {
    $frame = New-Frame $s
    $bytes = Get-Payload $frame
    $frame.Dispose()
    $writer.Write([byte]($s%256))
    $writer.Write([byte]($s%256))
    $writer.Write([uint16]0)
    $writer.Write([uint16]1)
    $writer.Write([uint16]32)
    $writer.Write([uint32]$bytes.Length)
    $writer.Write([uint32](6+16*$sizes.Count+$frames.Length))
    $frames.Write($bytes,0,$bytes.Length)
}
$writer.Write($frames.ToArray())
$writer.Flush()
[File]::WriteAllBytes($Output,$index.ToArray())
$writer.Dispose()
$frames.Dispose()
$index.Dispose()
