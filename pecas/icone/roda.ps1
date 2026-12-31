param($d)
Add-Type -AssemblyName System.Drawing
function C($r,$g,$b){[Drawing.Color]::FromArgb($r,$g,$b)}
function B($c){New-Object Drawing.SolidBrush $c}
$S=1024
$p=New-Object Drawing.Bitmap $S,$S; $g=[Drawing.Graphics]::FromImage($p); $g.SmoothingMode='AntiAlias'
$path=New-Object Drawing.Drawing2D.GraphicsPath; $a=16;$z=$S-32;$r=300
$path.AddArc($a,$a,$r,$r,180,90);$path.AddArc($a+$z-$r,$a,$r,$r,270,90);$path.AddArc($a+$z-$r,$a+$z-$r,$r,$r,0,90);$path.AddArc($a,$a+$z-$r,$r,$r,90,90);$path.CloseFigure()
$g.FillPath((B (C 212 47 52)),$path)
function Disc($c,$rad){$g.FillEllipse((B $c),512-$rad,512-$rad,2*$rad,2*$rad)}
$ink=C 23 24 28; $white=C 244 244 246
Disc $ink 420; Disc $white 318; Disc $ink 272
for($i=0;$i -lt 10;$i++){ $s=$g.Save(); $g.TranslateTransform(512,512); $g.RotateTransform($i*36)
 $pts=[Drawing.PointF[]]@((New-Object Drawing.PointF -20,-60),(New-Object Drawing.PointF -31,-285),(New-Object Drawing.PointF 31,-285),(New-Object Drawing.PointF 20,-60)); $g.FillPolygon((B $white),$pts); $g.Restore($s)}
Disc $white 98; Disc (C 212 47 52) 52
$o=New-Object Drawing.Bitmap 256,256; $q=[Drawing.Graphics]::FromImage($o); $q.InterpolationMode='HighQualityBicubic'; $q.PixelOffsetMode='HighQuality'; $q.DrawImage($p,0,0,256,256); $o.Save("$d/roda.png")
