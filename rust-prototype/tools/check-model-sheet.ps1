# How many of the model sheet's kinds are in their pictures (tools/run-smoke.ps1 calls this after a model-sheet run).
# A model is drawn in <kind>_look.png when more than 300 of its pixels are not one of the sheet's three flat key colours
# (sky, floor, grid line: src/model_sheet.rs). A shader that does not compile leaves the plain floor: 0 drawn.
# Prints the number of kinds drawn. ASCII only (Windows PowerShell 5.1 reads scripts as cp1252).
param([Parameter(Mandatory)][string]$Dir, [Parameter(Mandatory)][string[]]$Kinds)
Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @'
using System;
using System.Drawing;
using System.Drawing.Imaging;
public static class SheetPixels {
    static bool Near(int r, int g, int b, int R, int G, int B) { return Math.Abs(r - R) + Math.Abs(g - G) + Math.Abs(b - B) < 24; }
    public static int Model(string path) {
        using (var bmp = new Bitmap(path)) {
            var rect = new Rectangle(0, 0, bmp.Width, bmp.Height);
            var data = bmp.LockBits(rect, ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
            int n = 0;
            try {
                var bytes = new byte[data.Stride * data.Height];
                System.Runtime.InteropServices.Marshal.Copy(data.Scan0, bytes, 0, bytes.Length);
                for (int y = 0; y < data.Height; y++) for (int x = 0; x < data.Width; x++) {
                    int i = y * data.Stride + x * 4; int b = bytes[i], g = bytes[i + 1], r = bytes[i + 2];
                    if (!Near(r, g, b, 31, 48, 61) && !Near(r, g, b, 40, 140, 160) && !Near(r, g, b, 20, 90, 110)) n++;
                }
            } finally { bmp.UnlockBits(data); }
            return n;
        }
    }
}
'@
$drawn = 0
foreach ($k in $Kinds) {
    $f = Join-Path $Dir "${k}_look.png"
    if ((Test-Path $f) -and [SheetPixels]::Model($f) -gt 300) { $drawn++ }
}
$drawn
