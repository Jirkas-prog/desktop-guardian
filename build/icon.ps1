using namespace System.Drawing
using namespace System.Drawing.Drawing2D
using namespace System.Drawing.Imaging
using namespace System.IO

# Rebuild the native multi-resolution icon from its vector paths.
[CmdletBinding()]
param(
    [string]$Output = (Join-Path $PSScriptRoot 'app.ico'),
    [string]$Preview
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

function New-GuardianShield([single]$Scale, [single]$Shift) {
    $p = [GraphicsPath]::new()
    $p.AddBezier(44,3, 48,1, 52,1, 56,3)
    $p.AddBezier(56,3, 70,10, 77,11, 88,13)
    $p.AddBezier(88,13, 93,14, 95,17, 95,22)
    $p.AddLine(95,22, 95,39)
    $p.AddBezier(95,39, 95,65, 81,84, 55,97)
    $p.AddBezier(55,97, 52,99, 48,99, 45,97)
    $p.AddBezier(45,97, 19,84, 5,65, 5,39)
    $p.AddLine(5,39, 5,22)
    $p.AddBezier(5,22, 5,17, 7,14, 12,13)
    $p.AddBezier(12,13, 23,11, 30,10, 44,3)
    $p.CloseFigure()
    $t = [Matrix]::new($Scale,0,0,$Scale,50*(1-$Scale),50*(1-$Scale)+$Shift)
    $p.Transform($t)
    $t.Dispose()
    return $p
}

function New-GuardianFrame([int]$Size) {
    $n = [Math]::Max(640,$Size*5)
    $canvas = [Bitmap]::new($n,$n, [PixelFormat]::Format32bppPArgb)
    $g = [Graphics]::FromImage($canvas)
    $g.ScaleTransform($n/100,$n/100)
    $g.SmoothingMode = [SmoothingMode]::AntiAlias
    $g.PixelOffsetMode = [PixelOffsetMode]::Half
    $small = $Size -le 24
    $edge = New-GuardianShield 1 0
    $rim = New-GuardianShield 0.974 -0.6
    $face = New-GuardianShield $(if ($small) {0.974} else {0.925}) -0.2
    $ink = [LinearGradientBrush]::new([Point]::new(34,0),[Point]::new(66,98),
        [Color]::FromArgb(41,143,255),[Color]::FromArgb(1,48,153))
    $g.FillPath($ink,$edge)
    $ink.Dispose()
    if (!$small) {
        $rimLight = [LinearGradientBrush]::new([Point]::new(43,0),[Point]::new(57,95),
            [Color]::FromArgb(195,237,255),[Color]::FromArgb(36,111,241))
        $g.FillPath($rimLight,$rim)
        $rimLight.Dispose()
    }
    $blue = [LinearGradientBrush]::new([Point]::new(22,4),[Point]::new(78,93),
        [Color]::White,[Color]::Blue)
    $stops = [ColorBlend]::new(4)
    $stops.Colors = [Color[]]@([Color]::FromArgb(36,168,255),[Color]::FromArgb(11,115,253),
        [Color]::FromArgb(21,83,225),[Color]::FromArgb(4,44,154))
    $stops.Positions = [single[]]@(0,0.36,0.66,1)
    $blue.InterpolationColors = $stops
    $g.FillPath($blue,$face)
    $blue.Dispose()
    if (!$small) {
        $g.SetClip($face)
        $sweep = [GraphicsPath]::new()
        $sweep.AddBezier(4,82, 55,75, 79,56, 95,13)
        $sweep.AddLine(103,10, 102,99)
        $sweep.AddLine(102,99, 0,99)
        $sweep.CloseFigure()
        $light = [LinearGradientBrush]::new([Point]::new(14,86),[Point]::new(97,16),
            [Color]::FromArgb(20,0,38,172),[Color]::FromArgb(116,46,194,255))
        $g.FillPath($light,$sweep)
        $sweep.Dispose()
        $light.Dispose()
        $g.ResetClip()
    }
    $rim.Dispose()
    $face.Dispose()
    $edge.Dispose()

    # Align tile boundaries with real pixels at taskbar sizes.
    $u = 100.0/$Size
    $x = [Math]::Round($Size*0.25)*$u
    $y = [Math]::Round($Size*0.235)*$u
    $side = [Math]::Round($Size*0.207)*$u
    $gap = [Math]::Max(1,[Math]::Round($Size*0.055))*$u
    if ($Size -eq 28 -or $Size -eq 32) { $y -= $u }
    $r = $side*0.22
    $mark = [GraphicsPath]::new()
    foreach ($cell in @(@($x,$y),@(($x+$side+$gap),$y),@($x,($y+$side+$gap)))) {
        $l,$t = $cell
        $right = $l+$side-2*$r
        $bottom = $t+$side-2*$r
        $mark.StartFigure()
        $mark.AddArc($l,$t,2*$r,2*$r,180,90)
        $mark.AddArc($right,$t,2*$r,2*$r,270,90)
        $mark.AddArc($right,$bottom,2*$r,2*$r,0,90)
        $mark.AddArc($l,$bottom,2*$r,2*$r,90,90)
        $mark.CloseFigure()
    }
    $tick = [GraphicsPath]::new()
    if ($Size -le 32) {
        $tick.AddLine(55,60, 63,68.5)
        $tick.AddLine(63,68.5, 80.5,50)
    } else {
        $tick.AddLine(55.6,59.7, 62.5,66.4)
        $tick.AddLine(62.5,66.4, 78.9,48.4)
    }
    $pen = [Pen]::new([Color]::White, $(if($small){10.3}else{8.3}))
    $pen.StartCap = $pen.EndCap = [LineCap]::Round
    $pen.LineJoin = [LineJoin]::Round
    if (!$small) {
        $g.TranslateTransform(0,1.3)
        $shadow = [SolidBrush]::new([Color]::FromArgb(76,0,26,135))
        $pen.Color = $shadow.Color
        $g.FillPath($shadow,$mark)
        $g.DrawPath($pen,$tick)
        $g.TranslateTransform(0,-1.3)
        $pen.Color = [Color]::White
        $shadow.Dispose()
    }
    $g.FillPath([Brushes]::White,$mark)
    $g.DrawPath($pen,$tick)
    $mark.Dispose()
    $tick.Dispose()
    $pen.Dispose()
    $g.Dispose()

    $frame = [Bitmap]::new($Size,$Size,[PixelFormat]::Format32bppArgb)
    $out = [Graphics]::FromImage($frame)
    $out.InterpolationMode = [InterpolationMode]::HighQualityBicubic
    $out.PixelOffsetMode = [PixelOffsetMode]::Half
    $out.DrawImage($canvas,0,0,$Size,$Size)
    $out.Dispose()
    $canvas.Dispose()
    return $frame
}

# Use 32-bit DIBs with matching AND masks for small images and PNG for large ones.
function Get-GuardianPayload([Bitmap]$Frame) {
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

$sizes = 16,20,24,28,32,36,40,42,44,48,56,60,64,70,72,80,96,128,256
$index = [MemoryStream]::new()
$writer = [BinaryWriter]::new($index)
$writer.Write([int]65536)
$writer.Write([uint16]$sizes.Count)
$frames = [MemoryStream]::new()
foreach ($s in $sizes) {
    $frame = New-GuardianFrame $s
    $bytes = Get-GuardianPayload $frame
    if ($s -eq 256 -and $Preview) { [File]::WriteAllBytes($Preview,$bytes) }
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
